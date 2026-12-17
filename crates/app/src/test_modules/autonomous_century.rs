use replatform_simulation::{AutonomousPolicyStage, SimulationContext, SimulationSeed};

use crate::autonomous_century::{
    run_autonomous_century_scenario, AutonomousCenturyEventKind, AutonomousCenturyManifest,
    AUTONOMOUS_CENTURY_MAX_SIMS,
};

#[test]
fn century_fixture_is_deterministic_and_proves_policy_provenance() {
    let report = run_autonomous_century_scenario(AutonomousCenturyManifest::default())
        .expect("century fixture should complete");

    assert_eq!(report.manifest.sims, AUTONOMOUS_CENTURY_MAX_SIMS);
    assert_eq!(report.final_tick, report.target_tick);
    assert!(report.career_assignments > 0);
    assert!(report.relationship_transitions > 0);
    assert!(report.births_applied > 0);
    assert!(report
        .provenance
        .iter()
        .any(|event| { event.kind == AutonomousCenturyEventKind::Career && event.owner_applied }));
    assert!(report.provenance.iter().any(|event| {
        event.kind == AutonomousCenturyEventKind::Relationship && event.owner_applied
    }));
    assert!(report
        .provenance
        .iter()
        .any(|event| { event.kind == AutonomousCenturyEventKind::Birth && event.owner_applied }));
    assert!(report.repeated_equal);
    assert!(report.continuation_equal);
    assert_eq!(report.invariant_violations, 0);
    // TASK-104 residual 5: the failed ledger used to grow by one per
    // checkpoint because the birth policy kept requesting births beyond
    // `max_active_sims`. The policy now pre-checks the canonical guards, so
    // no terminal failure should be recorded in this fixture.
    assert!(
        report.failed_event_codes.is_empty(),
        "unexpected terminal population failures: {:?}",
        report.failed_event_codes
    );
}

#[test]
fn century_manifest_rejects_non_bounded_population() {
    let manifest = AutonomousCenturyManifest {
        sims: AUTONOMOUS_CENTURY_MAX_SIMS - 1,
        ..AutonomousCenturyManifest::default()
    };

    assert!(run_autonomous_century_scenario(manifest).is_err());
}

#[test]
fn century_continuation_uses_equal_manifest_half() {
    let mut manifest = AutonomousCenturyManifest {
        years: 2,
        checkpoint_count: 2,
        ..AutonomousCenturyManifest::default()
    };

    let report = run_autonomous_century_scenario(manifest)
        .expect("even two-year century boundary fixture should complete");

    assert_eq!(report.final_tick, report.target_tick);
    assert!(report.save_bytes > 0);
    assert!(report.peak_save_bytes >= report.save_bytes);
    assert!(report.continuation_equal);

    manifest.years = 3;
    assert!(run_autonomous_century_scenario(manifest).is_err());
    manifest.years = 1;
    assert!(run_autonomous_century_scenario(manifest).is_err());
}

#[test]
fn default_policy_context_keeps_autonomous_stages_disabled() {
    let context = SimulationContext::new(SimulationSeed(42));

    assert!(context.autonomous_policy.enabled_stages.is_empty());
    assert!(!context
        .autonomous_policy
        .enabled_stages
        .contains(&AutonomousPolicyStage::Career));
    assert!(!context
        .autonomous_policy
        .enabled_stages
        .contains(&AutonomousPolicyStage::Relationship));
    assert!(!context
        .autonomous_policy
        .enabled_stages
        .contains(&AutonomousPolicyStage::Birth));
}
