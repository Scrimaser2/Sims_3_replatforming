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
fn set_activity_level_replaces_stale_due_entries_and_clears_them() {
    let world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();
    let due_ticks_for_sim = |context: &SimulationContext| {
        context
            .due_activities
            .iter()
            .filter(|(_, sim_ids)| sim_ids.contains(&SimId(1)))
            .map(|(tick, _)| *tick)
            .collect::<Vec<_>>()
    };

    assert!(set_activity_level(
        &world,
        &mut context,
        &mut trace,
        SimId(1),
        ActivityLevel::Active,
        ActivityTransitionReason::Scenario,
    ));
    assert_eq!(due_ticks_for_sim(&context), vec![Tick(1)]);

    // Changing level removes the old due tick instead of accumulating both.
    assert!(set_activity_level(
        &world,
        &mut context,
        &mut trace,
        SimId(1),
        ActivityLevel::NearBackground,
        ActivityTransitionReason::Scenario,
    ));
    assert_eq!(due_ticks_for_sim(&context), vec![Tick(10)]);
    assert_eq!(scheduled_work_len(&context.due_activities), 1);
    assert_eq!(context.activities[&SimId(1)].next_due_tick, Some(Tick(10)));

    // Levels without a period clear the due index entry entirely.
    assert!(set_activity_level(
        &world,
        &mut context,
        &mut trace,
        SimId(1),
        ActivityLevel::Background,
        ActivityTransitionReason::Scenario,
    ));
    assert!(due_ticks_for_sim(&context).is_empty());
    assert_eq!(context.activities[&SimId(1)].next_due_tick, None);

    assert!(set_activity_level(
        &world,
        &mut context,
        &mut trace,
        SimId(1),
        ActivityLevel::Historical,
        ActivityTransitionReason::Scenario,
    ));
    assert_eq!(
        context.activities[&SimId(1)].level,
        ActivityLevel::Historical
    );
    assert_eq!(context.activities[&SimId(1)].next_due_tick, None);
    assert!(context.due_activities.is_empty());

    // Even manually duplicated stale entries collapse to the new one.
    context
        .due_activities
        .insert(Tick(50), BTreeSet::from([SimId(1)]));
    context
        .due_activities
        .insert(Tick(60), BTreeSet::from([SimId(1)]));
    assert!(set_activity_level(
        &world,
        &mut context,
        &mut trace,
        SimId(1),
        ActivityLevel::Active,
        ActivityTransitionReason::Scenario,
    ));
    assert_eq!(due_ticks_for_sim(&context), vec![Tick(1)]);
}

#[test]
fn set_activity_level_capacity_guard_allows_replacement_but_not_new_entries() {
    let mut world = demo_world();
    let mut other_sim = world.sims[0].clone();
    other_sim.id = SimId(2);
    world.sims.push(other_sim);
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();
    assert!(set_activity_level(
        &world,
        &mut context,
        &mut trace,
        SimId(1),
        ActivityLevel::Active,
        ActivityTransitionReason::Scenario,
    ));
    for tick in 0..(SCHEDULED_WORK_CAPACITY as u64 - 1) {
        context
            .due_activities
            .insert(Tick(100 + tick), BTreeSet::from([SimId(tick + 10)]));
    }
    assert_eq!(
        scheduled_work_len(&context.due_activities),
        SCHEDULED_WORK_CAPACITY
    );

    // Replacement is net-zero, so it succeeds and keeps exactly one entry.
    assert!(set_activity_level(
        &world,
        &mut context,
        &mut trace,
        SimId(1),
        ActivityLevel::NearBackground,
        ActivityTransitionReason::Scenario,
    ));
    assert_eq!(
        scheduled_work_len(&context.due_activities),
        SCHEDULED_WORK_CAPACITY
    );
    let sim_due_ticks = context
        .due_activities
        .iter()
        .filter(|(_, sim_ids)| sim_ids.contains(&SimId(1)))
        .map(|(tick, _)| *tick)
        .collect::<Vec<_>>();
    assert_eq!(sim_due_ticks, vec![Tick(10)]);

    // Negative control: a net-new entry at capacity is still rejected
    // without mutating state.
    assert!(!set_activity_level(
        &world,
        &mut context,
        &mut trace,
        SimId(2),
        ActivityLevel::Active,
        ActivityTransitionReason::Scenario,
    ));
    assert!(!context.activities.contains_key(&SimId(2)));
    assert_eq!(
        scheduled_work_len(&context.due_activities),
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
