use super::*;

fn two_member_household() -> (WorldState, SimulationContext) {
    let mut world = demo_world();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: VecDeque::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    context.lifecycle.records.insert(
        SimId(2),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    (world, context)
}

#[test]
fn estate_retains_household_assets_and_is_idempotent() {
    let (mut world, mut context) = two_member_household();
    open_account(&world, &mut context, HouseholdId(1), Money(25)).unwrap();
    context.household_homes.insert(HouseholdId(1), LotId(7));
    let decision = plan_estate(&world, &context, SimId(1)).unwrap();
    assert_eq!(decision.beneficiary, Some(SimId(2)));
    assert_eq!(
        decision.disposition,
        EstateDisposition::RetainHouseholdAssets
    );
    let mut trace = SimulationTrace::default();

    assert_eq!(
        apply_estate(
            &mut world,
            &mut context,
            decision,
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        )
        .unwrap(),
        EstateApplyResult::Applied
    );
    assert_eq!(account_balance(&context, HouseholdId(1)), Money(25));
    assert_eq!(household_home(&context, HouseholdId(1)), Some(LotId(7)));
    assert_eq!(
        world.sims.iter().map(|sim| sim.id).collect::<Vec<_>>(),
        vec![SimId(2)]
    );
    assert_eq!(context.estate_decisions.get(&SimId(1)), Some(&decision));
    assert_eq!(
        apply_estate(
            &mut world,
            &mut context,
            decision,
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        )
        .unwrap(),
        EstateApplyResult::AlreadyApplied
    );
}

#[test]
fn estate_rejections_are_typed_and_non_mutating() {
    let (world, context) = two_member_household();
    let mut work_context = SimulationContext::from_snapshot(context.snapshot());
    work_context.work_schedules.insert(
        ScheduleId(1),
        WorkSchedule {
            id: ScheduleId(1),
            sim_id: SimId(1),
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
            start_tick: Tick(0),
            completion_tick: Tick(2),
            status: WorkStatus::Scheduled,
        },
    );
    let active_work = plan_estate(&world, &work_context, SimId(1)).unwrap();
    assert_eq!(active_work.disposition, EstateDisposition::ActiveWork);
    let mut unchanged_world = world.clone();
    let mut trace = SimulationTrace::default();
    assert_eq!(
        apply_estate(
            &mut unchanged_world,
            &mut work_context,
            active_work,
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        ),
        Err(EstateApplyError::Rejected(EstateDisposition::ActiveWork))
    );
    assert_eq!(unchanged_world, world);

    let mut sole_world = demo_world();
    let mut sole_context = SimulationContext::new(SimulationSeed(42));
    sole_context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    open_account(&sole_world, &mut sole_context, HouseholdId(1), Money(1)).unwrap();
    let sole = plan_estate(&sole_world, &sole_context, SimId(1)).unwrap();
    assert_eq!(sole.disposition, EstateDisposition::SoleMemberEconomy);
    assert_eq!(
        apply_estate(
            &mut sole_world,
            &mut sole_context,
            sole,
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        ),
        Err(EstateApplyError::Rejected(
            EstateDisposition::SoleMemberEconomy
        ))
    );
    assert_eq!(sole_world.sims.len(), 1);
    assert!(sole_context.estate_decisions.is_empty());
}

#[test]
fn last_member_death_retains_empty_household_and_structural_home() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    context.household_homes.insert(HouseholdId(1), LotId(7));

    let decision = plan_estate(&world, &context, SimId(1)).unwrap();
    assert_eq!(decision.beneficiary, None);
    assert_eq!(
        decision.disposition,
        EstateDisposition::RetainEmptyHousehold
    );
    let mut trace = SimulationTrace::default();
    assert_eq!(
        apply_estate(
            &mut world,
            &mut context,
            decision,
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        )
        .unwrap(),
        EstateApplyResult::Applied
    );

    assert!(world.sims.is_empty());
    assert_eq!(world.households.len(), 1);
    assert_eq!(household_home(&context, HouseholdId(1)), Some(LotId(7)));
    assert_eq!(context.estate_decisions.get(&SimId(1)), Some(&decision));
    assert!(validate_estate_decisions(&world, &context).is_ok());
}

#[test]
fn estate_rejects_dangling_home_before_mutation() {
    let (mut world, mut context) = two_member_household();
    context.household_homes.insert(HouseholdId(99), LotId(7));
    let decision = plan_estate(&world, &context, SimId(1)).unwrap();
    let original_world = world.clone();
    let original_context = context.snapshot();
    let mut trace = SimulationTrace::default();

    assert_eq!(
        apply_estate(
            &mut world,
            &mut context,
            decision,
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        ),
        Err(EstateApplyError::InvalidHouseholdState)
    );
    assert_eq!(world, original_world);
    assert_eq!(context.snapshot(), original_context);
    assert!(trace.events().next().is_none());
}

#[test]
fn estate_distinguishes_pending_and_settled_work() {
    let (world, mut context) = two_member_household();
    let schedule = WorkSchedule {
        id: ScheduleId(1),
        sim_id: SimId(1),
        career_id: CareerId(1),
        work_unit_id: WorkUnitId(1),
        start_tick: Tick(0),
        completion_tick: Tick(2),
        status: WorkStatus::Completed,
    };
    context.work_schedules.insert(schedule.id, schedule);
    let pending = plan_estate(&world, &context, SimId(1)).unwrap();
    assert_eq!(pending.disposition, EstateDisposition::PendingIncome);
    context.economy.applied_events.insert(
        EconomicEventKey::WorkCompletion(WorkTransitionKey {
            schedule_id: schedule.id,
            transition: WorkTransition::WorkCompleted,
        }),
        EconomicTransactionId(1),
    );
    let settled = plan_estate(&world, &context, SimId(1)).unwrap();
    // Settled terminal work is reclaimable at death, so the household
    // disposition (with its beneficiary) governs instead of SettledWork.
    assert_eq!(
        settled.disposition,
        EstateDisposition::RetainHouseholdAssets
    );
    assert_eq!(settled.beneficiary, Some(SimId(2)));
}

fn completed_schedule(context: &mut SimulationContext, completion_tick: Tick) {
    let schedule = WorkSchedule {
        id: ScheduleId(1),
        sim_id: SimId(1),
        career_id: CareerId(1),
        work_unit_id: WorkUnitId(1),
        start_tick: Tick(0),
        completion_tick,
        status: WorkStatus::Completed,
    };
    context.work_schedules.insert(schedule.id, schedule);
    let key = WorkTransitionKey {
        schedule_id: ScheduleId(1),
        transition: WorkTransition::WorkCompleted,
    };
    context.applied_work_transitions.insert(key);
    context.work_effects.insert(
        key,
        WorkEffect::Completed {
            schedule_id: ScheduleId(1),
            at: completion_tick,
        },
    );
}

#[test]
fn estate_validator_accepts_stable_facts_policy_tamper_boundary() {
    // TASK-110 / TASK-105 N2 characterization: restore validation is
    // deliberately limited to facts that cannot change after application.
    // A tampered beneficiary that is still *known* passes; an unknown
    // beneficiary is rejected. The stronger application-time facts
    // (membership, active household) are enforced by plan/apply only,
    // because a beneficiary may legitimately die or move afterwards.
    let (mut world, mut context) = two_member_household();
    context.lifecycle.policy.newborn_ticks = 0;
    context.household_homes.insert(HouseholdId(1), LotId(7));
    let mut trace = SimulationTrace::default();
    let decision = plan_estate(&world, &context, SimId(1)).unwrap();
    apply_estate(
        &mut world,
        &mut context,
        decision,
        DeathCause::Scenario,
        Tick(0),
        &mut trace,
    )
    .unwrap();

    world.sims.push(Sim {
        id: SimId(9),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: VecDeque::new(),
        next_action_id: 1,
    });
    context.lifecycle.records.insert(
        SimId(9),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );

    let mut tampered = decision;
    tampered.beneficiary = Some(SimId(9));
    context.estate_decisions.insert(SimId(1), tampered);
    assert!(validate_estate_decisions(&world, &context).is_ok());

    // Negative control: a beneficiary that is neither active nor in the
    // lifecycle history is rejected.
    tampered.beneficiary = Some(SimId(77));
    context.estate_decisions.insert(SimId(1), tampered);
    assert!(validate_estate_decisions(&world, &context).is_err());
}

#[test]
fn beneficiary_second_death_keeps_estate_decisions_valid() {
    let (mut world, mut context) = two_member_household();
    // Keep the fixture's Adult stages coherent with the lifecycle policy.
    context.lifecycle.policy.newborn_ticks = 0;
    context.household_homes.insert(HouseholdId(1), LotId(7));
    let mut trace = SimulationTrace::default();
    let first = plan_estate(&world, &context, SimId(1)).unwrap();
    assert_eq!(
        apply_estate(
            &mut world,
            &mut context,
            first,
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        )
        .unwrap(),
        EstateApplyResult::Applied
    );
    assert!(validate_estate_decisions(&world, &context).is_ok());
    assert!(validate_lifecycle_state(&world, &context).is_ok());

    let second = plan_estate(&world, &context, SimId(2)).unwrap();
    assert_eq!(second.disposition, EstateDisposition::RetainEmptyHousehold);
    assert_eq!(
        apply_estate(
            &mut world,
            &mut context,
            second,
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        )
        .unwrap(),
        EstateApplyResult::Applied
    );

    // The first decision is historical: its beneficiary is now dead, which
    // is recorded by a terminal lifecycle record and must not invalidate it.
    assert_eq!(context.estate_decisions.get(&SimId(1)), Some(&first));
    assert_eq!(context.estate_decisions.get(&SimId(2)), Some(&second));
    assert!(validate_estate_decisions(&world, &context).is_ok());
    assert!(validate_lifecycle_state(&world, &context).is_ok());
}

#[test]
fn beneficiary_household_split_and_join_keeps_estate_decision_valid() {
    let (mut world, mut context) = two_member_household();
    context.lifecycle.policy.newborn_ticks = 0;
    context.population.policy.topology_epoch = Some(7);
    world.sims.push(Sim {
        id: SimId(3),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: VecDeque::new(),
        next_action_id: 1,
    });
    context.lifecycle.records.insert(
        SimId(3),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    open_account(&world, &mut context, HouseholdId(1), Money(25)).unwrap();
    context.household_homes.insert(HouseholdId(1), LotId(7));
    let mut trace = SimulationTrace::default();
    let decision = plan_estate(&world, &context, SimId(1)).unwrap();
    assert_eq!(decision.beneficiary, Some(SimId(2)));
    apply_estate(
        &mut world,
        &mut context,
        decision,
        DeathCause::Scenario,
        Tick(0),
        &mut trace,
    )
    .unwrap();

    split_household(
        &mut world,
        &mut context,
        &HouseholdSplitRequest {
            source_household: HouseholdId(1),
            member_ids: vec![SimId(2)],
            destination_household: HouseholdId(2),
            destination_home: LotId(8),
            topology_epoch: 7,
        },
        Some(&BTreeSet::from([LotId(8)])),
    )
    .unwrap();
    assert_eq!(
        world
            .sims
            .iter()
            .find(|sim| sim.id == SimId(2))
            .unwrap()
            .household,
        HouseholdId(2)
    );
    assert_eq!(context.estate_decisions.get(&SimId(1)), Some(&decision));
    assert!(validate_estate_decisions(&world, &context).is_ok());
    assert!(validate_lifecycle_state(&world, &context).is_ok());

    world.households.push(Household { id: HouseholdId(3) });
    context.household_homes.insert(HouseholdId(3), LotId(9));
    join_household(
        &mut world,
        &mut context,
        &HouseholdJoinRequest {
            source_household: HouseholdId(2),
            destination_household: HouseholdId(3),
            member_id: SimId(2),
        },
    )
    .unwrap();
    assert_eq!(
        world
            .sims
            .iter()
            .find(|sim| sim.id == SimId(2))
            .unwrap()
            .household,
        HouseholdId(3)
    );
    assert_eq!(context.estate_decisions.get(&SimId(1)), Some(&decision));
    assert!(validate_estate_decisions(&world, &context).is_ok());
    assert!(validate_lifecycle_state(&world, &context).is_ok());
}

#[test]
fn pending_income_must_settle_before_death_then_estate_applies() {
    let (mut world, mut context) = two_member_household();
    context.lifecycle.policy.newborn_ticks = 0;
    open_account(&world, &mut context, HouseholdId(1), Money(10)).unwrap();
    completed_schedule(&mut context, Tick(0));
    let mut trace = SimulationTrace::default();

    let pending = plan_estate(&world, &context, SimId(1)).unwrap();
    assert_eq!(pending.disposition, EstateDisposition::PendingIncome);
    assert_eq!(
        apply_estate(
            &mut world,
            &mut context,
            pending,
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        ),
        Err(EstateApplyError::Rejected(EstateDisposition::PendingIncome))
    );
    assert!(world.sims.iter().any(|sim| sim.id == SimId(1)));
    assert!(context.estate_decisions.is_empty());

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
    let settled = plan_estate(&world, &context, SimId(1)).unwrap();
    assert_eq!(
        settled.disposition,
        EstateDisposition::RetainHouseholdAssets
    );
    assert_eq!(
        apply_estate(
            &mut world,
            &mut context,
            settled,
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        )
        .unwrap(),
        EstateApplyResult::Applied
    );
    assert!(!world.sims.iter().any(|sim| sim.id == SimId(1)));
    assert_eq!(account_balance(&context, HouseholdId(1)), Money(17));
    assert_eq!(
        context.work_schedules[&ScheduleId(1)].status,
        WorkStatus::Completed
    );
    assert!(validate_estate_decisions(&world, &context).is_ok());
    assert!(validate_lifecycle_state(&world, &context).is_ok());
    assert!(validate_economy_state(&world, &context).is_ok());
}

#[test]
fn employed_elder_dies_after_completed_settled_schedule() {
    let (mut world, mut context) = two_member_household();
    world.time = GameTime::new(Tick(5));
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 0,
        elder_ticks: 5,
    };
    for sim_id in [SimId(1), SimId(2)] {
        context.lifecycle.records.get_mut(&sim_id).unwrap().stage = LifeStage::Elder;
    }
    open_account(&world, &mut context, HouseholdId(1), Money(10)).unwrap();
    completed_schedule(&mut context, Tick(4));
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

    let decision = plan_estate(&world, &context, SimId(1)).unwrap();
    assert_eq!(
        decision.disposition,
        EstateDisposition::RetainHouseholdAssets
    );
    assert_eq!(decision.beneficiary, Some(SimId(2)));
    let mut trace = SimulationTrace::default();
    assert_eq!(
        apply_estate(
            &mut world,
            &mut context,
            decision,
            DeathCause::Scenario,
            Tick(5),
            &mut trace,
        )
        .unwrap(),
        EstateApplyResult::Applied
    );
    assert!(!world.sims.iter().any(|sim| sim.id == SimId(1)));
    assert_eq!(account_balance(&context, HouseholdId(1)), Money(17));
    assert_eq!(context.estate_decisions.get(&SimId(1)), Some(&decision));
    assert!(validate_estate_decisions(&world, &context).is_ok());
    assert!(validate_lifecycle_state(&world, &context).is_ok());
    assert!(validate_economy_state(&world, &context).is_ok());
}

#[test]
fn terminal_missed_and_interrupted_schedules_do_not_block_estate() {
    let (mut world, mut context) = two_member_household();
    context.lifecycle.policy.newborn_ticks = 0;
    for (id, status, transition) in [
        (
            ScheduleId(1),
            WorkStatus::Missed,
            WorkTransition::WorkMissed,
        ),
        (
            ScheduleId(2),
            WorkStatus::Interrupted,
            WorkTransition::WorkInterrupted,
        ),
    ] {
        context.work_schedules.insert(
            id,
            WorkSchedule {
                id,
                sim_id: SimId(1),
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
                WorkTransition::WorkMissed => WorkEffect::Missed {
                    schedule_id: id,
                    at: Tick(0),
                },
                WorkTransition::WorkInterrupted => WorkEffect::Interrupted {
                    schedule_id: id,
                    at: Tick(0),
                },
                _ => unreachable!("fixture only uses terminal transitions"),
            },
        );
    }

    let decision = plan_estate(&world, &context, SimId(1)).unwrap();
    assert_eq!(
        decision.disposition,
        EstateDisposition::RetainHouseholdAssets
    );
    let mut trace = SimulationTrace::default();
    assert_eq!(
        apply_estate(
            &mut world,
            &mut context,
            decision,
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        )
        .unwrap(),
        EstateApplyResult::Applied
    );
    assert!(!world.sims.iter().any(|sim| sim.id == SimId(1)));
    assert_eq!(context.work_schedules.len(), 2);
    assert!(validate_estate_decisions(&world, &context).is_ok());
    assert!(validate_lifecycle_state(&world, &context).is_ok());
    assert!(validate_economy_state(&world, &context).is_ok());
}
