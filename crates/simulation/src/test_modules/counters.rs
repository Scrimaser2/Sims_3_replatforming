use super::*;

#[test]
fn work_counters_observe_historical_action_visits_without_changing_replay_hash() {
    let mut world = demo_world();
    let sim_id = world.sims[0].id;
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.activities.insert(
        sim_id,
        ActivityState {
            level: ActivityLevel::Historical,
            next_due_tick: None,
        },
    );
    let mut counted_trace = SimulationTrace::default();
    advance_action_queues(&mut world, &mut context, &mut counted_trace);

    let mut plain_trace = SimulationTrace::default();
    plain_trace.push(TraceEvent {
        tick: Tick(0),
        name: "sentinel",
        value: 42,
    });
    let mut counted_hash_trace = SimulationTrace::default();
    counted_hash_trace.push(TraceEvent {
        tick: Tick(0),
        name: "sentinel",
        value: 42,
    });

    assert_eq!(counted_trace.work_counters().action_entities_visited, 1);
    assert_eq!(counted_trace.work_counters().historical_entities_visited, 1);
    assert_eq!(plain_trace.replay_hash(), counted_hash_trace.replay_hash());
}

#[test]
fn scheduler_work_counters_are_deterministic_for_equal_steps() {
    let mut first_world = demo_world();
    let mut second_world = first_world.clone();
    let mut first_context = SimulationContext::new(SimulationSeed(42));
    let mut second_context = SimulationContext::new(SimulationSeed(42));
    let mut first_trace = SimulationTrace::default();
    let mut second_trace = SimulationTrace::default();
    let scheduler =
        Scheduler::default().with_phase_system(SimulationPhase::Actions, advance_action_queues);
    let second_scheduler =
        Scheduler::default().with_phase_system(SimulationPhase::Actions, advance_action_queues);

    scheduler.step(&mut first_world, &mut first_context, &mut first_trace);
    second_scheduler.step(&mut second_world, &mut second_context, &mut second_trace);

    assert_eq!(first_trace.work_counters(), second_trace.work_counters());
    assert_eq!(first_trace.replay_hash(), second_trace.replay_hash());
    assert_eq!(first_world, second_world);
    assert_eq!(first_context.snapshot(), second_context.snapshot());
}
