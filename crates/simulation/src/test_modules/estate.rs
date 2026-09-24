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
    assert_eq!(settled.disposition, EstateDisposition::SettledWork);
}
