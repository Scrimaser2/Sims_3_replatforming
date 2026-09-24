use crate::{build_milestone_fixture, DistrictMilestoneManifest};
use crate::{
    AutonomousRelationshipReport, InteractionFailure, RelationshipDispatchDiagnostics,
    RelationshipSelectionDiagnostics, RelationshipSelectionStatus,
};
use replatform_navigation::ReservationTable;
use replatform_persistence::{
    compact, decode, encode, materialize_compacted, restore, snapshot, CompactionPolicy,
};
use replatform_simulation::{
    advance_autonomous_policy_system, advance_lifecycle, advance_population_system,
    advance_work_system, relationship_disposition, AutonomousPolicyStage, GameTime, LifeStage,
    LifeStagePolicy, Motive, RelationshipDisposition, Scheduler, SimLifecycle, SimulationContext,
    SimulationContextSnapshot, SimulationPhase, SimulationTrace, Tick, WorldState, TICKS_PER_DAY,
};
use std::collections::{BTreeMap, BTreeSet};

pub const DEMOGRAPHIC_CHARACTERIZATION_SCHEMA_VERSION: u16 = 1;
pub const DEMOGRAPHIC_CHARACTERIZATION_MAX_SEEDS: usize = 4;
pub const DEMOGRAPHIC_CHARACTERIZATION_MAX_HORIZONS: usize = 3;
pub const DEMOGRAPHIC_CHARACTERIZATION_MAX_YEARS: u64 = 100;
pub const DEMOGRAPHIC_CHARACTERIZATION_MAX_PROVENANCE: usize = 4_096;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DemographicCharacterizationManifest {
    pub schema_version: u16,
    pub seeds: Vec<u64>,
    pub horizons_years: Vec<u64>,
    pub sims: u64,
    pub households: u64,
    pub checkpoints: u32,
    pub provenance_capacity: usize,
}

impl Default for DemographicCharacterizationManifest {
    fn default() -> Self {
        Self {
            schema_version: DEMOGRAPHIC_CHARACTERIZATION_SCHEMA_VERSION,
            seeds: vec![42, 43, 44],
            horizons_years: vec![10, 50, 100],
            sims: 500,
            households: 100,
            checkpoints: 10,
            provenance_capacity: DEMOGRAPHIC_CHARACTERIZATION_MAX_PROVENANCE,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DemographicHorizonReport {
    pub seed: u64,
    pub years: u64,
    pub final_tick: Tick,
    pub active_sims: u64,
    pub births: u64,
    pub natural_deaths: u64,
    pub newborns: u64,
    pub adults: u64,
    pub elders: u64,
    pub households: u64,
    pub empty_households: u64,
    pub relationship_edges: u64,
    pub positive_relationships: u64,
    pub social_eligibility_candidates: u64,
    pub relationship_interactions: u64,
    pub relationship_qualified: u64,
    pub family_decisions: u64,
    pub relationship_rate_bps: Option<u64>,
    pub family_formation_rate_bps: Option<u64>,
    pub family_formation_attempts: u64,
    pub family_formation_queued: u64,
    pub family_formation_applied: u64,
    pub family_formation_failed: u64,
    pub family_formation_outcomes: u64,
    pub genealogy_edges: u64,
    pub estate_outcomes: u64,
    pub economy_accounts: u64,
    pub pending_events: usize,
    pub applied_events: usize,
    pub failed_events: usize,
    pub invariant_violations: usize,
    pub continuation_equal: bool,
    pub relationship_status: &'static str,
    pub family_status: &'static str,
    pub birth_status: &'static str,
    pub remote_status: &'static str,
    pub provenance_events: Vec<DemographicProvenance>,
    pub provenance_overflow: usize,
    pub genealogy_depth: DemographicGenealogyDepth,
    pub household_structure: DemographicHouseholdStructure,
    pub runtime_born_sims: u64,
    pub runtime_born_adults: u64,
    pub runtime_born_policy_participants: u64,
    pub runtime_g2_births: u64,
    pub generational_status: &'static str,
    pub estate_disposition_distribution: Vec<(&'static str, u64)>,
    pub bottleneck_candidates: Vec<DemographicBottleneckObservation>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
/// Per-profile sums of policy selection observations across checkpoints.
///
/// Visit counters may include the same Sim at multiple checkpoints; they are not unique-Sim counts.
pub struct DemographicRelationshipSelection {
    pub policy_steps: u64,
    pub evaluated_policy_steps: u64,
    pub world_population_observation_total: u64,
    pub prefix_sim_visits: u64,
    pub outside_prefix_population_total: u64,
    pub excluded_live_policy_visits: u64,
    pub excluded_inactive_visits: u64,
    pub excluded_social_need_satisfied_visits: u64,
    pub excluded_busy_visits: u64,
    pub actor_candidate_visits: u64,
    pub actors_with_local_target: u64,
    pub actors_without_local_target: u64,
    pub actor_candidates_with_duplicate_pair: u64,
    pub actor_candidates_unvisited_by_pair_budget: u64,
    pub unique_pairs_considered: u64,
    pub cooldown_skips: u64,
    pub interactions_started: u64,
    pub interactions_failed: u64,
    pub dispatch_attempted: u64,
    pub dispatch_policy_revalidation_failed: u64,
    pub dispatch_start_rejected: u64,
    pub dispatch_completed: u64,
    pub dispatch_pending: u64,
    pub dispatch_advance_failed: u64,
    pub dispatch_terminal_failed: u64,
    pub dispatch_start_failures: BTreeMap<InteractionFailure, u64>,
    pub dispatch_advance_failures: BTreeMap<InteractionFailure, u64>,
}

impl DemographicRelationshipSelection {
    fn record(
        &mut self,
        report: &AutonomousRelationshipReport,
        selection: &RelationshipSelectionDiagnostics,
        dispatch: &RelationshipDispatchDiagnostics,
    ) {
        self.policy_steps = self.policy_steps.saturating_add(1);
        if selection.status != RelationshipSelectionStatus::Evaluated {
            return;
        }
        self.evaluated_policy_steps = self.evaluated_policy_steps.saturating_add(1);
        self.world_population_observation_total = self
            .world_population_observation_total
            .saturating_add(selection.world_population_size as u64);
        self.prefix_sim_visits = self
            .prefix_sim_visits
            .saturating_add(selection.prefix_sim_visits as u64);
        self.outside_prefix_population_total = self
            .outside_prefix_population_total
            .saturating_add(selection.outside_prefix_population as u64);
        self.excluded_live_policy_visits = self
            .excluded_live_policy_visits
            .saturating_add(selection.excluded_live_policy as u64);
        self.excluded_inactive_visits = self
            .excluded_inactive_visits
            .saturating_add(selection.excluded_inactive as u64);
        self.excluded_social_need_satisfied_visits = self
            .excluded_social_need_satisfied_visits
            .saturating_add(selection.excluded_social_need_satisfied as u64);
        self.excluded_busy_visits = self
            .excluded_busy_visits
            .saturating_add(selection.excluded_busy as u64);
        self.actor_candidate_visits = self
            .actor_candidate_visits
            .saturating_add(selection.actor_candidates as u64);
        self.actors_with_local_target = self
            .actors_with_local_target
            .saturating_add(selection.actors_with_local_target as u64);
        self.actors_without_local_target = self
            .actors_without_local_target
            .saturating_add(selection.actors_without_local_target as u64);
        self.actor_candidates_with_duplicate_pair = self
            .actor_candidates_with_duplicate_pair
            .saturating_add(selection.actor_candidates_with_duplicate_pair as u64);
        self.actor_candidates_unvisited_by_pair_budget = self
            .actor_candidates_unvisited_by_pair_budget
            .saturating_add(selection.actor_candidates_unvisited_by_pair_budget as u64);
        self.unique_pairs_considered = self
            .unique_pairs_considered
            .saturating_add(report.pairs_considered as u64);
        self.cooldown_skips = self
            .cooldown_skips
            .saturating_add(report.cooldown_skipped as u64);
        self.interactions_started = self
            .interactions_started
            .saturating_add(report.started as u64);
        self.interactions_failed = self
            .interactions_failed
            .saturating_add(report.failed as u64);
        self.dispatch_attempted = self
            .dispatch_attempted
            .saturating_add(dispatch.attempted as u64);
        self.dispatch_policy_revalidation_failed = self
            .dispatch_policy_revalidation_failed
            .saturating_add(dispatch.policy_revalidation_failed as u64);
        self.dispatch_start_rejected = self
            .dispatch_start_rejected
            .saturating_add(dispatch.start_rejected as u64);
        self.dispatch_completed = self
            .dispatch_completed
            .saturating_add(dispatch.completed as u64);
        self.dispatch_pending = self
            .dispatch_pending
            .saturating_add(dispatch.pending as u64);
        self.dispatch_advance_failed = self
            .dispatch_advance_failed
            .saturating_add(dispatch.advance_failed as u64);
        self.dispatch_terminal_failed = self
            .dispatch_terminal_failed
            .saturating_add(dispatch.terminal_failed as u64);
        for (failure, count) in &dispatch.start_failures {
            let total = self.dispatch_start_failures.entry(*failure).or_default();
            *total = total.saturating_add(*count as u64);
        }
        for (failure, count) in &dispatch.advance_failures {
            let total = self.dispatch_advance_failures.entry(*failure).or_default();
            *total = total.saturating_add(*count as u64);
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DemographicGenealogyDepth {
    pub max_depth: u64,
    pub g0: u64,
    pub g1: u64,
    pub g2_plus: u64,
    pub unresolved: u64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DemographicHouseholdStructure {
    pub occupied_households: u64,
    pub empty_households: u64,
    pub empty_households_with_homes: u64,
    pub empty_households_with_accounts: u64,
    pub empty_households_with_owned_objects: u64,
    pub empty_account_count: u64,
    pub empty_owned_object_count: u64,
    pub household_size_distribution: Vec<(u64, u64)>,
    pub inactive_household_identities: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DemographicBottleneckObservation {
    pub rank: u64,
    pub stage: &'static str,
    pub owner: &'static str,
    pub input: u64,
    pub output: u64,
    pub shortfall: u64,
    pub loss_bps: u64,
    pub classification: &'static str,
    pub status: &'static str,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DemographicProvenance {
    pub kind: &'static str,
    pub event_id: Option<u64>,
    pub subjects: Vec<u64>,
    pub owner: &'static str,
    pub outcome: &'static str,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DemographicCharacterizationReport {
    pub manifest: DemographicCharacterizationManifest,
    pub profiles: Vec<DemographicHorizonReport>,
    pub repeated_equal: bool,
    pub continuation_equal: bool,
    pub invariant_violations: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DemographicSelectionProfile {
    pub seed: u64,
    pub years: u64,
    pub selection: DemographicRelationshipSelection,
}

#[derive(Clone, Debug, Eq, PartialEq)]
/// The existing demographic report plus its app-owned social selection diagnostics.
pub struct DemographicCharacterizationDiagnostics {
    pub characterization: DemographicCharacterizationReport,
    pub selection_profiles: Vec<DemographicSelectionProfile>,
}

pub fn run_demographic_characterization(
    manifest: DemographicCharacterizationManifest,
) -> Result<DemographicCharacterizationReport, &'static str> {
    Ok(run_demographic_characterization_with_diagnostics(manifest)?.characterization)
}

pub fn run_demographic_characterization_with_diagnostics(
    manifest: DemographicCharacterizationManifest,
) -> Result<DemographicCharacterizationDiagnostics, &'static str> {
    validate_manifest(&manifest)?;
    let mut profiles = Vec::new();
    let mut selection_profiles = Vec::new();
    let mut repeated_equal = true;
    let mut continuation_equal = true;
    for seed in &manifest.seeds {
        for years in &manifest.horizons_years {
            let first = run_profile(&manifest, *seed, *years, false)?;
            let repeat = run_profile(&manifest, *seed, *years, false)?;
            let continued = run_profile(&manifest, *seed, *years, true)?;
            repeated_equal &= first == repeat;
            let profile_continuation_equal = first.world == continued.world
                && semantic_context_equal(&first.context, &continued.context)
                && first.report == continued.report
                && first.relationship_selection == continued.relationship_selection;
            continuation_equal &= profile_continuation_equal;
            selection_profiles.push(DemographicSelectionProfile {
                seed: *seed,
                years: *years,
                selection: first.relationship_selection,
            });
            profiles.push(first.report);
        }
    }
    let invariant_violations = profiles
        .iter()
        .map(|profile| profile.invariant_violations)
        .sum();
    Ok(DemographicCharacterizationDiagnostics {
        characterization: DemographicCharacterizationReport {
            manifest,
            profiles,
            repeated_equal,
            continuation_equal,
            invariant_violations,
        },
        selection_profiles,
    })
}

fn semantic_context_equal(
    expected: &SimulationContextSnapshot,
    actual: &SimulationContextSnapshot,
) -> bool {
    let mut expected = expected.clone();
    let mut actual = actual.clone();
    expected.applied_interactions.clear();
    expected.applied_interaction_order.clear();
    expected.due_activities.clear();
    expected.background_events.clear();
    actual.applied_interactions.clear();
    actual.applied_interaction_order.clear();
    actual.due_activities.clear();
    actual.background_events.clear();
    expected == actual
}

#[derive(Clone, Debug, PartialEq)]
struct ProfileState {
    world: WorldState,
    context: SimulationContextSnapshot,
    report: DemographicHorizonReport,
    relationship_selection: DemographicRelationshipSelection,
}

#[derive(Clone, Copy, Debug)]
struct ProfileAdvanceConfig {
    years: u64,
    checkpoints: u32,
    provenance_capacity: usize,
    split: bool,
}

fn run_profile(
    manifest: &DemographicCharacterizationManifest,
    seed: u64,
    years: u64,
    split: bool,
) -> Result<ProfileState, &'static str> {
    let milestone = DistrictMilestoneManifest {
        schema_version: crate::MILESTONE_SCHEMA_VERSION,
        seed,
        sims: manifest.sims,
        households: manifest.households,
        years,
        checkpoint_count: manifest.checkpoints.min(years as u32),
    };
    let (world, mut context, district, streaming) =
        build_milestone_fixture(milestone).map_err(|_| "demographic fixture setup failed")?;
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 0,
        elder_ticks: years.saturating_mul(TICKS_PER_DAY * 365).saturating_mul(7) / 10,
    };
    context.autonomous_policy.enabled_stages = [
        AutonomousPolicyStage::Birth,
        AutonomousPolicyStage::Mortality,
        AutonomousPolicyStage::Relationship,
        AutonomousPolicyStage::Household,
    ]
    .into_iter()
    .collect();
    for sim in &world.sims {
        context.lifecycle.records.insert(
            sim.id,
            SimLifecycle {
                birth_tick: Tick(0),
                stage: LifeStage::Adult,
                death_tick: None,
                death_cause: None,
            },
        );
    }
    let mut state = advance_profile(
        world,
        context,
        district,
        streaming,
        ProfileAdvanceConfig {
            years,
            checkpoints: manifest.checkpoints,
            provenance_capacity: manifest.provenance_capacity,
            split,
        },
    )?;
    state.report.seed = seed;
    Ok(state)
}

fn advance_profile(
    mut world: WorldState,
    mut context: SimulationContext,
    mut district: replatform_world::DistrictLayout,
    mut streaming: replatform_world::StreamingState,
    config: ProfileAdvanceConfig,
) -> Result<ProfileState, &'static str> {
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Autonomy, advance_autonomous_policy_system)
        .with_phase_system(SimulationPhase::Background, advance_population_system)
        .with_phase_system(SimulationPhase::Background, advance_work_system);
    let mut trace = SimulationTrace::default();
    let mut coordinator = crate::InteractionCoordinator::new();
    let mut reservations = ReservationTable::default();
    let mut social_eligibility_candidates = 0u64;
    let mut relationship_selection = DemographicRelationshipSelection::default();
    let mut relationship_interactions = 0u64;
    let mut relationship_qualified = 0u64;
    let mut family_decisions = 0u64;
    let mut runtime_born_sims = BTreeSet::new();
    let mut runtime_born_adults = BTreeSet::new();
    let mut runtime_born_policy_participants = BTreeSet::new();
    let mut runtime_g2_births = BTreeSet::new();
    let split_checkpoint = if config.split {
        config.checkpoints / 2
    } else {
        0
    };
    for checkpoint in 1..=config.checkpoints {
        let target_tick = config
            .years
            .saturating_mul(365)
            .saturating_mul(TICKS_PER_DAY)
            .saturating_mul(u64::from(checkpoint))
            / u64::from(config.checkpoints);
        scheduler
            .advance_to(
                &mut world,
                &mut context,
                &mut trace,
                GameTime::new(Tick(target_tick)),
            )
            .map_err(|_| "demographic time advance failed")?;
        for sim in &mut world.sims {
            sim.social_need = Motive::new(0.2, 0.0, world.time);
        }
        let (relationship, selection, dispatch) =
            crate::advance_autonomous_relationship_policy_with_dispatch_diagnostics(
                &mut world,
                &mut context,
                &mut coordinator,
                &mut reservations,
                &mut trace,
                &crate::AutonomousRelationshipConfig {
                    enabled: true,
                    max_candidates: 8,
                    max_pairs_per_step: 2,
                    cooldown_ticks: 2,
                    negative_enabled: false,
                },
            );
        relationship_selection.record(&relationship, &selection, &dispatch);
        social_eligibility_candidates =
            social_eligibility_candidates.saturating_add(relationship.candidates_considered as u64);
        relationship_interactions =
            relationship_interactions.saturating_add(relationship.completed as u64);
        relationship_qualified = relationship_qualified.saturating_add(
            relationship
                .completed_interactions
                .iter()
                .filter(|completion| completion.after == RelationshipDisposition::Positive)
                .count() as u64,
        );
        for event in context.population.applied.values() {
            let replatform_simulation::PopulationEventKind::Birth { sim, parents, .. } =
                &event.kind
            else {
                continue;
            };
            if runtime_born_sims.insert(sim.id)
                && parents.iter().any(|parent| {
                    context
                        .genealogy
                        .edges
                        .iter()
                        .any(|edge| edge.child == *parent)
                })
            {
                runtime_g2_births.insert(sim.id);
            }
        }
        for sim_id in &runtime_born_sims {
            if context
                .lifecycle
                .records
                .get(sim_id)
                .is_some_and(|record| record.stage == LifeStage::Adult)
            {
                runtime_born_adults.insert(*sim_id);
            }
        }
        for completion in &relationship.completed_interactions {
            for sim_id in [completion.pair.0, completion.pair.1] {
                if runtime_born_adults.contains(&sim_id) {
                    runtime_born_policy_participants.insert(sim_id);
                }
            }
        }
        let family =
            crate::advance_autonomous_family_formation_policy(&world, &mut context, &mut trace);
        family_decisions = family_decisions.saturating_add(family.family_decisions as u64);
        let _ = advance_lifecycle(&world, &mut context, &mut trace);
        if config.split && checkpoint == split_checkpoint {
            let payload = encode(snapshot(
                &world,
                &context,
                Some(district.clone()),
                Some(streaming.clone()),
            ))
            .map_err(|_| "demographic checkpoint encoding failed")?;
            let restored =
                restore(decode(&payload).map_err(|_| "demographic checkpoint decoding failed")?)
                    .map_err(|_| "demographic checkpoint restore failed")?;
            world = restored.world;
            context = restored.context;
            district = restored
                .district
                .ok_or("demographic checkpoint omitted district")?;
            streaming = restored
                .streaming
                .ok_or("demographic checkpoint omitted streaming")?;
            let compacted = compact(
                &snapshot(
                    &world,
                    &context,
                    Some(district.clone()),
                    Some(streaming.clone()),
                ),
                Vec::new(),
                Vec::new(),
                CompactionPolicy::default(),
            )
            .map_err(|_| "demographic compaction failed")?;
            let compact_payload = materialize_compacted(&compacted)
                .map_err(|_| "demographic compact materialization failed")?;
            world = compact_payload.world;
            context = SimulationContext::from_snapshot(compact_payload.context);
            district = compact_payload
                .district
                .ok_or("demographic compact payload omitted district")?;
            streaming = compact_payload.streaming.unwrap_or_default();
        }
    }
    let active = world.sims.len() as u64;
    let births = context
        .population
        .applied
        .values()
        .filter(|event| {
            matches!(
                event.kind,
                replatform_simulation::PopulationEventKind::Birth { .. }
            )
        })
        .count() as u64;
    let deaths = context
        .lifecycle
        .records
        .values()
        .filter(|record| record.death_cause == Some(replatform_simulation::DeathCause::Natural))
        .count() as u64;
    let newborns = context
        .lifecycle
        .records
        .values()
        .filter(|record| record.stage == LifeStage::Newborn)
        .count() as u64;
    let adults = context
        .lifecycle
        .records
        .values()
        .filter(|record| record.stage == LifeStage::Adult)
        .count() as u64;
    let elders = context
        .lifecycle
        .records
        .values()
        .filter(|record| record.stage == LifeStage::Elder)
        .count() as u64;
    let occupied = world
        .sims
        .iter()
        .map(|sim| sim.household)
        .collect::<std::collections::BTreeSet<_>>();
    let invariant_violations = replatform_simulation::validate_population(&world, &context).is_err()
        as usize
        + replatform_simulation::validate_lifecycle_state(&world, &context).is_err() as usize
        + replatform_simulation::validate_genealogy_state(&world, &context).is_err() as usize
        + replatform_simulation::validate_households(&world, &context.household_homes, None)
            .is_err() as usize;
    let relationship_edges = context.relationships.len() as u64;
    let positive_relationships = context
        .relationships
        .keys()
        .filter(|key| {
            relationship_disposition(&context, key.0, key.1) == RelationshipDisposition::Positive
        })
        .count() as u64;
    let is_family_event = |kind: &replatform_simulation::PopulationEventKind| {
        matches!(
            kind,
            replatform_simulation::PopulationEventKind::HouseholdJoin { .. }
                | replatform_simulation::PopulationEventKind::CohabitationSplit { .. }
                | replatform_simulation::PopulationEventKind::SplitHousehold { .. }
        )
    };
    let family_policy_queued = context
        .autonomous_policy_requests
        .iter()
        .filter(|request| is_family_event(&request.kind))
        .count() as u64;
    let family_formation_queued = family_policy_queued.saturating_add(
        context
            .population
            .pending
            .values()
            .filter(|event| is_family_event(&event.kind))
            .count() as u64,
    );
    let family_formation_applied = context
        .population
        .applied
        .values()
        .filter(|event| is_family_event(&event.kind))
        .count() as u64;
    let family_formation_failed = context
        .population
        .failed
        .values()
        .filter(|failure| is_family_event(&failure.event.kind))
        .count() as u64;
    let family_formation_attempts = family_formation_queued
        .saturating_add(family_formation_applied)
        .saturating_add(family_formation_failed);
    let family_formation_outcomes =
        family_formation_applied.saturating_add(family_formation_failed);
    let relationship_rate_bps = rate_bps(relationship_qualified, social_eligibility_candidates);
    let family_formation_rate_bps = rate_bps(family_formation_applied, family_formation_attempts);
    let family_provenance = |event: &replatform_simulation::PopulationEvent,
                             outcome: &'static str,
                             owner: &'static str| {
        match &event.kind {
            replatform_simulation::PopulationEventKind::HouseholdJoin {
                member_id,
                relationship_pair,
                ..
            } => Some(DemographicProvenance {
                kind: "family_formation",
                event_id: Some(event.id.0),
                subjects: vec![relationship_pair.0 .0, relationship_pair.1 .0, member_id.0],
                owner,
                outcome,
            }),
            replatform_simulation::PopulationEventKind::CohabitationSplit {
                member_ids,
                relationship_pair,
                ..
            } => Some(DemographicProvenance {
                kind: "family_formation",
                event_id: Some(event.id.0),
                subjects: std::iter::once(relationship_pair.0 .0)
                    .chain(std::iter::once(relationship_pair.1 .0))
                    .chain(member_ids.iter().map(|id| id.0))
                    .collect(),
                owner,
                outcome,
            }),
            replatform_simulation::PopulationEventKind::SplitHousehold { member_ids, .. } => {
                Some(DemographicProvenance {
                    kind: "family_formation",
                    event_id: Some(event.id.0),
                    subjects: member_ids.iter().map(|id| id.0).collect(),
                    owner,
                    outcome,
                })
            }
            _ => None,
        }
    };
    let mut provenance_events = context
        .relationships
        .keys()
        .map(|pair| DemographicProvenance {
            kind: "relationship",
            event_id: None,
            subjects: vec![pair.0 .0, pair.1 .0],
            owner: "simulation::social",
            outcome: "observed",
        })
        .collect::<Vec<_>>();
    provenance_events.extend(
        context
            .autonomous_policy_requests
            .iter()
            .filter_map(|request| match &request.kind {
                replatform_simulation::PopulationEventKind::HouseholdJoin {
                    member_id,
                    relationship_pair,
                    ..
                } => Some(DemographicProvenance {
                    kind: "family_formation",
                    event_id: None,
                    subjects: vec![relationship_pair.0 .0, relationship_pair.1 .0, member_id.0],
                    owner: "app::household_policy",
                    outcome: "queued",
                }),
                _ => None,
            })
            .collect::<Vec<_>>(),
    );
    provenance_events.extend(
        context
            .population
            .applied
            .values()
            .filter_map(|event| match &event.kind {
                replatform_simulation::PopulationEventKind::Birth { parents, .. }
                | replatform_simulation::PopulationEventKind::BirthRequest { parents, .. } => {
                    Some(DemographicProvenance {
                        kind: "birth",
                        event_id: Some(event.id.0),
                        subjects: parents.iter().map(|id| id.0).collect(),
                        owner: "simulation::population",
                        outcome: "owner_applied",
                    })
                }
                replatform_simulation::PopulationEventKind::Death { sim_id, .. } => {
                    Some(DemographicProvenance {
                        kind: "death",
                        event_id: Some(event.id.0),
                        subjects: vec![sim_id.0],
                        owner: "simulation::estate",
                        outcome: "owner_applied",
                    })
                }
                replatform_simulation::PopulationEventKind::HouseholdJoin { .. }
                | replatform_simulation::PopulationEventKind::CohabitationSplit { .. }
                | replatform_simulation::PopulationEventKind::SplitHousehold { .. } => {
                    family_provenance(event, "owner_applied", "simulation::household")
                }
                _ => None,
            })
            .collect::<Vec<_>>(),
    );
    provenance_events.extend(
        context
            .population
            .pending
            .values()
            .filter_map(|event| family_provenance(event, "queued", "simulation::population"))
            .collect::<Vec<_>>(),
    );
    provenance_events.extend(
        context
            .population
            .failed
            .values()
            .filter_map(|failure| {
                family_provenance(&failure.event, "failed", "simulation::population")
            })
            .collect::<Vec<_>>(),
    );
    let provenance_overflow = provenance_events
        .len()
        .saturating_sub(config.provenance_capacity);
    provenance_events.truncate(config.provenance_capacity);
    let genealogy_depth = genealogy_depth(&world, &context);
    let household_structure = household_structure(&world, &context);
    let bottleneck_candidates = bottleneck_candidates(BottleneckCandidateConfig {
        social_eligibility: social_eligibility_candidates,
        interactions: relationship_interactions,
        qualified: relationship_qualified,
        family_decisions,
        family_applied: family_formation_applied,
        births,
        runtime_born_policy_participants: runtime_born_policy_participants.len() as u64,
        runtime_g2_births: runtime_g2_births.len() as u64,
    });
    Ok(ProfileState {
        world,
        context: context.snapshot(),
        relationship_selection,
        report: DemographicHorizonReport {
            seed: 0,
            years: config.years,
            final_tick: GameTime::new(Tick(config.years * 365 * TICKS_PER_DAY)).tick,
            active_sims: active,
            births,
            natural_deaths: deaths,
            newborns,
            adults,
            elders,
            households: context.household_homes.len() as u64,
            empty_households: context
                .household_homes
                .keys()
                .filter(|id| !occupied.contains(id))
                .count() as u64,
            relationship_edges,
            positive_relationships,
            social_eligibility_candidates,
            relationship_interactions,
            relationship_qualified,
            family_decisions,
            relationship_rate_bps,
            family_formation_rate_bps,
            family_formation_attempts,
            family_formation_queued,
            family_formation_applied,
            family_formation_failed,
            family_formation_outcomes,
            genealogy_edges: context.genealogy.edges.len() as u64,
            estate_outcomes: context.estate_decisions.len() as u64,
            economy_accounts: context.economy.accounts.len() as u64,
            pending_events: context.population.pending.len(),
            applied_events: context.population.applied.len(),
            failed_events: context.population.failed.len(),
            invariant_violations,
            continuation_equal: true,
            relationship_status: if relationship_edges > 0 {
                "Verified"
            } else {
                "Deferred"
            },
            family_status: if family_formation_attempts > 0 {
                "Verified"
            } else {
                "Deferred"
            },
            birth_status: if births > 0 { "Verified" } else { "Deferred" },
            remote_status: "Deferred",
            provenance_events,
            provenance_overflow,
            genealogy_depth,
            household_structure,
            bottleneck_candidates,
            runtime_born_sims: runtime_born_sims.len() as u64,
            runtime_born_adults: runtime_born_adults.len() as u64,
            runtime_born_policy_participants: runtime_born_policy_participants.len() as u64,
            runtime_g2_births: runtime_g2_births.len() as u64,
            generational_status: if runtime_g2_births.is_empty() {
                "Deferred"
            } else {
                "Verified"
            },
            estate_disposition_distribution: estate_disposition_distribution(&context),
        },
    })
}

fn genealogy_depth(world: &WorldState, context: &SimulationContext) -> DemographicGenealogyDepth {
    let known = world
        .sims
        .iter()
        .map(|sim| sim.id)
        .chain(context.lifecycle.records.keys().copied())
        .collect::<BTreeSet<_>>();
    let mut parents = BTreeMap::<replatform_simulation::SimId, Vec<_>>::new();
    for edge in &context.genealogy.edges {
        parents.entry(edge.child).or_default().push(edge.parent);
    }
    let mut depths = BTreeMap::new();
    for sim_id in &known {
        if !parents.contains_key(sim_id) {
            depths.insert(*sim_id, 0u64);
        }
    }
    loop {
        let mut changed = false;
        for (child, child_parents) in &parents {
            if depths.contains_key(child)
                || child_parents
                    .iter()
                    .any(|parent| !depths.contains_key(parent))
            {
                continue;
            }
            let depth = child_parents
                .iter()
                .filter_map(|parent| depths.get(parent))
                .copied()
                .max()
                .unwrap_or(0)
                .saturating_add(1);
            depths.insert(*child, depth);
            changed = true;
        }
        if !changed {
            break;
        }
    }
    let mut report = DemographicGenealogyDepth {
        unresolved: known.len().saturating_sub(depths.len()) as u64,
        ..Default::default()
    };
    for depth in depths.values().copied() {
        report.max_depth = report.max_depth.max(depth);
        match depth {
            0 => report.g0 += 1,
            1 => report.g1 += 1,
            _ => report.g2_plus += 1,
        }
    }
    report
}

fn household_structure(
    world: &WorldState,
    context: &SimulationContext,
) -> DemographicHouseholdStructure {
    let mut sizes = BTreeMap::<replatform_simulation::HouseholdId, u64>::new();
    let mut occupied = BTreeSet::new();
    for sim in &world.sims {
        occupied.insert(sim.household);
        *sizes.entry(sim.household).or_default() += 1;
    }
    let empty = context
        .household_homes
        .keys()
        .filter(|household| !occupied.contains(household))
        .copied()
        .collect::<BTreeSet<_>>();
    let empty_with_accounts = empty
        .iter()
        .filter(|household| context.economy.accounts.contains_key(household))
        .count() as u64;
    let empty_with_owned_objects = empty
        .iter()
        .filter(|household| {
            context
                .economy
                .ownership
                .values()
                .any(|owner| owner == *household)
        })
        .count() as u64;
    let empty_account_count = empty
        .iter()
        .filter(|household| context.economy.accounts.contains_key(household))
        .count() as u64;
    let empty_owned_object_count = context
        .economy
        .ownership
        .values()
        .filter(|owner| empty.contains(owner))
        .count() as u64;
    let household_size_distribution = sizes.values().fold(BTreeMap::new(), |mut bins, size| {
        *bins.entry(*size).or_default() += 1;
        bins
    });
    DemographicHouseholdStructure {
        occupied_households: occupied.len() as u64,
        empty_households: empty.len() as u64,
        empty_households_with_homes: empty
            .iter()
            .filter(|household| context.household_homes.contains_key(household))
            .count() as u64,
        empty_households_with_accounts: empty_with_accounts,
        empty_households_with_owned_objects: empty_with_owned_objects,
        empty_account_count,
        empty_owned_object_count,
        household_size_distribution: household_size_distribution.into_iter().collect(),
        inactive_household_identities: empty.len() as u64,
    }
}

struct BottleneckCandidateConfig {
    social_eligibility: u64,
    interactions: u64,
    qualified: u64,
    family_decisions: u64,
    family_applied: u64,
    births: u64,
    runtime_born_policy_participants: u64,
    runtime_g2_births: u64,
}

fn bottleneck_candidates(
    config: BottleneckCandidateConfig,
) -> Vec<DemographicBottleneckObservation> {
    let stages = [
        (
            "social_to_interaction",
            "app::relationship_policy",
            config.social_eligibility,
            config.interactions,
        ),
        (
            "interaction_to_relationship",
            "simulation::social",
            config.interactions,
            config.qualified,
        ),
        (
            "relationship_to_family",
            "app::household_policy",
            config.qualified,
            config.family_decisions,
        ),
        (
            "family_to_household",
            "simulation::household",
            config.family_decisions,
            config.family_applied,
        ),
        (
            "household_to_birth",
            "simulation::population",
            config.family_applied,
            config.births,
        ),
        (
            "runtime_born_to_next_generation",
            "simulation::genealogy",
            config.runtime_born_policy_participants,
            config.runtime_g2_births,
        ),
    ];
    let mut candidates = stages
        .into_iter()
        .filter(|(_, _, input, output)| *input > 0 && output < input)
        .map(
            |(stage, owner, input, output)| DemographicBottleneckObservation {
                rank: 0,
                stage,
                owner,
                input,
                output,
                shortfall: input.saturating_sub(output),
                loss_bps: input.saturating_sub(output).saturating_mul(10_000) / input,
                classification: "measurement gap",
                status: "Unresolved",
            },
        )
        .collect::<Vec<_>>();
    candidates.sort_by(|left, right| {
        right
            .loss_bps
            .cmp(&left.loss_bps)
            .then_with(|| right.shortfall.cmp(&left.shortfall))
            .then_with(|| left.stage.cmp(right.stage))
    });
    for (rank, candidate) in candidates.iter_mut().enumerate() {
        candidate.rank = rank as u64 + 1;
    }
    candidates
}

fn estate_disposition_distribution(context: &SimulationContext) -> Vec<(&'static str, u64)> {
    let mut distribution = BTreeMap::new();
    for decision in context.estate_decisions.values() {
        let name = match decision.disposition {
            replatform_simulation::EstateDisposition::RetainHouseholdAssets => {
                "RetainHouseholdAssets"
            }
            replatform_simulation::EstateDisposition::RetainEmptyHousehold => {
                "RetainEmptyHousehold"
            }
            replatform_simulation::EstateDisposition::ActiveWork => "ActiveWork",
            replatform_simulation::EstateDisposition::PendingIncome => "PendingIncome",
            replatform_simulation::EstateDisposition::SettledWork => "SettledWork",
            replatform_simulation::EstateDisposition::SoleMemberEconomy => "SoleMemberEconomy",
            replatform_simulation::EstateDisposition::SoleMemberUnsupported => {
                "SoleMemberUnsupported"
            }
        };
        *distribution.entry(name).or_default() += 1;
    }
    distribution.into_iter().collect()
}

fn rate_bps(numerator: u64, denominator: u64) -> Option<u64> {
    (denominator > 0).then(|| numerator.saturating_mul(10_000) / denominator)
}

fn validate_manifest(manifest: &DemographicCharacterizationManifest) -> Result<(), &'static str> {
    if manifest.schema_version != DEMOGRAPHIC_CHARACTERIZATION_SCHEMA_VERSION
        || manifest.seeds.is_empty()
        || manifest.seeds.len() > DEMOGRAPHIC_CHARACTERIZATION_MAX_SEEDS
        || manifest.seeds.windows(2).any(|pair| pair[0] == pair[1])
        || manifest.horizons_years.is_empty()
        || manifest.horizons_years.len() > DEMOGRAPHIC_CHARACTERIZATION_MAX_HORIZONS
        || manifest
            .horizons_years
            .iter()
            .any(|years| *years == 0 || *years > DEMOGRAPHIC_CHARACTERIZATION_MAX_YEARS)
        || manifest.sims != 500
        || manifest.households != 100
        || manifest.checkpoints == 0
        || manifest.checkpoints > 100
        || manifest.provenance_capacity == 0
        || manifest.provenance_capacity > DEMOGRAPHIC_CHARACTERIZATION_MAX_PROVENANCE
        || manifest
            .horizons_years
            .iter()
            .any(|years| manifest.checkpoints > *years as u32)
    {
        return Err("invalid demographic characterization manifest");
    }
    Ok(())
}
