#![forbid(unsafe_code)]

use replatform_simulation::{
    advance_action_queues, advance_activity_system, advance_work_system, assign_career, demo_world,
    register_work_definition, schedule_background_event, schedule_work, validate_work_state,
    ActivityLevel, ActivityState, CareerId, GameTime, SimId, SimulationContext, SimulationPhase,
    SimulationSeed, SimulationTrace, Tick, WorkCounters, WorkDefinition, WorkSchedule, WorkStatus,
    WorkUnitId, TICKS_PER_DAY,
};
use std::time::Instant;

#[path = "performance/task_084_gate.rs"]
mod task_084_gate;

const SCENARIO_VERSION: u8 = 6;
const DEFAULT_ACTIVE: u64 = 16;
const DEFAULT_NEAR_BACKGROUND: u64 = 16;
const DEFAULT_BACKGROUND: u64 = 64;
const DEFAULT_SAMPLE_TICKS: u64 = 20;
const DEFAULT_YEARS: u64 = 10;
const DEFAULT_SEED: u64 = 42;
const DEFAULT_PROFILE: &str = "local-characterization-v1";
const DEFAULT_SOURCE_TASK: &str = "TASK-046";
const GENERATIONAL_PROFILE: &str = "generational-local-characterization-v1";
const GENERATIONAL_SOURCE_TASK: &str = "TASK-048";
const GENERATIONAL_ACTIVE: u64 = 16;
const GENERATIONAL_NEAR_BACKGROUND: u64 = 16;
const GENERATIONAL_BACKGROUND: u64 = 468;
const GENERATIONAL_YEARS: u64 = 100;
const HISTORICAL_MATRIX: [u64; 5] = [0, 1_000, 10_000, 100_000, 1_000_000];
const UNAVAILABLE_COUNTERS: [&str; 9] = [
    "queue_insert_remove_peak",
    "retries",
    "goap_search_expansions",
    "route_astar_expansions",
    "replans_conflicts",
    "residency_evictions",
    "significant_events_save_bytes",
    "peak_memory_wall_clock",
    "production_historical_no_tick",
];
const HISTORICAL_MODE: &str = "synthetic_summary";
const ASSERT_PROFILE: &str = "local-characterization-v1";
const ASSERT_MAX_CASE_ELAPSED_MICROS: u128 = 30_000_000;

#[derive(Clone, Copy, Debug)]
struct Config {
    active: u64,
    near_background: u64,
    background: u64,
    years: u64,
    sample_ticks: u64,
    seed: u64,
    assert_invariants: bool,
    profile: &'static str,
    source_task: &'static str,
}

#[derive(Clone, Debug)]
struct HistoricalSummary {
    entities: u64,
}

#[derive(Clone, Debug)]
struct CaseReport {
    historical: u64,
    ticks: u64,
    counters: WorkCounters,
    active_entities_visited: u64,
    work_schedules: u64,
    work_due_entries: u64,
    work_terminal: u64,
    work_effects: u64,
    work_schedule_rejections: u64,
    invariant_violations: u64,
    elapsed_micros: u128,
    unavailable_counters: &'static [&'static str],
}

fn parse_config() -> Result<Config, String> {
    let mut config = Config {
        active: DEFAULT_ACTIVE,
        near_background: DEFAULT_NEAR_BACKGROUND,
        background: DEFAULT_BACKGROUND,
        years: DEFAULT_YEARS,
        sample_ticks: DEFAULT_SAMPLE_TICKS,
        seed: DEFAULT_SEED,
        assert_invariants: false,
        profile: DEFAULT_PROFILE,
        source_task: DEFAULT_SOURCE_TASK,
    };
    let mut args = std::env::args().skip(1);
    while let Some(argument) = args.next() {
        match argument.as_str() {
            "--active" => {
                ensure_profile_override_allowed(config.profile, "--active")?;
                config.active = parse_u64(&mut args, "--active")?;
            }
            "--near-background" => {
                ensure_profile_override_allowed(config.profile, "--near-background")?;
                config.near_background = parse_u64(&mut args, "--near-background")?
            }
            "--background" => {
                ensure_profile_override_allowed(config.profile, "--background")?;
                config.background = parse_u64(&mut args, "--background")?;
            }
            "--years" => {
                ensure_profile_override_allowed(config.profile, "--years")?;
                config.years = parse_u64(&mut args, "--years")?;
            }
            "--ticks" => {
                ensure_profile_override_allowed(config.profile, "--ticks")?;
                config.sample_ticks = parse_u64(&mut args, "--ticks")?;
            }
            "--seed" => {
                ensure_profile_override_allowed(config.profile, "--seed")?;
                config.seed = parse_u64(&mut args, "--seed")?;
            }
            "--generational-local" => {
                config.active = GENERATIONAL_ACTIVE;
                config.near_background = GENERATIONAL_NEAR_BACKGROUND;
                config.background = GENERATIONAL_BACKGROUND;
                config.years = GENERATIONAL_YEARS;
                config.profile = GENERATIONAL_PROFILE;
                config.source_task = GENERATIONAL_SOURCE_TASK;
            }
            "--assert" => config.assert_invariants = true,
            "--help" => {
                println!(
                    "Usage: replatform-performance [--generational-local] [--active N] [--near-background N] [--background N] [--years N] [--ticks N] [--seed N] [--assert]"
                );
                std::process::exit(0);
            }
            unknown => return Err(format!("unknown argument: {unknown}")),
        }
    }
    if config.active == 0 {
        return Err("--active must be positive".to_owned());
    }
    if config.sample_ticks == 0 {
        return Err("--ticks must be positive".to_owned());
    }
    Ok(config)
}

fn ensure_profile_override_allowed(profile: &str, flag: &str) -> Result<(), String> {
    if profile == GENERATIONAL_PROFILE {
        Err(format!(
            "{flag} cannot override the locked {GENERATIONAL_PROFILE} profile"
        ))
    } else {
        Ok(())
    }
}

fn semantic_reports_equal(first: &[CaseReport], second: &[CaseReport]) -> bool {
    first.len() == second.len()
        && first.iter().zip(second).all(|(left, right)| {
            left.historical == right.historical
                && left.ticks == right.ticks
                && left.counters == right.counters
                && left.active_entities_visited == right.active_entities_visited
                && left.work_schedules == right.work_schedules
                && left.work_due_entries == right.work_due_entries
                && left.work_terminal == right.work_terminal
                && left.work_effects == right.work_effects
                && left.work_schedule_rejections == right.work_schedule_rejections
                && left.invariant_violations == right.invariant_violations
                && left.unavailable_counters == right.unavailable_counters
        })
}

fn parse_u64(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<u64, String> {
    let value = args
        .next()
        .ok_or_else(|| format!("{flag} requires a value"))?;
    value
        .parse()
        .map_err(|_| format!("{flag} requires an unsigned integer"))
}

fn threshold_violations(reports: &[CaseReport]) -> usize {
    reports
        .iter()
        .filter(|report| report.elapsed_micros > ASSERT_MAX_CASE_ELAPSED_MICROS)
        .count()
}

fn total_threshold_violations(
    primary_reports: &[CaseReport],
    repeated_reports: &[CaseReport],
) -> usize {
    threshold_violations(primary_reports) + threshold_violations(repeated_reports)
}

fn scenario(
    active: u64,
    near_background: u64,
    background: u64,
    historical: u64,
    years: u64,
    seed: u64,
    sample_ticks: u64,
) -> CaseReport {
    let started_at = Instant::now();
    let mut world = demo_world();
    let template = world.sims[0].clone();
    world.sims.clear();
    let mut context = SimulationContext::new(SimulationSeed(seed));
    let mut trace = SimulationTrace::default();
    let mut next_id = 1;
    let mut next_schedule_id = 1;
    let mut work_schedule_rejections: u64 = 0;

    let _ = register_work_definition(
        &mut context,
        WorkDefinition {
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
        },
    );

    let mut add_group = |count: u64, level: ActivityLevel, due: bool| {
        for _ in 0..count {
            let sim_id = SimId(next_id);
            next_id = next_id.saturating_add(1);
            let mut sim = template.clone();
            sim.id = sim_id;
            world.sims.push(sim);
            context.activities.insert(
                sim_id,
                ActivityState {
                    level,
                    next_due_tick: due.then_some(Tick(0)),
                },
            );
            if due {
                context
                    .due_activities
                    .entry(Tick(0))
                    .or_default()
                    .insert(sim_id);
            }
            if level == ActivityLevel::Background {
                schedule_background_event(&world, &mut context, sim_id, Tick(0));
            }
            let _ = assign_career(&world, &mut context, sim_id, CareerId(1));
            let schedule = WorkSchedule::new(
                replatform_simulation::ScheduleId(next_schedule_id),
                sim_id,
                CareerId(1),
                WorkUnitId(1),
                Tick(0),
                Tick(1),
            );
            next_schedule_id = next_schedule_id.saturating_add(1);
            if schedule_work(&world, &mut context, schedule).is_err() {
                work_schedule_rejections = work_schedule_rejections.saturating_add(1);
            }
        }
    };
    add_group(active, ActivityLevel::Active, true);
    add_group(near_background, ActivityLevel::NearBackground, true);
    add_group(background, ActivityLevel::Background, false);
    context.population.policy.known_lots = None;
    let historical_summary = HistoricalSummary {
        entities: historical,
    };

    let scheduler = replatform_simulation::Scheduler::default()
        .with_phase_system(
            SimulationPhase::Autonomy,
            replatform_simulation::advance_autonomous_policy_system,
        )
        .with_phase_system(
            SimulationPhase::Autonomy,
            replatform_simulation::advance_autonomous_career_system,
        )
        .with_phase_system(SimulationPhase::Background, advance_activity_system)
        .with_phase_system(SimulationPhase::Background, advance_work_system)
        .with_phase_system(
            SimulationPhase::Background,
            replatform_simulation::advance_population_system,
        )
        .with_phase_system(SimulationPhase::Actions, advance_action_queues);
    for _ in 0..sample_ticks {
        scheduler.step(&mut world, &mut context, &mut trace);
    }
    let year_ticks = years.saturating_mul(365).saturating_mul(TICKS_PER_DAY);
    let target_tick = Tick(year_ticks.max(world.time.tick.0));
    let _ = scheduler.advance_to(
        &mut world,
        &mut context,
        &mut trace,
        GameTime::new(target_tick),
    );

    let counters = trace.work_counters().clone();
    let work_schedules = context.work_schedules.len() as u64;
    let work_due_entries = context
        .due_work
        .values()
        .map(|schedule_ids| schedule_ids.len() as u64)
        .sum();
    let work_terminal = context
        .work_schedules
        .values()
        .filter(|schedule| !matches!(schedule.status, WorkStatus::Scheduled | WorkStatus::Running))
        .count() as u64;
    let work_effects = context.work_effects.len() as u64;
    let invariant_violations = u64::from(counters.historical_entities_visited > 0)
        + u64::from(validate_work_state(&world, &context).is_err());
    CaseReport {
        historical: historical_summary.entities,
        ticks: sample_ticks,
        active_entities_visited: counters.active_entities_visited,
        work_schedules,
        work_due_entries,
        work_terminal,
        work_effects,
        work_schedule_rejections,
        counters,
        invariant_violations,
        // Round up from nanoseconds so a valid sub-microsecond measurement is
        // represented as one microsecond instead of being truncated to zero.
        elapsed_micros: started_at.elapsed().as_nanos().saturating_add(999) / 1_000,
        unavailable_counters: &UNAVAILABLE_COUNTERS,
    }
}

fn main() {
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    match task_084_gate::run_if_requested(&arguments) {
        Ok(true) => return,
        Ok(false) => {}
        Err(error) => {
            eprintln!("TASK-084 configuration or gate failed: {error}");
            std::process::exit(1);
        }
    }
    let config = match parse_config() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("configuration error: {error}");
            std::process::exit(2);
        }
    };
    println!(
        "scenario_version={} source_task={} profile={} historical_mode={} measurement_mode=host_wall_clock production_sla=unverified assert_profile={} max_case_elapsed_micros={} resource_thresholds=unavailable repeat_mode={} seed={} years={} active={} near_background={} background={} sample_ticks={}",
        SCENARIO_VERSION,
        config.source_task,
        config.profile,
        HISTORICAL_MODE,
        ASSERT_PROFILE,
        ASSERT_MAX_CASE_ELAPSED_MICROS,
        if config.profile == GENERATIONAL_PROFILE {
            "equal-seed-semantic"
        } else {
            "not-run"
        },
        config.seed,
        config.years,
        config.active,
        config.near_background,
        config.background,
        config.sample_ticks
    );
    println!(
        "historical\tticks\tactive_visits\tnear_visits\tbackground_visits\thistorical_visits\tactivity_lookups\tphase_runs\ttrace_events\tqueue_events\tfailures\twork_schedules\twork_due_entries\twork_terminal\twork_effects\twork_schedule_rejections\tinvariant_violations\telapsed_micros\tunavailable"
    );

    let mut reports = Vec::with_capacity(HISTORICAL_MATRIX.len());
    for historical in HISTORICAL_MATRIX {
        let report = scenario(
            config.active,
            config.near_background,
            config.background,
            historical,
            config.years,
            config.seed,
            config.sample_ticks,
        );
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            report.historical,
            report.ticks,
            report.active_entities_visited,
            report.counters.near_background_entities_visited,
            report.counters.background_entities_visited,
            report.counters.historical_entities_visited,
            report.counters.activity_entity_lookups,
            report.counters.scheduler_phase_runs,
            report.counters.trace_events_emitted,
            report.counters.queue_events,
            report.counters.failures,
            report.work_schedules,
            report.work_due_entries,
            report.work_terminal,
            report.work_effects,
            report.work_schedule_rejections,
            report.invariant_violations,
            report.elapsed_micros,
            report.unavailable_counters.join(","),
        );
        reports.push(report);
    }

    let (repeat_equal, repeated_threshold_violations) = if config.profile == GENERATIONAL_PROFILE {
        let repeated_reports = HISTORICAL_MATRIX
            .iter()
            .map(|historical| {
                scenario(
                    config.active,
                    config.near_background,
                    config.background,
                    *historical,
                    config.years,
                    config.seed,
                    config.sample_ticks,
                )
            })
            .collect::<Vec<_>>();
        (
            semantic_reports_equal(&reports, &repeated_reports),
            total_threshold_violations(&[], &repeated_reports),
        )
    } else {
        (true, 0)
    };

    let baseline = reports[0].active_entities_visited;
    let active_work_growth = reports
        .iter()
        .any(|report| report.active_entities_visited != baseline);
    let total_violations = reports
        .iter()
        .map(|report| report.invariant_violations)
        .sum::<u64>()
        + u64::from(active_work_growth)
        + u64::from(config.profile == GENERATIONAL_PROFILE && !repeat_equal);
    let threshold_violations = threshold_violations(&reports) + repeated_threshold_violations;
    println!("Invariant violations: {total_violations}");
    println!("Threshold violations: {threshold_violations}");
    println!("Repeat threshold violations: {repeated_threshold_violations}");
    println!(
        "Equal-seed semantic repeat: {}",
        if config.profile == GENERATIONAL_PROFILE {
            repeat_equal.to_string()
        } else {
            "not-run".to_owned()
        }
    );
    if config.assert_invariants && (total_violations > 0 || threshold_violations > 0) {
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_performance_scenarios_have_equal_reports() {
        let first = scenario(2, 1, 1, 3, 1, 42, 2);
        let second = scenario(2, 1, 1, 3, 1, 42, 2);

        assert_eq!(first.counters, second.counters);
        assert_eq!(
            first.active_entities_visited,
            second.active_entities_visited
        );
        assert_eq!(first.invariant_violations, second.invariant_violations);
    }

    #[test]
    fn generational_profile_repeat_compares_semantics_not_wall_clock() {
        let first = vec![
            scenario(
                GENERATIONAL_ACTIVE,
                GENERATIONAL_NEAR_BACKGROUND,
                GENERATIONAL_BACKGROUND,
                0,
                GENERATIONAL_YEARS,
                42,
                DEFAULT_SAMPLE_TICKS,
            ),
            scenario(
                GENERATIONAL_ACTIVE,
                GENERATIONAL_NEAR_BACKGROUND,
                GENERATIONAL_BACKGROUND,
                1_000_000,
                GENERATIONAL_YEARS,
                42,
                DEFAULT_SAMPLE_TICKS,
            ),
        ];
        let mut second = first.clone();
        second[0].elapsed_micros = second[0].elapsed_micros.saturating_add(1);

        assert!(semantic_reports_equal(&first, &second));
        assert_eq!(first[0].counters.historical_entities_visited, 0);
        assert_eq!(first[1].counters.historical_entities_visited, 0);
        assert!(first.iter().all(|report| report.invariant_violations == 0));
    }

    #[test]
    fn generational_profile_rejects_workload_and_seed_overrides() {
        for flag in [
            "--active",
            "--near-background",
            "--background",
            "--years",
            "--ticks",
            "--seed",
        ] {
            assert!(ensure_profile_override_allowed(GENERATIONAL_PROFILE, flag).is_err());
            assert!(ensure_profile_override_allowed(DEFAULT_PROFILE, flag).is_ok());
        }
    }

    #[test]
    fn threshold_gate_includes_repeated_reports() {
        let mut repeated = scenario(2, 1, 1, 0, 1, 42, 1);
        repeated.elapsed_micros = ASSERT_MAX_CASE_ELAPSED_MICROS + 1;

        assert_eq!(total_threshold_violations(&[], &[repeated]), 1);
    }

    #[test]
    fn historical_summary_does_not_enter_runtime_visit_counters() {
        let baseline = scenario(2, 1, 1, 0, 1, 42, 1);
        let historical = scenario(2, 1, 1, 1_000_000, 1, 42, 1);

        assert_eq!(baseline.counters.historical_entities_visited, 0);
        assert_eq!(historical.counters.historical_entities_visited, 0);
        assert_eq!(historical.invariant_violations, 0);
        assert_eq!(
            historical.active_entities_visited,
            baseline.active_entities_visited
        );
    }

    #[test]
    fn populated_work_scenario_reports_terminal_cleanup_and_effects() {
        let report = scenario(2, 1, 1, 0, 1, 42, 2);

        assert_eq!(report.work_schedules, 4);
        assert_eq!(report.work_due_entries, 0);
        assert_eq!(report.work_terminal, 4);
        assert_eq!(report.work_effects, 8);
        assert_eq!(report.work_schedule_rejections, 0);
        assert_eq!(report.invariant_violations, 0);
    }

    #[test]
    fn populated_work_scenario_rejects_only_over_capacity_schedules() {
        let report = scenario(4_096, 1, 0, 0, 0, 42, 1);

        assert_eq!(report.work_schedules, 4_096);
        assert_eq!(report.work_schedule_rejections, 1);
        assert_eq!(report.invariant_violations, 0);
    }

    #[test]
    fn report_separates_host_measurement_from_unavailable_production_counters() {
        let report = scenario(2, 1, 1, 0, 1, 42, 1);

        assert!(report.elapsed_micros > 0);
        assert!(report
            .unavailable_counters
            .contains(&"peak_memory_wall_clock"));
        assert!(report
            .unavailable_counters
            .contains(&"production_historical_no_tick"));
        assert_eq!(report.invariant_violations, 0);
    }

    #[test]
    fn assert_threshold_gate_rejects_only_cases_over_declared_budget() {
        let mut within_budget = scenario(2, 1, 1, 0, 1, 42, 1);
        within_budget.elapsed_micros = ASSERT_MAX_CASE_ELAPSED_MICROS;
        assert_eq!(threshold_violations(&[within_budget]), 0);

        let mut over_budget = scenario(2, 1, 1, 0, 1, 42, 1);
        over_budget.elapsed_micros = ASSERT_MAX_CASE_ELAPSED_MICROS + 1;
        assert_eq!(threshold_violations(&[over_budget]), 1);
    }
}
