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
fn schedule_work_rejects_terminal_statuses_and_indexes_only_active_ones() {
    // Positive control: Scheduled and Running are indexed as due.
    for status in [WorkStatus::Scheduled, WorkStatus::Running] {
        let (world, mut context) = work_fixture();
        let mut schedule = WorkSchedule::new(
            ScheduleId(1),
            SimId(1),
            CareerId(7),
            WorkUnitId(11),
            Tick(10),
            Tick(20),
        );
        schedule.status = status;
        assert_eq!(schedule_work(&world, &mut context, schedule), Ok(()));
        assert!(context.work_schedules.contains_key(&ScheduleId(1)));
        assert!(context
            .due_work
            .values()
            .any(|ids| ids.contains(&ScheduleId(1))));
    }

    for status in [
        WorkStatus::Completed,
        WorkStatus::Missed,
        WorkStatus::Interrupted,
        WorkStatus::Unavailable,
    ] {
        let (world, mut context) = work_fixture();
        let mut schedule = WorkSchedule::new(
            ScheduleId(1),
            SimId(1),
            CareerId(7),
            WorkUnitId(11),
            Tick(10),
            Tick(20),
        );
        schedule.status = status;
        assert_eq!(
            schedule_work(&world, &mut context, schedule),
            Err(WorkScheduleError::TerminalStatus)
        );
        assert!(context.work_schedules.is_empty());
        assert!(context.due_work.is_empty());
    }
}

#[test]
fn work_validator_retains_terminal_history_of_deceased_sim() {
    let (mut world, mut context) = work_fixture();
    register_and_schedule(&world, &mut context, 1, 1, 5);
    context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Newborn,
            death_tick: None,
            death_cause: None,
        },
    );
    world.time.tick = Tick(1);
    let mut trace = SimulationTrace::default();
    assert!(miss_work(&mut context, ScheduleId(1), &mut trace, Tick(1)));
    assert!(validate_work_state(&world, &context).is_ok());

    // Positive control: retire_sim retains the terminal schedule as history.
    assert_eq!(
        retire_sim(
            &mut world,
            &mut context,
            SimId(1),
            DeathCause::Scenario,
            Tick(1),
            &mut trace,
        )
        .unwrap(),
        LifecycleApplyResult::Applied
    );
    assert!(!world.sims.iter().any(|sim| sim.id == SimId(1)));
    assert_eq!(
        context.work_schedules[&ScheduleId(1)].status,
        WorkStatus::Missed
    );
    assert!(validate_work_state(&world, &context).is_ok());

    // Negative controls: active statuses for the deceased Sim are rejected,
    // as is terminal history pointing at an unknown Sim.
    for status in [WorkStatus::Scheduled, WorkStatus::Running] {
        context
            .work_schedules
            .get_mut(&ScheduleId(1))
            .unwrap()
            .status = status;
        assert!(validate_work_state(&world, &context).is_err());
    }
    context
        .work_schedules
        .get_mut(&ScheduleId(1))
        .unwrap()
        .status = WorkStatus::Missed;
    context
        .work_schedules
        .get_mut(&ScheduleId(1))
        .unwrap()
        .sim_id = SimId(999);
    assert_eq!(
        validate_work_state(&world, &context),
        Err("work state references an unknown Sim")
    );
}

#[test]
fn work_validator_enforces_status_transition_matrix() {
    fn fixture(
        status: WorkStatus,
        transitions: &[WorkTransition],
    ) -> (WorldState, SimulationContext) {
        let (world, mut context) = work_fixture();
        context.work_schedules.insert(
            ScheduleId(1),
            WorkSchedule {
                id: ScheduleId(1),
                sim_id: SimId(1),
                career_id: CareerId(7),
                work_unit_id: WorkUnitId(11),
                start_tick: Tick(0),
                completion_tick: Tick(10),
                status,
            },
        );
        for transition in transitions {
            let key = WorkTransitionKey {
                schedule_id: ScheduleId(1),
                transition: *transition,
            };
            context.applied_work_transitions.insert(key);
            context
                .work_effects
                .insert(key, work_effect_for_test(*transition));
        }
        (world, context)
    }

    fn work_effect_for_test(transition: WorkTransition) -> WorkEffect {
        match transition {
            WorkTransition::WorkStarted => WorkEffect::Started {
                schedule_id: ScheduleId(1),
                at: Tick(0),
            },
            WorkTransition::WorkCompleted => WorkEffect::Completed {
                schedule_id: ScheduleId(1),
                at: Tick(10),
            },
            WorkTransition::WorkMissed => WorkEffect::Missed {
                schedule_id: ScheduleId(1),
                at: Tick(0),
            },
            WorkTransition::WorkInterrupted => WorkEffect::Interrupted {
                schedule_id: ScheduleId(1),
                at: Tick(0),
            },
            WorkTransition::WorkUnavailable => WorkEffect::Unavailable {
                schedule_id: ScheduleId(1),
                at: Tick(0),
            },
        }
    }

    use WorkTransition::{
        WorkCompleted, WorkInterrupted, WorkMissed, WorkStarted, WorkUnavailable,
    };
    let valid_cases: &[(WorkStatus, &[WorkTransition])] = &[
        (WorkStatus::Scheduled, &[]),
        (WorkStatus::Running, &[WorkStarted]),
        (WorkStatus::Completed, &[WorkStarted, WorkCompleted]),
        (WorkStatus::Missed, &[WorkMissed]),
        (WorkStatus::Interrupted, &[WorkInterrupted]),
        (WorkStatus::Interrupted, &[WorkStarted, WorkInterrupted]),
        (WorkStatus::Unavailable, &[WorkUnavailable]),
        (WorkStatus::Unavailable, &[WorkStarted, WorkUnavailable]),
    ];
    for (status, transitions) in valid_cases {
        let (world, context) = fixture(*status, transitions);
        assert_eq!(
            validate_work_state(&world, &context),
            Ok(()),
            "valid case {status:?} {transitions:?}"
        );
    }

    let invalid_cases: &[(WorkStatus, &[WorkTransition])] = &[
        (WorkStatus::Scheduled, &[WorkStarted]),
        (WorkStatus::Scheduled, &[WorkCompleted]),
        (WorkStatus::Running, &[]),
        (WorkStatus::Running, &[WorkStarted, WorkCompleted]),
        (WorkStatus::Running, &[WorkMissed]),
        (WorkStatus::Completed, &[WorkCompleted]),
        (WorkStatus::Completed, &[WorkStarted]),
        (WorkStatus::Completed, &[WorkStarted, WorkMissed]),
        (
            WorkStatus::Completed,
            &[WorkStarted, WorkCompleted, WorkInterrupted],
        ),
        (WorkStatus::Missed, &[WorkStarted, WorkMissed]),
        (WorkStatus::Missed, &[WorkInterrupted]),
        (WorkStatus::Interrupted, &[WorkCompleted]),
        (WorkStatus::Unavailable, &[]),
    ];
    for (status, transitions) in invalid_cases {
        let (world, context) = fixture(*status, transitions);
        assert_eq!(
            validate_work_state(&world, &context),
            Err("work schedule status disagrees with applied transitions"),
            "invalid case {status:?} {transitions:?}"
        );
    }

    // Negative control for the pre-existing due-index rule: a coherent
    // terminal schedule must not remain due.
    let (world, mut context) = fixture(WorkStatus::Completed, &[WorkStarted, WorkCompleted]);
    context
        .due_work
        .entry(Tick(0))
        .or_default()
        .insert(ScheduleId(1));
    assert!(validate_work_state(&world, &context).is_err());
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
