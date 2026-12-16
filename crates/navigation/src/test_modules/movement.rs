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

#[test]
fn same_cell_reserved_movement_completes_immediately_and_cleans_up() {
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
    let request = request(1, 1, 1);
    let route = find_route(&world, request).expect("same-cell route should exist");
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();

    let grant = start_reserved_movement(&mut world, &mut reservations, request, &route, &mut trace)
        .expect("same-cell movement should complete through the reserved entrypoint");

    assert!(grant.preempted.is_empty());
    assert_eq!(world.sim_positions.get(&SimId(1)), Some(&CellId(1)));
    assert!(world.movements.is_empty());
    assert!(reservations.reservations().is_empty());
    assert_eq!(reservations.active_request(SimId(1)), None);
    assert_eq!(reservations.replan_attempts(SimId(1)), 0);
    assert_eq!(
        advance_reserved_movement(&mut world, &mut reservations, SimId(1), &mut trace),
        None
    );
    assert!(trace
        .events()
        .any(|event| event.name == "movement_completed"));
}

#[test]
fn stranded_finished_movement_state_completes_on_advance() {
    // Simulates restored state that the old code stranded forever:
    // `next_step` already past (or at) the end of the route.
    let mut world = demo_world();
    world.layout = HouseLayout {
        portals: Vec::new(),
        object_cells: BTreeMap::new(),
    };
    world.movements.insert(
        SimId(1),
        replatform_simulation::MovementState {
            route: vec![CellId(1)],
            next_step: 1,
        },
    );
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();

    assert_eq!(
        advance_reserved_movement(&mut world, &mut reservations, SimId(1), &mut trace),
        Some(true)
    );
    assert!(world.movements.is_empty());
    assert_eq!(world.sim_positions.get(&SimId(1)), Some(&CellId(1)));

    world.movements.insert(
        SimId(1),
        replatform_simulation::MovementState {
            route: vec![CellId(1), CellId(2)],
            next_step: 5,
        },
    );
    assert_eq!(
        advance_reserved_movement(&mut world, &mut reservations, SimId(1), &mut trace),
        Some(true)
    );
    assert!(world.movements.is_empty());
    assert_eq!(world.sim_positions.get(&SimId(1)), Some(&CellId(2)));
}

#[test]
fn multi_portal_preemption_cleans_all_state_and_sim_can_move_again() {
    let mut world = demo_world();
    let mut second = world.sims[0].clone();
    second.id = SimId(2);
    second
        .actions
        .push_back(Action::new(ActionId(1), ActionKind::UseObject, 1));
    second.actions.front_mut().unwrap().status = ActionStatus::Running;
    world.sims.push(second);
    world.layout = HouseLayout {
        portals: vec![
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
            Portal {
                id: PortalId(4),
                from: CellId(1),
                to: CellId(5),
                traversal_ticks: 1,
                open: true,
                bidirectional: false,
            },
        ],
        object_cells: BTreeMap::new(),
    };
    let low_request = request(2, 1, 4);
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
    .expect("high movement should preempt the multi-portal route");

    assert_eq!(grant.preempted, vec![SimId(2)]);
    assert!(!world.movements.contains_key(&SimId(2)));
    assert_eq!(reservations.active_request(SimId(2)), None);
    assert_eq!(reservations.replan_attempts(SimId(2)), 0);
    assert!(
        reservations
            .reservations()
            .iter()
            .all(|reservation| reservation.sim_id == SimId(1)),
        "every portal reservation of the preempted Sim must be released"
    );
    assert_eq!(
        world.sims[1].actions.front().map(|action| action.status),
        Some(ActionStatus::Interrupted)
    );

    // Repeated release of the preempted Sim is harmless and does not
    // disturb the winner's reservations.
    reservations.release_sim(SimId(2));
    reservations.release_sim(SimId(2));
    assert!(reservations
        .reservations()
        .iter()
        .all(|reservation| reservation.sim_id == SimId(1)));

    // The preempted Sim is not busy forever: a fresh route on a free
    // portal starts normally.
    let retry_request = request(2, 1, 5);
    let retry_route = find_route(&world, retry_request).expect("retry route should exist");
    start_reserved_movement(
        &mut world,
        &mut reservations,
        retry_request,
        &retry_route,
        &mut trace,
    )
    .expect("preempted Sim should be able to move again");
    assert!(world.movements.contains_key(&SimId(2)));
}

#[test]
fn parallel_portals_use_the_reserved_portal_not_the_first_endpoint_match() {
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
                to: CellId(2),
                traversal_ticks: 1,
                open: true,
                bidirectional: false,
            },
        ],
        object_cells: BTreeMap::new(),
    };
    let request = request(1, 1, 2);
    let mut route = find_route(&world, request).expect("route should exist");
    // The search deterministically picks portal 1; force the parallel
    // portal 2 to prove movement follows the reserved portal id.
    route.portals = vec![PortalId(2)];
    route.explanation.portals = vec![PortalId(2)];
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();

    start_reserved_movement(&mut world, &mut reservations, request, &route, &mut trace)
        .expect("movement via the parallel portal should start");
    assert_eq!(
        advance_reserved_movement(&mut world, &mut reservations, SimId(1), &mut trace),
        Some(true)
    );
    assert_eq!(world.sim_positions.get(&SimId(1)), Some(&CellId(2)));
    assert!(world.movements.is_empty());
    assert!(reservations.reservations().is_empty());
}

#[test]
fn closed_reserved_parallel_portal_invalidates_instead_of_using_open_twin() {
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
                to: CellId(2),
                traversal_ticks: 1,
                open: true,
                bidirectional: false,
            },
        ],
        object_cells: BTreeMap::new(),
    };
    let request = request(1, 1, 2);
    let mut route = find_route(&world, request).expect("route should exist");
    route.portals = vec![PortalId(2)];
    route.explanation.portals = vec![PortalId(2)];
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    start_reserved_movement(&mut world, &mut reservations, request, &route, &mut trace)
        .expect("movement via the parallel portal should start");
    world.layout.portals[1].open = false;

    assert_eq!(
        advance_reserved_movement(&mut world, &mut reservations, SimId(1), &mut trace),
        Some(false)
    );
    // The closed reserved portal invalidates the step; the replan then
    // legitimately routes via the open parallel portal 1.
    assert!(trace
        .events()
        .any(|event| event.name == "movement_replanned"));
    assert!(world.movements.contains_key(&SimId(1)));
    assert!(reservations
        .reservations()
        .iter()
        .any(|reservation| reservation.portal_id == PortalId(1)));
    assert!(reservations
        .reservations()
        .iter()
        .all(|reservation| reservation.portal_id != PortalId(2)));
    assert_eq!(world.sim_positions.get(&SimId(1)), Some(&CellId(1)));
}

#[test]
fn expiry_sweep_releases_orphaned_active_state_once_ticks_pass() {
    let mut world = demo_world();
    let mut second = world.sims[0].clone();
    second.id = SimId(2);
    world.sims.push(second);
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
    // External interruption leaves table state behind (no release).
    interrupt_movement(&mut world, SimId(1), &mut trace);

    // Negative control: at tick 0 the reservations are still current, so
    // the sweep must not release the active request yet.
    assert_eq!(
        advance_reserved_movement(&mut world, &mut reservations, SimId(2), &mut trace),
        None
    );
    assert!(reservations.active_request(SimId(1)).is_some());

    // Once every reserved tick is in the past, the sweep on an unrelated
    // entrypoint prunes the entries and releases the orphaned request.
    world.time.tick = Tick(5);
    advance_reserved_movement(&mut world, &mut reservations, SimId(2), &mut trace);
    assert!(reservations.reservations().is_empty());
    assert_eq!(reservations.active_request(SimId(1)), None);
    assert_eq!(reservations.replan_attempts(SimId(1)), 0);
    assert_eq!(reservations.expire_before(Tick(5)), 0);
}
