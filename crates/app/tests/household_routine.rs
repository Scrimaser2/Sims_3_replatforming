use replatform_app::{run_household_routine_alpha, AlphaNeighborhoodManifest};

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
