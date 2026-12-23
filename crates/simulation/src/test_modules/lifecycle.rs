use super::*;

#[test]
fn birth_is_idempotent_and_stage_advances_from_game_time() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 2,
        elder_ticks: 5,
    };
    let mut newborn = world.sims[0].clone();
    newborn.id = SimId(2);

    assert_eq!(
        register_birth(&mut world, &mut context, newborn.clone(), Tick(0)).unwrap(),
        LifecycleApplyResult::Applied
    );
    assert_eq!(
        register_birth(&mut world, &mut context, newborn, Tick(0)).unwrap(),
        LifecycleApplyResult::AlreadyApplied
    );
    world.time = GameTime::new(Tick(2));
    let mut trace = SimulationTrace::default();
    assert_eq!(advance_lifecycle(&world, &mut context, &mut trace), 1);
    assert_eq!(context.lifecycle.records[&SimId(2)].stage, LifeStage::Adult);
    assert!(validate_lifecycle_state(&world, &context).is_ok());
}

#[test]
fn retirement_cleans_active_runtime_state_and_is_idempotent() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut retiring = world.sims[0].clone();
    retiring.id = SimId(2);
    register_birth(&mut world, &mut context, retiring, Tick(0)).unwrap();
    context.activities.insert(
        SimId(2),
        ActivityState {
            level: ActivityLevel::Active,
            next_due_tick: Some(Tick(1)),
        },
    );
    context
        .due_activities
        .insert(Tick(1), BTreeSet::from([SimId(2)]));
    context
        .background_events
        .insert(Tick(2), BTreeSet::from([SimId(2)]));
    context.sim_lots.insert(SimId(2), LotId(1));
    context.traits.insert(SimId(2), Traits::default());
    context.identities.insert(
        SimId(2),
        SimIdentity {
            display_name: "Retiring".to_owned(),
        },
    );
    world.sim_positions.insert(SimId(2), CellId(1));
    let mut trace = SimulationTrace::default();

    assert_eq!(
        retire_sim(
            &mut world,
            &mut context,
            SimId(2),
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        )
        .unwrap(),
        LifecycleApplyResult::Applied
    );
    assert!(!world.sims.iter().any(|sim| sim.id == SimId(2)));
    assert!(!world.sim_positions.contains_key(&SimId(2)));
    assert!(!context.activities.contains_key(&SimId(2)));
    assert!(!context
        .due_activities
        .values()
        .flatten()
        .any(|id| *id == SimId(2)));
    assert!(!context
        .background_events
        .values()
        .flatten()
        .any(|id| *id == SimId(2)));
    assert!(!context.identities.contains_key(&SimId(2)));
    assert_eq!(
        context.lifecycle.records[&SimId(2)].death_cause,
        Some(DeathCause::Scenario)
    );
    assert_eq!(
        retire_sim(
            &mut world,
            &mut context,
            SimId(2),
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        )
        .unwrap(),
        LifecycleApplyResult::AlreadyApplied
    );
}

#[test]
fn retirement_rejects_full_event_ledger_without_mutation() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut retiring = world.sims[0].clone();
    retiring.id = SimId(2);
    register_birth(&mut world, &mut context, retiring, Tick(0)).unwrap();
    for index in 0..(LIFECYCLE_EVENT_CAPACITY - context.lifecycle.events.len()) {
        context.lifecycle.events.insert(
            LifecycleEventKey::Birth(SimId(10_000 + index as u64)),
            Tick(0),
        );
    }
    let mut trace = SimulationTrace::default();

    assert_eq!(
        retire_sim(
            &mut world,
            &mut context,
            SimId(2),
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        ),
        Err(LifecycleError::CapacityExceeded)
    );
    assert!(world.sims.iter().any(|sim| sim.id == SimId(2)));
    assert_eq!(context.lifecycle.records[&SimId(2)].death_tick, None);
    assert!(!context
        .lifecycle
        .events
        .contains_key(&LifecycleEventKey::Death(SimId(2))));
    assert!(trace.events().next().is_none());
}

#[test]
fn retirement_rejects_invalid_death_tick_without_mutation() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut retiring = world.sims[0].clone();
    retiring.id = SimId(2);
    register_birth(&mut world, &mut context, retiring, Tick(0)).unwrap();
    world.time = GameTime::new(Tick(1));
    let mut trace = SimulationTrace::default();

    assert_eq!(
        retire_sim(
            &mut world,
            &mut context,
            SimId(2),
            DeathCause::Scenario,
            Tick(2),
            &mut trace,
        ),
        Err(LifecycleError::InvalidDeathTick)
    );
    assert!(world.sims.iter().any(|sim| sim.id == SimId(2)));
    assert_eq!(context.lifecycle.records[&SimId(2)].death_tick, None);
    assert!(trace.events().next().is_none());
}

fn registered_second_sim() -> (WorldState, SimulationContext) {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut retiring = world.sims[0].clone();
    retiring.id = SimId(2);
    register_birth(&mut world, &mut context, retiring, Tick(0)).unwrap();
    (world, context)
}

fn schedule_with_transition(
    context: &mut SimulationContext,
    id: ScheduleId,
    status: WorkStatus,
    transition: WorkTransition,
) {
    context.work_schedules.insert(
        id,
        WorkSchedule {
            id,
            sim_id: SimId(2),
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
            start_tick: Tick(0),
            completion_tick: Tick(0),
            status,
        },
    );
    let key = WorkTransitionKey {
        schedule_id: id,
        transition,
    };
    context.applied_work_transitions.insert(key);
    context.work_effects.insert(
        key,
        match transition {
            WorkTransition::WorkStarted => WorkEffect::Started {
                schedule_id: id,
                at: Tick(0),
            },
            WorkTransition::WorkCompleted => WorkEffect::Completed {
                schedule_id: id,
                at: Tick(0),
            },
            WorkTransition::WorkMissed => WorkEffect::Missed {
                schedule_id: id,
                at: Tick(0),
            },
            WorkTransition::WorkInterrupted => WorkEffect::Interrupted {
                schedule_id: id,
                at: Tick(0),
            },
            WorkTransition::WorkUnavailable => WorkEffect::Unavailable {
                schedule_id: id,
                at: Tick(0),
            },
        },
    );
}

#[test]
fn retirement_reclaims_terminal_schedules_and_cleans_due_work() {
    let (mut world, mut context) = registered_second_sim();
    schedule_with_transition(
        &mut context,
        ScheduleId(1),
        WorkStatus::Missed,
        WorkTransition::WorkMissed,
    );
    schedule_with_transition(
        &mut context,
        ScheduleId(2),
        WorkStatus::Interrupted,
        WorkTransition::WorkInterrupted,
    );
    schedule_with_transition(
        &mut context,
        ScheduleId(3),
        WorkStatus::Unavailable,
        WorkTransition::WorkUnavailable,
    );
    context
        .due_work
        .insert(Tick(0), BTreeSet::from([ScheduleId(1), ScheduleId(2)]));
    let mut trace = SimulationTrace::default();

    assert_eq!(
        retire_sim(
            &mut world,
            &mut context,
            SimId(2),
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        )
        .unwrap(),
        LifecycleApplyResult::Applied
    );
    assert!(!world.sims.iter().any(|sim| sim.id == SimId(2)));
    assert_eq!(
        context.work_schedules[&ScheduleId(1)].status,
        WorkStatus::Missed
    );
    assert_eq!(
        context.work_schedules[&ScheduleId(2)].status,
        WorkStatus::Interrupted
    );
    assert_eq!(
        context.work_schedules[&ScheduleId(3)].status,
        WorkStatus::Unavailable
    );
    assert!(!context
        .due_work
        .values()
        .flatten()
        .any(|id| *id == ScheduleId(1) || *id == ScheduleId(2)));
    assert!(validate_lifecycle_state(&world, &context).is_ok());
}

#[test]
fn retirement_rejects_scheduled_and_running_work_without_mutation() {
    for status in [WorkStatus::Scheduled, WorkStatus::Running] {
        let (mut world, mut context) = registered_second_sim();
        context.work_schedules.insert(
            ScheduleId(1),
            WorkSchedule {
                id: ScheduleId(1),
                sim_id: SimId(2),
                career_id: CareerId(1),
                work_unit_id: WorkUnitId(1),
                start_tick: Tick(0),
                completion_tick: Tick(1),
                status,
            },
        );
        let mut trace = SimulationTrace::default();

        assert_eq!(
            retire_sim(
                &mut world,
                &mut context,
                SimId(2),
                DeathCause::Scenario,
                Tick(0),
                &mut trace,
            ),
            Err(LifecycleError::ActiveWorkReference(SimId(2)))
        );
        assert!(world.sims.iter().any(|sim| sim.id == SimId(2)));
        assert_eq!(context.lifecycle.records[&SimId(2)].death_tick, None);
        assert!(trace.events().next().is_none());
    }
}

#[test]
fn retirement_requires_completed_income_settlement_before_death() {
    let (mut world, mut context) = registered_second_sim();
    schedule_with_transition(
        &mut context,
        ScheduleId(1),
        WorkStatus::Completed,
        WorkTransition::WorkCompleted,
    );
    open_account(&world, &mut context, HouseholdId(1), Money(10)).unwrap();
    let mut trace = SimulationTrace::default();

    assert_eq!(
        retire_sim(
            &mut world,
            &mut context,
            SimId(2),
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        ),
        Err(LifecycleError::PendingWorkIncome(SimId(2)))
    );
    assert!(world.sims.iter().any(|sim| sim.id == SimId(2)));
    assert_eq!(context.lifecycle.records[&SimId(2)].death_tick, None);

    assert_eq!(
        apply_work_income(
            &world,
            &mut context,
            ScheduleId(1),
            EconomicTransactionId(1),
            Money(7),
        )
        .unwrap(),
        EconomicApplyResult::Applied { balance: Money(17) }
    );
    assert_eq!(
        retire_sim(
            &mut world,
            &mut context,
            SimId(2),
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        )
        .unwrap(),
        LifecycleApplyResult::Applied
    );
    assert_eq!(account_balance(&context, HouseholdId(1)), Money(17));
    assert!(validate_lifecycle_state(&world, &context).is_ok());
    assert!(validate_economy_state(&world, &context).is_ok());
}

#[test]
fn lifecycle_validator_rejects_future_death_tick_and_stage_mismatch() {
    let (mut world, mut context) = registered_second_sim();
    assert!(validate_lifecycle_state(&world, &context).is_ok());

    context.lifecycle.records.get_mut(&SimId(2)).unwrap().stage = LifeStage::Adult;
    assert_eq!(
        validate_lifecycle_state(&world, &context),
        Err("lifecycle stage disagrees with policy")
    );
    context.lifecycle.records.get_mut(&SimId(2)).unwrap().stage = LifeStage::Newborn;
    assert!(validate_lifecycle_state(&world, &context).is_ok());

    let mut trace = SimulationTrace::default();
    retire_sim(
        &mut world,
        &mut context,
        SimId(2),
        DeathCause::Scenario,
        Tick(0),
        &mut trace,
    )
    .unwrap();
    assert!(validate_lifecycle_state(&world, &context).is_ok());

    let record = context.lifecycle.records.get_mut(&SimId(2)).unwrap();
    record.death_tick = Some(Tick(5));
    context
        .lifecycle
        .events
        .insert(LifecycleEventKey::Death(SimId(2)), Tick(5));
    assert_eq!(
        validate_lifecycle_state(&world, &context),
        Err("lifecycle death tick is in the future")
    );

    let record = context.lifecycle.records.get_mut(&SimId(2)).unwrap();
    record.death_tick = Some(Tick(0));
    record.stage = LifeStage::Elder;
    context
        .lifecycle
        .events
        .insert(LifecycleEventKey::Death(SimId(2)), Tick(0));
    assert_eq!(
        validate_lifecycle_state(&world, &context),
        Err("lifecycle stage disagrees with policy")
    );
}
