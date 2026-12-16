use super::*;
use replatform_simulation::{
    assign_career, register_work_definition, schedule_work, CareerId, ScheduleId, WorkDefinition,
    WorkEffect, WorkSchedule, WorkStatus, WorkTransition, WorkTransitionKey, WorkUnitId,
};

#[test]
fn save_and_compaction_roundtrip_preserve_populated_work_state() {
    let (world, mut context) = fixture();
    assign_career(&world, &mut context, SimId(1), CareerId(7)).unwrap();
    register_work_definition(
        &mut context,
        WorkDefinition {
            career_id: CareerId(7),
            work_unit_id: WorkUnitId(11),
        },
    )
    .unwrap();
    schedule_work(
        &world,
        &mut context,
        WorkSchedule::new(
            ScheduleId(1),
            SimId(1),
            CareerId(7),
            WorkUnitId(11),
            Tick(10),
            Tick(20),
        ),
    )
    .unwrap();
    let payload = snapshot(&world, &context, None, None);
    let restored = restore(decode(&encode(payload.clone()).unwrap()).unwrap()).unwrap();
    assert_eq!(restored.context.work_assignments, context.work_assignments);
    assert_eq!(restored.context.work_schedules, context.work_schedules);

    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let materialized =
        materialize_compacted(&decode_compacted(&encode_compacted(&compacted).unwrap()).unwrap())
            .unwrap();
    assert_eq!(
        materialized.context.work_definitions,
        context.work_definitions
    );
    assert_eq!(materialized.context.work_schedules, context.work_schedules);
    assert_eq!(
        materialized.context.work_schedules[&ScheduleId(1)].status,
        WorkStatus::Scheduled
    );
}

#[test]
fn save_and_compaction_preserve_pending_running_and_terminal_work_effects() {
    let (world, mut context) = fixture();
    assign_career(&world, &mut context, SimId(1), CareerId(7)).unwrap();
    register_work_definition(
        &mut context,
        WorkDefinition {
            career_id: CareerId(7),
            work_unit_id: WorkUnitId(11),
        },
    )
    .unwrap();
    for (schedule_id, start_tick, completion_tick) in [(1, 10, 20), (2, 30, 40), (3, 50, 60)] {
        schedule_work(
            &world,
            &mut context,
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
    context
        .work_schedules
        .get_mut(&ScheduleId(1))
        .unwrap()
        .status = WorkStatus::Running;
    context
        .work_schedules
        .get_mut(&ScheduleId(2))
        .unwrap()
        .status = WorkStatus::Completed;
    context
        .work_schedules
        .get_mut(&ScheduleId(3))
        .unwrap()
        .status = WorkStatus::Missed;
    context.due_work.retain(|_, schedule_ids| {
        schedule_ids.remove(&ScheduleId(2));
        schedule_ids.remove(&ScheduleId(3));
        !schedule_ids.is_empty()
    });
    // Status x applied-transitions coherence (M-S-07b): Running requires
    // WorkStarted; Completed requires Started+Completed; Missed requires Missed.
    for (schedule_id, transition) in [
        (ScheduleId(1), WorkTransition::WorkStarted),
        (ScheduleId(2), WorkTransition::WorkStarted),
        (ScheduleId(3), WorkTransition::WorkMissed),
    ] {
        context.applied_work_transitions.insert(WorkTransitionKey {
            schedule_id,
            transition,
        });
    }
    let key = WorkTransitionKey {
        schedule_id: ScheduleId(2),
        transition: WorkTransition::WorkCompleted,
    };
    context.applied_work_transitions.insert(key);
    context.work_effects.insert(
        key,
        WorkEffect::Completed {
            schedule_id: ScheduleId(2),
            at: Tick(40),
        },
    );

    let payload = snapshot(&world, &context, None, None);
    let restored = restore(decode(&encode(payload.clone()).unwrap()).unwrap()).unwrap();
    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let materialized =
        materialize_compacted(&decode_compacted(&encode_compacted(&compacted).unwrap()).unwrap())
            .unwrap();

    let restored_context = restored.context.snapshot();
    for restored_context in [restored_context, materialized.context] {
        assert_eq!(restored_context.work_schedules, context.work_schedules);
        assert_eq!(restored_context.due_work, context.due_work);
        assert_eq!(restored_context.work_effects, context.work_effects);
        assert_eq!(
            restored_context.applied_work_transitions,
            context.applied_work_transitions
        );
    }
}

#[test]
fn save_validation_rejects_work_schedule_with_unknown_sim() {
    let (world, mut context) = fixture();
    context.work_schedules.insert(
        ScheduleId(1),
        WorkSchedule::new(
            ScheduleId(1),
            SimId(404),
            CareerId(7),
            WorkUnitId(11),
            Tick(1),
            Tick(2),
        ),
    );
    let payload = snapshot(&world, &context, None, None);
    assert!(matches!(
        encode(payload),
        Err(SaveError::InvalidPayload(message)) if message.contains("unknown Sim")
    ));
}

#[test]
fn save_validation_rejects_mismatched_work_map_identity() {
    let (world, mut context) = fixture();
    context.work_schedules.insert(
        ScheduleId(1),
        WorkSchedule::new(
            ScheduleId(2),
            SimId(1),
            CareerId(7),
            WorkUnitId(11),
            Tick(1),
            Tick(2),
        ),
    );
    let payload = snapshot(&world, &context, None, None);
    assert!(matches!(
        encode(payload),
        Err(SaveError::InvalidPayload(message))
            if message.contains("map key does not match embedded identity")
    ));
}

#[test]
fn save_validation_rejects_mismatched_work_effect_payload() {
    let (world, mut context) = fixture();
    context.work_schedules.insert(
        ScheduleId(1),
        WorkSchedule::new(
            ScheduleId(1),
            SimId(1),
            CareerId(7),
            WorkUnitId(11),
            Tick(1),
            Tick(2),
        ),
    );
    let key = WorkTransitionKey {
        schedule_id: ScheduleId(1),
        transition: WorkTransition::WorkStarted,
    };
    context.applied_work_transitions.insert(key);
    context.work_effects.insert(
        key,
        WorkEffect::Completed {
            schedule_id: ScheduleId(1),
            at: Tick(2),
        },
    );
    let payload = snapshot(&world, &context, None, None);
    assert!(matches!(
        encode(payload),
        Err(SaveError::InvalidPayload(message))
            if message.contains("unknown or unapplied transition")
    ));
}
