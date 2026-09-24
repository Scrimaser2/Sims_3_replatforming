use super::*;

fn work_fixture() -> (WorldState, SimulationContext) {
    (demo_world(), SimulationContext::new(SimulationSeed(42)))
}

fn register_and_schedule(
    world: &WorldState,
    context: &mut SimulationContext,
    schedule_id: u64,
    start_tick: u64,
    completion_tick: u64,
) {
    assign_career(world, context, SimId(1), CareerId(7)).unwrap();
    register_work_definition(
        context,
        WorkDefinition {
            career_id: CareerId(7),
            work_unit_id: WorkUnitId(11),
        },
    )
    .unwrap();
    schedule_work(
        world,
        context,
        WorkSchedule::new(
            ScheduleId(schedule_id),
            SimId(1),
            CareerId(7),
            WorkUnitId(11),
            Tick(start_tick),
            Tick(completion_tick),
        ),
    )
    .unwrap();
}

#[test]
fn work_schedule_uses_game_time_and_applies_start_and_completion_once() {
    let (mut world, mut context) = work_fixture();
    let mut trace = SimulationTrace::default();
    register_and_schedule(&world, &mut context, 1, 10, 20);

    world.time.tick = Tick(10);
    advance_work_system(&mut world, &mut context, &mut trace);
    assert_eq!(
        context.work_schedules[&ScheduleId(1)].status,
        WorkStatus::Running
    );
    assert_eq!(
        trace
            .events()
            .filter(|event| event.name == "work_started")
            .count(),
        1
    );

    world.time.tick = Tick(20);
    advance_work_system(&mut world, &mut context, &mut trace);
    advance_work_system(&mut world, &mut context, &mut trace);
    assert_eq!(
        context.work_schedules[&ScheduleId(1)].status,
        WorkStatus::Completed
    );
    assert_eq!(
        trace
            .events()
            .filter(|event| event.name == "work_completed")
            .count(),
        1
    );
}

#[test]
fn background_fast_forward_matches_active_terminal_outcome_and_effect_trace() {
    let (mut active_world, mut active_context) = work_fixture();
    let (mut background_world, mut background_context) = work_fixture();
    register_and_schedule(&active_world, &mut active_context, 1, 10, 20);
    register_and_schedule(&background_world, &mut background_context, 1, 10, 20);
    let mut active_trace = SimulationTrace::default();
    let mut background_trace = SimulationTrace::default();

    active_world.time.tick = Tick(10);
    advance_work_system(&mut active_world, &mut active_context, &mut active_trace);
    active_world.time.tick = Tick(20);
    advance_work_system(&mut active_world, &mut active_context, &mut active_trace);

    background_world.time.tick = Tick(20);
    advance_work_system(
        &mut background_world,
        &mut background_context,
        &mut background_trace,
    );

    assert_eq!(
        active_context.work_schedules[&ScheduleId(1)].status,
        background_context.work_schedules[&ScheduleId(1)].status
    );
    let active_events = active_trace
        .events()
        .filter(|event| event.name.starts_with("work_"))
        .map(|event| event.name)
        .collect::<Vec<_>>();
    let background_events = background_trace
        .events()
        .filter(|event| event.name.starts_with("work_"))
        .map(|event| event.name)
        .collect::<Vec<_>>();
    assert_eq!(active_events, background_events);
}

#[test]
fn unavailable_interrupted_and_missed_schedules_are_terminal() {
    let (world, mut context) = work_fixture();
    let mut trace = SimulationTrace::default();
    schedule_work(
        &world,
        &mut context,
        WorkSchedule::new(
            ScheduleId(1),
            SimId(1),
            CareerId(7),
            WorkUnitId(11),
            Tick(1),
            Tick(2),
        ),
    )
    .unwrap();
    let mut world = world;
    world.time.tick = Tick(1);
    advance_work_system(&mut world, &mut context, &mut trace);
    assert_eq!(
        context.work_schedules[&ScheduleId(1)].status,
        WorkStatus::Unavailable
    );

    let (world, mut context) = work_fixture();
    register_and_schedule(&world, &mut context, 2, 1, 5);
    assert!(interrupt_work(
        &mut context,
        ScheduleId(2),
        &mut trace,
        Tick(0)
    ));
    assert_eq!(
        context.work_schedules[&ScheduleId(2)].status,
        WorkStatus::Interrupted
    );
    assert!(context.due_work.is_empty());
    assert_eq!(
        context.work_effects[&WorkTransitionKey {
            schedule_id: ScheduleId(2),
            transition: WorkTransition::WorkInterrupted,
        }],
        WorkEffect::Interrupted {
            schedule_id: ScheduleId(2),
            at: Tick(0),
        }
    );

    let (world, mut context) = work_fixture();
    register_and_schedule(&world, &mut context, 3, 1, 5);
    assert!(miss_work(&mut context, ScheduleId(3), &mut trace, Tick(1)));
    assert_eq!(
        context.work_schedules[&ScheduleId(3)].status,
        WorkStatus::Missed
    );
    assert!(context.due_work.is_empty());
}

#[test]
fn due_processing_marks_a_late_scheduled_work_missed_and_keeps_state_valid() {
    let (world, mut context) = work_fixture();
    register_and_schedule(&world, &mut context, 4, 1, 5);
    let mut world = world;
    let mut trace = SimulationTrace::default();
    world.time.tick = Tick(6);

    advance_work_system(&mut world, &mut context, &mut trace);

    assert_eq!(
        context.work_schedules[&ScheduleId(4)].status,
        WorkStatus::Missed
    );
    assert!(context.due_work.is_empty());
    assert!(validate_work_state(&world, &context).is_ok());
}

#[test]
fn work_effect_codec_rejects_duplicate_transition_keys() {
    let (_, context) = work_fixture();
    let key = WorkTransitionKey {
        schedule_id: ScheduleId(1),
        transition: WorkTransition::WorkCompleted,
    };
    let effect = WorkEffect::Completed {
        schedule_id: ScheduleId(1),
        at: Tick(2),
    };
    let mut snapshot = serde_json::to_value(context.snapshot()).unwrap();
    snapshot["work_effects"] = serde_json::json!([
        [
            serde_json::to_value(key).unwrap(),
            serde_json::to_value(effect).unwrap()
        ],
        [
            serde_json::to_value(key).unwrap(),
            serde_json::to_value(effect).unwrap()
        ]
    ]);

    assert!(serde_json::from_value::<SimulationContextSnapshot>(snapshot).is_err());
}
