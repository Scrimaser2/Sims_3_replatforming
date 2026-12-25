//! Cross-crate application orchestration boundaries.
#![forbid(unsafe_code)]

pub mod aging_story;
pub mod alpha_neighborhood;
pub mod autonomous_century;
pub mod autonomy_alpha;
pub mod background;
pub mod beta_autonomy;
pub mod birth_residual_risk;
pub mod birth_risk;
pub mod career_economy_alpha;
pub mod career_risk;
pub mod cross_lot;
pub mod daily;
pub mod death_estate;
pub mod demographic_characterization;
mod demographic_funnel_fixture;
pub mod gameplay_balance;
pub mod generational;
pub mod generational_concurrency;
pub mod generational_risk;
pub mod household_economy;
pub mod household_policy;
pub mod household_routine;
pub mod integrated_alpha_day;
pub mod integrated_society;
pub mod interaction;
pub mod m1_day;
pub mod m2_week;
pub mod milestone;
pub mod mortality_risk;
pub mod playable_save_load;
pub mod relationship_policy;
pub mod remote_social;
pub mod session;
pub mod setup;
pub mod society;
pub mod society_activation;
pub mod story_progression;

pub use daily::{
    advance_daily_step, advance_daily_step_with_runtime, advance_daily_step_with_scheduler,
    advance_daily_step_with_scheduler_and_runtime, resolve_daily_decision, DailyDecisionResolution,
    DailyFailureKind, DailyNavigationFailure, DailyRuntime, DailyRuntimeCounters, DailyStepReport,
};

pub use aging_story::{
    run_aging_story_household_continuation, AgingStoryDeferredReason, AgingStoryEventKind,
    AgingStoryOutcome, AgingStoryProvenance, AgingStoryReport, AGING_STORY_CHILD_ID,
    AGING_STORY_SCHEMA_VERSION,
};
pub use alpha_neighborhood::{
    alpha_neighborhood_replay_digest, build_alpha_neighborhood,
    reconstruct_alpha_neighborhood_streaming, validate_alpha_neighborhood, AlphaNeighborhoodError,
    AlphaNeighborhoodFixture, AlphaNeighborhoodManifest, ALPHA_NEIGHBORHOOD_SCHEMA_VERSION,
    ALPHA_NEIGHBORHOOD_SIM_COUNT,
};
pub use autonomy_alpha::{
    run_needs_traits_emotions_alpha, AutonomyAlphaReport, AUTONOMY_ALPHA_SIM_COUNT,
};

pub use death_estate::{
    build_autonomous_death_estate_checkpoint, run_autonomous_death_estate_scenario,
    AutonomousDeathEstateCheckpoint, AutonomousDeathEstateNegativeEvidence,
    AutonomousDeathEstateReport, AutonomousDeathPolicyEvidence,
};

pub use career_risk::{
    run_autonomous_career_risk_scenario, AutonomousCareerRiskError, AutonomousCareerRiskReport,
    CAREER_RISK_MAX_SIMS,
};

pub use career_economy_alpha::{
    run_career_economy_alpha_scenario, CareerEconomyAlphaError, CareerEconomyAlphaReport,
    CAREER_ECONOMY_ALPHA_ASSIGNMENT_COUNT, CAREER_ECONOMY_ALPHA_SIM_COUNT,
};

pub use household_routine::{
    run_household_routine_alpha, HouseholdRoutineReport, HouseholdRoutineSession,
    HouseholdRoutineStep,
};

pub use cross_lot::{
    run_cross_lot_navigation_evidence, CrossLotNavigationDisposition, CrossLotNavigationReport,
    CROSS_LOT_NAVIGATION_SCHEMA_VERSION,
};

pub use autonomous_century::{
    run_autonomous_century_scenario, AutonomousCenturyCheckpointReport, AutonomousCenturyError,
    AutonomousCenturyManifest, AutonomousCenturyReport, AUTONOMOUS_CENTURY_MAX_SIMS,
};

pub use demographic_characterization::{
    run_demographic_characterization, run_demographic_characterization_with_diagnostics,
    DemographicBottleneckObservation, DemographicCharacterizationDiagnostics,
    DemographicCharacterizationManifest, DemographicCharacterizationReport,
    DemographicExpandedPrefixProfile, DemographicFamilyPolicyOutcome, DemographicFunnelEvidence,
    DemographicGenealogyDepth, DemographicHorizonReport, DemographicHouseholdStructure,
    DemographicProvenance, DemographicRelationshipSelection, DemographicSelectionProfile,
    DemographicSelectionReachabilityProfile, DEMOGRAPHIC_CHARACTERIZATION_SCHEMA_VERSION,
};

pub use demographic_funnel_fixture::{
    run_demographic_positive_cohort_fixture, DemographicPositiveCohortReport,
    DEMOGRAPHIC_FUNNEL_FIXTURE_ID,
};

pub use birth_risk::{
    run_autonomous_birth_risk_scenario, AutonomousBirthRiskError, AutonomousBirthRiskReport,
    BIRTH_RISK_FIXTURE_SEED,
};

pub use birth_residual_risk::{
    run_birth_residual_risk_scenario, BirthResidualRiskReport, BIRTH_RESIDUAL_RISK_SCHEMA_VERSION,
};

pub use interaction::{
    InteractionCoordinator, InteractionFailure, InteractionOutcome, MAX_INTERACTION_ATTEMPTS,
};

pub use integrated_society::{
    run_autonomous_society_characterization, AutonomousSocietyBottleneck,
    AutonomousSocietyDisposition, AutonomousSocietyManifest, AutonomousSocietyReport,
    AUTONOMOUS_SOCIETY_FIXTURE_ID, AUTONOMOUS_SOCIETY_SCHEMA_VERSION,
};

pub use integrated_alpha_day::{
    run_integrated_alpha_day, IntegratedAlphaDayError, IntegratedAlphaDayManifest,
    IntegratedAlphaDayReport, INTEGRATED_ALPHA_DAY_SCHEMA_VERSION,
};

pub use beta_autonomy::{
    beta_autonomy_threshold_met, beta_workload_passes, run_beta_autonomy_seed,
    run_beta_autonomy_workload, summarize_beta_workload, BetaAutonomySeedReport,
    BetaWorkloadSummary, BETA_AUTONOMY_DAYS, BETA_AUTONOMY_SEEDS,
};

pub use household_policy::{
    advance_autonomous_family_formation_policy, advance_autonomous_household_policy,
    build_autonomous_family_formation_request, build_autonomous_household_split_request,
    run_autonomous_family_formation_scenario, run_autonomous_household_scenario,
    AutonomousFamilyFormationBottleneck, AutonomousFamilyFormationProvenance,
    AutonomousFamilyFormationProvenanceOutcome, AutonomousFamilyFormationProvenanceStage,
    AutonomousFamilyFormationReport, AutonomousHouseholdPolicyReport,
    AutonomousHouseholdSplitCandidate, FAMILY_FORMATION_MAX_RELATIONSHIP_STEPS,
    HOUSEHOLD_POLICY_MAX_PAIRS,
};

pub use generational::{
    continue_autonomous_generational_scenario,
    continue_autonomous_generational_to_downstream_checkpoint,
    run_autonomous_generational_pre_adult_scenario, run_autonomous_generational_scenario,
    run_autonomous_joined_generational_scenario, AutonomousGenerationalReport,
    AutonomousJoinedGenerationalProvenance, AutonomousJoinedGenerationalProvenanceOutcome,
    AutonomousJoinedGenerationalProvenanceStage, AutonomousJoinedGenerationalReport,
};

pub use generational_concurrency::{
    run_generational_concurrency_evidence, run_generational_concurrency_worker,
    GenerationalConcurrencyError, GenerationalConcurrencyReport, OverlapOutcome, ProcessOutcome,
    GENERATIONAL_CONCURRENCY_SCHEMA_VERSION,
};

pub use gameplay_balance::{
    run_gameplay_balance_characterization, GameplayBalanceCheckpoint, GameplayBalanceDisposition,
    GameplayBalanceManifest, GameplayBalanceObservation, GameplayBalanceReport,
    GAMEPLAY_BALANCE_SCHEMA_VERSION,
};

pub use generational_risk::{
    generational_residual_risk_report, GenerationalResidualRiskReport, GenerationalRiskDisposition,
};

pub use replatform_presentation::{
    generational_gui_boundary_report, GenerationalGuiBoundaryDisposition,
    GenerationalGuiBoundaryReport,
};

pub use milestone::{
    build_milestone_fixture, run_district_milestone, DistrictMilestoneManifest,
    DistrictMilestoneReport, MilestoneError, MILESTONE_SCHEMA_VERSION,
};

pub use mortality_risk::{
    run_autonomous_mortality_characterization, AutonomousMortalityReport,
    AUTONOMOUS_MORTALITY_SCHEMA_VERSION,
};

pub use relationship_policy::{
    advance_autonomous_relationship_policy,
    advance_autonomous_relationship_policy_with_diagnostics,
    advance_autonomous_relationship_policy_with_dispatch_diagnostics,
    run_autonomous_relationship_scenario, AutonomousRelationshipCompletion,
    AutonomousRelationshipConfig, AutonomousRelationshipReport, RelationshipDispatchDiagnostics,
    RelationshipSelectionDiagnostics, RelationshipSelectionStatus,
    RELATIONSHIP_RISK_MAX_CANDIDATES,
};

pub use remote_social::{
    advance_autonomous_remote_social_policy, autonomous_remote_social_fixture_layout,
    run_autonomous_remote_social_scenario, AutonomousRemoteSocialConfig,
    AutonomousRemoteSocialReport, RemoteSocialDisposition, RemoteSocialFailure,
    RemoteSocialFaultInjection, RemoteSocialProvenanceEvent, AUTONOMOUS_REMOTE_SOCIAL_MAX_ATTEMPTS,
    AUTONOMOUS_REMOTE_SOCIAL_MAX_CANDIDATES, AUTONOMOUS_REMOTE_SOCIAL_SCHEMA_VERSION,
};

pub use story_progression::{
    run_story_progression_characterization, story_progression_has_repeated_chain,
    CharacterizationDisposition, StoryProgressionDecision, StoryProgressionManifest,
    StoryProgressionPrecondition, StoryProgressionReport, STORY_PROGRESSION_PROVENANCE_CAPACITY,
    STORY_PROGRESSION_SCHEMA_VERSION,
};

pub use playable_save_load::{
    run_playable_save_load_alpha, PlayableSaveLoadError, PlayableSaveLoadReport,
};

#[cfg(test)]
#[path = "test_modules/alpha_neighborhood.rs"]
mod alpha_neighborhood_tests;
#[cfg(test)]
#[path = "test_modules/alpha_neighborhood_topology.rs"]
mod alpha_neighborhood_topology_tests;
#[cfg(test)]
#[path = "test_modules/autonomous_century.rs"]
mod autonomous_century_tests;
#[cfg(test)]
#[path = "test_modules/autonomy_alpha.rs"]
mod autonomy_alpha_tests;
#[cfg(test)]
#[path = "test_modules/birth_risk.rs"]
mod birth_risk_tests;
#[cfg(test)]
#[path = "test_modules/career_economy_alpha.rs"]
mod career_economy_alpha_tests;
#[cfg(test)]
#[path = "test_modules/career_risk.rs"]
mod career_risk_tests;
#[cfg(test)]
#[path = "test_modules/death_estate.rs"]
mod death_estate_tests;
#[cfg(test)]
#[path = "test_modules/demographic_characterization.rs"]
mod demographic_characterization_tests;
#[cfg(test)]
#[path = "test_modules/generational_concurrency.rs"]
mod generational_concurrency_tests;
#[cfg(test)]
#[path = "test_modules/generational.rs"]
mod generational_tests;
#[cfg(test)]
#[path = "test_modules/household_policy.rs"]
mod household_policy_tests;
#[cfg(test)]
#[path = "test_modules/integrated_alpha_day.rs"]
mod integrated_alpha_day_tests;
#[cfg(test)]
#[path = "test_modules/integrated_society.rs"]
mod integrated_society_tests;
#[cfg(test)]
#[path = "test_modules/m1_day.rs"]
mod m1_day_tests;
#[cfg(test)]
#[path = "test_modules/milestone.rs"]
mod milestone_tests;
#[cfg(test)]
#[path = "test_modules/mortality_risk.rs"]
mod mortality_risk_tests;
#[cfg(test)]
#[path = "test_modules/relationship_policy.rs"]
mod relationship_policy_tests;
#[cfg(test)]
#[path = "test_modules/society_activation.rs"]
mod society_activation_tests;
#[cfg(test)]
#[path = "test_modules/society.rs"]
mod society_tests;
#[cfg(test)]
#[path = "test_modules/story_progression.rs"]
mod story_progression_tests;
