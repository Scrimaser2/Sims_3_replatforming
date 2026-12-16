use super::*;

#[test]
fn save_load_continue_matches_uninterrupted_scheduler_replay() {
    let mut uninterrupted_world = fixture().0;
    uninterrupted_world.sims[0]
        .actions
        .push_back(Action::new(ActionId(1), ActionKind::Sleep, 3));
    uninterrupted_world.sims[0].next_action_id = 2;
    let mut uninterrupted_context = SimulationContext::new(SimulationSeed(42));
    let mut uninterrupted_trace = SimulationTrace::default();
    let scheduler = Scheduler::default()
        .with_system(trace_tick)
        .with_system(replatform_simulation::advance_action_queues);
    for _ in 0..6 {
        scheduler.step(
            &mut uninterrupted_world,
            &mut uninterrupted_context,
            &mut uninterrupted_trace,
        );
    }

    let mut resumed_world = fixture().0;
    resumed_world.sims[0]
        .actions
        .push_back(Action::new(ActionId(1), ActionKind::Sleep, 3));
    resumed_world.sims[0].next_action_id = 2;
    let mut resumed_context = SimulationContext::new(SimulationSeed(42));
    let mut resumed_trace = SimulationTrace::default();
    for _ in 0..2 {
        scheduler.step(&mut resumed_world, &mut resumed_context, &mut resumed_trace);
    }
    let encoded = encode(snapshot(&resumed_world, &resumed_context, None, None)).unwrap();
    let restored = restore(decode(&encoded).unwrap()).unwrap();
    resumed_world = restored.world;
    resumed_context = restored.context;
    for _ in 2..6 {
        scheduler.step(&mut resumed_world, &mut resumed_context, &mut resumed_trace);
    }

    assert_eq!(resumed_world, uninterrupted_world);
    assert_eq!(resumed_context.snapshot(), uninterrupted_context.snapshot());
    assert_eq!(
        resumed_trace.replay_hash(),
        uninterrupted_trace.replay_hash()
    );
}

#[test]
fn inspector_and_event_query_are_read_only_and_deterministic() {
    let (world, context) = fixture();
    let mut trace = SimulationTrace::default();
    trace.push(TraceEvent {
        tick: replatform_simulation::Tick(3),
        name: "decision_selected",
        value: world.sims[0].id.0,
    });
    let before = context.snapshot();
    let inspection = inspect_sim(&world, &context, &trace, world.sims[0].id).unwrap();
    assert_eq!(inspection.sim.id, world.sims[0].id);
    assert_eq!(inspection.recent_events.len(), 1);
    let events = query_events(
        &trace,
        &EventFilter {
            tick: Some(replatform_simulation::Tick(3)),
            value: Some(world.sims[0].id.0),
            name: Some("decision_selected".to_owned()),
        },
    );
    assert_eq!(events.len(), 1);
    assert_eq!(context.snapshot(), before);
}
