use replatform_app::{
    run_household_routine_alpha, AlphaNeighborhoodManifest, HouseholdRoutineSession,
    HouseholdRoutineStep,
};
use replatform_navigation::{MacroRouteFailure, MacroTripFailure};

#[test]
fn bounded_household_routine_visits_public_lot_and_returns_home_deterministically() {
    let first = run_household_routine_alpha(AlphaNeighborhoodManifest::default()).unwrap();
    let repeated = run_household_routine_alpha(AlphaNeighborhoodManifest::default()).unwrap();

    assert_eq!(first, repeated);
    assert_eq!(
        first.visited_lots,
        vec![first.home, first.public_lot, first.home]
    );
    assert!(first.movement_complete);
    assert_eq!(first.terminal_failure, None);
    assert!(first.reservations_released);
    assert!(first.leases_released);
}

#[test]
fn household_session_retries_a_transient_no_route_and_finishes_round_trip() {
    let mut session = HouseholdRoutineSession::new(AlphaNeighborhoodManifest::default()).unwrap();
    session.fixture_mut().district.macro_links[0].open = false;
    assert_eq!(session.step(), HouseholdRoutineStep::Running);
    assert_eq!(session.fixture().world.time.tick.0, 1);

    session.fixture_mut().district.macro_links[0].open = true;
    let mut outcome = HouseholdRoutineStep::Running;
    for _ in 0..8 {
        outcome = session.step();
        if outcome != HouseholdRoutineStep::Running {
            break;
        }
    }
    assert_eq!(outcome, HouseholdRoutineStep::Completed);
    let report = session.report();
    assert_eq!(
        report.visited_lots,
        vec![report.home, report.public_lot, report.home]
    );
    assert_eq!(report.terminal_failure, None);
    assert!(report.movement_complete);
    assert!(report.reservations_released);
    assert!(report.leases_released);
}

#[test]
fn household_session_retry_exhaustion_returns_typed_failure_and_cleans_up() {
    let mut session = HouseholdRoutineSession::new(AlphaNeighborhoodManifest::default()).unwrap();
    session.fixture_mut().district.macro_links[0].open = false;

    assert_eq!(session.step(), HouseholdRoutineStep::Running);
    assert_eq!(session.step(), HouseholdRoutineStep::Running);
    assert_eq!(
        session.step(),
        HouseholdRoutineStep::Failed(MacroTripFailure::Route(MacroRouteFailure::NoRoute))
    );
    let report = session.report();
    assert_eq!(
        report.terminal_failure,
        Some(MacroTripFailure::Route(MacroRouteFailure::NoRoute))
    );
    assert_eq!(report.visited_lots, vec![report.home]);
    assert!(report.movement_complete);
    assert!(report.reservations_released);
    assert!(report.leases_released);
}

#[test]
fn household_session_interruption_releases_active_route_and_fixture_leases() {
    let mut session = HouseholdRoutineSession::new(AlphaNeighborhoodManifest::default()).unwrap();
    assert_eq!(session.step(), HouseholdRoutineStep::Running);
    assert!(!session.report().reservations_released);
    assert_eq!(
        session.interrupt(),
        HouseholdRoutineStep::Failed(MacroTripFailure::Interrupted)
    );

    let report = session.report();
    assert_eq!(report.terminal_failure, Some(MacroTripFailure::Interrupted));
    assert_eq!(report.visited_lots, vec![report.home]);
    assert!(report.movement_complete);
    assert!(report.reservations_released);
    assert!(report.leases_released);
}
