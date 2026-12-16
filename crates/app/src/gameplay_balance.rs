use crate::autonomous_century::{
    run_autonomous_century_scenario, AutonomousCenturyCheckpointReport, AutonomousCenturyManifest,
    AutonomousCenturyReport, AUTONOMOUS_CENTURY_MAX_SIMS,
};

pub const GAMEPLAY_BALANCE_SCHEMA_VERSION: u16 = 1;
pub const GAMEPLAY_BALANCE_MAX_SEEDS: usize = 8;
pub const GAMEPLAY_BALANCE_MAX_HORIZONS: usize = 8;
pub const GAMEPLAY_BALANCE_MAX_YEARS: u64 = 100;
pub const GAMEPLAY_BALANCE_MAX_CHECKPOINTS: u32 = 100;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GameplayBalanceManifest {
    pub schema_version: u16,
    pub seeds: Vec<u64>,
    pub horizons_years: Vec<u64>,
    pub sims: usize,
    pub checkpoint_count: u32,
}

impl Default for GameplayBalanceManifest {
    fn default() -> Self {
        Self {
            schema_version: GAMEPLAY_BALANCE_SCHEMA_VERSION,
            seeds: vec![42, 43],
            horizons_years: vec![10, 100],
            sims: AUTONOMOUS_CENTURY_MAX_SIMS,
            checkpoint_count: 10,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GameplayBalanceCheckpoint {
    pub checkpoint: u32,
    pub tick: u64,
    pub active_sims: usize,
    pub newborns: usize,
    pub adults: usize,
    pub elders: usize,
    pub births: usize,
    pub deaths: usize,
    pub estate_outcomes: usize,
    pub career_assignments: usize,
    pub relationship_transitions: usize,
    pub household_count: usize,
    pub max_household_size: usize,
    pub household_size_distribution: Vec<(usize, usize)>,
    pub genealogy_edges: usize,
    pub pending_events: usize,
    pub failed_events: usize,
    pub deferred_events: usize,
    pub invariant_violations: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GameplayBalanceObservation {
    pub seed: u64,
    pub horizon_years: u64,
    pub sim_count: usize,
    pub final_tick: u64,
    pub event_count: usize,
    pub sim_year_denominator: u64,
    pub events_per_sim_year_micros: u64,
    pub active_sims: usize,
    pub newborns: usize,
    pub adults: usize,
    pub elders: usize,
    pub births: usize,
    pub deaths: usize,
    pub estate_outcomes: usize,
    pub career_assignments: usize,
    pub relationship_transitions: usize,
    pub household_count: usize,
    pub max_household_size: usize,
    pub household_size_distribution: Vec<(usize, usize)>,
    pub genealogy_edges: usize,
    pub pending_events: usize,
    pub failed_events: usize,
    pub deferred_events: usize,
    pub invariant_violations: usize,
    pub checkpoints: Vec<GameplayBalanceCheckpoint>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GameplayBalanceDisposition {
    Verified,
    TypedFailure,
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GameplayBalanceReport {
    pub schema_version: u16,
    pub source_task: &'static str,
    pub fixture_id: &'static str,
    pub manifest: GameplayBalanceManifest,
    pub observations: Vec<GameplayBalanceObservation>,
    pub equal_seed_repeatable: bool,
    pub checkpoint_continuation_equal: bool,
    pub seed_sensitivity_observed: bool,
    pub setup_events_excluded: bool,
    pub starvation_metric: Option<usize>,
    pub failure_cause_breakdown_available: bool,
    pub disposition: GameplayBalanceDisposition,
}

pub fn run_gameplay_balance_characterization(
    manifest: GameplayBalanceManifest,
) -> Result<GameplayBalanceReport, &'static str> {
    validate_manifest(&manifest)?;
    let mut observations = Vec::new();
    let mut equal_seed_repeatable = true;
    let mut checkpoint_continuation_equal = true;
    let mut setup_events_excluded = true;
    for &seed in &manifest.seeds {
        for &horizon_years in &manifest.horizons_years {
            let century_manifest = century_manifest(&manifest, seed, horizon_years);
            let first = run_autonomous_century_scenario(century_manifest)
                .map_err(|_| "gameplay balance fixture failed")?;
            let repeated = run_autonomous_century_scenario(century_manifest)
                .map_err(|_| "gameplay balance repeat failed")?;
            equal_seed_repeatable &=
                first.repeated_equal && semantic_report_equal(&first, &repeated);
            checkpoint_continuation_equal &= first.continuation_equal;
            setup_events_excluded &= century_setup_excluded(&first);
            observations.push(observation_from_report(&first));
        }
    }
    let seed_sensitivity_observed = (0..manifest.horizons_years.len()).any(|offset| {
        observations
            .iter()
            .skip(offset)
            .step_by(manifest.horizons_years.len())
            .map(|observation| observation.event_count)
            .collect::<Vec<_>>()
            .windows(2)
            .any(|pair| pair[0] != pair[1])
    });
    let disposition = if equal_seed_repeatable
        && checkpoint_continuation_equal
        && observations.iter().all(|observation| {
            observation.invariant_violations == 0 && observation.sim_year_denominator > 0
        }) {
        GameplayBalanceDisposition::Verified
    } else {
        GameplayBalanceDisposition::TypedFailure
    };
    Ok(GameplayBalanceReport {
        schema_version: GAMEPLAY_BALANCE_SCHEMA_VERSION,
        source_task: "TASK-052",
        fixture_id: "replatform-app-generational-balance-v1",
        manifest,
        observations,
        equal_seed_repeatable,
        checkpoint_continuation_equal,
        seed_sensitivity_observed,
        setup_events_excluded,
        starvation_metric: None,
        failure_cause_breakdown_available: false,
        disposition,
    })
}

fn validate_manifest(manifest: &GameplayBalanceManifest) -> Result<(), &'static str> {
    if manifest.schema_version != GAMEPLAY_BALANCE_SCHEMA_VERSION
        || manifest.seeds.is_empty()
        || manifest.seeds.len() > GAMEPLAY_BALANCE_MAX_SEEDS
        || manifest.horizons_years.is_empty()
        || manifest.horizons_years.len() > GAMEPLAY_BALANCE_MAX_HORIZONS
        || manifest.sims == 0
        || manifest.sims > AUTONOMOUS_CENTURY_MAX_SIMS
        || manifest.checkpoint_count == 0
        || manifest.checkpoint_count > GAMEPLAY_BALANCE_MAX_CHECKPOINTS
        || manifest
            .horizons_years
            .iter()
            .any(|years| *years == 0 || *years > GAMEPLAY_BALANCE_MAX_YEARS)
        || manifest
            .seeds
            .iter()
            .enumerate()
            .any(|(index, seed)| manifest.seeds[..index].contains(seed))
    {
        return Err("invalid gameplay balance manifest");
    }
    Ok(())
}

fn century_manifest(
    manifest: &GameplayBalanceManifest,
    seed: u64,
    years: u64,
) -> AutonomousCenturyManifest {
    AutonomousCenturyManifest {
        schema_version: 1,
        seed,
        sims: manifest.sims,
        years,
        checkpoint_count: manifest.checkpoint_count,
    }
}

fn century_setup_excluded(report: &AutonomousCenturyReport) -> bool {
    // The century runner records only owner-applied canonical transitions as
    // provenance; setup mutations never enter this evidence set. Treat an
    // empty or mixed set as not-proven so the flag reflects actual evidence.
    !report.provenance.is_empty() && report.provenance.iter().all(|event| event.owner_applied)
}

fn semantic_report_equal(left: &AutonomousCenturyReport, right: &AutonomousCenturyReport) -> bool {
    let mut left = left.clone();
    let mut right = right.clone();
    left.save_bytes = 0;
    left.peak_save_bytes = 0;
    right.save_bytes = 0;
    right.peak_save_bytes = 0;
    left == right
}

fn observation_from_report(report: &AutonomousCenturyReport) -> GameplayBalanceObservation {
    let last = report
        .checkpoint_reports
        .last()
        .expect("validated century report has a checkpoint");
    let event_count =
        report.career_assignments + report.relationship_transitions + report.births_applied;
    let sim_year_denominator = (report.sim_count as u64).saturating_mul(report.manifest.years);
    let events_per_sim_year_micros = if sim_year_denominator == 0 {
        0
    } else {
        (event_count as u64)
            .saturating_mul(1_000_000)
            .checked_div(sim_year_denominator)
            .unwrap_or(0)
    };
    GameplayBalanceObservation {
        seed: report.manifest.seed,
        horizon_years: report.manifest.years,
        sim_count: report.sim_count,
        final_tick: report.final_tick.0,
        event_count,
        sim_year_denominator,
        events_per_sim_year_micros,
        active_sims: last.active_sims,
        newborns: last.newborns,
        adults: last.adults,
        elders: last.elders,
        births: last.births_applied,
        deaths: last.deaths_observed,
        estate_outcomes: last.estate_outcomes,
        career_assignments: last.career_assignments,
        relationship_transitions: last.relationship_transitions,
        household_count: last.household_count,
        max_household_size: last.max_household_size,
        household_size_distribution: last.household_size_distribution.clone(),
        genealogy_edges: last.genealogy_edges,
        pending_events: last.pending_events,
        failed_events: last.failed_events,
        deferred_events: last.deferred_events,
        invariant_violations: last.invariant_violations,
        checkpoints: report
            .checkpoint_reports
            .iter()
            .map(checkpoint_from_report)
            .collect(),
    }
}

fn checkpoint_from_report(report: &AutonomousCenturyCheckpointReport) -> GameplayBalanceCheckpoint {
    GameplayBalanceCheckpoint {
        checkpoint: report.checkpoint,
        tick: report.tick.0,
        active_sims: report.active_sims,
        newborns: report.newborns,
        adults: report.adults,
        elders: report.elders,
        births: report.births_applied,
        deaths: report.deaths_observed,
        estate_outcomes: report.estate_outcomes,
        career_assignments: report.career_assignments,
        relationship_transitions: report.relationship_transitions,
        household_count: report.household_count,
        max_household_size: report.max_household_size,
        household_size_distribution: report.household_size_distribution.clone(),
        genealogy_edges: report.genealogy_edges,
        pending_events: report.pending_events,
        failed_events: report.failed_events,
        deferred_events: report.deferred_events,
        invariant_violations: report.invariant_violations,
    }
}
