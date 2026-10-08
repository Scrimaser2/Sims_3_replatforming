use super::*;

#[test]
fn manifest_locks_population_horizon_workload_and_measurement_limits() {
    assert_eq!(TASK_084_VERSION, 3);
    assert_eq!(TASK_084_ACTIVE + TASK_084_NEAR + TASK_084_BACKGROUND, 100);
    assert_eq!(TASK_084_DAYS, 365);

    let manifest = task_084_manifest_line(42);
    for field in [
        "profile=100-sim-year-fast-forward-v3",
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
        "growth_boundary=compacted_persistence_v1",
        "historical_summary_counts=0,1000000",
        "min_activity_entity_lookups=32 unit=entity_lookups",
        "min_trace_events_emitted=100 unit=events",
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
fn manifest_threshold_values_are_the_values_used_by_profile_predicate() {
    assert_eq!(
        TASK_084_MIN_ACTIVITY_LOOKUPS,
        TASK_084_ACTIVE + TASK_084_NEAR
    );
    assert_eq!(TASK_084_MIN_TRACE_EVENTS, TASK_084_SIMS);
    let mut counters = WorkCounters::default();
    assert!(!task_084_resource_thresholds_met(&counters));
    counters.activity_entity_lookups = TASK_084_MIN_ACTIVITY_LOOKUPS;
    assert!(!task_084_resource_thresholds_met(&counters));
    counters.trace_events_emitted = TASK_084_MIN_TRACE_EVENTS;
    assert!(task_084_resource_thresholds_met(&counters));
    counters.trace_events_emitted -= 1;
    assert!(!task_084_resource_thresholds_met(&counters));
}

#[test]
fn task_084_semantic_comparison_rejects_report_only_and_counter_only_changes() {
    let baseline = Task084Result {
        final_save: vec![1, 2, 3],
        checkpoint_save_bytes: 10,
        counters: WorkCounters::default(),
        invariant_violations: 0,
        final_sims: 100,
        final_tick: 365 * TICKS_PER_DAY,
        work_schedules: 100,
        work_terminal: 100,
        work_effects: 0,
        elapsed_micros: 100,
    };
    let mut report_only_change = baseline.clone();
    report_only_change.work_effects += 1;
    assert_eq!(baseline.final_save, report_only_change.final_save);
    assert!(!task_084_semantic_results_equal(
        &baseline,
        &report_only_change
    ));

    let mut counter_only_change = baseline.clone();
    counter_only_change.counters.activity_entity_lookups += 1;
    assert_eq!(baseline.final_save, counter_only_change.final_save);
    assert!(!task_084_semantic_results_equal(
        &baseline,
        &counter_only_change
    ));

    // Nondeterministic and checkpoint-branch-only measurements are excluded.
    let mut measurement_only_change = baseline.clone();
    measurement_only_change.elapsed_micros += 1;
    measurement_only_change.checkpoint_save_bytes += 1;
    assert!(task_084_semantic_results_equal(
        &baseline,
        &measurement_only_change
    ));
}

#[test]
fn task_084_equal_seed_and_checkpoint_continuation_pass_assert_gate() {
    run_task_084(42, true).expect("determinism, restore continuation and invariant gate");
}
