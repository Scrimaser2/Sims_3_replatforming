//! Beta autonomy workload characterization (TASK-088).
//!
//! Workload B from TASK-087: 10 Sims, 30 in-game days, 5 fixed seeds,
//! normal (fixed-tick) speed. Thresholds below are fixed BEFORE any
//! workload-B run and must not be tuned after seeing results (TASK-087 §8,
//! TASK-088 acceptance #4). A seed that cannot complete the underlying
//! integrated fixture returns a typed failure instead of a fabricated
//! metric; threshold evaluation is pure and separately testable.

use crate::integrated_alpha_day::{
    run_integrated_alpha_day, IntegratedAlphaDayError, IntegratedAlphaDayManifest,
    IntegratedAlphaDayReport,
};
use replatform_simulation::{Money, SimId, Tick, TICKS_PER_DAY};
use std::collections::BTreeMap;

/// Fixed beta seeds (TASK-088 owns this list; chosen before workload B).
pub const BETA_AUTONOMY_SEEDS: [u64; 5] = [42, 43, 44, 45, 46];
/// Workload B duration in in-game days (TASK-087).
pub const BETA_AUTONOMY_DAYS: u64 = 30;
/// Minimum Sims (of 10) with at least one completed autonomous
/// hunger-restoration effect over the run.
pub const BETA_AUTONOMY_MIN_SIMS_WITH_ACTION_EFFECTS: usize = 8;
/// Minimum completed work transitions over the run.
pub const BETA_AUTONOMY_MIN_WORK_COMPLETIONS: usize = 1;
/// Minimum settled work income (minor units) over the run.
pub const BETA_AUTONOMY_MIN_INCOME: u64 = 1;

/// Per-seed autonomy outcome. Counts are taken from the integrated
/// fixture's continuous branch; each causal stage is reported separately
/// (attempts vs completions vs applied effects), never merged.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BetaAutonomySeedReport {
    pub seed: u64,
    pub days: u64,
    pub ticks: u64,
    pub checkpoints: [u64; 4],
    pub initial_sims: usize,
    pub final_sims: usize,
    pub autonomy_decisions: u64,
    pub action_effects_by_sim: BTreeMap<SimId, u64>,
    pub sims_with_action_effects: usize,
    pub work_completions: usize,
    pub income: Money,
    pub completed_trips: usize,
    pub social_events: usize,
    pub aging_events: usize,
    pub daily_failures: u64,
    pub trace_failures: u64,
    pub stuck_sims: usize,
    pub invariant_violations: usize,
    pub restore_equal: bool,
    pub replay_equal: bool,
    pub repeated_equal: bool,
    pub valid: bool,
    pub threshold_met: bool,
}

/// Pure threshold evaluation over one seed report. Fixed before workload B.
pub fn beta_autonomy_threshold_met(report: &BetaAutonomySeedReport) -> bool {
    report.valid
        && report.restore_equal
        && report.replay_equal
        && report.repeated_equal
        && report.daily_failures == 0
        && report.trace_failures == 0
        && report.stuck_sims == 0
        && report.invariant_violations == 0
        && report.sims_with_action_effects >= BETA_AUTONOMY_MIN_SIMS_WITH_ACTION_EFFECTS
        && report.work_completions >= BETA_AUTONOMY_MIN_WORK_COMPLETIONS
        && report.income.0 >= BETA_AUTONOMY_MIN_INCOME
        && report.social_events >= 1
        && report.aging_events >= 1
}

fn seed_report_from(run: &IntegratedAlphaDayReport, days: u64) -> BetaAutonomySeedReport {
    let sims_with_action_effects = run
        .action_effects_by_sim
        .values()
        .filter(|count| **count > 0)
        .count();
    let mut report = BetaAutonomySeedReport {
        seed: run.seed,
        days,
        ticks: run.ticks,
        checkpoints: [
            0,
            TICKS_PER_DAY.min(run.ticks),
            run.checkpoint_tick.0,
            days.saturating_mul(TICKS_PER_DAY),
        ],
        initial_sims: run.initial_sims,
        final_sims: run.final_sims,
        autonomy_decisions: run.autonomy_decisions,
        action_effects_by_sim: run.action_effects_by_sim.clone(),
        sims_with_action_effects,
        work_completions: run.work_completions,
        income: run.income,
        completed_trips: run.completed_trips,
        social_events: run.social_events,
        aging_events: run.aging_events,
        daily_failures: run.daily_failures,
        trace_failures: run.trace_failures,
        stuck_sims: run.stuck_sims,
        invariant_violations: run.invariant_violations,
        restore_equal: run.restore_equal,
        replay_equal: run.replay_equal,
        repeated_equal: run.repeated_equal,
        valid: run.valid,
        threshold_met: false,
    };
    report.threshold_met = beta_autonomy_threshold_met(&report);
    report
}

/// Runs one beta-workload seed at the given day horizon (30 for workload B).
pub fn run_beta_autonomy_seed(
    seed: u64,
    days: u64,
) -> Result<BetaAutonomySeedReport, IntegratedAlphaDayError> {
    let run = run_integrated_alpha_day(IntegratedAlphaDayManifest {
        seed,
        days,
        ..IntegratedAlphaDayManifest::default()
    })?;
    Ok(seed_report_from(&run, days))
}

/// Runs all five fixed beta seeds at workload-B duration.
pub fn run_beta_autonomy_workload() -> Result<Vec<BetaAutonomySeedReport>, IntegratedAlphaDayError>
{
    BETA_AUTONOMY_SEEDS
        .iter()
        .map(|seed| run_beta_autonomy_seed(*seed, BETA_AUTONOMY_DAYS))
        .collect()
}

/// Aggregate long-run stability summary over per-seed reports (TASK-092).
/// Wall-clock durations are deliberately absent: ticks are canonical,
/// host timings are reported separately at the CLI boundary.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BetaWorkloadSummary {
    pub seeds_run: usize,
    pub seeds_passed: usize,
    pub total_ticks: u64,
    pub total_autonomy_decisions: u64,
    pub total_sims_with_action_effects: usize,
    pub min_sims_with_action_effects: usize,
    pub total_work_completions: usize,
    pub total_income: Money,
    pub total_social_events: usize,
    pub total_aging_events: usize,
    pub total_daily_failures: u64,
    pub total_trace_failures: u64,
    pub total_invariant_violations: usize,
    pub all_thresholds_met: bool,
}

pub fn summarize_beta_workload(reports: &[BetaAutonomySeedReport]) -> BetaWorkloadSummary {
    BetaWorkloadSummary {
        seeds_run: reports.len(),
        seeds_passed: reports.iter().filter(|report| report.threshold_met).count(),
        total_ticks: reports.iter().map(|report| report.ticks).sum(),
        total_autonomy_decisions: reports.iter().map(|report| report.autonomy_decisions).sum(),
        total_sims_with_action_effects: reports
            .iter()
            .map(|report| report.sims_with_action_effects)
            .sum(),
        min_sims_with_action_effects: reports
            .iter()
            .map(|report| report.sims_with_action_effects)
            .min()
            .unwrap_or(0),
        total_work_completions: reports.iter().map(|report| report.work_completions).sum(),
        total_income: Money(
            reports
                .iter()
                .map(|report| report.income.0)
                .fold(0u64, u64::saturating_add),
        ),
        total_social_events: reports.iter().map(|report| report.social_events).sum(),
        total_aging_events: reports.iter().map(|report| report.aging_events).sum(),
        total_daily_failures: reports.iter().map(|report| report.daily_failures).sum(),
        total_trace_failures: reports.iter().map(|report| report.trace_failures).sum(),
        total_invariant_violations: reports
            .iter()
            .map(|report| report.invariant_violations)
            .sum(),
        all_thresholds_met: reports.iter().all(|report| report.threshold_met),
    }
}

/// Long-run gate verdict: all five fixed seeds ran and every seed met its
/// pre-fixed threshold. Any missing/failed seed is a FAIL, never averaged.
pub fn beta_workload_passes(summary: &BetaWorkloadSummary) -> bool {
    summary.seeds_run == BETA_AUTONOMY_SEEDS.len()
        && summary.seeds_passed == summary.seeds_run
        && summary.all_thresholds_met
}

/// Canonical comparison view of a seed report: wall-clock-free stable
/// fields only (durations and transient sample buffers are excluded by
/// construction — this report carries none).
pub fn beta_autonomy_checkpoint_ticks(days: u64) -> [Tick; 2] {
    [
        Tick(days.saturating_mul(TICKS_PER_DAY) / 2),
        Tick(days.saturating_mul(TICKS_PER_DAY)),
    ]
}

#[cfg(test)]
mod beta_autonomy_tests {
    use super::*;

    fn sample_report() -> BetaAutonomySeedReport {
        BetaAutonomySeedReport {
            seed: 42,
            days: BETA_AUTONOMY_DAYS,
            ticks: BETA_AUTONOMY_DAYS * TICKS_PER_DAY,
            checkpoints: [
                0,
                TICKS_PER_DAY,
                7 * TICKS_PER_DAY,
                BETA_AUTONOMY_DAYS * TICKS_PER_DAY,
            ],
            initial_sims: 10,
            final_sims: 10,
            autonomy_decisions: 100,
            action_effects_by_sim: (1..=10).map(|id| (SimId(id), 3)).collect(),
            sims_with_action_effects: 10,
            work_completions: 1,
            income: Money(250),
            completed_trips: 1,
            social_events: 1,
            aging_events: 1,
            daily_failures: 0,
            trace_failures: 0,
            stuck_sims: 0,
            invariant_violations: 0,
            restore_equal: true,
            replay_equal: true,
            repeated_equal: true,
            valid: true,
            threshold_met: true,
        }
    }

    #[test]
    fn beta_threshold_accepts_complete_report_and_rejects_each_shortfall() {
        assert!(beta_autonomy_threshold_met(&sample_report()));

        let mut short = sample_report();
        short.sims_with_action_effects = BETA_AUTONOMY_MIN_SIMS_WITH_ACTION_EFFECTS - 1;
        assert!(!beta_autonomy_threshold_met(&short));

        let mut failed = sample_report();
        failed.daily_failures = 1;
        assert!(!beta_autonomy_threshold_met(&failed));

        let mut diverged = sample_report();
        diverged.replay_equal = false;
        assert!(!beta_autonomy_threshold_met(&diverged));

        let mut no_work = sample_report();
        no_work.work_completions = 0;
        no_work.income = Money(0);
        assert!(!beta_autonomy_threshold_met(&no_work));

        let mut bad_restore = sample_report();
        bad_restore.restore_equal = false;
        assert!(!beta_autonomy_threshold_met(&bad_restore));

        let mut bad_repeat = sample_report();
        bad_repeat.repeated_equal = false;
        assert!(!beta_autonomy_threshold_met(&bad_repeat));

        let mut trace_failed = sample_report();
        trace_failed.trace_failures = 1;
        assert!(!beta_autonomy_threshold_met(&trace_failed));

        let mut stuck = sample_report();
        stuck.stuck_sims = 1;
        assert!(!beta_autonomy_threshold_met(&stuck));

        let mut invariants = sample_report();
        invariants.invariant_violations = 1;
        assert!(!beta_autonomy_threshold_met(&invariants));

        let mut no_social = sample_report();
        no_social.social_events = 0;
        assert!(!beta_autonomy_threshold_met(&no_social));

        let mut no_aging = sample_report();
        no_aging.aging_events = 0;
        assert!(!beta_autonomy_threshold_met(&no_aging));

        let mut no_income = sample_report();
        no_income.income = Money(0);
        assert!(!beta_autonomy_threshold_met(&no_income));

        let mut invalid = sample_report();
        invalid.valid = false;
        assert!(!beta_autonomy_threshold_met(&invalid));
    }

    #[test]
    fn beta_autonomy_two_day_seed_smoke_is_deterministic_and_structured() {
        let report = run_beta_autonomy_seed(42, 2).expect("two-day beta seed should complete");
        assert_eq!(report.ticks, 2 * TICKS_PER_DAY);
        assert_eq!(report.checkpoints[3], report.ticks);
        assert_eq!(report.initial_sims, 10);
        assert_eq!(report.final_sims, 10);
        assert!(report.restore_equal && report.replay_equal && report.repeated_equal);
        assert_eq!(
            report.sims_with_action_effects,
            report
                .action_effects_by_sim
                .values()
                .filter(|count| **count > 0)
                .count()
        );
        assert_eq!(report.threshold_met, beta_autonomy_threshold_met(&report));
    }
}

#[cfg(test)]
mod workload_summary_tests {
    use super::*;

    fn report(seed: u64, passed: bool) -> BetaAutonomySeedReport {
        let mut report = BetaAutonomySeedReport {
            seed,
            days: BETA_AUTONOMY_DAYS,
            ticks: BETA_AUTONOMY_DAYS * TICKS_PER_DAY,
            checkpoints: [
                0,
                TICKS_PER_DAY,
                7 * TICKS_PER_DAY,
                BETA_AUTONOMY_DAYS * TICKS_PER_DAY,
            ],
            initial_sims: 10,
            final_sims: 10,
            autonomy_decisions: 10,
            action_effects_by_sim: (1..=9).map(|id| (SimId(id), 1)).collect(),
            sims_with_action_effects: 9,
            work_completions: 2,
            income: Money(500),
            completed_trips: 1,
            social_events: 3,
            aging_events: 1,
            daily_failures: 0,
            trace_failures: 0,
            stuck_sims: 0,
            invariant_violations: 0,
            restore_equal: true,
            replay_equal: true,
            repeated_equal: true,
            valid: true,
            threshold_met: passed,
        };
        report.threshold_met = passed;
        report
    }

    #[test]
    fn workload_summary_aggregates_and_requires_all_seeds() {
        let reports: Vec<_> = BETA_AUTONOMY_SEEDS
            .iter()
            .map(|seed| report(*seed, true))
            .collect();
        let summary = summarize_beta_workload(&reports);
        assert_eq!(summary.seeds_run, 5);
        assert_eq!(summary.seeds_passed, 5);
        assert!(summary.all_thresholds_met);
        assert!(beta_workload_passes(&summary));
        assert_eq!(summary.total_work_completions, 10);
        assert_eq!(summary.total_income, Money(2500));
        assert_eq!(summary.min_sims_with_action_effects, 9);
        assert_eq!(summary.total_invariant_violations, 0);

        let mut with_failure = reports.clone();
        with_failure[2].threshold_met = false;
        let failed = summarize_beta_workload(&with_failure);
        assert_eq!(failed.seeds_passed, 4);
        assert!(!failed.all_thresholds_met);
        assert!(!beta_workload_passes(&failed));

        let partial = summarize_beta_workload(&reports[..4]);
        assert!(!beta_workload_passes(&partial));
    }
}
