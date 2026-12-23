use crate::{build_milestone_fixture, DistrictMilestoneManifest};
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

#[cfg(test)]
#[path = "test_modules/demographic_funnel.rs"]
mod demographic_funnel_tests;
#[cfg(test)]
#[path = "test_modules/demographic_selection_reachability.rs"]
mod demographic_selection_reachability_tests;

mod types;

use types::validate_manifest;
pub use types::{
    DemographicBottleneckObservation, DemographicCharacterizationDiagnostics,
    DemographicCharacterizationManifest, DemographicCharacterizationReport,
    DemographicExpandedPrefixProfile, DemographicFamilyPolicyOutcome, DemographicFunnelEvidence,
    DemographicGenealogyDepth, DemographicHorizonReport, DemographicHouseholdStructure,
    DemographicProvenance, DemographicRelationshipSelection, DemographicSelectionProfile,
    DemographicSelectionReachabilityProfile, DEMOGRAPHIC_CHARACTERIZATION_MAX_HORIZONS,
    DEMOGRAPHIC_CHARACTERIZATION_MAX_PROVENANCE, DEMOGRAPHIC_CHARACTERIZATION_MAX_SEEDS,
    DEMOGRAPHIC_CHARACTERIZATION_MAX_YEARS, DEMOGRAPHIC_CHARACTERIZATION_SCHEMA_VERSION,
};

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
    let mut selection_reachability_profiles = Vec::new();
    let mut expanded_prefix_profiles = Vec::new();
    let mut repeated_equal = true;
    let mut continuation_equal = true;
    for seed in &manifest.seeds {
        for years in &manifest.horizons_years {
            let first = run_profile(
                &manifest,
                *seed,
                *years,
                false,
                RELATIONSHIP_CHARACTERIZATION_PREFIX,
            )?;
            let repeat = run_profile(
                &manifest,
                *seed,
                *years,
                false,
                RELATIONSHIP_CHARACTERIZATION_PREFIX,
            )?;
            let continued = run_profile(
                &manifest,
                *seed,
                *years,
                true,
                RELATIONSHIP_CHARACTERIZATION_PREFIX,
            )?;
            repeated_equal &= first == repeat;
            let profile_continuation_equal = first.world == continued.world
                && semantic_context_equal(&first.context, &continued.context)
                && continuation_reports_equal(&first.report, &continued.report)
                && first.relationship_selection == continued.relationship_selection
                && first.reachability == continued.reachability;
            continuation_equal &= profile_continuation_equal;
            let expanded_first = run_profile(&manifest, *seed, *years, false, usize::MAX)?;
            let expanded_repeat = run_profile(&manifest, *seed, *years, false, usize::MAX)?;
            let expanded_continued = run_profile(&manifest, *seed, *years, true, usize::MAX)?;
            repeated_equal &= expanded_first == expanded_repeat;
            continuation_equal &= expanded_first.world == expanded_continued.world
                && semantic_context_equal(&expanded_first.context, &expanded_continued.context)
                && continuation_reports_equal(&expanded_first.report, &expanded_continued.report)
                && expanded_first.relationship_selection
                    == expanded_continued.relationship_selection
                && expanded_first.reachability == expanded_continued.reachability;
            selection_profiles.push(DemographicSelectionProfile {
                seed: *seed,
                years: *years,
                selection: first.relationship_selection,
            });
            selection_reachability_profiles.push(reachability_profile(
                *seed,
                *years,
                &first.reachability,
            ));
            expanded_prefix_profiles.push(DemographicExpandedPrefixProfile {
                seed: *seed,
                years: *years,
                candidate_scope: "full_current_population",
                profile: expanded_first.report,
                selection: expanded_first.relationship_selection,
                reachability: reachability_profile(*seed, *years, &expanded_first.reachability),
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
        selection_reachability_profiles,
        expanded_prefix_profiles,
    })
}

fn reachability_profile(
    seed: u64,
    years: u64,
    evidence: &DemographicSelectionReachabilityEvidence,
) -> DemographicSelectionReachabilityProfile {
    DemographicSelectionReachabilityProfile {
        seed,
        years,
        ordinary_prefix_limit: RELATIONSHIP_CHARACTERIZATION_PREFIX,
        unique_eligible_actors_in_prefix: evidence.prefix_actor_ids.len(),
        unique_actors_with_local_target_in_prefix: evidence.prefix_actors_with_local_target.len(),
        unique_eligible_targets_in_prefix: evidence.prefix_eligible_target_ids.len(),
        unique_selected_targets_in_prefix: evidence.prefix_selected_target_ids.len(),
        unique_local_pairs_in_prefix: evidence.prefix_pairs.len(),
        unique_eligible_actors_in_population: evidence.population_actor_ids.len(),
        unique_eligible_actors_outside_prefix: evidence
            .population_actor_ids
            .difference(&evidence.prefix_sim_ids)
            .count(),
        unique_actors_with_local_target_outside_prefix: evidence
            .population_actors_with_local_target
            .difference(&evidence.prefix_sim_ids)
            .count(),
        unique_actors_with_local_target_in_population: evidence
            .population_actors_with_local_target
            .len(),
        unique_eligible_targets_in_population: evidence.population_eligible_target_ids.len(),
        unique_eligible_targets_outside_prefix: evidence
            .population_eligible_target_ids
            .difference(&evidence.prefix_sim_ids)
            .count(),
        unique_selected_targets_in_population: evidence.population_selected_target_ids.len(),
        unique_selected_targets_outside_prefix: evidence
            .population_selected_target_ids
            .difference(&evidence.prefix_sim_ids)
            .count(),
        unique_local_pairs_in_population: evidence.population_pairs.len(),
        unique_local_pairs_with_outside_prefix_endpoint: evidence
            .population_pairs
            .iter()
            .filter(|(left, right)| {
                !evidence.prefix_sim_ids.contains(left) || !evidence.prefix_sim_ids.contains(right)
            })
            .count(),
        unique_population_sims_observed: evidence.population_sim_ids.len(),
        unique_population_sims_with_lot_observed: evidence.population_sim_ids_with_lot.len(),
        unique_population_sims_with_position_observed: evidence
            .population_sim_ids_with_position
            .len(),
        unique_population_sims_with_lot_without_position_observed: evidence
            .population_sim_ids_with_lot_without_position
            .len(),
        unique_position_ids_without_population_sim_observed: evidence
            .population_position_ids_without_sim
            .len(),
        unique_actors_with_same_lot_target: evidence.actors_with_same_lot_target.len(),
        unique_actors_with_positioned_target: evidence.actors_with_positioned_target.len(),
        unique_actors_with_stationary_target: evidence.actors_with_stationary_target.len(),
        unique_actors_with_live_policy_target: evidence.actors_with_live_policy_target.len(),
        unique_actors_with_socially_active_target: evidence
            .actors_with_socially_active_target
            .len(),
        unique_actors_with_unbusy_target: evidence.actors_with_unbusy_target.len(),
        unique_eligible_local_edges: evidence.eligible_edges.len(),
        unique_eligible_local_pairs: evidence.eligible_pairs.len(),
    }
}

const RELATIONSHIP_CHARACTERIZATION_PREFIX: usize = 8;

/// Compares canonical context state for a continuous profile against a
/// split profile. Every persisted field is compared directly, including
/// `applied_interactions`/`applied_interaction_order`: that bounded dedup
/// ledger is stored in `SimulationContextSnapshot`, restored verbatim by a
/// plain checkpoint restore, and is not derivable from the retained
/// relationship state, so divergence in it must surface here.
///
/// The only exemption is the pair of scheduling queues normalized by
/// [`normalize_compacted_runtime_queues`], whose omission is part of the
/// archival compaction contract rather than checkpoint semantics.
/// Compares per-profile reports across the continuous and split branches.
///
/// `continuation_exercised` describes the run configuration (a non-split
/// branch never restores), not the resulting canonical state, so it is
/// excluded from the cross-branch equality exactly like branch-specific save
/// byte sizes are excluded in century comparisons (TASK-113 / M-APP-06b).
fn continuation_reports_equal(
    left: &DemographicHorizonReport,
    right: &DemographicHorizonReport,
) -> bool {
    let mut left = left.clone();
    let mut right = right.clone();
    left.continuation_exercised = false;
    right.continuation_exercised = false;
    left == right
}

pub(super) fn semantic_context_equal(
    expected: &SimulationContextSnapshot,
    actual: &SimulationContextSnapshot,
) -> bool {
    // Archival compaction drops the two runtime scheduling queues and
    // materialization rebuilds them empty. Do not simply discard them:
    // accept either full equality or the documented "materialized side is
    // empty" shape, so a wrong non-empty queue still fails the comparison
    // (TASK-113 / M-APP-06a).
    let queues_match_documented_contract = (expected.due_activities == actual.due_activities
        && expected.background_events == actual.background_events)
        || (actual.due_activities.is_empty() && actual.background_events.is_empty());
    queues_match_documented_contract
        && normalize_compacted_runtime_queues(expected.clone())
            == normalize_compacted_runtime_queues(actual.clone())
}

/// Clears only `due_activities` and `background_events`.
///
/// Architectural reason: these `Tick -> SimId` scheduling queues are
/// persisted in `SimulationContextSnapshot` and restored verbatim by a plain
/// checkpoint restore -- the split leg in `advance_profile` verifies that
/// restore with full snapshot equality before compaction. The continued
/// branch then passes through archival compaction, whose
/// `CompactedSnapshot` intentionally contains "meaningful state without
/// continuation runtime queues" and whose `materialize_compacted` rebuilds
/// empty transient runtime structures. The queues are derived scheduling
/// indexes of the retained `activities` state (levels and `next_due_tick`),
/// which remains compared directly; normalizing only the queue
/// representation mirrors that persistence contract without masking
/// divergence in canonical activity state.
pub(super) fn normalize_compacted_runtime_queues(
    mut snapshot: SimulationContextSnapshot,
) -> SimulationContextSnapshot {
    snapshot.due_activities.clear();
    snapshot.background_events.clear();
    snapshot
}

#[derive(Clone, Debug, PartialEq)]
struct ProfileState {
    world: WorldState,
    context: SimulationContextSnapshot,
    report: DemographicHorizonReport,
    relationship_selection: DemographicRelationshipSelection,
    reachability: DemographicSelectionReachabilityEvidence,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct DemographicSelectionReachabilityEvidence {
    population_sim_ids: BTreeSet<replatform_simulation::SimId>,
    population_sim_ids_with_lot: BTreeSet<replatform_simulation::SimId>,
    population_sim_ids_with_position: BTreeSet<replatform_simulation::SimId>,
    population_sim_ids_with_lot_without_position: BTreeSet<replatform_simulation::SimId>,
    population_position_ids_without_sim: BTreeSet<replatform_simulation::SimId>,
    prefix_sim_ids: BTreeSet<replatform_simulation::SimId>,
    prefix_actor_ids: BTreeSet<replatform_simulation::SimId>,
    prefix_actors_with_local_target: BTreeSet<replatform_simulation::SimId>,
    prefix_eligible_target_ids: BTreeSet<replatform_simulation::SimId>,
    prefix_selected_target_ids: BTreeSet<replatform_simulation::SimId>,
    prefix_pairs: BTreeSet<(replatform_simulation::SimId, replatform_simulation::SimId)>,
    population_actor_ids: BTreeSet<replatform_simulation::SimId>,
    population_actors_with_local_target: BTreeSet<replatform_simulation::SimId>,
    population_eligible_target_ids: BTreeSet<replatform_simulation::SimId>,
    population_selected_target_ids: BTreeSet<replatform_simulation::SimId>,
    population_pairs: BTreeSet<(replatform_simulation::SimId, replatform_simulation::SimId)>,
    actors_with_same_lot_target: BTreeSet<replatform_simulation::SimId>,
    actors_with_positioned_target: BTreeSet<replatform_simulation::SimId>,
    actors_with_stationary_target: BTreeSet<replatform_simulation::SimId>,
    actors_with_live_policy_target: BTreeSet<replatform_simulation::SimId>,
    actors_with_socially_active_target: BTreeSet<replatform_simulation::SimId>,
    actors_with_unbusy_target: BTreeSet<replatform_simulation::SimId>,
    eligible_edges: BTreeSet<(replatform_simulation::SimId, replatform_simulation::SimId)>,
    eligible_pairs: BTreeSet<(replatform_simulation::SimId, replatform_simulation::SimId)>,
}

impl DemographicSelectionReachabilityEvidence {
    fn record(
        &mut self,
        observation: crate::relationship_policy::RelationshipSelectionReachability,
    ) {
        self.population_sim_ids
            .extend(observation.population_sim_ids);
        self.population_sim_ids_with_lot
            .extend(observation.population_sim_ids_with_lot);
        self.population_sim_ids_with_position
            .extend(observation.population_sim_ids_with_position);
        self.population_sim_ids_with_lot_without_position
            .extend(observation.population_sim_ids_with_lot_without_position);
        self.population_position_ids_without_sim
            .extend(observation.population_position_ids_without_sim);
        self.prefix_sim_ids.extend(observation.prefix_sim_ids);
        self.prefix_actor_ids.extend(observation.prefix_actor_ids);
        self.prefix_actors_with_local_target
            .extend(observation.prefix_actors_with_local_target);
        self.prefix_eligible_target_ids
            .extend(observation.prefix_eligible_target_ids);
        self.prefix_selected_target_ids
            .extend(observation.prefix_selected_target_ids);
        self.prefix_pairs.extend(observation.prefix_pairs);
        self.population_actor_ids
            .extend(observation.population_actor_ids);
        self.population_actors_with_local_target
            .extend(observation.population_actors_with_local_target);
        self.population_eligible_target_ids
            .extend(observation.population_eligible_target_ids);
        self.population_selected_target_ids
            .extend(observation.population_selected_target_ids);
        self.population_pairs.extend(observation.population_pairs);
        self.actors_with_same_lot_target
            .extend(observation.population_actors_with_same_lot_target);
        self.actors_with_positioned_target
            .extend(observation.population_actors_with_positioned_target);
        self.actors_with_stationary_target
            .extend(observation.population_actors_with_stationary_target);
        self.actors_with_live_policy_target
            .extend(observation.population_actors_with_live_policy_target);
        self.actors_with_socially_active_target
            .extend(observation.population_actors_with_socially_active_target);
        self.actors_with_unbusy_target
            .extend(observation.population_actors_with_unbusy_target);
        self.eligible_edges
            .extend(observation.population_eligible_edges);
        self.eligible_pairs
            .extend(observation.population_eligible_pairs);
    }
}

#[derive(Clone, Copy, Debug)]
struct ProfileAdvanceConfig {
    years: u64,
    checkpoints: u32,
    provenance_capacity: usize,
    split: bool,
    relationship_max_candidates: usize,
}

fn run_profile(
    manifest: &DemographicCharacterizationManifest,
    seed: u64,
    years: u64,
    split: bool,
    relationship_max_candidates: usize,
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
            relationship_max_candidates,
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
    let mut reachability = DemographicSelectionReachabilityEvidence::default();
    let mut relationship_interactions = 0u64;
    let mut relationship_qualified = 0u64;
    let mut family_decisions = 0u64;
    let mut family_policy_queued = 0u64;
    let mut family_policy_already_present = 0u64;
    let mut family_policy_rejected = 0u64;
    let mut family_policy_outcomes = Vec::new();
    let mut runtime_born_sims = BTreeSet::new();
    let mut runtime_born_adults = BTreeSet::new();
    let mut runtime_g2_births = BTreeSet::new();
    let mut runtime_born_participant_ticks = BTreeMap::new();
    let mut positive_interaction_ids = BTreeSet::new();
    let mut positive_interactions_with_family_decision = BTreeSet::new();
    let mut family_event_interactions = BTreeMap::new();
    let mut positive_interactions_with_queued_join = BTreeSet::new();
    let mut positive_interactions_with_applied_join = BTreeSet::new();
    let mut positive_interactions_with_failed_join = BTreeSet::new();
    let mut positive_interactions_with_already_present_policy = BTreeSet::new();
    let mut positive_interactions_with_rejected_policy = BTreeSet::new();
    let split_checkpoint = if config.split {
        config.checkpoints / 2
    } else {
        0
    };
    let continuation_exercised = config.split && config.checkpoints > 1;
    // Not applicable runs stay true so ordinary/non-split profiles remain
    // comparable; a split run with one checkpoint stays false because no
    // restore can occur.
    let mut continuation_equal = !continuation_exercised;
    for checkpoint in 1..=config.checkpoints {
        // Family conversion links only use qualifying interactions from this checkpoint.
        let mut positive_interaction_ticks = BTreeMap::new();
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
            sim.needs.social = Motive::new(0.2, 0.0, world.time);
        }
        reachability.record(
            crate::relationship_policy::relationship_selection_reachability(
                &world,
                &context,
                RELATIONSHIP_CHARACTERIZATION_PREFIX,
            ),
        );
        let (relationship, selection, dispatch) =
            crate::advance_autonomous_relationship_policy_with_dispatch_diagnostics(
                &mut world,
                &mut context,
                &mut coordinator,
                &mut reservations,
                &mut trace,
                &crate::AutonomousRelationshipConfig {
                    enabled: true,
                    max_candidates: config.relationship_max_candidates,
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
                .filter(|completion| {
                    is_positive_relationship_transition(completion.before, completion.after)
                })
                .count() as u64,
        );
        for completion in &relationship.completed_interactions {
            if is_positive_relationship_transition(completion.before, completion.after) {
                positive_interaction_ids.insert(completion.interaction_id);
                if let Some(key) = replatform_simulation::RelationshipKey::new(
                    completion.pair.0,
                    completion.pair.1,
                ) {
                    if let Some(interaction_tick) = context
                        .relationships
                        .get(&key)
                        .and_then(|state| state.last_interaction)
                    {
                        positive_interaction_ticks
                            .insert((key.0, key.1, interaction_tick), completion.interaction_id);
                    }
                }
            }
        }
        for event in context.population.applied.values() {
            let (parents, children) = match &event.kind {
                replatform_simulation::PopulationEventKind::Birth { sim, parents, .. } => {
                    (parents.as_slice(), vec![sim.id])
                }
                replatform_simulation::PopulationEventKind::BirthRequest {
                    parents,
                    birth_tick,
                    ..
                } => (
                    parents.as_slice(),
                    applied_birth_request_children(
                        parents,
                        *birth_tick,
                        &context.lifecycle.records,
                        &context.genealogy.edges,
                    ),
                ),
                _ => continue,
            };
            if children.is_empty() {
                continue;
            }
            for child_id in children {
                if runtime_born_sims.insert(child_id)
                    && parents.iter().any(|parent| {
                        context
                            .genealogy
                            .edges
                            .iter()
                            .any(|edge| edge.child == *parent)
                    })
                {
                    runtime_g2_births.insert(child_id);
                }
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
            record_runtime_born_policy_participants(
                completion.pair,
                &runtime_born_adults,
                world.time.tick,
                &mut runtime_born_participant_ticks,
            );
        }
        let family =
            crate::advance_autonomous_family_formation_policy(&world, &mut context, &mut trace);
        family_decisions = family_decisions.saturating_add(family.family_decisions as u64);
        if let Some(pair) = family.pair {
            let relationship_tick = replatform_simulation::RelationshipKey::new(pair.0, pair.1)
                .and_then(|key| context.relationships.get(&key))
                .and_then(|state| state.last_interaction);
            let family_outcome = project_family_policy_outcome(
                &family,
                world.time.tick,
                relationship_tick,
                &positive_interaction_ticks,
            )
            .expect("family policy pair yields a policy outcome");
            let linked_interaction = family_outcome.interaction_id;
            if let Some(interaction_id) = linked_interaction {
                positive_interactions_with_family_decision.insert(interaction_id);
            }
            match family_outcome.outcome {
                crate::AutonomousFamilyFormationProvenanceOutcome::Queued => {
                    family_policy_queued = family_policy_queued.saturating_add(1);
                }
                crate::AutonomousFamilyFormationProvenanceOutcome::AlreadyPresent => {
                    family_policy_already_present = family_policy_already_present.saturating_add(1);
                    if let Some(interaction_id) = linked_interaction {
                        positive_interactions_with_already_present_policy.insert(interaction_id);
                    }
                }
                crate::AutonomousFamilyFormationProvenanceOutcome::Rejected => {
                    family_policy_rejected = family_policy_rejected.saturating_add(1);
                    if let Some(interaction_id) = linked_interaction {
                        positive_interactions_with_rejected_policy.insert(interaction_id);
                    }
                }
                _ => unreachable!("policy projection emits only request outcomes"),
            }
            if let (Some(interaction_id), Some(event_id)) =
                (linked_interaction, family_outcome.population_event_id)
            {
                family_event_interactions.insert(event_id, interaction_id);
            }
            if family_outcome.outcome == crate::AutonomousFamilyFormationProvenanceOutcome::Queued {
                if let Some(interaction_id) = linked_interaction {
                    positive_interactions_with_queued_join.insert(interaction_id);
                }
            }
            family_policy_outcomes.push(family_outcome);
        }
        for event in context.population.applied.values() {
            let Some(interaction_id) =
                linked_household_join_interaction(event, &family_event_interactions)
            else {
                continue;
            };
            positive_interactions_with_applied_join.insert(interaction_id);
        }
        for failure in context.population.failed.values() {
            let Some(interaction_id) =
                linked_household_join_interaction(&failure.event, &family_event_interactions)
            else {
                continue;
            };
            positive_interactions_with_failed_join.insert(interaction_id);
        }
        let _ = advance_lifecycle(&world, &mut context, &mut trace);
        if config.split && checkpoint == split_checkpoint {
            let expected_world = world.clone();
            let expected_context = context.snapshot();
            let expected_district = district.clone();
            // Streaming leases are runtime-only (I-12 policy A): restore
            // normalizes them to zero, so compare against normalized leases
            // instead of falsely reporting a canonical divergence.
            let expected_streaming = {
                let mut normalized = streaming.clone();
                for lease in normalized.regions.values_mut() {
                    lease.lease_count = 0;
                }
                normalized
            };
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
            continuation_equal = restored.world == expected_world
                && restored.context.snapshot() == expected_context
                && restored.district.as_ref() == Some(&expected_district)
                && restored.streaming.as_ref() == Some(&expected_streaming);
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
    let family_policy_requests = family_policy_outcomes.len() as u64;
    let relationship_rate_bps =
        relationship_qualification_rate_bps(relationship_interactions, relationship_qualified);
    let family_formation_rate_bps = None;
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
                replatform_simulation::PopulationEventKind::HouseholdJoin { .. } => {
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
        interactions: relationship_interactions,
        qualified: relationship_qualified,
        positive_interactions_with_applied_join: positive_interactions_with_applied_join.len()
            as u64,
    });
    let funnel = DemographicFunnelEvidence {
        positive_interaction_ids: positive_interaction_ids.len() as u64,
        positive_interactions_with_family_decision: positive_interactions_with_family_decision.len()
            as u64,
        positive_interactions_with_queued_household_join: positive_interactions_with_queued_join
            .len() as u64,
        positive_interactions_with_applied_household_join: positive_interactions_with_applied_join
            .len() as u64,
        positive_interactions_with_failed_household_join: positive_interactions_with_failed_join
            .len() as u64,
        positive_interactions_with_already_present_family_policy:
            positive_interactions_with_already_present_policy.len() as u64,
        positive_interactions_with_rejected_family_policy:
            positive_interactions_with_rejected_policy.len() as u64,
        runtime_born_policy_participant_ids: runtime_born_participant_ticks.len() as u64,
        runtime_born_participants_with_subsequent_birth: 0,
        subsequent_births_from_runtime_born_participants: 0,
        runtime_born_participants_with_subsequent_g2_birth: 0,
        subsequent_g2_births_from_runtime_born_participants: 0,
    };
    let first_missing_causal_stage =
        first_missing_causal_stage(&relationship_selection, relationship_interactions, &funnel);
    let mut report = DemographicHorizonReport {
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
        family_policy_requests,
        family_policy_queued,
        family_policy_already_present,
        family_policy_rejected,
        family_policy_outcomes,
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
        continuation_equal,
        continuation_exercised,
        relationship_status: if relationship_edges > 0 {
            "Verified"
        } else {
            "Deferred"
        },
        family_status: if family_policy_requests > 0 || family_formation_attempts > 0 {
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
        runtime_born_policy_participants: runtime_born_participant_ticks.len() as u64,
        runtime_g2_births: runtime_g2_births.len() as u64,
        funnel,
        first_missing_causal_stage,
        generational_status: if runtime_g2_births.is_empty() {
            "Deferred"
        } else {
            "Verified"
        },
        estate_disposition_distribution: estate_disposition_distribution(&context),
    };
    finalize_profile_report(
        &mut report,
        &context,
        &runtime_born_participant_ticks,
        &relationship_selection,
    );
    Ok(ProfileState {
        world,
        context: context.snapshot(),
        relationship_selection,
        reachability,
        report,
    })
}

fn first_missing_causal_stage(
    selection: &DemographicRelationshipSelection,
    completed_interactions: u64,
    funnel: &DemographicFunnelEvidence,
) -> &'static str {
    if selection.actor_candidate_visits == 0 {
        "eligible_actor"
    } else if selection.unique_pairs_considered == 0 {
        "local_pair"
    } else if selection.interactions_started == 0 {
        "dispatch_start"
    } else if completed_interactions == 0 {
        "interaction_completion"
    } else if funnel.positive_interaction_ids == 0 {
        "positive_transition"
    } else if funnel.positive_interactions_with_family_decision == 0 {
        "same_checkpoint_family_decision"
    } else if funnel.positive_interactions_with_applied_household_join == 0 {
        "applied_household_join"
    } else if funnel.runtime_born_policy_participant_ids == 0 {
        "runtime_born_policy_participation"
    } else if funnel.runtime_born_participants_with_subsequent_birth == 0 {
        "subsequent_birth"
    } else {
        // These profile totals do not identify one cohort across the household
        // join and later runtime-born participation/birth strands.
        "cross_stage_cohort_link_unverified"
    }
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

pub(super) struct BottleneckCandidateConfig {
    pub(super) interactions: u64,
    pub(super) qualified: u64,
    pub(super) positive_interactions_with_applied_join: u64,
}

pub(super) fn bottleneck_candidates(
    config: BottleneckCandidateConfig,
) -> Vec<DemographicBottleneckObservation> {
    let stages = [
        (
            "interaction_to_relationship",
            "simulation::social",
            config.interactions,
            config.qualified,
        ),
        (
            "positive_interaction_to_household_join",
            "simulation::household",
            config.qualified,
            config.positive_interactions_with_applied_join,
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

pub(super) fn relationship_qualification_rate_bps(
    completed_interactions: u64,
    positive: u64,
) -> Option<u64> {
    rate_bps(positive, completed_interactions)
}

pub(super) fn is_positive_relationship_transition(
    before: RelationshipDisposition,
    after: RelationshipDisposition,
) -> bool {
    before != RelationshipDisposition::Positive && after == RelationshipDisposition::Positive
}

pub(super) fn positive_interaction_for_pair_tick(
    pair: (replatform_simulation::SimId, replatform_simulation::SimId),
    tick: Tick,
    interactions: &BTreeMap<
        (
            replatform_simulation::SimId,
            replatform_simulation::SimId,
            Tick,
        ),
        replatform_simulation::InteractionId,
    >,
) -> Option<replatform_simulation::InteractionId> {
    let pair = replatform_simulation::RelationshipKey::new(pair.0, pair.1)?;
    interactions.get(&(pair.0, pair.1, tick)).copied()
}

pub(super) fn project_family_policy_outcome(
    report: &crate::AutonomousFamilyFormationReport,
    checkpoint_tick: Tick,
    relationship_tick: Option<Tick>,
    interactions: &BTreeMap<
        (
            replatform_simulation::SimId,
            replatform_simulation::SimId,
            Tick,
        ),
        replatform_simulation::InteractionId,
    >,
) -> Option<DemographicFamilyPolicyOutcome> {
    let pair = report.pair?;
    let outcome = if report.queued_event.is_some() {
        crate::AutonomousFamilyFormationProvenanceOutcome::Queued
    } else if report.already_present {
        crate::AutonomousFamilyFormationProvenanceOutcome::AlreadyPresent
    } else {
        crate::AutonomousFamilyFormationProvenanceOutcome::Rejected
    };
    Some(DemographicFamilyPolicyOutcome {
        pair,
        interaction_id: relationship_tick
            .filter(|tick| *tick == checkpoint_tick)
            .and_then(|_| positive_interaction_for_pair_tick(pair, checkpoint_tick, interactions)),
        population_event_id: report.queued_event,
        outcome,
    })
}

pub(super) fn linked_household_join_interaction(
    event: &replatform_simulation::PopulationEvent,
    interactions: &BTreeMap<
        replatform_simulation::PopulationEventId,
        replatform_simulation::InteractionId,
    >,
) -> Option<replatform_simulation::InteractionId> {
    matches!(
        &event.kind,
        replatform_simulation::PopulationEventKind::HouseholdJoin { .. }
    )
    .then(|| interactions.get(&event.id).copied())
    .flatten()
}

pub(super) fn parents_with_later_policy_participation(
    parents: &[replatform_simulation::SimId],
    birth_tick: Tick,
    participant_ticks: &BTreeMap<replatform_simulation::SimId, Tick>,
) -> BTreeSet<replatform_simulation::SimId> {
    parents
        .iter()
        .filter(|parent| {
            participant_ticks
                .get(parent)
                .is_some_and(|participated_at| birth_tick > *participated_at)
        })
        .copied()
        .collect()
}

pub(super) fn linked_birth_parents(
    event: &replatform_simulation::PopulationEvent,
    participant_ticks: &BTreeMap<replatform_simulation::SimId, Tick>,
) -> BTreeSet<replatform_simulation::SimId> {
    match &event.kind {
        replatform_simulation::PopulationEventKind::Birth {
            birth_tick,
            parents,
            ..
        }
        | replatform_simulation::PopulationEventKind::BirthRequest {
            birth_tick,
            parents,
            ..
        } => parents_with_later_policy_participation(parents, *birth_tick, participant_ticks),
        _ => BTreeSet::new(),
    }
}

fn applied_birth_children(
    event: &replatform_simulation::PopulationEvent,
    lifecycle_records: &BTreeMap<replatform_simulation::SimId, replatform_simulation::SimLifecycle>,
    genealogy_edges: &BTreeSet<replatform_simulation::GenealogyEdge>,
) -> Vec<replatform_simulation::SimId> {
    match &event.kind {
        replatform_simulation::PopulationEventKind::Birth { sim, .. } => vec![sim.id],
        replatform_simulation::PopulationEventKind::BirthRequest {
            parents,
            birth_tick,
            ..
        } => {
            applied_birth_request_children(parents, *birth_tick, lifecycle_records, genealogy_edges)
        }
        _ => Vec::new(),
    }
}

fn record_runtime_born_policy_participants(
    pair: (replatform_simulation::SimId, replatform_simulation::SimId),
    runtime_born_adults: &BTreeSet<replatform_simulation::SimId>,
    tick: Tick,
    participant_ticks: &mut BTreeMap<replatform_simulation::SimId, Tick>,
) {
    for sim_id in [pair.0, pair.1] {
        if runtime_born_adults.contains(&sim_id) {
            participant_ticks.entry(sim_id).or_insert(tick);
        }
    }
}

fn apply_birth_funnel_projection(
    report: &mut DemographicHorizonReport,
    context: &SimulationContext,
    participant_ticks: &BTreeMap<replatform_simulation::SimId, Tick>,
) {
    let mut runtime_born_sims = BTreeSet::new();
    let mut runtime_g2_births = BTreeSet::new();
    let mut participants_with_birth = BTreeSet::new();
    let mut participant_birth_children = BTreeSet::new();
    let mut participants_with_g2_birth = BTreeSet::new();
    let mut participant_g2_children = BTreeSet::new();

    for event in context.population.applied.values() {
        let children =
            applied_birth_children(event, &context.lifecycle.records, &context.genealogy.edges);
        if children.is_empty() {
            continue;
        }

        let parents = match &event.kind {
            replatform_simulation::PopulationEventKind::Birth { parents, .. }
            | replatform_simulation::PopulationEventKind::BirthRequest { parents, .. } => parents,
            _ => continue,
        };
        for child_id in &children {
            if runtime_born_sims.insert(*child_id)
                && parents.iter().any(|parent| {
                    context
                        .genealogy
                        .edges
                        .iter()
                        .any(|edge| edge.child == *parent)
                })
            {
                runtime_g2_births.insert(*child_id);
            }
        }

        for parent in linked_birth_parents(event, participant_ticks) {
            participants_with_birth.insert(parent);
            participant_birth_children.extend(children.iter().copied());
            if context
                .genealogy
                .edges
                .iter()
                .any(|edge| edge.child == parent)
            {
                participants_with_g2_birth.insert(parent);
                participant_g2_children.extend(children.iter().copied());
            }
        }
    }

    report.births = context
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
    report.birth_status = if report.births > 0 {
        "Verified"
    } else {
        "Deferred"
    };
    report.runtime_born_sims = runtime_born_sims.len() as u64;
    report.runtime_g2_births = runtime_g2_births.len() as u64;
    report.generational_status = if runtime_g2_births.is_empty() {
        "Deferred"
    } else {
        "Verified"
    };
    report.runtime_born_policy_participants = participant_ticks.len() as u64;
    report.funnel.runtime_born_policy_participant_ids = participant_ticks.len() as u64;
    report
        .funnel
        .runtime_born_participants_with_subsequent_birth = participants_with_birth.len() as u64;
    report
        .funnel
        .subsequent_births_from_runtime_born_participants = participant_birth_children.len() as u64;
    report
        .funnel
        .runtime_born_participants_with_subsequent_g2_birth =
        participants_with_g2_birth.len() as u64;
    report
        .funnel
        .subsequent_g2_births_from_runtime_born_participants = participant_g2_children.len() as u64;
}

fn finalize_profile_report(
    report: &mut DemographicHorizonReport,
    context: &SimulationContext,
    participant_ticks: &BTreeMap<replatform_simulation::SimId, Tick>,
    relationship_selection: &DemographicRelationshipSelection,
) {
    apply_birth_funnel_projection(report, context, participant_ticks);
    report.first_missing_causal_stage = first_missing_causal_stage(
        relationship_selection,
        report.relationship_interactions,
        &report.funnel,
    );
}

fn applied_birth_request_children(
    parents: &[replatform_simulation::SimId],
    birth_tick: Tick,
    lifecycle_records: &BTreeMap<replatform_simulation::SimId, replatform_simulation::SimLifecycle>,
    genealogy_edges: &BTreeSet<replatform_simulation::GenealogyEdge>,
) -> Vec<replatform_simulation::SimId> {
    let expected_parents = parents.iter().copied().collect::<BTreeSet<_>>();
    let children = lifecycle_records
        .iter()
        .filter(|(child, record)| {
            if record.birth_tick != birth_tick {
                return false;
            }
            let child_parents = genealogy_edges
                .iter()
                .filter(|edge| edge.child == **child)
                .map(|edge| edge.parent)
                .collect::<BTreeSet<_>>();
            child_parents == expected_parents
        })
        .map(|(child, _)| *child)
        .collect::<Vec<_>>();
    if children.len() == 1 {
        children
    } else {
        Vec::new()
    }
}
