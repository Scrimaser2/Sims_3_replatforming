use crate::{
    run_integrated_alpha_day, IntegratedAlphaDayError, IntegratedAlphaDayManifest,
    INTEGRATED_ALPHA_DAY_SCHEMA_VERSION,
};

#[test]
fn integrated_alpha_day_rejects_unsupported_or_out_of_range_manifests() {
    let mut manifest = IntegratedAlphaDayManifest::default();
    manifest.schema_version = INTEGRATED_ALPHA_DAY_SCHEMA_VERSION + 1;
    assert_eq!(
        run_integrated_alpha_day(manifest),
        Err(IntegratedAlphaDayError::InvalidManifest)
    );

    for household_count in [0, 1, 5] {
        let manifest = IntegratedAlphaDayManifest {
            household_count,
            ..IntegratedAlphaDayManifest::default()
        };
        assert_eq!(
            run_integrated_alpha_day(manifest),
            Err(IntegratedAlphaDayError::InvalidManifest)
        );
    }
}

#[test]
fn integrated_alpha_day_applies_required_events_and_restores_midday_deterministically() {
    let report = run_integrated_alpha_day(IntegratedAlphaDayManifest::default())
        .expect("the integrated alpha day should complete with all required events");

    assert_eq!(report.schema_version, INTEGRATED_ALPHA_DAY_SCHEMA_VERSION);
    assert_eq!(report.initial_sims, 10);
    assert_eq!(report.final_sims, 10);
    assert_eq!(report.ticks, replatform_simulation::TICKS_PER_DAY);
    assert!(report.autonomy_decisions > 0);
    assert!(report.work_completions > 0);
    assert!(report.income.0 > 0);
    assert_eq!(report.completed_trips, 1);
    assert_eq!(report.social_events, 1);
    assert_eq!(report.aging_events, 1);
    assert!(report.restore_equal);
    assert!(report.replay_equal);
    assert!(report.repeated_equal);
    assert!(report.valid);
    assert_eq!(report.stuck_sims, 0);
    assert!(!report.stale_reservations);
    assert!(!report.leaked_transient_state);
}
