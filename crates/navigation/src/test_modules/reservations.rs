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

fn bidirectional_world() -> WorldState {
    world_with_portals(vec![Portal {
        id: PortalId(1),
        from: CellId(1),
        to: CellId(2),
        traversal_ticks: 1,
        open: true,
        bidirectional: true,
    }])
}

#[test]
fn earlier_sequence_wins_at_same_tick_regardless_of_sim_id() {
    // Policy is (tick, sequence, sim_id): Sim 2 with sequence 0 outranks
    // Sim 1 with sequence 1 at the same tick even though its id is higher.
    let world = bidirectional_world();
    let early = request(2, 1, 2);
    let late = request(1, 2, 1);
    let mut late = late;
    late.request_sequence = 1;
    let forward = find_route(&world, early).expect("forward route should exist");
    let backward = find_route(&world, late).expect("backward route should exist");

    let mut reservations = ReservationTable::default();
    reservations
        .try_reserve(early, &forward, Tick(0))
        .expect("earlier sequence should reserve first");
    assert_eq!(
        reservations.try_reserve(late, &backward, Tick(0)),
        Err(RouteFailure::ReservationBlocked)
    );

    // Negative control: with the call order reversed the earlier sequence
    // still preempts, now in the opposite direction.
    let mut reversed = ReservationTable::default();
    reversed
        .try_reserve(late, &backward, Tick(0))
        .expect("later sequence can reserve first when alone");
    reversed
        .try_reserve(early, &forward, Tick(0))
        .expect("earlier sequence should preempt at the same tick");
    assert_eq!(reversed.reservations().len(), 1);
    assert_eq!(reversed.reservations()[0].sim_id, SimId(2));
}

#[test]
fn earlier_tick_dominates_sequence_and_sim_id() {
    let world = bidirectional_world();
    let mut existing = request(9, 1, 2);
    existing.request_tick = Tick(0);
    existing.request_sequence = 99;
    let mut incoming = request(1, 2, 1);
    incoming.request_tick = Tick(1);
    incoming.request_sequence = 0;
    let forward = find_route(&world, existing).expect("forward route should exist");
    let backward = find_route(&world, incoming).expect("backward route should exist");
    let mut reservations = ReservationTable::default();
    reservations
        .try_reserve(existing, &forward, Tick(0))
        .expect("earlier tick should reserve");

    assert_eq!(
        reservations.try_reserve(incoming, &backward, Tick(0)),
        Err(RouteFailure::ReservationBlocked)
    );
}

#[test]
fn reservation_tick_overflow_fails_typedly_without_mutation() {
    let world = world_with_portals(vec![
        Portal {
            id: PortalId(1),
            from: CellId(1),
            to: CellId(2),
            traversal_ticks: 2,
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
    let request = request(1, 1, 3);
    let route = find_route(&world, request).expect("route should exist");
    let mut reservations = ReservationTable::default();

    // Arrival/tick arithmetic would pass `Tick::MAX`: typed failure, and
    // the table is left exactly as it was (no partial reservation).
    assert_eq!(
        reservations.try_reserve(request, &route, Tick(u64::MAX - 1)),
        Err(RouteFailure::InvalidRoute)
    );
    assert!(reservations.reservations().is_empty());
    assert_eq!(reservations.expire_before(Tick(0)), 0);

    reservations
        .try_reserve(request, &route, Tick(0))
        .expect("the same route reserves at a representable tick");
    assert_eq!(reservations.reservations().len(), 3);
}

#[test]
fn origin_cell_is_reserved_at_the_departure_tick() {
    // Distinct portals isolate occupancy from portal conflicts: Sim 1
    // departs cell 1 via portal 1, Sim 2 would depart the same cell at the
    // same tick via portal 3. The origin occupancy claim blocks Sim 2.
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
            id: PortalId(3),
            from: CellId(1),
            to: CellId(3),
            traversal_ticks: 1,
            open: true,
            bidirectional: false,
        },
    ]);
    let first = request(1, 1, 2);
    let second = request(2, 1, 3);
    let first_route = find_route(&world, first).expect("first route should exist");
    let second_route = find_route(&world, second).expect("second route should exist");
    let mut reservations = ReservationTable::default();
    reservations
        .try_reserve(first, &first_route, Tick(0))
        .expect("first route should reserve");

    assert_eq!(
        reservations.try_reserve(second, &second_route, Tick(0)),
        Err(RouteFailure::ReservationBlocked)
    );

    // Negative control: departing one tick later shares no occupancy claim.
    reservations
        .try_reserve(second, &second_route, Tick(1))
        .expect("departure at a later tick should reserve");
}

#[test]
fn preemption_releases_every_reservation_of_the_preempted_sim() {
    // The low-priority route spans three portals over ticks 0..6. The
    // high-priority route conflicts only with its first portal at tick 0;
    // preemption must still free the preempted Sim's later portal ticks.
    let world = world_with_portals(vec![
        Portal {
            id: PortalId(1),
            from: CellId(1),
            to: CellId(2),
            traversal_ticks: 2,
            open: true,
            bidirectional: true,
        },
        Portal {
            id: PortalId(2),
            from: CellId(2),
            to: CellId(3),
            traversal_ticks: 2,
            open: true,
            bidirectional: false,
        },
        Portal {
            id: PortalId(3),
            from: CellId(3),
            to: CellId(4),
            traversal_ticks: 2,
            open: true,
            bidirectional: false,
        },
    ]);
    let low = request(2, 1, 4);
    let high = request(1, 2, 1);
    let low_route = find_route(&world, low).expect("low route should exist");
    let high_route = find_route(&world, high).expect("high route should exist");
    let mut reservations = ReservationTable::default();
    reservations
        .try_reserve(low, &low_route, Tick(0))
        .expect("low route should reserve");
    assert_eq!(reservations.reservations().len(), 6);

    let grant = reservations
        .try_reserve(high, &high_route, Tick(0))
        .expect("higher priority should preempt");
    assert_eq!(grant.preempted, vec![SimId(2)]);
    assert!(
        reservations
            .reservations()
            .iter()
            .all(|reservation| reservation.sim_id == SimId(1)),
        "no stale portal reservation of the preempted Sim may remain"
    );

    // The preempted Sim's last portal tick is free again for a third Sim.
    let third = request(3, 3, 4);
    let third_route = find_route(&world, third).expect("third route should exist");
    reservations
        .try_reserve(third, &third_route, Tick(4))
        .expect("freed future reservation should be reusable");
}

#[test]
fn repeated_release_is_harmless_and_does_not_touch_other_sims() {
    let world = bidirectional_world();
    let route = find_route(&world, request(1, 1, 2)).expect("route should exist");
    let mut reservations = ReservationTable::default();
    reservations
        .try_reserve(request(1, 1, 2), &route, Tick(0))
        .expect("route should reserve");

    reservations.release_sim(SimId(1));
    reservations.release_sim(SimId(1));
    reservations.release_sim(SimId(99));
    assert!(reservations.reservations().is_empty());

    reservations
        .try_reserve(request(1, 1, 2), &route, Tick(0))
        .expect("route should reserve again after repeated release");
    reservations.release_sim(SimId(2));
    assert_eq!(reservations.reservations().len(), 1);
    assert_eq!(reservations.reservations()[0].sim_id, SimId(1));
}
