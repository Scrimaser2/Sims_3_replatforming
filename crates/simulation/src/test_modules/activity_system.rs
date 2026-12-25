use super::*;

#[test]
fn activity_levels_schedule_only_due_nonhistorical_work() {
    let mut world = demo_world();
    let sim_id = world.sims[0].id;
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();

    assert!(set_activity_level(
        &world,
        &mut context,
        &mut trace,
        sim_id,
        ActivityLevel::NearBackground,
        ActivityTransitionReason::Interest,
    ));
    assert!(!activity_is_due(&context, sim_id, Tick(9)));
    world.time.tick = Tick(10);
    advance_activity_system(&mut world, &mut context, &mut trace);
    assert_eq!(context.activities[&sim_id].next_due_tick, Some(Tick(20)));

    assert!(set_activity_level(
        &world,
        &mut context,
        &mut trace,
        sim_id,
        ActivityLevel::Historical,
        ActivityTransitionReason::Scenario,
    ));
    world.time.tick = Tick(20);
    advance_activity_system(&mut world, &mut context, &mut trace);
    assert_eq!(
        trace
            .events()
            .filter(|event| event.name == "activity_tick")
            .count(),
        1
    );
}

#[test]
fn background_event_wakes_only_background_sim_and_historical_is_removed_from_schedule() {
    let mut world = demo_world();
    let sim_id = world.sims[0].id;
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();

    assert!(set_activity_level(
        &world,
        &mut context,
        &mut trace,
        sim_id,
        ActivityLevel::Background,
        ActivityTransitionReason::Event,
    ));
    assert!(schedule_background_event(
        &world,
        &mut context,
        sim_id,
        Tick(5),
    ));
    world.time.tick = Tick(5);
    let _ = advance_background_social(&mut world, &mut context, &mut trace);
    assert!(trace
        .events()
        .any(|event| event.name == "background_event_tick"));

    assert!(set_activity_level(
        &world,
        &mut context,
        &mut trace,
        sim_id,
        ActivityLevel::Historical,
        ActivityTransitionReason::Scenario,
    ));
    assert_eq!(context.activities[&sim_id].level, ActivityLevel::Historical);
    assert!(!context
        .due_activities
        .values()
        .any(|ids| ids.contains(&sim_id)));
    assert!(!context
        .background_events
        .values()
        .any(|ids| ids.contains(&sim_id)));
    assert!(!schedule_background_event(
        &world,
        &mut context,
        sim_id,
        Tick(6),
    ));
}
