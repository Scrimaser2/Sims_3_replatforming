use super::*;

#[test]
fn enabled_career_risk_fixture_reaches_income_once_with_valid_state() {
    let report = run_autonomous_career_risk_scenario(CAREER_RISK_MAX_SIMS, 42).unwrap();

    assert_eq!(report.sim_count, CAREER_RISK_MAX_SIMS);
    assert_eq!(report.assigned, 64);
    assert_eq!(report.completed, 64);
    assert_eq!(report.income_events, 64);
    assert_eq!(report.balance, replatform_simulation::Money(6_400));
    assert_eq!(report.due_entries, 0);
    assert_eq!(report.applied_transitions, 128);
    assert_eq!(report.effects, 128);
    assert!(report.continuation_equal);
    assert_eq!(report.invariant_violations, 0);
}

#[test]
fn enabled_career_risk_fixture_is_deterministic_for_equal_seed() {
    let first = run_autonomous_career_risk_scenario(500, 42).unwrap();
    let second = run_autonomous_career_risk_scenario(500, 42).unwrap();

    assert_eq!(first, second);
}

#[test]
fn career_risk_fixture_rejects_unbounded_sim_counts() {
    assert_eq!(
        run_autonomous_career_risk_scenario(0, 42),
        Err(AutonomousCareerRiskError::InvalidSimCount)
    );
    assert_eq!(
        run_autonomous_career_risk_scenario(CAREER_RISK_MAX_SIMS + 1, 42),
        Err(AutonomousCareerRiskError::InvalidSimCount)
    );
}
