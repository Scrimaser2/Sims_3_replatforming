use super::*;

#[test]
fn reserved_movement_advances_per_step_releases_and_traces_completion() {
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
                from: CellId(2),
                to: CellId(3),
                traversal_ticks: 1,
                open: true,
                bidirectional: false,
            },
        ],
        object_cells: BTreeMap::new(),
    };
    let request = request(1, 1, 3);
    let route = find_route(&world, request).expect("route should exist");
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();

    start_reserved_movement(&mut world, &mut reservations, request, &route, &mut trace)
        .expect("movement should start");
    assert_eq!(world.sim_positions.get(&SimId(1)), Some(&CellId(1)));
    assert_eq!(reservations.reservations().len(), 2);
    assert_eq!(
        advance_reserved_movement(&mut world, &mut reservations, SimId(1), &mut trace),
        Some(false)
    );
    assert_eq!(world.sim_positions.get(&SimId(1)), Some(&CellId(2)));
    assert_eq!(reservations.reservations().len(), 2);
    world.time.tick = Tick(1);
    assert_eq!(
        advance_reserved_movement(&mut world, &mut reservations, SimId(1), &mut trace),
        Some(true)
    );
    assert!(world.movements.is_empty());
    assert!(reservations.reservations().is_empty());
    assert!(trace.events().any(|event| event.name == "route_selected"));
    assert!(trace
        .events()
        .any(|event| event.name == "movement_completed"));
}

#[test]
fn ordinary_scheduler_step_does_not_run_fast_forward_cleanup() {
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
    let route = find_route(&world, request).expect("route should exist");
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    start_reserved_movement(&mut world, &mut reservations, request, &route, &mut trace)
        .expect("movement should start");
    let scheduler = Scheduler::default();
    let mut cleanup_called = false;
    let mut context = SimulationContext::new(replatform_simulation::SimulationSeed(42));

    scheduler.step_with_external(
        &mut world,
        &mut context,
        &mut trace,
        &mut |phase, _, _, _| {
            if phase == SimulationPhase::FastForwardCleanup {
                cleanup_called = true;
                reservations.release_sim(SimId(1));
            }
        },
    );

    assert!(!cleanup_called);
    assert!(!reservations.reservations().is_empty());
    assert!(world.movements.contains_key(&SimId(1)));
}

#[test]
fn preempted_movement_is_interrupted_and_reported() {
    let mut world = demo_world();
    let mut second = world.sims[0].clone();
    second.id = SimId(2);
    world.sims.push(second);
    world.layout = HouseLayout {
        portals: vec![Portal {
            id: PortalId(1),
            from: CellId(1),
            to: CellId(2),
            traversal_ticks: 1,
            open: true,
            bidirectional: true,
        }],
        object_cells: BTreeMap::new(),
    };
    let low_request = request(2, 1, 2);
    let high_request = request(1, 2, 1);
    let low_route = find_route(&world, low_request).expect("low route should exist");
    let high_route = find_route(&world, high_request).expect("high route should exist");
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();

    start_reserved_movement(
        &mut world,
        &mut reservations,
        low_request,
        &low_route,
        &mut trace,
    )
    .expect("low movement should start");
    let grant = start_reserved_movement(
        &mut world,
        &mut reservations,
        high_request,
        &high_route,
        &mut trace,
    )
    .expect("high movement should preempt lower priority route");

    assert_eq!(grant.preempted, vec![SimId(2)]);
    assert!(!world.movements.contains_key(&SimId(2)));
    assert!(trace
        .events()
        .any(|event| event.name == "movement_interrupted"));
    assert!(trace
        .events()
        .any(|event| event.name == "reservation_preempted"));
    assert!(trace
        .events()
        .any(|event| event.name == "route_conflicts" && event.value == 1));
}

#[test]
fn closed_portal_interrupts_movement_preserves_cell_and_requests_replan() {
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

    assert_eq!(
        advance_reserved_movement(&mut world, &mut reservations, SimId(1), &mut trace),
        Some(false)
    );
    assert_eq!(world.sim_positions.get(&SimId(1)), Some(&CellId(1)));
    assert!(world.movements.is_empty());
    assert!(reservations.reservations().is_empty());
    assert_eq!(
        world.sims[0].actions.front().map(|action| action.status),
        Some(ActionStatus::Failed)
    );
    assert!(trace
        .events()
        .any(|event| event.name == "movement_replan_requested"));
}

#[test]
fn route_failure_trace_is_bounded_and_typed() {
    let mut trace = SimulationTrace::default();
    let request = request(1, 1, 2);

    trace_route_failure(&mut trace, request, 3, RouteFailure::ReservationBlocked);

    assert!(trace
        .events()
        .any(|event| event.name == "route_expanded_nodes" && event.value == 3));
    assert!(trace.events().any(|event| event.name == "route_failed"));
    assert!(!trace.events().any(|event| event.name == "route_selected"));
}

#[test]
fn movement_interruption_does_not_change_unrelated_running_action() {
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
    world.sims[0].actions = std::collections::VecDeque::from([
        Action::new(ActionId(1), ActionKind::Sleep, 2),
        Action::new(ActionId(2), ActionKind::UseObject, 1),
    ]);
    world.sims[0].actions.front_mut().unwrap().status = ActionStatus::Running;
    let mut request = request(1, 1, 2);
    request.action_id = Some(ActionId(2));
    let route = find_route(&world, request).expect("route should exist");
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    start_reserved_movement(&mut world, &mut reservations, request, &route, &mut trace)
        .expect("movement should start");

    assert_eq!(world.sims[0].actions[0].status, ActionStatus::Running);
    interrupt_movement(&mut world, SimId(1), &mut trace);
    assert_eq!(world.sims[0].actions[0].status, ActionStatus::Running);
    assert!(world.movements.is_empty());
}
