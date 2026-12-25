use crate::society_activation::{run_society_activation, short_test_manifest};

#[test]
fn society_activation_drop_background_event_negative_control_is_detected() {
    let mut manifest = short_test_manifest(100_000);
    manifest.negative_control = crate::society_activation::SocietyFault::DropBackgroundEvent;
    let report = run_society_activation(&manifest).expect("society activation run");
    let negative = report
        .negative_control
        .as_ref()
        .expect("negative control branch");
    assert!(negative.fault_applied, "drop fault was not applied");
    let divergence = report
        .negative_divergence
        .as_ref()
        .expect("negative divergence");
    assert!(
        report.gate.negative_control_detected && divergence.detected(),
        "drop-event negative control must be detected: {divergence:#?}"
    );
    assert_eq!(
        report.baseline.focus_switches, 0,
        "baseline must not switch focus"
    );
    assert!(
        report.switched.focus_switches > 0,
        "switched branch must apply focus switches"
    );
    assert!(
        report.gate.positive_equivalent,
        "positive branch must stay equivalent: {:#?}",
        report.positive_divergence
    );
}

#[test]
fn society_activation_positive_equivalent_negative_control_detected() {
    // Bounded prefix of the 30-day default matrix: every branch, the focus
    // switch, the direct-mutation negative control and the equal-seed repeat
    // are exercised. The full 30-day manifest is the documented opt-in
    // acceptance (DEFAULT_SOCIETY_TICKS).
    let manifest = short_test_manifest(150_000);
    let report = run_society_activation(&manifest).expect("society activation run");

    assert!(
        report.gate.background_activity_observed,
        "background social/topology must run: {:?}",
        report.baseline.background
    );
    // Prevent a tautology: baseline must stay on the founder while the
    // switched branch must really move focus (including background members),
    // and the repeat must reproduce the switched branch exactly.
    assert_eq!(
        report.baseline.focus_switches, 0,
        "baseline must not switch focus"
    );
    assert!(
        report.switched.focus_switches > 0,
        "switched branch must apply focus switches"
    );
    assert_eq!(
        report.repeat.focus_switches, report.switched.focus_switches,
        "repeat must use the same focus sequence"
    );
    assert_eq!(report.repeat.projection, report.switched.projection);
    assert_eq!(report.repeat.background, report.switched.background);
    assert_eq!(report.repeat.daily, report.switched.daily);
    assert!(
        report.gate.invariants_ok,
        "invariant violations: {} last={:?}",
        report.invariants.violations, report.invariants.last_failure
    );
    assert!(
        report.gate.population_bounds_ok,
        "population bounds violated: {:?}",
        report.population
    );
    assert!(
        report.gate.equal_seed_repeat,
        "equal-seed repeat must be identical"
    );
    assert!(
        report.gate.runtime_parity_ok,
        "runtime parity diverged: {:#?}",
        report.runtime_parity
    );
    assert!(
        report.gate.positive_equivalent,
        "positive focus-switch must be equivalent: {:#?}",
        report.positive_divergence
    );
    let negative = report
        .negative_control
        .as_ref()
        .expect("negative control branch");
    assert!(
        negative.fault_applied,
        "negative control fault was not applied"
    );
    let negative_divergence = report
        .negative_divergence
        .as_ref()
        .expect("negative divergence report");
    assert!(
        report.gate.negative_control_detected && negative_divergence.detected(),
        "negative control must be detected: {negative_divergence:#?}"
    );
    assert!(report.gate.passed, "gate failed: {report:#?}");
}
