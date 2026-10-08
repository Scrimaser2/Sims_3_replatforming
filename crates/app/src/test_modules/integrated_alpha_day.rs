use crate::{
    run_integrated_alpha_day, IntegratedAlphaDayError, IntegratedAlphaDayManifest,
    INTEGRATED_ALPHA_DAY_SCHEMA_VERSION,
};

#[test]
fn integrated_alpha_day_rejects_unsupported_or_out_of_range_manifests() {
    let manifest = IntegratedAlphaDayManifest {
        schema_version: INTEGRATED_ALPHA_DAY_SCHEMA_VERSION + 1,
        ..IntegratedAlphaDayManifest::default()
    };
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
    assert!(report.event_evidence_equal);
    assert!(report.repeated_equal);
    assert!(report.valid);
    assert_eq!(report.daily_failures, 0);
    assert_eq!(report.trace_failures, 0);
    assert_eq!(report.invariant_violations, 0);
    assert_eq!(report.stuck_sims, 0);
    assert!(!report.stale_reservations);
    assert!(!report.leaked_transient_state);
    assert!(!report.owner_events.is_empty());
    assert!(report.owner_events.len() <= 64);
    assert_eq!(
        report.owner_event_count,
        report.owner_event_counts.values().copied().sum::<u64>()
    );
    assert_eq!(
        report.owner_events_truncated,
        report.owner_event_count > report.owner_events.len() as u64
    );
    assert!(report.owner_event_digest != 0);
    assert!(report
        .owner_events
        .iter()
        .all(|event| event.tick.0 <= report.ticks));
    for required_kind in [
        crate::integrated_alpha_day::IntegratedAlphaDayEventKind::ActionEffectApplied,
        crate::integrated_alpha_day::IntegratedAlphaDayEventKind::WorkCompleted,
        crate::integrated_alpha_day::IntegratedAlphaDayEventKind::IncomeSettled,
        crate::integrated_alpha_day::IntegratedAlphaDayEventKind::MultiLotTravelCompleted,
        crate::integrated_alpha_day::IntegratedAlphaDayEventKind::SocialOutcomeApplied,
        crate::integrated_alpha_day::IntegratedAlphaDayEventKind::AgingTransitionApplied,
    ] {
        assert!(report
            .owner_event_counts
            .get(&required_kind)
            .is_some_and(|count| *count > 0));
        assert!(report
            .owner_events
            .iter()
            .any(|event| event.kind == required_kind));
    }
}
