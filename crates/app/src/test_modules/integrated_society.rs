use super::integrated_society::{
    run_autonomous_society_characterization, AutonomousSocietyBottleneck,
    AutonomousSocietyDisposition, AutonomousSocietyEdgeStatus, AutonomousSocietyManifest,
    AUTONOMOUS_SOCIETY_SCHEMA_VERSION,
};

#[test]
fn integrated_society_report_is_bounded_and_continuation_deterministic() {
    let report = run_autonomous_society_characterization(Default::default()).unwrap();
    assert_eq!(report.schema_version, AUTONOMOUS_SOCIETY_SCHEMA_VERSION);
    assert_eq!(report.seeds, 2);
    assert_eq!(report.steps, 32);
    assert!(report.setup_events_excluded);
    assert!(report.no_authored_future_events);
    assert!(report.repeated_equal);
    assert!(report.checkpoint_continuation_equal);
    assert!(report.compact_continuation_equal);
    assert_eq!(report.invariant_violations, 0);
    assert_eq!(report.births_applied, 8);
    assert_eq!(report.household_transitions, 4);
    assert_eq!(report.next_generation_participants, 8);
    assert_eq!(report.natural_deaths, 4);
    assert_eq!(report.estate_outcomes, 4);
    assert_eq!(report.bottleneck, AutonomousSocietyBottleneck::None);
    assert_eq!(report.disposition, AutonomousSocietyDisposition::Verified);
    assert_eq!(
        report.household_status,
        AutonomousSocietyEdgeStatus::Verified
    );
    assert_eq!(report.birth_status, AutonomousSocietyEdgeStatus::Verified);
    assert_eq!(
        report.next_generation_status,
        AutonomousSocietyEdgeStatus::Verified
    );
    assert_eq!(
        report.mortality_status,
        AutonomousSocietyEdgeStatus::Verified
    );
    assert!(report.provenance <= 4_096);
    assert_eq!(report.provenance_overflow, 0);
}

#[test]
fn integrated_society_manifest_rejects_unbounded_or_duplicate_inputs() {
    let invalid_schema = AutonomousSocietyManifest {
        schema_version: AUTONOMOUS_SOCIETY_SCHEMA_VERSION + 1,
        ..Default::default()
    };
    assert!(run_autonomous_society_characterization(invalid_schema).is_err());

    let duplicate_seed = AutonomousSocietyManifest {
        seeds: vec![42, 42],
        ..Default::default()
    };
    assert!(run_autonomous_society_characterization(duplicate_seed).is_err());

    let invalid_checkpoint = AutonomousSocietyManifest {
        checkpoints: vec![0],
        ..Default::default()
    };
    assert!(run_autonomous_society_characterization(invalid_checkpoint).is_err());

    let terminal_checkpoint = AutonomousSocietyManifest {
        checkpoints: vec![32],
        ..Default::default()
    };
    assert!(run_autonomous_society_characterization(terminal_checkpoint).is_err());

    let ignored_checkpoint = AutonomousSocietyManifest {
        checkpoints: vec![8, 16],
        ..Default::default()
    };
    assert!(run_autonomous_society_characterization(ignored_checkpoint).is_err());
}

#[test]
fn integrated_society_report_keeps_per_seed_and_completion_provenance() {
    let report = run_autonomous_society_characterization(Default::default()).unwrap();

    assert_eq!(report.per_seed.len(), 2);
    assert!(report.per_seed.iter().all(|seed| {
        seed.repeated_equal && seed.checkpoint_continuation_equal && seed.compact_continuation_equal
    }));
    assert!(report.per_seed.iter().all(|seed| {
        seed.relationship_transitions >= 2
            && seed.household_transitions >= 2
            && seed.births_applied >= 2
            && seed.next_generation_participants >= 2
            && seed.natural_deaths >= 2
    }));
    assert_eq!(
        report
            .provenance_events
            .iter()
            .filter(|event| event.kind == "relationship")
            .count(),
        report.local_interactions
    );
    assert!(report
        .provenance_events
        .iter()
        .all(|event| !event.setup && !event.subjects.is_empty()));
    assert!(report.provenance_events.iter().all(|event| {
        !matches!(event.kind, "relationship" | "birth" | "death" | "household")
            || event.event_id.is_some()
    }));
}
