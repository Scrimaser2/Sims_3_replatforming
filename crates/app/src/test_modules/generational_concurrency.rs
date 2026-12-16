use crate::{run_generational_concurrency_evidence, GenerationalConcurrencyReport, OverlapOutcome};
use replatform_persistence::WriterCoordinationPolicy;

fn evidence() -> GenerationalConcurrencyReport {
    run_generational_concurrency_evidence(42)
        .expect("generational concurrency evidence should complete")
}

#[test]
fn generational_concurrency_report_is_versioned_and_keeps_serialized_writer_policy() {
    let report = evidence();

    assert_eq!(report.schema_version, "generational-concurrency-v1");
    assert_eq!(report.source_task, "TASK-050");
    assert_eq!(
        report.fixture_id,
        "replatform-app-generational-concurrency-v1"
    );
    assert_eq!(
        report.writer_policy.writer_coordination,
        WriterCoordinationPolicy::SerializedCallerOnly
    );
    assert_eq!(report.environment, "unix-local-filesystem");
}

#[test]
fn generational_concurrency_report_covers_repair_and_preserves_generations() {
    let report = evidence();

    assert!(report.sequential_duplicate_commits);
    assert!(report.sequential_conflicting_commit);
    assert!(report.stale_temp_rejected);
    assert!(report.explicit_repair_succeeded);
    assert!(report.current_generation_valid);
    assert!(report.previous_generation_valid);
    assert!(!report.temp_present);
}

#[test]
fn generational_concurrency_overlap_is_bounded_and_never_claims_unexpected_success() {
    let report = evidence();

    assert!(matches!(
        report.overlap_outcome,
        OverlapOutcome::TypedUnsupported | OverlapOutcome::BothCommitted
    ));
    // Whichever bounded outcome occurred, a readable generation must remain
    // and no temp file may be left blocking.
    assert!(report.overlap_current_generation_valid);
    assert!(!report.overlap_temp_present);
}
