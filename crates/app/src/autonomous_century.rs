use crate::{
    advance_autonomous_relationship_policy, AutonomousRelationshipConfig, InteractionCoordinator,
};
use replatform_navigation::ReservationTable;
use replatform_persistence::{decode, encode, restore, snapshot, SaveError};
use replatform_simulation::{
    advance_action_queues, advance_autonomous_career_system, advance_autonomous_policy_system,
    advance_population_system, advance_work_system, has_canonical_sim_order, open_account,
    register_work_definition, register_work_income, set_activity_level, validate_economy_state,
    validate_estate_decisions, validate_genealogy_state, validate_households,
    validate_lifecycle_state, validate_population, validate_work_state, ActivityLevel,
    ActivityTransitionReason, AutonomousBirthConfig, AutonomousCareerConfig, AutonomousPolicyStage,
    CareerId, CellId, GameTime, Household, HouseholdId, LifeStage, Money, Motive, Needs, Scheduler,
    Sim, SimId, SimLifecycle, SimulationContext, SimulationContextSnapshot, SimulationPhase,
    SimulationSeed, SimulationTrace, Tick, Traits, WorkDefinition, WorkUnitId, WorldState,
    TICKS_PER_DAY,
};
use replatform_world::LotId;
use std::collections::BTreeSet;

pub const AUTONOMOUS_CENTURY_SCHEMA_VERSION: u16 = 1;
pub const AUTONOMOUS_CENTURY_MAX_SIMS: usize = 500;
pub const AUTONOMOUS_CENTURY_DEFAULT_YEARS: u64 = 100;
pub const AUTONOMOUS_CENTURY_DEFAULT_CHECKPOINTS: u32 = 100;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AutonomousCenturyManifest {
    pub schema_version: u16,
    pub seed: u64,
    pub sims: usize,
    pub years: u64,
    pub checkpoint_count: u32,
}

impl Default for AutonomousCenturyManifest {
    fn default() -> Self {
        Self {
            schema_version: AUTONOMOUS_CENTURY_SCHEMA_VERSION,
            seed: 42,
            sims: AUTONOMOUS_CENTURY_MAX_SIMS,
            years: AUTONOMOUS_CENTURY_DEFAULT_YEARS,
            checkpoint_count: AUTONOMOUS_CENTURY_DEFAULT_CHECKPOINTS,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutonomousCenturyEventKind {
    Career,
    Relationship,
    Birth,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AutonomousCenturyProvenance {
    pub kind: AutonomousCenturyEventKind,
    pub subject: SimId,
    pub event_id: u64,
    pub owner_applied: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutonomousCenturyCheckpointReport {
    pub checkpoint: u32,
    pub tick: Tick,
    pub active_sims: usize,
    pub newborns: usize,
    pub adults: usize,
    pub elders: usize,
    pub births_applied: usize,
    pub deaths_observed: usize,
    pub relationship_transitions: usize,
    pub household_count: usize,
    pub max_household_size: usize,
    pub household_size_distribution: Vec<(usize, usize)>,
    pub career_assignments: usize,
    pub work_terminals: usize,
    pub income_events: usize,
    pub genealogy_edges: usize,
    pub estate_outcomes: usize,
    pub pending_events: usize,
    pub applied_events: usize,
    pub failed_events: usize,
    pub deferred_events: usize,
    pub save_bytes: usize,
    pub invariant_violations: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutonomousCenturyReport {
    pub manifest: AutonomousCenturyManifest,
    pub target_tick: Tick,
    pub final_tick: Tick,
    pub checkpoints: u32,
    pub execution_mode: &'static str,
    pub sim_count: usize,
    pub career_assignments: usize,
    pub relationship_transitions: usize,
    pub births_applied: usize,
    pub semantic_events: usize,
    pub peak_pending_events: usize,
    pub save_bytes: usize,
    pub peak_save_bytes: usize,
    pub replay_hash: u64,
    pub provenance: Vec<AutonomousCenturyProvenance>,
    pub checkpoint_reports: Vec<AutonomousCenturyCheckpointReport>,
    /// Terminal population failure counts by stable code label at the end of
    /// the run. Exposed so a growing `failed` ledger is explained by its
    /// actual codes instead of an assumption (TASK-104 residual 5).
    pub failed_event_codes: Vec<(&'static str, usize)>,
    pub repeated_equal: bool,
    pub continuation_equal: bool,
    pub invariant_violations: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AutonomousCenturyError {
    InvalidManifest,
    Save(SaveError),
    TimeAdvance,
}

fn checkpoint_reports_semantically_equal(
    left: &[AutonomousCenturyCheckpointReport],
    right: &[AutonomousCenturyCheckpointReport],
) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|(left, right)| {
            let mut left = left.clone();
            let mut right = right.clone();
            left.save_bytes = 0;
            right.save_bytes = 0;
            left == right
        })
}

/// Runs the explicit opt-in century fixture. The normal runtime remains
/// unchanged; this boundary owns only deterministic fixture orchestration.
pub fn run_autonomous_century_scenario(
    manifest: AutonomousCenturyManifest,
) -> Result<AutonomousCenturyReport, AutonomousCenturyError> {
    validate_manifest(manifest)?;
    let (world, context) = build_fixture(manifest);
    let continuous = run_once(
        world.clone(),
        SimulationContext::from_snapshot(context.snapshot()),
        manifest,
        None,
    )?;
    let repeated = run_once(
        world.clone(),
        SimulationContext::from_snapshot(context.snapshot()),
        manifest,
        None,
    )?;
    let continued = run_once(world, context, manifest, Some(manifest.years / 2))?;

    let mut report = continuous.report;
    report.repeated_equal = report.replay_hash == repeated.report.replay_hash
        && report.provenance == repeated.report.provenance
        && report.final_tick == repeated.report.final_tick
        && report.semantic_events == repeated.report.semantic_events
        && report.checkpoint_reports == repeated.report.checkpoint_reports;
    report.continuation_equal = report.replay_hash == continued.report.replay_hash
        && report.final_tick == continued.report.final_tick
        && report.semantic_events == continued.report.semantic_events
        && report.provenance == continued.report.provenance
        && checkpoint_reports_semantically_equal(
            &report.checkpoint_reports,
            &continued.report.checkpoint_reports,
        )
        && continued.state == continuous.state;
    report.save_bytes = continued.report.save_bytes;
    report.peak_save_bytes = continued.report.peak_save_bytes;
    report.peak_pending_events = report
        .peak_pending_events
        .max(continued.report.peak_pending_events);
    report.invariant_violations = invariant_violations(&continuous.state.0, &continuous.state.1);
    Ok(report)
}

#[derive(Clone)]
struct RunResult {
    state: (WorldState, SimulationContextSnapshot),
    report: AutonomousCenturyReport,
}

fn run_once(
    mut world: WorldState,
    mut context: SimulationContext,
    manifest: AutonomousCenturyManifest,
    save_split_years: Option<u64>,
) -> Result<RunResult, AutonomousCenturyError> {
    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = ReservationTable::default();
    let mut provenance = Vec::new();
    let mut save_bytes = 0;
    let mut peak_save_bytes = 0;
    let mut peak_pending_events = 0;
    let mut checkpoint_reports = Vec::new();
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Autonomy, advance_autonomous_policy_system)
        .with_phase_system(SimulationPhase::Autonomy, advance_autonomous_career_system)
        .with_phase_system(SimulationPhase::Background, advance_population_system)
        .with_phase_system(SimulationPhase::Background, advance_work_system)
        .with_phase_system(SimulationPhase::Actions, advance_action_queues);
    let split_checkpoint = save_split_years.map(|years| {
        (years.saturating_mul(manifest.checkpoint_count as u64) / manifest.years).max(1)
    });

    for checkpoint in 1..=manifest.checkpoint_count {
        let current_time = world.time;
        for sim_id in [SimId(1), SimId(2)] {
            if let Some(sim) = world.sims.iter_mut().find(|sim| sim.id == sim_id) {
                sim.needs.social = replatform_simulation::Motive::new(0.2, 0.0, current_time);
            }
        }
        if replatform_simulation::relationship_disposition(&context, SimId(1), SimId(2))
            != replatform_simulation::RelationshipDisposition::Positive
        {
            let before_relationships = context.relationships.clone();
            let relationship_report = advance_autonomous_relationship_policy(
                &mut world,
                &mut context,
                &mut coordinator,
                &mut reservations,
                &mut trace,
                &AutonomousRelationshipConfig {
                    enabled: true,
                    max_candidates: 64,
                    max_pairs_per_step: 1,
                    cooldown_ticks: 1,
                    negative_enabled: true,
                },
            );
            for (key, relationship) in &context.relationships {
                if before_relationships.get(key) == Some(relationship) {
                    continue;
                }
                provenance.push(AutonomousCenturyProvenance {
                    kind: AutonomousCenturyEventKind::Relationship,
                    subject: key.0,
                    event_id: relationship_report
                        .last_completed_interaction
                        .map_or(0, |interaction_id| interaction_id.0),
                    owner_applied: true,
                });
            }
        }

        let target_tick = manifest
            .years
            .saturating_mul(365)
            .saturating_mul(TICKS_PER_DAY)
            .saturating_mul(u64::from(checkpoint))
            / u64::from(manifest.checkpoint_count);
        let before_schedules = context
            .work_schedules
            .keys()
            .copied()
            .collect::<BTreeSet<_>>();
        let before_applied = context.population.applied.len();
        scheduler
            .advance_to_with_external(
                &mut world,
                &mut context,
                &mut trace,
                GameTime::new(Tick(target_tick)),
                &mut |phase, _, phase_context, _| {
                    if phase == SimulationPhase::Autonomy {
                        peak_pending_events =
                            peak_pending_events.max(phase_context.population.pending.len());
                    }
                },
            )
            .map_err(|_| AutonomousCenturyError::TimeAdvance)?;

        for schedule_id in context
            .work_schedules
            .keys()
            .filter(|id| !before_schedules.contains(id))
        {
            if let Some(schedule) = context.work_schedules.get(schedule_id) {
                provenance.push(AutonomousCenturyProvenance {
                    kind: AutonomousCenturyEventKind::Career,
                    subject: schedule.sim_id,
                    event_id: schedule_id.0,
                    owner_applied: true,
                });
            }
        }
        let applied_events = context.population.applied.values().skip(before_applied);
        for event in applied_events {
            if let replatform_simulation::PopulationEventKind::BirthRequest { parents, .. } =
                &event.kind
            {
                if let Some(subject) = parents.first().copied() {
                    provenance.push(AutonomousCenturyProvenance {
                        kind: AutonomousCenturyEventKind::Birth,
                        subject,
                        event_id: event.id.0,
                        owner_applied: true,
                    });
                }
            }
        }
        peak_pending_events = peak_pending_events.max(context.population.pending.len());

        if split_checkpoint == Some(u64::from(checkpoint)) {
            let payload = encode(snapshot(&world, &context, None, None))
                .map_err(AutonomousCenturyError::Save)?;
            save_bytes = payload.len();
            peak_save_bytes = peak_save_bytes.max(save_bytes);
            let restored = restore(decode(&payload).map_err(AutonomousCenturyError::Save)?)
                .map_err(AutonomousCenturyError::Save)?;
            world = restored.world;
            context = restored.context;
            coordinator = InteractionCoordinator::new();
            reservations = ReservationTable::default();
        }

        let context_snapshot = context.snapshot();
        let mut stage_counts = [0usize; 3];
        for record in context.lifecycle.records.values() {
            match context
                .lifecycle
                .policy
                .stage_at(record.birth_tick, world.time.tick)
            {
                LifeStage::Newborn => stage_counts[0] += 1,
                LifeStage::Adult => stage_counts[1] += 1,
                LifeStage::Elder => stage_counts[2] += 1,
            }
        }
        let mut household_sizes = BTreeSet::new();
        let mut household_counts = std::collections::BTreeMap::new();
        for sim in &world.sims {
            *household_counts.entry(sim.household).or_insert(0usize) += 1;
        }
        household_sizes.extend(household_counts.values().copied());
        let mut household_size_distribution = std::collections::BTreeMap::new();
        for size in household_counts.values().copied() {
            *household_size_distribution.entry(size).or_insert(0usize) += 1;
        }
        checkpoint_reports.push(AutonomousCenturyCheckpointReport {
            checkpoint,
            tick: world.time.tick,
            active_sims: world.sims.len(),
            newborns: stage_counts[0],
            adults: stage_counts[1],
            elders: stage_counts[2],
            births_applied: provenance
                .iter()
                .filter(|event| event.kind == AutonomousCenturyEventKind::Birth)
                .count(),
            deaths_observed: context
                .lifecycle
                .records
                .values()
                .filter(|record| record.death_tick.is_some())
                .count(),
            relationship_transitions: provenance
                .iter()
                .filter(|event| event.kind == AutonomousCenturyEventKind::Relationship)
                .count(),
            household_count: household_counts.len(),
            max_household_size: household_sizes.iter().next_back().copied().unwrap_or(0),
            household_size_distribution: household_size_distribution.into_iter().collect(),
            career_assignments: provenance
                .iter()
                .filter(|event| event.kind == AutonomousCenturyEventKind::Career)
                .count(),
            work_terminals: context.applied_work_transitions.len(),
            income_events: context.economy.applied_events.len(),
            genealogy_edges: context.genealogy.edges.len(),
            estate_outcomes: context.estate_decisions.len(),
            pending_events: context.population.pending.len(),
            applied_events: context.population.applied.len(),
            failed_events: context.population.failed.len(),
            deferred_events: 0,
            save_bytes: if split_checkpoint == Some(u64::from(checkpoint)) {
                save_bytes
            } else {
                0
            },
            invariant_violations: invariant_violations(&world, &context_snapshot),
        });
    }

    let state = (world.clone(), context.snapshot());
    let mut failed_codes = std::collections::BTreeMap::new();
    for failure in context.population.failed.values() {
        *failed_codes.entry(failure.code.label()).or_insert(0usize) += 1;
    }
    let report = AutonomousCenturyReport {
        manifest,
        target_tick: Tick(
            manifest
                .years
                .saturating_mul(365)
                .saturating_mul(TICKS_PER_DAY),
        ),
        final_tick: world.time.tick,
        checkpoints: manifest.checkpoint_count,
        execution_mode: "semantic-fast-forward-checkpoints",
        sim_count: world.sims.len(),
        career_assignments: provenance
            .iter()
            .filter(|event| event.kind == AutonomousCenturyEventKind::Career)
            .count(),
        relationship_transitions: provenance
            .iter()
            .filter(|event| event.kind == AutonomousCenturyEventKind::Relationship)
            .count(),
        births_applied: provenance
            .iter()
            .filter(|event| event.kind == AutonomousCenturyEventKind::Birth)
            .count(),
        semantic_events: provenance.len(),
        peak_pending_events,
        save_bytes,
        peak_save_bytes,
        replay_hash: trace.replay_hash(),
        provenance,
        checkpoint_reports,
        failed_event_codes: failed_codes.into_iter().collect(),
        repeated_equal: false,
        continuation_equal: false,
        invariant_violations: invariant_violations(&state.0, &state.1),
    };
    Ok(RunResult { state, report })
}

fn build_fixture(manifest: AutonomousCenturyManifest) -> (WorldState, SimulationContext) {
    let template = replatform_simulation::demo_world().sims[0].clone();
    let mut world = replatform_simulation::demo_world();
    world.sims = (1..=manifest.sims)
        .map(|id| Sim {
            id: SimId(id as u64),
            household: HouseholdId(1),
            needs: Needs {
                social: Motive::new(if id <= 2 { 0.2 } else { 1.0 }, 0.0, GameTime::new(Tick(0))),
                ..template.needs
            },
            ..template.clone()
        })
        .collect();
    world.households = vec![Household { id: HouseholdId(1) }];

    let mut context = SimulationContext::new(SimulationSeed(manifest.seed));
    context.lifecycle.policy = replatform_simulation::LifeStagePolicy {
        newborn_ticks: 0,
        elder_ticks: TICKS_PER_DAY * 365 * 101,
    };
    context.population.policy.max_active_sims = Some(manifest.sims + 1);
    context.population.policy.max_households = Some(1);
    context.population.policy.known_lots = Some([LotId(2)].into_iter().collect());
    context.population.policy.topology_epoch = Some(1);
    context.autonomous_policy.enabled_stages = [
        AutonomousPolicyStage::Career,
        AutonomousPolicyStage::Relationship,
        AutonomousPolicyStage::Birth,
    ]
    .into_iter()
    .collect();
    context.autonomous_policy.max_candidates_per_stage = 64;
    context.autonomous_career = AutonomousCareerConfig {
        enabled: true,
        max_candidates_per_step: 64,
        max_assignments_per_step: 16,
        schedule_duration_ticks: 2,
        ..Default::default()
    };
    context.autonomous_birth = AutonomousBirthConfig {
        max_parent_candidates: 64,
        max_pairs_per_step: 1,
        max_births_per_step: 1,
        cooldown_ticks: 1,
        max_household_members: None,
    };
    register_work_definition(
        &mut context,
        WorkDefinition {
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
        },
    )
    .expect("century fixture work definition must be unique");
    register_work_income(&mut context, WorkUnitId(1), Money(100))
        .expect("century fixture wage must be positive");
    open_account(&world, &mut context, HouseholdId(1), Money(0))
        .expect("century fixture household account must be unique");
    context.household_homes.insert(HouseholdId(1), LotId(2));
    for sim in &world.sims {
        context.sim_lots.insert(sim.id, LotId(2));
        context.traits.insert(
            sim.id,
            if sim.id <= SimId(2) {
                Traits::new(0, 0, 100, 0, 0)
            } else {
                Traits::default()
            },
        );
        context.lifecycle.records.insert(
            sim.id,
            SimLifecycle {
                birth_tick: Tick(0),
                stage: LifeStage::Adult,
                death_tick: None,
                death_cause: None,
            },
        );
        world.sim_positions.insert(sim.id, CellId(1));
        let _ = set_activity_level(
            &world,
            &mut context,
            &mut SimulationTrace::default(),
            sim.id,
            ActivityLevel::Active,
            ActivityTransitionReason::Scenario,
        );
    }
    context.relationships.insert(
        replatform_simulation::RelationshipKey::new(SimId(1), SimId(2))
            .expect("century fixture parents must differ"),
        replatform_simulation::RelationshipState {
            affinity: replatform_simulation::SOCIAL_POSITIVE_THRESHOLD - 1,
            ..replatform_simulation::RelationshipState::default()
        },
    );
    (world, context)
}

fn invariant_violations(world: &WorldState, context: &SimulationContextSnapshot) -> usize {
    let context = SimulationContext::from_snapshot(context.clone());
    usize::from(!has_canonical_sim_order(world))
        + usize::from(validate_lifecycle_state(world, &context).is_err())
        + usize::from(validate_genealogy_state(world, &context).is_err())
        + usize::from(
            validate_households(
                world,
                &context.household_homes,
                context.population.policy.known_lots.as_ref(),
            )
            .is_err(),
        )
        + usize::from(validate_population(world, &context).is_err())
        + usize::from(validate_work_state(world, &context).is_err())
        + usize::from(validate_economy_state(world, &context).is_err())
        + usize::from(validate_estate_decisions(world, &context).is_err())
}

fn validate_manifest(manifest: AutonomousCenturyManifest) -> Result<(), AutonomousCenturyError> {
    if manifest.schema_version != AUTONOMOUS_CENTURY_SCHEMA_VERSION
        || manifest.sims != AUTONOMOUS_CENTURY_MAX_SIMS
        || manifest.years == 0
        || manifest.years < 2
        || !manifest.years.is_multiple_of(2)
        || manifest.checkpoint_count == 0
        || u64::from(manifest.checkpoint_count) > manifest.years
    {
        return Err(AutonomousCenturyError::InvalidManifest);
    }
    Ok(())
}
