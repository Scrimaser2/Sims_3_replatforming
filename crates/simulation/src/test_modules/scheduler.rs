use super::*;

#[test]
fn independent_demo_runs_produce_identical_state_and_trace_for_same_seed() {
    let first = run_demo(SimulationSeed(42), TICKS_PER_DAY);
    let second = run_demo(SimulationSeed(42), TICKS_PER_DAY);

    assert_eq!(first.0, second.0);
    assert_eq!(first.1, second.1);
    assert_eq!(first.1.replay_hash(), second.1.replay_hash());
}

#[test]
fn scheduler_runs_phases_and_external_hook_in_canonical_order() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Time, trace_tick)
        .with_phase_system(SimulationPhase::Actions, advance_action_queues);
    let mut observed_phases = Vec::new();

    scheduler.step_with_external(
        &mut world,
        &mut context,
        &mut trace,
        &mut |phase, _, _, _| observed_phases.push(phase),
    );

    assert_eq!(observed_phases, SimulationPhase::ORDER);
    assert_eq!(world.time.tick, Tick(1));
    assert_eq!(trace.events().next().map(|event| event.name), Some("tick"));
}

#[test]
fn scheduler_step_remains_bounded_for_large_game_time_gap() {
    let mut world = demo_world();
    world.time = GameTime::new(Tick(u64::MAX - 1));
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();
    let scheduler = Scheduler::default();
    let mut hook_calls = 0;

    scheduler.step_with_external(&mut world, &mut context, &mut trace, &mut |_, _, _, _| {
        hook_calls += 1
    });

    assert_eq!(hook_calls, SimulationPhase::ORDER.len());
    assert_eq!(world.time.tick, Tick(u64::MAX));
}

#[test]
fn advance_to_runs_only_adjacent_fixed_step_and_preserves_noop_time() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();
    let scheduler = Scheduler::default().with_phase_system(SimulationPhase::Time, trace_tick);

    assert!(scheduler
        .advance_to(&mut world, &mut context, &mut trace, GameTime::new(Tick(0)),)
        .is_ok());
    assert_eq!(world.time.tick, Tick(0));
    assert!(scheduler
        .advance_to(&mut world, &mut context, &mut trace, GameTime::new(Tick(1)),)
        .is_ok());
    assert_eq!(world.time.tick, Tick(1));
    assert_eq!(trace.events().count(), 1);
}

#[test]
fn advance_to_fast_forwards_semantic_phases_and_rejects_backward_time() {
    let mut world = demo_world();
    world.sims[0]
        .actions
        .push_back(Action::new(ActionId(1), ActionKind::Sleep, 3));
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();
    assert!(set_activity_level(
        &world,
        &mut context,
        &mut trace,
        SimId(1),
        ActivityLevel::Background,
        ActivityTransitionReason::Scenario,
    ));
    assert!(schedule_background_event(
        &world,
        &mut context,
        SimId(1),
        Tick(0),
    ));
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Time, trace_tick)
        .with_phase_system(SimulationPhase::Actions, advance_action_queues)
        .with_phase_system(
            SimulationPhase::Background,
            advance_background_social_system,
        )
        .with_phase_system(SimulationPhase::Background, advance_activity_system);

    assert!(scheduler
        .advance_to(
            &mut world,
            &mut context,
            &mut trace,
            GameTime::new(Tick(10)),
        )
        .is_ok());
    assert_eq!(world.time.tick, Tick(10));
    assert_eq!(scheduler.simulation_tick(), SimulationTick(1));
    assert_eq!(
        world.sims[0].actions.front().map(|action| action.status),
        Some(ActionStatus::Queued)
    );
    assert!(trace
        .events()
        .any(|event| event.name == "background_event_tick" && event.tick == Tick(10)));
    assert!(!trace.events().any(|event| event.name == "action_started"));

    world.time = GameTime::new(Tick(10));
    let backward =
        scheduler.advance_to(&mut world, &mut context, &mut trace, GameTime::new(Tick(5)));
    assert_eq!(
        backward,
        Err(TimeAdvanceError::TargetBeforeCurrent {
            current: Tick(10),
            target: Tick(5),
        })
    );
    assert_eq!(world.time.tick, Tick(10));
    assert_eq!(scheduler.simulation_tick(), SimulationTick(1));
}

#[test]
fn fast_forward_calls_external_cleanup_and_interrupts_active_runtime_state() {
    let mut world = demo_world();
    let mut action = Action::new(ActionId(1), ActionKind::Sleep, 3);
    action.status = ActionStatus::Running;
    world.sims[0].actions.push_back(action);
    world.movements.insert(
        SimId(1),
        MovementState {
            route: vec![CellId(1), CellId(2)],
            next_step: 1,
        },
    );
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();
    let scheduler = Scheduler::default();
    let mut observed_phases = Vec::new();
    let mut released_reservations = false;

    scheduler
        .advance_to_with_external(
            &mut world,
            &mut context,
            &mut trace,
            GameTime::new(Tick(10)),
            &mut |phase, _, _, _| {
                observed_phases.push(phase);
                if phase == SimulationPhase::FastForwardCleanup {
                    released_reservations = true;
                }
            },
        )
        .expect("semantic fast-forward should complete");

    assert!(released_reservations);
    assert!(observed_phases.contains(&SimulationPhase::Background));
    assert!(observed_phases.contains(&SimulationPhase::Streaming));
    assert_eq!(world.movements.get(&SimId(1)), None);
    assert_eq!(
        world.sims[0].actions.front().map(|action| action.status),
        Some(ActionStatus::Interrupted)
    );
    assert!(trace
        .events()
        .any(|event| event.name == "action_interrupted" && event.tick == Tick(10)));
    assert!(trace
        .events()
        .any(|event| event.name == "movement_interrupted" && event.tick == Tick(10)));
}

#[test]
fn simulation_tick_is_independent_from_semantic_game_time() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();
    let scheduler = Scheduler::default();

    scheduler.step(&mut world, &mut context, &mut trace);
    scheduler.step(&mut world, &mut context, &mut trace);

    assert_eq!(scheduler.simulation_tick(), SimulationTick(2));
    assert_eq!(world.time, GameTime::new(Tick(2)));

    scheduler
        .advance_to(
            &mut world,
            &mut context,
            &mut trace,
            GameTime::new(Tick(100)),
        )
        .expect("semantic fast-forward should be bounded and deterministic");
    assert_eq!(scheduler.simulation_tick(), SimulationTick(3));
    assert_eq!(world.time, GameTime::new(Tick(100)));
}

#[test]
fn same_cell_begin_movement_does_not_strand_a_movement_state() {
    let mut world = demo_world();

    assert!(begin_movement(&mut world, SimId(1), vec![CellId(7)]));
    assert_eq!(world.sim_positions.get(&SimId(1)), Some(&CellId(7)));
    assert!(!world.movements.contains_key(&SimId(1)));

    // Positive control: a two-cell route still creates a movement that
    // advances and completes normally.
    assert!(begin_movement(
        &mut world,
        SimId(1),
        vec![CellId(7), CellId(8)]
    ));
    assert!(world.movements.contains_key(&SimId(1)));
    let mut trace = SimulationTrace::default();
    assert_eq!(
        advance_movement(&mut world, SimId(1), &mut trace),
        Some(true)
    );
    assert!(!world.movements.contains_key(&SimId(1)));
    assert_eq!(world.sim_positions.get(&SimId(1)), Some(&CellId(8)));
    assert!(trace
        .events()
        .any(|event| event.name == "movement_completed"));
}

#[test]
fn advance_movement_treats_finished_states_as_completion() {
    let mut world = demo_world();
    let mut trace = SimulationTrace::default();

    // Single-cell state stranded at `next_step == route.len()`.
    world.movements.insert(
        SimId(1),
        MovementState {
            route: vec![CellId(3)],
            next_step: 1,
        },
    );
    assert_eq!(
        advance_movement(&mut world, SimId(1), &mut trace),
        Some(true)
    );
    assert!(!world.movements.contains_key(&SimId(1)));
    assert_eq!(world.sim_positions.get(&SimId(1)), Some(&CellId(3)));

    // Restored state with `next_step` beyond the route.
    world.movements.insert(
        SimId(1),
        MovementState {
            route: vec![CellId(3), CellId(4)],
            next_step: 9,
        },
    );
    assert_eq!(
        advance_movement(&mut world, SimId(1), &mut trace),
        Some(true)
    );
    assert!(!world.movements.contains_key(&SimId(1)));
    assert_eq!(world.sim_positions.get(&SimId(1)), Some(&CellId(4)));

    // Malformed empty route is cleaned up instead of stranding forever,
    // and a Sim with no movement at all still returns `None`.
    world.movements.insert(
        SimId(1),
        MovementState {
            route: Vec::new(),
            next_step: 0,
        },
    );
    assert_eq!(
        advance_movement(&mut world, SimId(1), &mut trace),
        Some(true)
    );
    assert!(!world.movements.contains_key(&SimId(1)));
    assert_eq!(advance_movement(&mut world, SimId(1), &mut trace), None);
}
