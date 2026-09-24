use super::*;

#[test]
fn traversal_duration_keeps_sim_in_place_until_reservation_window_ends() {
    let mut world = demo_world();
    world.layout = HouseLayout {
        portals: vec![Portal {
            id: PortalId(1),
            from: CellId(1),
            to: CellId(2),
            traversal_ticks: 2,
            open: true,
            bidirectional: false,
        }],
        object_cells: BTreeMap::new(),
    };
    let request = request(1, 1, 2);
    let route = find_route(&world, request).expect("route should exist");
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();

    start_reserved_movement(&mut world, &mut reservations, request, &route, &mut trace)
        .expect("movement should start");
    assert_eq!(reservations.reservations().len(), 2);
    assert_eq!(
        advance_reserved_movement(&mut world, &mut reservations, SimId(1), &mut trace),
        Some(false)
    );
    assert_eq!(world.sim_positions.get(&SimId(1)), Some(&CellId(1)));
    world.time.tick = Tick(1);
    assert_eq!(
        advance_reserved_movement(&mut world, &mut reservations, SimId(1), &mut trace),
        Some(true)
    );
    assert_eq!(world.sim_positions.get(&SimId(1)), Some(&CellId(2)));
}

#[test]
fn invalidated_route_replans_to_an_open_alternative_and_recovers_action() {
    let mut world = demo_world();
    world.layout = HouseLayout {
        portals: vec![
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
                from: CellId(1),
                to: CellId(3),
                traversal_ticks: 1,
                open: true,
                bidirectional: false,
            },
            Portal {
                id: PortalId(3),
                from: CellId(3),
                to: CellId(2),
                traversal_ticks: 1,
                open: true,
                bidirectional: false,
            },
        ],
        object_cells: BTreeMap::new(),
    };
    world.sims[0]
        .actions
        .push_back(Action::new(ActionId(1), ActionKind::UseObject, 1));
    world.sims[0].actions.front_mut().unwrap().status = ActionStatus::Running;
    let request = request(1, 1, 2);
    let route = find_route(&world, request).expect("route should exist");
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();

    start_reserved_movement(&mut world, &mut reservations, request, &route, &mut trace)
        .expect("movement should start");
    world.layout.portals[0].open = false;

    assert_eq!(
        advance_reserved_movement(&mut world, &mut reservations, SimId(1), &mut trace),
        Some(false)
    );
    assert!(world.movements.contains_key(&SimId(1)));
    assert_eq!(
        world.sims[0].actions.front().map(|action| action.status),
        Some(ActionStatus::Queued)
    );
    assert!(trace
        .events()
        .any(|event| event.name == "movement_replanned"));
}

#[test]
fn invalidated_route_without_alternative_fails_action_without_moving() {
    let mut world = demo_world();
    world.layout = HouseLayout {
        portals: vec![Portal {
            id: PortalId(1),
            from: CellId(1),
            to: CellId(2),
            traversal_ticks: 1,
            open: true,
            bidirectional: false,
        }],
        object_cells: BTreeMap::new(),
    };
    world.sims[0]
        .actions
        .push_back(Action::new(ActionId(1), ActionKind::UseObject, 1));
    world.sims[0].actions.front_mut().unwrap().status = ActionStatus::Running;
    let request = request(1, 1, 2);
    let route = find_route(&world, request).expect("route should exist");
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();

    start_reserved_movement(&mut world, &mut reservations, request, &route, &mut trace)
        .expect("movement should start");
    world.layout.portals[0].open = false;

    advance_reserved_movement(&mut world, &mut reservations, SimId(1), &mut trace);

    assert_eq!(world.sim_positions.get(&SimId(1)), Some(&CellId(1)));
    assert_eq!(
        world.sims[0].actions.front().map(|action| action.status),
        Some(ActionStatus::Failed)
    );
    assert!(trace
        .events()
        .any(|event| event.name == "movement_replan_exhausted"));
    assert_eq!(
        trace
            .events()
            .filter(|event| event.name == "movement_replan_requested")
            .count(),
        3
    );
}

#[test]
fn origin_mismatch_is_rejected_without_teleport_or_reservation() {
    let mut world = demo_world();
    world.layout = HouseLayout {
        portals: vec![Portal {
            id: PortalId(1),
            from: CellId(1),
            to: CellId(2),
            traversal_ticks: 1,
            open: true,
            bidirectional: false,
        }],
        object_cells: BTreeMap::new(),
    };
    world.sim_positions.insert(SimId(1), CellId(2));
    let request = request(1, 1, 2);
    let route = find_route(&world, request).expect("route should exist");
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();

    assert_eq!(
        start_reserved_movement(&mut world, &mut reservations, request, &route, &mut trace),
        Err(RouteFailure::InvalidOrigin)
    );
    assert_eq!(world.sim_positions.get(&SimId(1)), Some(&CellId(2)));
    assert!(world.movements.is_empty());
    assert!(reservations.reservations().is_empty());
}

#[test]
fn malformed_route_plan_returns_typed_failure_without_reservation() {
    let mut world = demo_world();
    world.layout = HouseLayout {
        portals: vec![Portal {
            id: PortalId(1),
            from: CellId(1),
            to: CellId(2),
            traversal_ticks: 1,
            open: true,
            bidirectional: false,
        }],
        object_cells: BTreeMap::new(),
    };
    let request = request(1, 1, 2);
    let mut route = find_route(&world, request).expect("route should exist");
    route.traversal_ticks.clear();
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();

    assert_eq!(
        reservations.try_reserve(request, &route, Tick(0)),
        Err(RouteFailure::InvalidRoute)
    );
    assert_eq!(
        start_reserved_movement(&mut world, &mut reservations, request, &route, &mut trace),
        Err(RouteFailure::InvalidRoute)
    );
    assert!(reservations.reservations().is_empty());
    assert!(trace.events().any(|event| event.name == "route_failed"));
}
