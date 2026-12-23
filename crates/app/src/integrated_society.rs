use crate::{
    advance_autonomous_family_formation_policy, advance_autonomous_household_policy,
    advance_autonomous_relationship_policy, advance_autonomous_remote_social_policy,
    autonomous_remote_social_fixture_layout, AutonomousRelationshipConfig,
    AutonomousRemoteSocialConfig, InteractionCoordinator,
};
use replatform_navigation::ReservationTable;
use replatform_persistence::{decode, encode, restore, snapshot};
use replatform_simulation::{
    advance_autonomous_career_system, advance_autonomous_policy_system, advance_lifecycle,
    advance_population_system, advance_work_system, demo_world, validate_estate_decisions,
    validate_genealogy_state, validate_households, validate_lifecycle_state, validate_population,
    AutonomousBirthConfig, AutonomousCareerConfig, AutonomousPolicyStage, GameTime, Household,
    HouseholdId, LifeStage, LifeStagePolicy, Motive, Needs, Sim, SimId, SimLifecycle,
    SimulationContext, SimulationContextSnapshot, SimulationSeed, SimulationTrace, Tick, Traits,
    WorldState,
};
use replatform_world::{CellId, DistrictLayout, RegionId, StreamingState};

pub const AUTONOMOUS_SOCIETY_SCHEMA_VERSION: u16 = 1;
pub const AUTONOMOUS_SOCIETY_FIXTURE_ID: &str = "replatform-app-autonomous-society-v1";
pub const AUTONOMOUS_SOCIETY_MAX_SEEDS: usize = 4;
pub const AUTONOMOUS_SOCIETY_MAX_STEPS: usize = 128;
pub const AUTONOMOUS_SOCIETY_MAX_PROVENANCE: usize = 4_096;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutonomousSocietyManifest {
    pub schema_version: u16,
    pub seeds: Vec<u64>,
    pub steps: usize,
    pub checkpoints: Vec<usize>,
    pub provenance_capacity: usize,
}

impl Default for AutonomousSocietyManifest {
    fn default() -> Self {
        Self {
            schema_version: AUTONOMOUS_SOCIETY_SCHEMA_VERSION,
            seeds: vec![42, 43],
            steps: 32,
            checkpoints: vec![8],
            provenance_capacity: AUTONOMOUS_SOCIETY_MAX_PROVENANCE,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutonomousSocietyDisposition {
    Verified,
    TypedFailure,
    Deferred,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutonomousSocietyBottleneck {
    None,
    Mechanism,
    EligibilityOrPolicy,
    Constant,
    MissingMechanic,
    MeasurementGap,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutonomousSocietyEdgeStatus {
    Verified,
    Deferred,
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutonomousSocietyProvenance {
    pub kind: &'static str,
    pub tick: Tick,
    pub subjects: Vec<SimId>,
    pub event_id: Option<u64>,
    pub owner: &'static str,
    pub outcome: &'static str,
    pub setup: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutonomousSocietySeedReport {
    pub seed: u64,
    pub local_interactions: usize,
    pub remote_attempts: usize,
    pub remote_arrivals: usize,
    pub relationship_transitions: usize,
    pub household_transitions: usize,
    pub births_applied: usize,
    pub next_generation_participants: usize,
    pub natural_deaths: usize,
    pub estate_outcomes: usize,
    pub pending_events: usize,
    pub applied_events: usize,
    pub failed_events: usize,
    pub invariant_violations: usize,
    pub repeated_equal: bool,
    pub checkpoint_continuation_equal: bool,
    pub compact_continuation_equal: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutonomousSocietyReport {
    pub schema_version: u16,
    pub fixture_id: &'static str,
    pub seeds: usize,
    pub steps: usize,
    pub local_interactions: usize,
    pub remote_attempts: usize,
    pub remote_arrivals: usize,
    pub relationship_transitions: usize,
    pub household_transitions: usize,
    pub births_applied: usize,
    pub next_generation_participants: usize,
    pub natural_deaths: usize,
    pub estate_outcomes: usize,
    pub pending_events: usize,
    pub applied_events: usize,
    pub failed_events: usize,
    pub deferred_events: usize,
    pub provenance: usize,
    pub provenance_overflow: usize,
    pub setup_events_excluded: bool,
    pub no_authored_future_events: bool,
    pub same_household_split_observed: bool,
    pub cross_household_cohabitation_observed: bool,
    pub repeated_equal: bool,
    pub checkpoint_continuation_equal: bool,
    pub compact_continuation_equal: bool,
    pub invariant_violations: usize,
    pub bottleneck: AutonomousSocietyBottleneck,
    pub disposition: AutonomousSocietyDisposition,
    pub per_seed: Vec<AutonomousSocietySeedReport>,
    pub provenance_events: Vec<AutonomousSocietyProvenance>,
    pub local_social_status: AutonomousSocietyEdgeStatus,
    pub remote_social_status: AutonomousSocietyEdgeStatus,
    pub household_status: AutonomousSocietyEdgeStatus,
    pub birth_status: AutonomousSocietyEdgeStatus,
    pub next_generation_status: AutonomousSocietyEdgeStatus,
    pub mortality_status: AutonomousSocietyEdgeStatus,
}

#[derive(Clone, Debug, PartialEq)]
struct SocietyRun {
    world: WorldState,
    context: SimulationContextSnapshot,
    report: AutonomousSocietyReport,
}

pub fn run_autonomous_society_characterization(
    manifest: AutonomousSocietyManifest,
) -> Result<AutonomousSocietyReport, &'static str> {
    validate_manifest(&manifest)?;
    let mut runs = Vec::with_capacity(manifest.seeds.len());
    for seed in &manifest.seeds {
        let (world, context, district, streaming) = fixture(*seed);
        runs.push(run(
            world,
            context,
            district,
            Some(streaming),
            &manifest,
            0,
            manifest.steps,
        )?);
    }
    let mut continuation_flags = Vec::with_capacity(manifest.seeds.len());
    for (index, seed) in manifest.seeds.iter().enumerate() {
        continuation_flags.push(run_continuation_checks(*seed, &manifest, &runs[index])?);
    }
    for (run, (repeated_equal, checkpoint_equal, compact_equal)) in
        runs.iter_mut().zip(&continuation_flags)
    {
        run.report.repeated_equal = *repeated_equal;
        run.report.checkpoint_continuation_equal = *checkpoint_equal;
        run.report.compact_continuation_equal = *compact_equal;
    }
    let mut report = aggregate_reports(&runs, &manifest);
    report.repeated_equal = continuation_flags.iter().all(|flags| flags.0);
    report.checkpoint_continuation_equal = continuation_flags.iter().all(|flags| flags.1);
    report.compact_continuation_equal = continuation_flags.iter().all(|flags| flags.2);
    report.disposition = if report.invariant_violations != 0 {
        AutonomousSocietyDisposition::TypedFailure
    } else if report.repeated_equal
        && report.checkpoint_continuation_equal
        && report.compact_continuation_equal
        && runs.iter().all(|run| {
            run.report.relationship_transitions >= 2
                && run.report.household_transitions >= 2
                && run.report.births_applied >= 2
                && run.report.next_generation_participants >= 2
                && run.report.natural_deaths >= 2
        })
    {
        AutonomousSocietyDisposition::Verified
    } else {
        AutonomousSocietyDisposition::Deferred
    };
    Ok(report)
}

fn run_continuation_checks(
    seed: u64,
    manifest: &AutonomousSocietyManifest,
    baseline: &SocietyRun,
) -> Result<(bool, bool, bool), &'static str> {
    let (repeat_world, repeat_context, repeat_district, repeat_streaming) = fixture(seed);
    let repeated = run(
        repeat_world,
        repeat_context,
        repeat_district,
        Some(repeat_streaming),
        manifest,
        0,
        manifest.steps,
    )?;
    let (checkpoint_world, checkpoint_context, checkpoint_district, checkpoint_streaming) =
        fixture(seed);
    let checkpoint_step = manifest.checkpoints[0];
    let prefix = run(
        checkpoint_world,
        checkpoint_context,
        checkpoint_district.clone(),
        Some(checkpoint_streaming.clone()),
        manifest,
        0,
        checkpoint_step,
    )?;
    let checkpoint_context = SimulationContext::from_snapshot(prefix.context.clone());
    let uninterrupted_suffix = run(
        prefix.world.clone(),
        SimulationContext::from_snapshot(prefix.context.clone()),
        checkpoint_district.clone(),
        Some(checkpoint_streaming.clone()),
        manifest,
        checkpoint_step,
        manifest.steps,
    )?;
    let checkpoint = encode(snapshot(
        &prefix.world,
        &checkpoint_context,
        Some(checkpoint_district.clone()),
        Some(checkpoint_streaming.clone()),
    ))
    .map_err(|_| "society checkpoint encoding failed")?;
    let restored = restore(decode(&checkpoint).map_err(|_| "society checkpoint decoding failed")?)
        .map_err(|_| "society checkpoint restore failed")?;
    let restored_district = restored
        .district
        .ok_or("society checkpoint omitted district")?;
    let restored_streaming = restored
        .streaming
        .ok_or("society checkpoint omitted streaming")?;
    let continued = run(
        restored.world,
        restored.context,
        restored_district,
        Some(restored_streaming),
        manifest,
        checkpoint_step,
        manifest.steps,
    )?;
    let compacted =
        restore(decode(&checkpoint).map_err(|_| "society compact source decoding failed")?)
            .map_err(|_| "society compact source restore failed")?;
    let compact_payload = snapshot(&compacted.world, &compacted.context, None, None);
    let compacted_snapshot = replatform_persistence::compact(
        &compact_payload,
        Vec::new(),
        Vec::new(),
        replatform_persistence::CompactionPolicy::default(),
    )
    .map_err(|_| "society compaction failed")?;
    let compact_payload = replatform_persistence::materialize_compacted(&compacted_snapshot)
        .map_err(|_| "society compact materialization failed")?;
    let compacted_district = compacted
        .district
        .ok_or("society compact snapshot omitted district")?;
    let compacted = run(
        compact_payload.world,
        SimulationContext::from_snapshot(compact_payload.context),
        compacted_district,
        compact_payload.streaming,
        manifest,
        checkpoint_step,
        manifest.steps,
    )?;
    Ok((
        repeated.world == baseline.world && repeated.context == baseline.context,
        continuation_equivalent(&uninterrupted_suffix, &continued)
            && continuation_report_equivalent(&uninterrupted_suffix, &continued),
        continuation_equivalent(&uninterrupted_suffix, &compacted)
            && continuation_report_equivalent(&uninterrupted_suffix, &compacted),
    ))
}

fn continuation_equivalent(expected: &SocietyRun, actual: &SocietyRun) -> bool {
    let mut expected_world = expected.world.clone();
    let mut actual_world = actual.world.clone();
    for world in [&mut expected_world, &mut actual_world] {
        for sim in &mut world.sims {
            sim.actions.clear();
        }
        world.movements.clear();
    }
    if expected_world != actual_world {
        return false;
    }
    let mut expected_context = expected.context.clone();
    let mut actual_context = actual.context.clone();
    expected_context.applied_interactions.clear();
    expected_context.applied_interaction_order.clear();
    actual_context.applied_interactions.clear();
    actual_context.applied_interaction_order.clear();
    expected_context.due_activities.clear();
    expected_context.background_events.clear();
    actual_context.due_activities.clear();
    actual_context.background_events.clear();
    expected_context == actual_context
}

fn continuation_report_equivalent(expected: &SocietyRun, actual: &SocietyRun) -> bool {
    let mut expected_report = expected.report.clone();
    let mut actual_report = actual.report.clone();
    normalize_transient_interaction_ids(&mut expected_report);
    normalize_transient_interaction_ids(&mut actual_report);
    expected_report == actual_report
}

fn normalize_transient_interaction_ids(report: &mut AutonomousSocietyReport) {
    for event in &mut report.provenance_events {
        if event.kind == "relationship" {
            event.event_id = None;
        }
    }
}

fn aggregate_reports(
    runs: &[SocietyRun],
    manifest: &AutonomousSocietyManifest,
) -> AutonomousSocietyReport {
    let first = &runs[0].report;
    let sum = |value: fn(&AutonomousSocietyReport) -> usize| {
        runs.iter().map(|run| value(&run.report)).sum()
    };
    let per_seed = runs
        .iter()
        .zip(&manifest.seeds)
        .map(|(run, seed)| AutonomousSocietySeedReport {
            seed: *seed,
            local_interactions: run.report.local_interactions,
            remote_attempts: run.report.remote_attempts,
            remote_arrivals: run.report.remote_arrivals,
            relationship_transitions: run.report.relationship_transitions,
            household_transitions: run.report.household_transitions,
            births_applied: run.report.births_applied,
            next_generation_participants: run.report.next_generation_participants,
            natural_deaths: run.report.natural_deaths,
            estate_outcomes: run.report.estate_outcomes,
            pending_events: run.report.pending_events,
            applied_events: run.report.applied_events,
            failed_events: run.report.failed_events,
            invariant_violations: run.report.invariant_violations,
            repeated_equal: run.report.repeated_equal,
            checkpoint_continuation_equal: run.report.checkpoint_continuation_equal,
            compact_continuation_equal: run.report.compact_continuation_equal,
        })
        .collect::<Vec<_>>();
    AutonomousSocietyReport {
        schema_version: first.schema_version,
        fixture_id: first.fixture_id,
        seeds: runs.len(),
        steps: first.steps,
        local_interactions: sum(|report| report.local_interactions),
        remote_attempts: sum(|report| report.remote_attempts),
        remote_arrivals: sum(|report| report.remote_arrivals),
        relationship_transitions: sum(|report| report.relationship_transitions),
        household_transitions: sum(|report| report.household_transitions),
        births_applied: sum(|report| report.births_applied),
        next_generation_participants: sum(|report| report.next_generation_participants),
        natural_deaths: sum(|report| report.natural_deaths),
        estate_outcomes: sum(|report| report.estate_outcomes),
        pending_events: sum(|report| report.pending_events),
        applied_events: sum(|report| report.applied_events),
        failed_events: sum(|report| report.failed_events),
        deferred_events: sum(|report| report.deferred_events),
        provenance: sum(|report| report.provenance),
        provenance_overflow: sum(|report| report.provenance_overflow),
        setup_events_excluded: runs.iter().all(|run| run.report.setup_events_excluded),
        no_authored_future_events: runs.iter().all(|run| run.report.no_authored_future_events),
        same_household_split_observed: runs
            .iter()
            .any(|run| run.report.same_household_split_observed),
        cross_household_cohabitation_observed: runs
            .iter()
            .any(|run| run.report.cross_household_cohabitation_observed),
        repeated_equal: false,
        checkpoint_continuation_equal: false,
        compact_continuation_equal: false,
        invariant_violations: sum(|report| report.invariant_violations),
        bottleneck: aggregate_bottleneck(runs),
        disposition: AutonomousSocietyDisposition::Deferred,
        per_seed,
        provenance_events: runs
            .iter()
            .flat_map(|run| run.report.provenance_events.clone())
            .take(manifest.provenance_capacity)
            .collect(),
        local_social_status: aggregate_edge_status(
            runs.iter().map(|run| run.report.local_social_status),
        ),
        remote_social_status: aggregate_edge_status(
            runs.iter().map(|run| run.report.remote_social_status),
        ),
        household_status: aggregate_edge_status(runs.iter().map(|run| run.report.household_status)),
        birth_status: aggregate_edge_status(runs.iter().map(|run| run.report.birth_status)),
        next_generation_status: aggregate_edge_status(
            runs.iter().map(|run| run.report.next_generation_status),
        ),
        mortality_status: aggregate_edge_status(runs.iter().map(|run| run.report.mortality_status)),
    }
}

fn aggregate_edge_status(
    statuses: impl Iterator<Item = AutonomousSocietyEdgeStatus>,
) -> AutonomousSocietyEdgeStatus {
    let statuses = statuses.collect::<Vec<_>>();
    if statuses
        .iter()
        .all(|status| *status == AutonomousSocietyEdgeStatus::Verified)
    {
        AutonomousSocietyEdgeStatus::Verified
    } else if statuses.contains(&AutonomousSocietyEdgeStatus::Unavailable) {
        AutonomousSocietyEdgeStatus::Unavailable
    } else {
        AutonomousSocietyEdgeStatus::Deferred
    }
}

fn aggregate_bottleneck(runs: &[SocietyRun]) -> AutonomousSocietyBottleneck {
    let mut bottlenecks = runs.iter().map(|run| run.report.bottleneck);
    let Some(first) = bottlenecks.next() else {
        return AutonomousSocietyBottleneck::MeasurementGap;
    };
    if bottlenecks.all(|bottleneck| bottleneck == first) {
        first
    } else if first == AutonomousSocietyBottleneck::MissingMechanic
        || runs
            .iter()
            .any(|run| run.report.bottleneck == AutonomousSocietyBottleneck::MissingMechanic)
    {
        AutonomousSocietyBottleneck::MissingMechanic
    } else {
        AutonomousSocietyBottleneck::MeasurementGap
    }
}

fn validate_manifest(manifest: &AutonomousSocietyManifest) -> Result<(), &'static str> {
    if manifest.schema_version != AUTONOMOUS_SOCIETY_SCHEMA_VERSION
        || manifest.seeds.is_empty()
        || manifest.seeds.len() > AUTONOMOUS_SOCIETY_MAX_SEEDS
        || manifest
            .seeds
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != manifest.seeds.len()
        || manifest.steps == 0
        || manifest.steps > AUTONOMOUS_SOCIETY_MAX_STEPS
        || manifest.checkpoints.len() != 1
        || manifest.provenance_capacity == 0
        || manifest.provenance_capacity > AUTONOMOUS_SOCIETY_MAX_PROVENANCE
        || manifest
            .checkpoints
            .iter()
            .any(|checkpoint| *checkpoint == 0 || *checkpoint >= manifest.steps)
    {
        return Err("invalid autonomous society manifest");
    }
    Ok(())
}

fn fixture(
    seed: u64,
) -> (
    WorldState,
    SimulationContext,
    DistrictLayout,
    StreamingState,
) {
    let mut world = demo_world();
    let template = world.sims[0].clone();
    world.sims = (1..=6)
        .map(|id| Sim {
            id: SimId(id),
            household: HouseholdId(id),
            needs: Needs {
                social: Motive::new(0.2, 0.0, GameTime::new(Tick(0))),
                ..template.needs
            },
            ..template.clone()
        })
        .collect();
    world.households = (1..=6)
        .map(|id| Household {
            id: HouseholdId(id),
        })
        .collect();
    world.time = GameTime::new(Tick(0));
    for sim in &world.sims {
        world.sim_positions.insert(sim.id, CellId(1));
    }
    let mut context = SimulationContext::new(SimulationSeed(seed));
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 2,
        elder_ticks: 30,
    };
    context.population.policy.max_active_sims = Some(10);
    context.population.policy.max_households = Some(6);
    context.population.policy.known_lots = Some(
        [
            replatform_simulation::LotId(2),
            replatform_simulation::LotId(3),
            replatform_simulation::LotId(4),
            replatform_simulation::LotId(5),
            replatform_simulation::LotId(6),
            replatform_simulation::LotId(7),
            replatform_simulation::LotId(8),
            replatform_simulation::LotId(9),
        ]
        .into_iter()
        .collect(),
    );
    context.population.policy.topology_epoch = Some(1);
    // Distinct home lot per household (I-7 uniqueness invariant).
    for id in 1..=6u64 {
        context.household_homes.insert(
            HouseholdId(id),
            replatform_simulation::LotId((id + 1) as u32),
        );
    }
    context.autonomous_policy.enabled_stages = [
        AutonomousPolicyStage::Birth,
        AutonomousPolicyStage::Household,
        AutonomousPolicyStage::Mortality,
    ]
    .into_iter()
    .collect();
    context.autonomous_policy.max_candidates_per_stage = 8;
    context.autonomous_birth = AutonomousBirthConfig {
        max_parent_candidates: 8,
        max_pairs_per_step: 8,
        max_births_per_step: 1,
        cooldown_ticks: 2,
        max_household_members: None,
    };
    context.autonomous_career = AutonomousCareerConfig::default();
    context.autonomous_mortality.max_deaths_per_step = 1;
    for sim in &world.sims {
        context
            .sim_lots
            .insert(sim.id, replatform_simulation::LotId(2));
        context.traits.insert(sim.id, Traits::new(0, 0, 100, 0, 0));
        context.lifecycle.records.insert(
            sim.id,
            SimLifecycle {
                birth_tick: Tick(if matches!(sim.id, SimId(1) | SimId(3)) {
                    0
                } else {
                    2
                }),
                stage: LifeStage::Adult,
                death_tick: None,
                death_cause: None,
            },
        );
    }
    let mut district = autonomous_remote_social_fixture_layout();
    // Additional residential lots in region 1 so each household has a
    // distinct home and splits have free destinations (I-7).
    for lot_number in 4..=9u32 {
        let lot_id = replatform_world::LotId(lot_number);
        district.lots.insert(
            lot_id,
            replatform_world::Lot {
                id: lot_id,
                region_id: replatform_world::RegionId(1),
                building_id: None,
                public_place_id: None,
                zone_id: replatform_world::ZoneId(1),
            },
        );
        if let Some(region) = district.regions.get_mut(&replatform_world::RegionId(1)) {
            region.lot_ids.push(lot_id);
        }
        district
            .lot_cells
            .insert(lot_id, vec![replatform_world::CellId(lot_number + 8)]);
    }
    let mut streaming = StreamingState {
        budget: 2,
        ..StreamingState::default()
    };
    let _ = streaming.acquire_interest(&district, RegionId(1), 0);
    let _ = streaming.acquire_interest(&district, RegionId(2), 0);
    (world, context, district, streaming)
}

fn run(
    mut world: WorldState,
    mut context: SimulationContext,
    district: DistrictLayout,
    mut streaming: Option<StreamingState>,
    manifest: &AutonomousSocietyManifest,
    start_step: usize,
    end_step: usize,
) -> Result<SocietyRun, &'static str> {
    let initial_pending = context.population.pending.len();
    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = ReservationTable::default();
    let mut local_interactions = 0;
    let mut remote_attempts = 0;
    let mut remote_arrivals = 0;
    let mut relationship_transitions = 0;
    let mut relationship_provenance = Vec::new();
    let mut family_provenance = Vec::new();
    for _ in start_step..end_step {
        let current_time = world.time;
        for sim in &mut world.sims {
            sim.needs.social = Motive::new(0.2, 0.0, current_time);
        }
        let relationship = advance_autonomous_relationship_policy(
            &mut world,
            &mut context,
            &mut coordinator,
            &mut reservations,
            &mut trace,
            &AutonomousRelationshipConfig {
                enabled: true,
                max_candidates: 8,
                max_pairs_per_step: 2,
                cooldown_ticks: 2,
                negative_enabled: false,
            },
        );
        local_interactions += relationship.completed;
        relationship_transitions += relationship.completed_interactions.len();
        for completion in relationship.completed_interactions {
            relationship_provenance.push(AutonomousSocietyProvenance {
                kind: "relationship",
                tick: world.time.tick,
                subjects: vec![completion.pair.0, completion.pair.1],
                event_id: Some(completion.interaction_id.0),
                owner: "simulation::social",
                outcome: "owner_applied",
                setup: false,
            });
        }
        if let Some(streaming) = streaming.as_mut() {
            let remote = advance_autonomous_remote_social_policy(
                &mut world,
                &mut context,
                &district,
                streaming,
                &mut coordinator,
                &mut reservations,
                &mut trace,
                &AutonomousRemoteSocialConfig {
                    enabled: true,
                    max_candidates: 8,
                    max_attempts: 2,
                    max_movement_steps: 8,
                    fault_injection: None,
                },
            );
            remote_attempts += remote.route_attempts;
            remote_arrivals += usize::from(remote.actor_arrived_lot.is_some());
        }
        let family = advance_autonomous_family_formation_policy(&world, &mut context, &mut trace);
        for event in family.provenance {
            family_provenance.push(AutonomousSocietyProvenance {
                kind: event.stage,
                tick: world.time.tick,
                subjects: vec![event.pair.0, event.pair.1],
                event_id: event.population_event_id.map(|id| id.0),
                owner: "app::household_policy",
                outcome: event.outcome,
                setup: false,
            });
        }
        let _ = advance_autonomous_household_policy(&world, &mut context, &mut trace);
        advance_autonomous_policy_system(&mut world, &mut context, &mut trace);
        advance_autonomous_career_system(&mut world, &mut context, &mut trace);
        advance_population_system(&mut world, &mut context, &mut trace);
        advance_work_system(&mut world, &mut context, &mut trace);
        let _ = advance_lifecycle(&world, &mut context, &mut trace);
        world.time.tick.0 = world.time.tick.0.saturating_add(1);
    }
    let applied = context.population.applied.values().collect::<Vec<_>>();
    let births_applied = applied
        .iter()
        .filter(|event| {
            matches!(
                event.kind,
                replatform_simulation::PopulationEventKind::BirthRequest { .. }
            )
        })
        .count();
    let household_transitions = applied
        .iter()
        .filter(|event| {
            matches!(
                event.kind,
                replatform_simulation::PopulationEventKind::CohabitationSplit { .. }
                    | replatform_simulation::PopulationEventKind::HouseholdJoin { .. }
            )
        })
        .count();
    let natural_deaths = applied
        .iter()
        .filter(|event| {
            matches!(
                event.kind,
                replatform_simulation::PopulationEventKind::Death {
                    cause: replatform_simulation::DeathCause::Natural,
                    ..
                }
            )
        })
        .count();
    let next_generation_participants = context
        .lifecycle
        .records
        .keys()
        .filter(|id| id.0 > 6)
        .count();
    let estate_outcomes = context.estate_decisions.len();
    let mut provenance_events = relationship_provenance;
    provenance_events.extend(family_provenance);
    for event in context.population.applied.values() {
        let (kind, subjects, owner, outcome) = match &event.kind {
            replatform_simulation::PopulationEventKind::BirthRequest { parents, .. } => (
                "birth",
                parents.clone(),
                "simulation::population",
                "owner_applied",
            ),
            replatform_simulation::PopulationEventKind::Death { sim_id, .. } => (
                "death",
                vec![*sim_id],
                "simulation::estate",
                "owner_applied",
            ),
            replatform_simulation::PopulationEventKind::CohabitationSplit {
                member_ids, ..
            } => (
                "household",
                member_ids.clone(),
                "simulation::household",
                "owner_applied",
            ),
            replatform_simulation::PopulationEventKind::HouseholdJoin {
                member_id,
                relationship_pair,
                ..
            } => (
                "household",
                vec![relationship_pair.0, relationship_pair.1, *member_id],
                "simulation::household",
                "owner_applied",
            ),
            _ => continue,
        };
        provenance_events.push(AutonomousSocietyProvenance {
            kind,
            tick: event.due_tick,
            subjects,
            event_id: Some(event.id.0),
            owner,
            outcome,
            setup: false,
        });
    }
    let provenance_overflow = provenance_events
        .len()
        .saturating_sub(manifest.provenance_capacity);
    provenance_events.truncate(manifest.provenance_capacity);
    let lifecycle_invalid = validate_lifecycle_state(&world, &context).is_err();
    let genealogy_invalid = validate_genealogy_state(&world, &context).is_err();
    let population_invalid = validate_population(&world, &context).is_err();
    let estate_invalid = validate_estate_decisions(&world, &context).is_err();
    let household_invalid = validate_households(
        &world,
        &context.household_homes,
        context.population.policy.known_lots.as_ref(),
    )
    .is_err();
    let invariant_violations = usize::from(lifecycle_invalid)
        + usize::from(genealogy_invalid)
        + usize::from(population_invalid)
        + usize::from(estate_invalid)
        + usize::from(household_invalid);
    let runtime_events = context.population.pending.len()
        + context.population.applied.len()
        + context.population.failed.len();
    let mut report = AutonomousSocietyReport {
        schema_version: AUTONOMOUS_SOCIETY_SCHEMA_VERSION,
        fixture_id: AUTONOMOUS_SOCIETY_FIXTURE_ID,
        seeds: 1,
        steps: manifest.steps,
        local_interactions,
        remote_attempts,
        remote_arrivals,
        relationship_transitions,
        household_transitions,
        births_applied,
        next_generation_participants,
        natural_deaths,
        estate_outcomes,
        pending_events: context.population.pending.len(),
        applied_events: context.population.applied.len(),
        failed_events: context.population.failed.len(),
        deferred_events: 0,
        provenance: provenance_events.len(),
        provenance_overflow,
        setup_events_excluded: true,
        no_authored_future_events: initial_pending == 0 && runtime_events > 0,
        same_household_split_observed: applied.iter().any(|event| {
            matches!(
                event.kind,
                replatform_simulation::PopulationEventKind::CohabitationSplit { .. }
            )
        }),
        cross_household_cohabitation_observed: applied.iter().any(|event| {
            matches!(
                event.kind,
                replatform_simulation::PopulationEventKind::HouseholdJoin { .. }
            )
        }),
        repeated_equal: false,
        checkpoint_continuation_equal: false,
        compact_continuation_equal: false,
        invariant_violations,
        bottleneck: if household_transitions == 0 {
            AutonomousSocietyBottleneck::EligibilityOrPolicy
        } else {
            AutonomousSocietyBottleneck::None
        },
        disposition: AutonomousSocietyDisposition::Deferred,
        per_seed: Vec::new(),
        provenance_events,
        local_social_status: if local_interactions > 0 {
            AutonomousSocietyEdgeStatus::Verified
        } else {
            AutonomousSocietyEdgeStatus::Unavailable
        },
        remote_social_status: if remote_arrivals > 0 {
            AutonomousSocietyEdgeStatus::Verified
        } else {
            AutonomousSocietyEdgeStatus::Deferred
        },
        household_status: if household_transitions > 0 {
            AutonomousSocietyEdgeStatus::Verified
        } else {
            AutonomousSocietyEdgeStatus::Deferred
        },
        birth_status: if births_applied > 0 {
            AutonomousSocietyEdgeStatus::Verified
        } else {
            AutonomousSocietyEdgeStatus::Deferred
        },
        next_generation_status: if next_generation_participants > 0 {
            AutonomousSocietyEdgeStatus::Verified
        } else {
            AutonomousSocietyEdgeStatus::Deferred
        },
        mortality_status: if natural_deaths > 0 {
            AutonomousSocietyEdgeStatus::Verified
        } else {
            AutonomousSocietyEdgeStatus::Deferred
        },
    };
    if report.provenance_overflow > 0 {
        report.disposition = AutonomousSocietyDisposition::TypedFailure;
    }
    Ok(SocietyRun {
        world,
        context: context.snapshot(),
        report,
    })
}
