use super::*;

#[test]
fn scheduled_work_rejects_new_entries_at_capacity_without_mutating_state() {
    let world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();
    for tick in 0..SCHEDULED_WORK_CAPACITY {
        context
            .due_activities
            .insert(Tick(tick as u64), BTreeSet::from([SimId(tick as u64 + 2)]));
    }

    assert!(!set_activity_level(
        &world,
        &mut context,
        &mut trace,
        SimId(1),
        ActivityLevel::NearBackground,
        ActivityTransitionReason::Scenario,
    ));
    assert!(!context.activities.contains_key(&SimId(1)));
    assert_eq!(
        scheduled_work_len(&context.due_activities),
        SCHEDULED_WORK_CAPACITY
    );
}

#[test]
fn background_work_rejects_new_entries_at_capacity() {
    let world = demo_world();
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
    for tick in 0..SCHEDULED_WORK_CAPACITY {
        context
            .background_events
            .insert(Tick(tick as u64), BTreeSet::from([SimId(tick as u64 + 2)]));
    }

    assert!(!schedule_background_event(
        &world,
        &mut context,
        SimId(1),
        Tick(SCHEDULED_WORK_CAPACITY as u64 + 1),
    ));
    assert_eq!(
        scheduled_work_len(&context.background_events),
        SCHEDULED_WORK_CAPACITY
    );
}

#[test]
fn different_seed_is_available_through_context_without_global_randomness() {
    let mut first = SimulationContext::new(SimulationSeed(1));
    let mut second = SimulationContext::new(SimulationSeed(2));

    assert_ne!(first.next_u64(), second.next_u64());
}

#[test]
fn trace_is_bounded_and_keeps_newest_events() {
    let mut trace = SimulationTrace::new(2);

    trace.push(TraceEvent {
        tick: Tick(1),
        name: "first",
        value: 1,
    });
    trace.push(TraceEvent {
        tick: Tick(2),
        name: "second",
        value: 2,
    });
    trace.push(TraceEvent {
        tick: Tick(3),
        name: "third",
        value: 3,
    });

    let events = trace.events().collect::<Vec<_>>();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].name, "second");
    assert_eq!(events[1].name, "third");
}
