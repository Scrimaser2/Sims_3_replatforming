use super::*;

#[test]
fn route_search_selects_lowest_cost_deterministic_path() {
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
        Portal {
            id: PortalId(3),
            from: CellId(1),
            to: CellId(3),
            traversal_ticks: 9,
            open: true,
            bidirectional: false,
        },
    ]);

    let route = find_route(&world, request(1, 1, 3)).expect("route should exist");

    assert_eq!(route.cells, vec![CellId(1), CellId(2), CellId(3)]);
    assert_eq!(route.portals, vec![PortalId(1), PortalId(2)]);
    assert_eq!(route.total_cost, 2);
}

#[test]
fn closed_portal_returns_typed_no_route() {
    let world = world_with_portals(vec![Portal {
        id: PortalId(1),
        from: CellId(1),
        to: CellId(2),
        traversal_ticks: 1,
        open: false,
        bidirectional: false,
    }]);

    let explanation = find_route(&world, request(1, 1, 2)).expect_err("route must be blocked");

    assert_eq!(explanation.failure, Some(RouteFailure::NoRoute));
    assert_eq!(explanation.expanded_nodes, 1);
}

#[test]
fn opposite_direction_portal_conflict_is_deterministic() {
    let world = world_with_portals(vec![Portal {
        id: PortalId(1),
        from: CellId(1),
        to: CellId(2),
        traversal_ticks: 1,
        open: true,
        bidirectional: true,
    }]);
    let forward = find_route(&world, request(1, 1, 2)).expect("forward route should exist");
    let backward = find_route(&world, request(2, 2, 1)).expect("backward route should exist");
    let mut reservations = ReservationTable::default();

    reservations
        .try_reserve(request(1, 1, 2), &forward, Tick(0))
        .expect("first reservation should win");
    assert_eq!(
        reservations.try_reserve(request(2, 2, 1), &backward, Tick(0)),
        Err(RouteFailure::ReservationBlocked)
    );
    assert_eq!(reservations.reservations().len(), 1);
}

#[test]
fn same_cell_route_is_a_single_cell_zero_cost_plan() {
    let world = world_with_portals(vec![Portal {
        id: PortalId(1),
        from: CellId(1),
        to: CellId(2),
        traversal_ticks: 1,
        open: true,
        bidirectional: false,
    }]);

    let route = find_route(&world, request(1, 1, 1)).expect("same-cell route should exist");

    assert_eq!(route.cells, vec![CellId(1)]);
    assert!(route.portals.is_empty());
    assert!(route.traversal_ticks.is_empty());
    assert_eq!(route.total_cost, 0);
}

#[test]
fn stale_open_entries_do_not_consume_the_expansion_bound() {
    // Cell 2 is first reached expensively (60), then cheaply via cell 6 (2).
    // The stale entry for cell 2 (estimate 60) would be expanded before the
    // expensive optimal branch to the target (estimate 100) if it were not
    // skipped, inflating `expanded_nodes` from 6 to 7.
    let world = world_with_portals(vec![
        Portal {
            id: PortalId(1),
            from: CellId(1),
            to: CellId(2),
            traversal_ticks: 60,
            open: true,
            bidirectional: false,
        },
        Portal {
            id: PortalId(2),
            from: CellId(1),
            to: CellId(3),
            traversal_ticks: 50,
            open: true,
            bidirectional: false,
        },
        Portal {
            id: PortalId(3),
            from: CellId(1),
            to: CellId(6),
            traversal_ticks: 1,
            open: true,
            bidirectional: false,
        },
        Portal {
            id: PortalId(4),
            from: CellId(6),
            to: CellId(2),
            traversal_ticks: 1,
            open: true,
            bidirectional: false,
        },
        Portal {
            id: PortalId(5),
            from: CellId(2),
            to: CellId(7),
            traversal_ticks: 1,
            open: true,
            bidirectional: false,
        },
        Portal {
            id: PortalId(6),
            from: CellId(3),
            to: CellId(5),
            traversal_ticks: 50,
            open: true,
            bidirectional: false,
        },
    ]);

    let route = find_route(&world, request(1, 1, 5)).expect("route should exist");

    assert_eq!(route.cells, vec![CellId(1), CellId(3), CellId(5)]);
    assert_eq!(route.portals, vec![PortalId(2), PortalId(6)]);
    assert_eq!(route.total_cost, 100);
    assert_eq!(route.explanation.expanded_nodes, 6);
}

#[test]
fn zero_traversal_portal_cost_matches_its_one_tick_reservation() {
    let world = world_with_portals(vec![Portal {
        id: PortalId(1),
        from: CellId(1),
        to: CellId(2),
        traversal_ticks: 0,
        open: true,
        bidirectional: false,
    }]);
    let request = request(1, 1, 2);

    let route = find_route(&world, request).expect("route should exist");
    assert_eq!(route.total_cost, 1);
    assert_eq!(route.traversal_ticks, vec![1]);

    let mut reservations = ReservationTable::default();
    reservations
        .try_reserve(request, &route, Tick(0))
        .expect("route should reserve");
    assert_eq!(reservations.reservations().len(), 1);
    assert_eq!(reservations.reservations()[0].tick, Tick(0));
}

#[test]
fn reverse_cost_heuristic_settles_at_most_the_configured_limit() {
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
        Portal {
            id: PortalId(3),
            from: CellId(3),
            to: CellId(4),
            traversal_ticks: 1,
            open: true,
            bidirectional: false,
        },
        Portal {
            id: PortalId(4),
            from: CellId(4),
            to: CellId(5),
            traversal_ticks: 1,
            open: true,
            bidirectional: false,
        },
    ]);

    let limited = crate::reservations::reverse_costs_with_limit(&world, CellId(5), 2);
    assert_eq!(limited.len(), 2);
    assert_eq!(limited.get(&CellId(5)), Some(&0));
    assert_eq!(limited.get(&CellId(4)), Some(&1));
    assert!(!limited.contains_key(&CellId(3)));

    // A partial heuristic must not change the route the search returns.
    let route = find_route(&world, request(1, 1, 5)).expect("route should exist");
    assert_eq!(
        route.cells,
        vec![CellId(1), CellId(2), CellId(3), CellId(4), CellId(5)]
    );
    assert_eq!(route.total_cost, 4);
}

#[test]
fn saturating_route_cost_does_not_wrap() {
    let world = world_with_portals(vec![
        Portal {
            id: PortalId(1),
            from: CellId(1),
            to: CellId(2),
            traversal_ticks: u32::MAX,
            open: true,
            bidirectional: false,
        },
        Portal {
            id: PortalId(2),
            from: CellId(2),
            to: CellId(3),
            traversal_ticks: u32::MAX,
            open: true,
            bidirectional: false,
        },
    ]);

    let route = find_route(&world, request(1, 1, 3)).expect("route should exist");

    assert_eq!(route.total_cost, u32::MAX);
}
