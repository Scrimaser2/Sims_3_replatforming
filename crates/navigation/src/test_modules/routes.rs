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
