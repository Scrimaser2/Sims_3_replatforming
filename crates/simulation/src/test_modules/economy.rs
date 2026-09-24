use super::*;

fn economy_world() -> WorldState {
    let mut world = demo_world();
    world.objects.push(WorldObject {
        id: ObjectId(7),
        kind: WorldObjectKind::Bed,
    });
    world
}

fn transaction(
    id: u64,
    tick: u64,
    direction: EconomicDirection,
    amount: u64,
) -> EconomicTransaction {
    EconomicTransaction {
        id: EconomicTransactionId(id),
        tick: Tick(tick),
        household: HouseholdId(1),
        direction,
        amount: Money(amount),
        source: EconomicSource::External,
        event_key: EconomicEventKey::External(EconomicTransactionId(id)),
    }
}

#[test]
fn ledger_is_integer_ordered_and_idempotent() {
    let world = economy_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(1), Money(100)).unwrap();

    assert_eq!(
        apply_transaction(
            &world,
            &mut context,
            transaction(1, 1, EconomicDirection::Income, 25),
        )
        .unwrap(),
        EconomicApplyResult::Applied {
            balance: Money(125)
        }
    );
    assert_eq!(
        apply_transaction(
            &world,
            &mut context,
            transaction(1, 1, EconomicDirection::Income, 25),
        )
        .unwrap(),
        EconomicApplyResult::AlreadyApplied {
            balance: Money(125)
        }
    );
    assert_eq!(account_balance(&context, HouseholdId(1)), Money(125));
    assert!(matches!(
        apply_transaction(
            &world,
            &mut context,
            transaction(2, 0, EconomicDirection::Expense, 1),
        ),
        Err(EconomicError::OutOfOrder { .. })
    ));
}

#[test]
fn failed_expense_and_acquisition_are_atomic() {
    let world = economy_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(1), Money(10)).unwrap();

    let failed = transaction(1, 1, EconomicDirection::Expense, 11);
    assert!(matches!(
        apply_transaction(&world, &mut context, failed),
        Err(EconomicError::InsufficientFunds { .. })
    ));
    assert_eq!(account_balance(&context, HouseholdId(1)), Money(10));
    assert!(context.economy.transactions.is_empty());

    let failed_purchase = transaction(2, 2, EconomicDirection::Expense, 11);
    assert!(matches!(
        acquire_object(&world, &mut context, failed_purchase, ObjectId(7)),
        Err(EconomicError::InsufficientFunds { .. })
    ));
    assert!(!context.economy.ownership.contains_key(&ObjectId(7)));
}

#[test]
fn ownership_requires_existing_objects_and_explicit_owner() {
    let world = economy_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(1), Money(100)).unwrap();
    acquire_object(
        &world,
        &mut context,
        transaction(1, 1, EconomicDirection::Expense, 20),
        ObjectId(7),
    )
    .unwrap();
    assert_eq!(context.economy.ownership[&ObjectId(7)], HouseholdId(1));
    assert!(matches!(
        acquire_object(
            &world,
            &mut context,
            transaction(2, 2, EconomicDirection::Expense, 20),
            ObjectId(7),
        ),
        Err(EconomicError::AlreadyOwned(ObjectId(7)))
    ));
    assert!(matches!(
        dispose_object(&mut context, ObjectId(7), HouseholdId(2)),
        Err(EconomicError::NotOwner { .. })
    ));
    dispose_object(&mut context, ObjectId(7), HouseholdId(1)).unwrap();
    assert!(context.economy.ownership.is_empty());
}

#[test]
fn completed_work_transition_maps_to_one_household_income_event() {
    let world = economy_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(1), Money(0)).unwrap();
    context.work_schedules.insert(
        ScheduleId(1),
        WorkSchedule::new(
            ScheduleId(1),
            SimId(1),
            CareerId(1),
            WorkUnitId(1),
            Tick(1),
            Tick(5),
        ),
    );
    context
        .work_schedules
        .get_mut(&ScheduleId(1))
        .unwrap()
        .status = WorkStatus::Completed;
    let key = WorkTransitionKey {
        schedule_id: ScheduleId(1),
        transition: WorkTransition::WorkCompleted,
    };
    context.applied_work_transitions.insert(key);

    let first = apply_work_income(
        &world,
        &mut context,
        ScheduleId(1),
        EconomicTransactionId(1),
        Money(50),
    )
    .unwrap();
    let second = apply_work_income(
        &world,
        &mut context,
        ScheduleId(1),
        EconomicTransactionId(1),
        Money(50),
    )
    .unwrap();
    assert_eq!(first, EconomicApplyResult::Applied { balance: Money(50) });
    assert_eq!(
        second,
        EconomicApplyResult::AlreadyApplied { balance: Money(50) }
    );
}

#[test]
fn work_system_settles_configured_income_once_on_completion() {
    let mut world = economy_world();
    world.time = GameTime::new(Tick(5));
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(1), Money(0)).unwrap();
    assign_career(&world, &mut context, SimId(1), CareerId(1)).unwrap();
    register_work_definition(
        &mut context,
        WorkDefinition {
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
        },
    )
    .unwrap();
    schedule_work(
        &world,
        &mut context,
        WorkSchedule::new(
            ScheduleId(1),
            SimId(1),
            CareerId(1),
            WorkUnitId(1),
            Tick(1),
            Tick(5),
        ),
    )
    .unwrap();
    register_work_income(&mut context, WorkUnitId(1), Money(75)).unwrap();
    apply_transaction(
        &world,
        &mut context,
        transaction(0, 0, EconomicDirection::Income, 10),
    )
    .unwrap();
    let mut trace = SimulationTrace::default();

    advance_work_system(&mut world, &mut context, &mut trace);
    advance_work_system(&mut world, &mut context, &mut trace);

    assert_eq!(account_balance(&context, HouseholdId(1)), Money(85));
    assert_eq!(context.economy.transactions.len(), 2);
    assert!(context
        .economy
        .transactions
        .contains_key(&EconomicTransactionId(1)));
    assert_eq!(context.economy.failed_events.len(), 0);
}

#[test]
fn work_income_failure_preserves_typed_unknown_account_cause() {
    let mut world = economy_world();
    world.time = GameTime::new(Tick(5));
    let mut context = SimulationContext::new(SimulationSeed(42));
    assign_career(&world, &mut context, SimId(1), CareerId(1)).unwrap();
    register_work_definition(
        &mut context,
        WorkDefinition {
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
        },
    )
    .unwrap();
    schedule_work(
        &world,
        &mut context,
        WorkSchedule::new(
            ScheduleId(1),
            SimId(1),
            CareerId(1),
            WorkUnitId(1),
            Tick(1),
            Tick(5),
        ),
    )
    .unwrap();
    register_work_income(&mut context, WorkUnitId(1), Money(75)).unwrap();
    let mut trace = SimulationTrace::default();

    advance_work_system(&mut world, &mut context, &mut trace);

    let key = EconomicEventKey::WorkCompletion(WorkTransitionKey {
        schedule_id: ScheduleId(1),
        transition: WorkTransition::WorkCompleted,
    });
    assert_eq!(
        context.economy.failed_events.get(&key),
        Some(&EconomicFailureCode::UnknownAccount)
    );
    assert!(context.economy.transactions.is_empty());
}

#[test]
fn wage_revisions_use_effective_tick_and_deterministic_order() {
    let mut world = economy_world();
    world.time = GameTime::new(Tick(10));
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(1), Money(0)).unwrap();
    assign_career(&world, &mut context, SimId(1), CareerId(1)).unwrap();
    register_work_definition(
        &mut context,
        WorkDefinition {
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
        },
    )
    .unwrap();
    schedule_work(
        &world,
        &mut context,
        WorkSchedule::new(
            ScheduleId(1),
            SimId(1),
            CareerId(1),
            WorkUnitId(1),
            Tick(1),
            Tick(10),
        ),
    )
    .unwrap();
    register_wage_revision(
        &mut context,
        WorkUnitId(1),
        WageRevision {
            revision: 2,
            effective_tick: Tick(10),
            amount: Money(75),
        },
    )
    .unwrap();
    register_wage_revision(
        &mut context,
        WorkUnitId(1),
        WageRevision {
            revision: 1,
            effective_tick: Tick(0),
            amount: Money(50),
        },
    )
    .unwrap();
    let mut trace = SimulationTrace::default();

    advance_work_system(&mut world, &mut context, &mut trace);

    assert_eq!(account_balance(&context, HouseholdId(1)), Money(75));
    assert_eq!(context.economy.wage_revisions[&WorkUnitId(1)].len(), 2);
    assert_eq!(context.economy.transactions.len(), 1);
}

#[test]
fn pre_effective_wage_revision_uses_legacy_income_fallback() {
    let mut world = economy_world();
    world.time = GameTime::new(Tick(5));
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(1), Money(0)).unwrap();
    assign_career(&world, &mut context, SimId(1), CareerId(1)).unwrap();
    register_work_definition(
        &mut context,
        WorkDefinition {
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
        },
    )
    .unwrap();
    schedule_work(
        &world,
        &mut context,
        WorkSchedule::new(
            ScheduleId(1),
            SimId(1),
            CareerId(1),
            WorkUnitId(1),
            Tick(1),
            Tick(5),
        ),
    )
    .unwrap();
    register_work_income(&mut context, WorkUnitId(1), Money(75)).unwrap();
    register_wage_revision(
        &mut context,
        WorkUnitId(1),
        WageRevision {
            revision: 1,
            effective_tick: Tick(10),
            amount: Money(90),
        },
    )
    .unwrap();
    let mut trace = SimulationTrace::default();

    advance_work_system(&mut world, &mut context, &mut trace);

    assert_eq!(account_balance(&context, HouseholdId(1)), Money(75));
}

#[test]
fn wage_revision_rejects_duplicate_effective_tick_and_capacity() {
    let mut context = SimulationContext::new(SimulationSeed(42));
    register_work_definition(
        &mut context,
        WorkDefinition {
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
        },
    )
    .unwrap();
    register_wage_revision(
        &mut context,
        WorkUnitId(1),
        WageRevision {
            revision: 1,
            effective_tick: Tick(0),
            amount: Money(50),
        },
    )
    .unwrap();
    assert!(matches!(
        register_wage_revision(
            &mut context,
            WorkUnitId(1),
            WageRevision {
                revision: 2,
                effective_tick: Tick(0),
                amount: Money(75),
            },
        ),
        Err(EconomicError::DuplicateWageRevision {
            work_unit: WorkUnitId(1),
            revision: 2,
        })
    ));

    let mut full = SimulationContext::new(SimulationSeed(42));
    full.work_definitions = context.work_definitions.clone();
    full.economy.wage_revisions.insert(
        WorkUnitId(1),
        (0..ECONOMIC_WAGE_REVISION_CAPACITY)
            .map(|index| WageRevision {
                revision: index as u64,
                effective_tick: Tick(index as u64),
                amount: Money(1),
            })
            .collect(),
    );
    assert!(matches!(
        register_wage_revision(
            &mut full,
            WorkUnitId(1),
            WageRevision {
                revision: 9_999,
                effective_tick: Tick(9_999),
                amount: Money(1),
            },
        ),
        Err(EconomicError::WageRevisionCapacityExceeded)
    ));
}
