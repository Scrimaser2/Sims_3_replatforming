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

fn replan_request_count(trace: &SimulationTrace) -> usize {
    trace
        .events()
        .filter(|event| event.name == "movement_replan_requested")
        .count()
}

#[test]
fn exhausted_replan_budget_does_not_poison_the_next_route() {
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
    let first_request = request(1, 1, 2);
    let route = find_route(&world, first_request).expect("route should exist");
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    start_reserved_movement(
        &mut world,
        &mut reservations,
        first_request,
        &route,
        &mut trace,
    )
    .expect("movement should start");
    world.layout.portals[0].open = false;

    advance_reserved_movement(&mut world, &mut reservations, SimId(1), &mut trace);

    assert_eq!(replan_request_count(&trace), 3);
    assert_eq!(reservations.replan_attempts(SimId(1)), 0);
    assert!(reservations.reservations().is_empty());

    // A brand-new request after reopening the portal gets a full budget:
    // closing it again runs three fresh replan attempts instead of failing
    // immediately on the exhausted counter of the previous episode.
    world.layout.portals[0].open = true;
    let mut second_request = request(1, 1, 2);
    second_request.action_id = None;
    second_request.request_tick = Tick(1);
    let second_route = find_route(&world, second_request).expect("second route should exist");
    world.time.tick = Tick(1);
    start_reserved_movement(
        &mut world,
        &mut reservations,
        second_request,
        &second_route,
        &mut trace,
    )
    .expect("new movement should start after exhaustion");
    assert_eq!(reservations.replan_attempts(SimId(1)), 0);
    world.layout.portals[0].open = false;

    advance_reserved_movement(&mut world, &mut reservations, SimId(1), &mut trace);

    assert_eq!(replan_request_count(&trace), 6);
    assert_eq!(reservations.replan_attempts(SimId(1)), 0);
}

#[test]
fn new_request_resets_replan_budget_without_an_intervening_release() {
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
    let mut initial_request = request(1, 1, 2);
    initial_request.action_id = None;
    let route = find_route(&world, initial_request).expect("route should exist");
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    start_reserved_movement(
        &mut world,
        &mut reservations,
        initial_request,
        &route,
        &mut trace,
    )
    .expect("movement should start");
    world.layout.portals[0].open = false;

    // One successful replan (attempt 1) via cell 3.
    advance_reserved_movement(&mut world, &mut reservations, SimId(1), &mut trace);
    assert_eq!(reservations.replan_attempts(SimId(1)), 1);
    assert_eq!(replan_request_count(&trace), 1);

    // A new external request replaces the movement with no release in
    // between; its budget must start from zero again.
    let mut replacement = request(1, 1, 3);
    replacement.action_id = None;
    let replacement_route =
        find_route(&world, replacement).expect("replacement route should exist");
    start_reserved_movement(
        &mut world,
        &mut reservations,
        replacement,
        &replacement_route,
        &mut trace,
    )
    .expect("replacement movement should start");
    assert_eq!(reservations.replan_attempts(SimId(1)), 0);

    // Closing portal 2 leaves no route to cell 3. Without the reset only
    // attempts 2 and 3 would run (2 requests); with it all 3 run.
    world.layout.portals[1].open = false;
    advance_reserved_movement(&mut world, &mut reservations, SimId(1), &mut trace);
    assert_eq!(replan_request_count(&trace), 1 + 3);
}
