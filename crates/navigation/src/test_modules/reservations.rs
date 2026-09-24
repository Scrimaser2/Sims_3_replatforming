use super::*;

#[test]
fn conflicting_route_is_acquired_atomically_and_can_be_released() {
    let world = world_with_portals(vec![
        Portal {
            id: PortalId(1),
            from: CellId(1),
            to: CellId(2),
            traversal_ticks: 1,
            open: true,
            bidirectional: false,
        },
        Portal {
            id: PortalId(2),
            from: CellId(2),
            to: CellId(3),
            traversal_ticks: 1,
            open: true,
            bidirectional: false,
        },
    ]);
    let route = find_route(&world, request(1, 1, 3)).expect("route should exist");
    let mut reservations = ReservationTable::default();
    reservations
        .try_reserve(request(1, 1, 3), &route, Tick(0))
        .expect("first route should reserve");
    let before_conflict = reservations.reservations().len();

    assert_eq!(
        reservations.try_reserve(request(2, 1, 3), &route, Tick(0)),
        Err(RouteFailure::ReservationBlocked)
    );
    assert_eq!(reservations.reservations().len(), before_conflict);

    reservations.release_sim(SimId(1));
    assert!(reservations.reservations().is_empty());
}

#[test]
fn higher_priority_request_wins_independent_of_call_order() {
    let world = world_with_portals(vec![Portal {
        id: PortalId(1),
        from: CellId(1),
        to: CellId(2),
        traversal_ticks: 1,
        open: true,
        bidirectional: true,
    }]);
    let lower_priority = request(2, 1, 2);
    let higher_priority = request(1, 2, 1);
    let forward = find_route(&world, lower_priority).expect("route should exist");
    let backward = find_route(&world, higher_priority).expect("route should exist");
    let mut reservations = ReservationTable::default();

    reservations
        .try_reserve(lower_priority, &forward, Tick(0))
        .expect("lower priority request can reserve first");
    reservations
        .try_reserve(higher_priority, &backward, Tick(0))
        .expect("higher priority request should preempt conflict");

    assert_eq!(reservations.reservations().len(), 1);
    assert_eq!(reservations.reservations()[0].sim_id, SimId(1));
}

#[test]
fn shared_destination_cell_is_reserved_at_arrival_tick() {
    let world = world_with_portals(vec![
        Portal {
            id: PortalId(1),
            from: CellId(1),
            to: CellId(3),
            traversal_ticks: 1,
            open: true,
            bidirectional: false,
        },
        Portal {
            id: PortalId(2),
            from: CellId(2),
            to: CellId(3),
            traversal_ticks: 1,
            open: true,
            bidirectional: false,
        },
    ]);
    let first_request = request(1, 1, 3);
    let second_request = request(2, 2, 3);
    let first_route = find_route(&world, first_request).expect("first route should exist");
    let second_route = find_route(&world, second_request).expect("second route should exist");
    let mut reservations = ReservationTable::default();
    reservations
        .try_reserve(first_request, &first_route, Tick(0))
        .expect("first route should reserve");

    assert_eq!(
        reservations.try_reserve(second_request, &second_route, Tick(0)),
        Err(RouteFailure::ReservationBlocked)
    );
}
