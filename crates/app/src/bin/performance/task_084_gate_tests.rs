use super::*;

#[test]
fn manifest_locks_population_horizon_workload_and_measurement_limits() {
    assert_eq!(TASK_084_VERSION, 1);
    assert_eq!(TASK_084_ACTIVE + TASK_084_NEAR + TASK_084_BACKGROUND, 100);
    assert_eq!(TASK_084_DAYS, 365);

    let manifest = task_084_manifest_line(42);
    for field in [
        "profile=100-sim-year-fast-forward-v1",
        "seed=42",
        "sims=100",
        "active=16",
        "near_background=16",
        "background=68",
        "days=365",
        "checkpoint_day=182",
        "systems=autonomous_policy,autonomous_career,activity,work,population",
        "queue_peak=unavailable",
        "peak_memory=unavailable",
        "full_fixed_tick_execution=unsupported",
        "runtime_production=unverified",
    ] {
        assert!(manifest.contains(field), "manifest missing {field}");
    }
    assert!(manifest.contains(&format!("horizon_ticks={}", 365 * TICKS_PER_DAY)));
}

#[test]
fn task_084_cli_accepts_seed_and_assert_only_for_opt_in_profile() {
    assert_eq!(
        parse_task_084_args(&["--task-084-local".to_owned()]).unwrap(),
        Some((DEFAULT_SEED, false))
    );
    assert_eq!(
        parse_task_084_args(&[
            "--task-084-local".to_owned(),
            "--seed".to_owned(),
            "7".to_owned(),
            "--assert".to_owned(),
        ])
        .unwrap(),
        Some((7, true))
    );
    assert!(parse_task_084_args(&["--task-084-local".to_owned(), "--seed".to_owned()]).is_err());
    assert!(parse_task_084_args(&["--task-084-local".to_owned(), "--unknown".to_owned()]).is_err());
    assert_eq!(parse_task_084_args(&["--assert".to_owned()]).unwrap(), None);
}

#[test]
fn task_084_assertion_gate_rejects_each_failed_acceptance_dimension() {
    assert!(task_084_gate_passes(true, true, true, true, 0));
    for failed in [
        (false, true, true, true, 0),
        (true, false, true, true, 0),
        (true, true, false, true, 0),
        (true, true, true, false, 0),
        (true, true, true, true, 1),
    ] {
        assert!(!task_084_gate_passes(
            failed.0, failed.1, failed.2, failed.3, failed.4
        ));
    }
}

#[test]
fn task_084_equal_seed_and_checkpoint_continuation_pass_assert_gate() {
    run_task_084(42, true).expect("determinism, restore continuation and invariant gate");
}

#[test]
fn task_084_historical_summary_does_not_increase_active_work() {
    let baseline = super::super::scenario(
        TASK_084_ACTIVE,
        TASK_084_NEAR,
        TASK_084_BACKGROUND,
        0,
        1,
        DEFAULT_SEED,
        super::super::DEFAULT_SAMPLE_TICKS,
    );
    let expanded = super::super::scenario(
        TASK_084_ACTIVE,
        TASK_084_NEAR,
        TASK_084_BACKGROUND,
        1_000_000,
        1,
        DEFAULT_SEED,
        super::super::DEFAULT_SAMPLE_TICKS,
    );
    assert_eq!(baseline.counters, expanded.counters);
    assert_eq!(
        baseline.active_entities_visited,
        expanded.active_entities_visited
    );
    assert_eq!(baseline.invariant_violations, 0);
    assert_eq!(expanded.invariant_violations, 0);
}
