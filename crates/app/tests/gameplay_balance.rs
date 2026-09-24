use replatform_app::{
    run_gameplay_balance_characterization, GameplayBalanceDisposition, GameplayBalanceManifest,
    GAMEPLAY_BALANCE_SCHEMA_VERSION,
};

#[test]
fn gameplay_balance_report_is_versioned_bounded_and_observational() {
    let report = run_gameplay_balance_characterization(GameplayBalanceManifest::default())
        .expect("default balance characterization should run");

    assert_eq!(report.schema_version, GAMEPLAY_BALANCE_SCHEMA_VERSION);
    assert_eq!(report.source_task, "TASK-052");
    assert_eq!(report.fixture_id, "replatform-app-generational-balance-v1");
    assert_eq!(report.observations.len(), 4);
    assert!(report.equal_seed_repeatable);
    assert!(report.checkpoint_continuation_equal);
    assert!(report.setup_events_excluded);
    assert_eq!(report.starvation_metric, None);
    assert!(!report.failure_cause_breakdown_available);
    assert!(report.observations.iter().all(|observation| {
        observation.sim_year_denominator > 0
            && observation.events_per_sim_year_micros
                == (observation.event_count as u64 * 1_000_000) / observation.sim_year_denominator
            && observation.invariant_violations == 0
            && observation
                .household_size_distribution
                .iter()
                .map(|(_, count)| *count)
                .sum::<usize>()
                == observation.household_count
            && observation
                .household_size_distribution
                .last()
                .map(|(size, _)| *size)
                == Some(observation.max_household_size)
            && !observation.checkpoints.is_empty()
    }));
    assert_eq!(report.disposition, GameplayBalanceDisposition::Verified);
}

#[test]
fn gameplay_balance_manifest_rejects_non_adjacent_duplicate_seed() {
    let manifest = GameplayBalanceManifest {
        seeds: vec![42, 43, 42],
        ..GameplayBalanceManifest::default()
    };

    assert!(run_gameplay_balance_characterization(manifest).is_err());
}

#[test]
fn gameplay_balance_manifest_rejects_empty_horizon() {
    let manifest = GameplayBalanceManifest {
        horizons_years: Vec::new(),
        ..GameplayBalanceManifest::default()
    };

    assert!(run_gameplay_balance_characterization(manifest).is_err());
}
