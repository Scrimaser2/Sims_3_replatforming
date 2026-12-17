//! Public manifest/report types and validation for demographic
//! characterization (extracted from the parent module; behavior-preserving).

use crate::{
    AutonomousRelationshipReport, InteractionFailure, RelationshipDispatchDiagnostics,
    RelationshipSelectionDiagnostics, RelationshipSelectionStatus,
};
use replatform_simulation::Tick;
use std::collections::BTreeMap;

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
    pub family_policy_requests: u64,
    pub family_policy_queued: u64,
    pub family_policy_already_present: u64,
    pub family_policy_rejected: u64,
    pub family_policy_outcomes: Vec<DemographicFamilyPolicyOutcome>,
    /// Positive completed interactions divided by completed dyadic interactions.
    pub relationship_rate_bps: Option<u64>,
    /// Unavailable until family request and owner outcomes share a defined cohort denominator.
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
    /// Whether a checkpoint continuation was actually executed for this
    /// profile. `continuation_equal == true` with this flag false means
    /// "not applicable", not "verified equal" (TASK-113 / M-APP-06b).
    pub continuation_exercised: bool,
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
    pub funnel: DemographicFunnelEvidence,
    /// Earliest causal stage without an observation in this bounded profile.
    pub first_missing_causal_stage: &'static str,
    pub generational_status: &'static str,
    pub estate_disposition_distribution: Vec<(&'static str, u64)>,
    pub bottleneck_candidates: Vec<DemographicBottleneckObservation>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
/// Identity-linked outcomes observed inside one seed × horizon profile.
pub struct DemographicFunnelEvidence {
    pub positive_interaction_ids: u64,
    pub positive_interactions_with_family_decision: u64,
    pub positive_interactions_with_queued_household_join: u64,
    pub positive_interactions_with_applied_household_join: u64,
    pub positive_interactions_with_failed_household_join: u64,
    pub positive_interactions_with_already_present_family_policy: u64,
    pub positive_interactions_with_rejected_family_policy: u64,
    pub runtime_born_policy_participant_ids: u64,
    pub runtime_born_participants_with_subsequent_birth: u64,
    pub subsequent_births_from_runtime_born_participants: u64,
    pub runtime_born_participants_with_subsequent_g2_birth: u64,
    pub subsequent_g2_births_from_runtime_born_participants: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DemographicFamilyPolicyOutcome {
    pub pair: (replatform_simulation::SimId, replatform_simulation::SimId),
    pub interaction_id: Option<replatform_simulation::InteractionId>,
    pub population_event_id: Option<replatform_simulation::PopulationEventId>,
    pub outcome: crate::AutonomousFamilyFormationProvenanceOutcome,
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
    pub(super) fn record(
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
    pub selection_reachability_profiles: Vec<DemographicSelectionReachabilityProfile>,
    pub expanded_prefix_profiles: Vec<DemographicExpandedPrefixProfile>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
/// Full-population policy execution from the same deterministic workload setup.
pub struct DemographicExpandedPrefixProfile {
    pub seed: u64,
    pub years: u64,
    pub candidate_scope: &'static str,
    pub profile: DemographicHorizonReport,
    pub selection: DemographicRelationshipSelection,
    pub reachability: DemographicSelectionReachabilityProfile,
}

#[derive(Clone, Debug, Eq, PartialEq)]
/// Per-profile target availability and policy-selected reachability for two candidate scopes.
pub struct DemographicSelectionReachabilityProfile {
    pub seed: u64,
    pub years: u64,
    pub ordinary_prefix_limit: usize,
    pub unique_eligible_actors_in_prefix: usize,
    pub unique_actors_with_local_target_in_prefix: usize,
    /// Unique local target Sims eligible for at least one actor within the ordinary candidate set.
    pub unique_eligible_targets_in_prefix: usize,
    /// Unique target Sims actually chosen by the deterministic selector for prefix actors.
    pub unique_selected_targets_in_prefix: usize,
    /// Unique canonical pairs selected by prefix actors.
    pub unique_local_pairs_in_prefix: usize,
    pub unique_eligible_actors_in_population: usize,
    pub unique_eligible_actors_outside_prefix: usize,
    pub unique_actors_with_local_target_outside_prefix: usize,
    pub unique_actors_with_local_target_in_population: usize,
    /// Unique local target Sims eligible for at least one actor with full-population candidates.
    pub unique_eligible_targets_in_population: usize,
    /// Eligible target identities outside the ordinary prefix, regardless of selector choice.
    pub unique_eligible_targets_outside_prefix: usize,
    /// Unique target Sims actually chosen by the deterministic selector with full-population candidates.
    pub unique_selected_targets_in_population: usize,
    /// Selected target identities outside the ordinary prefix.
    pub unique_selected_targets_outside_prefix: usize,
    /// Unique canonical pairs selected by full-population candidate evaluation.
    pub unique_local_pairs_in_population: usize,
    pub unique_local_pairs_with_outside_prefix_endpoint: usize,
    /// Distinct Sim IDs present at any relationship reachability checkpoint.
    pub unique_population_sims_observed: usize,
    /// Distinct observed population Sim IDs with a SimulationContext lot assignment.
    pub unique_population_sims_with_lot_observed: usize,
    /// Distinct observed population Sim IDs with a WorldState position.
    pub unique_population_sims_with_position_observed: usize,
    /// Distinct observed population Sim IDs that had a lot assignment but no position.
    pub unique_population_sims_with_lot_without_position_observed: usize,
    /// Distinct position-map IDs observed without a corresponding population Sim.
    pub unique_position_ids_without_population_sim_observed: usize,
    pub unique_actors_with_same_lot_target: usize,
    pub unique_actors_with_positioned_target: usize,
    pub unique_actors_with_stationary_target: usize,
    pub unique_actors_with_live_policy_target: usize,
    pub unique_actors_with_socially_active_target: usize,
    pub unique_actors_with_unbusy_target: usize,
    /// Unique directed (actor, target) links observed across checkpoints.
    pub unique_eligible_local_edges: usize,
    /// Unique canonical dyads with at least one eligible directed link.
    pub unique_eligible_local_pairs: usize,
}

pub(super) fn validate_manifest(
    manifest: &DemographicCharacterizationManifest,
) -> Result<(), &'static str> {
    if manifest.schema_version != DEMOGRAPHIC_CHARACTERIZATION_SCHEMA_VERSION
        || manifest.seeds.is_empty()
        || manifest.seeds.len() > DEMOGRAPHIC_CHARACTERIZATION_MAX_SEEDS
        || manifest
            .seeds
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != manifest.seeds.len()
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
