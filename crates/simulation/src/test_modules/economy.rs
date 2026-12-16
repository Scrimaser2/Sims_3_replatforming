use super::*;

fn economy_world() -> WorldState {
    let mut world = demo_world();
    // Transactions must not be future-dated relative to world time (I-6);
    // tick 10 covers the small authored ticks used by these fixtures.
    world.time = GameTime::new(Tick(10));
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

#[test]
fn future_transaction_is_rejected_before_mutation_and_applies_at_its_tick() {
    let mut world = economy_world();
    world.time = GameTime::new(Tick(5));
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(1), Money(100)).unwrap();
    let next_before = context.economy.next_transaction_id;

    let future = transaction(1, 6, EconomicDirection::Income, 25);
    assert_eq!(
        apply_transaction(&world, &mut context, future),
        Err(EconomicError::FutureTransaction {
            transaction_tick: Tick(6),
            current_tick: Tick(5),
        })
    );
    // Negative control: rejection happens before any mutation and does not
    // poison the order marker or consume the transaction id.
    assert_eq!(account_balance(&context, HouseholdId(1)), Money(100));
    assert!(context.economy.transactions.is_empty());
    assert!(context.economy.applied_events.is_empty());
    assert_eq!(context.economy.last_transaction_order, None);
    assert_eq!(context.economy.next_transaction_id, next_before);

    // Positive control: once world time reaches the transaction tick, the
    // same transaction applies exactly once.
    world.time = GameTime::new(Tick(6));
    assert_eq!(
        apply_transaction(&world, &mut context, future).unwrap(),
        EconomicApplyResult::Applied {
            balance: Money(125)
        }
    );
    assert_eq!(
        context.economy.last_transaction_order,
        Some((Tick(6), EconomicTransactionId(1)))
    );
}

#[test]
fn acquire_replay_after_dispose_does_not_restore_ownership() {
    let world = economy_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(1), Money(100)).unwrap();
    let purchase = transaction(1, 1, EconomicDirection::Expense, 20);

    assert_eq!(
        acquire_object(&world, &mut context, purchase, ObjectId(7)).unwrap(),
        EconomicApplyResult::Applied { balance: Money(80) }
    );
    assert_eq!(context.economy.ownership[&ObjectId(7)], HouseholdId(1));
    dispose_object(&mut context, ObjectId(7), HouseholdId(1)).unwrap();
    assert!(context.economy.ownership.is_empty());

    // M-S-01: replaying the disposed purchase must not re-insert ownership
    // or charge again.
    assert_eq!(
        acquire_object(&world, &mut context, purchase, ObjectId(7)).unwrap(),
        EconomicApplyResult::AlreadyApplied { balance: Money(80) }
    );
    assert!(context.economy.ownership.is_empty());
    assert_eq!(account_balance(&context, HouseholdId(1)), Money(80));

    // Positive control: a fresh purchase transaction acquires again.
    assert_eq!(
        acquire_object(
            &world,
            &mut context,
            transaction(2, 2, EconomicDirection::Expense, 20),
            ObjectId(7),
        )
        .unwrap(),
        EconomicApplyResult::Applied { balance: Money(60) }
    );
    assert_eq!(context.economy.ownership[&ObjectId(7)], HouseholdId(1));

    // Negative control: replay while owned is idempotent, and a different
    // purchase against the owned object is still rejected.
    assert_eq!(
        acquire_object(
            &world,
            &mut context,
            transaction(2, 2, EconomicDirection::Expense, 20),
            ObjectId(7),
        )
        .unwrap(),
        EconomicApplyResult::AlreadyApplied { balance: Money(60) }
    );
    assert!(matches!(
        acquire_object(
            &world,
            &mut context,
            transaction(3, 3, EconomicDirection::Expense, 20),
            ObjectId(7),
        ),
        Err(EconomicError::AlreadyOwned(ObjectId(7)))
    ));
    assert_eq!(account_balance(&context, HouseholdId(1)), Money(60));
}

fn completed_schedule(context: &mut SimulationContext, completion_tick: u64) {
    context.work_schedules.insert(
        ScheduleId(1),
        WorkSchedule::new(
            ScheduleId(1),
            SimId(1),
            CareerId(1),
            WorkUnitId(1),
            Tick(1),
            Tick(completion_tick),
        ),
    );
    context
        .work_schedules
        .get_mut(&ScheduleId(1))
        .unwrap()
        .status = WorkStatus::Completed;
    context.applied_work_transitions.insert(WorkTransitionKey {
        schedule_id: ScheduleId(1),
        transition: WorkTransition::WorkCompleted,
    });
}

#[test]
fn work_income_behind_ledger_marker_settles_at_effective_tick_without_loss() {
    let world = economy_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(1), Money(0)).unwrap();
    completed_schedule(&mut context, 5);
    // A later external transaction advances the marker beyond the
    // completion tick (restore + fast-forward shape): strict ordering
    // would reject settlement at tick 5 as OutOfOrder.
    apply_transaction(
        &world,
        &mut context,
        transaction(99, 8, EconomicDirection::Income, 10),
    )
    .unwrap();

    let result = apply_work_income(
        &world,
        &mut context,
        ScheduleId(1),
        EconomicTransactionId(1),
        Money(50),
    )
    .unwrap();
    // Income is preserved, settled at the effective tick 8, and the marker
    // does not move backwards.
    assert_eq!(result, EconomicApplyResult::Applied { balance: Money(60) });
    let settled = &context.economy.transactions[&EconomicTransactionId(1)];
    assert_eq!(settled.tick, Tick(8));
    assert_eq!(
        context.economy.last_transaction_order,
        Some((Tick(8), EconomicTransactionId(99)))
    );
    assert!(context.economy.failed_events.is_empty());
    assert_eq!(validate_economy_state(&world, &context), Ok(()));

    // Idempotent replay with a recalculated effective tick still resolves
    // to AlreadyApplied instead of a spurious conflict.
    assert_eq!(
        apply_work_income(
            &world,
            &mut context,
            ScheduleId(1),
            EconomicTransactionId(1),
            Money(50),
        )
        .unwrap(),
        EconomicApplyResult::AlreadyApplied { balance: Money(60) }
    );

    // Negative control: the settlement exception is scoped to work income;
    // a general out-of-order transaction is still rejected without mutation.
    assert!(matches!(
        apply_transaction(
            &world,
            &mut context,
            transaction(100, 7, EconomicDirection::Income, 1),
        ),
        Err(EconomicError::OutOfOrder { .. })
    ));
    assert_eq!(account_balance(&context, HouseholdId(1)), Money(60));
    assert!(!context
        .economy
        .transactions
        .contains_key(&EconomicTransactionId(100)));
}

#[test]
fn settle_retries_legacy_out_of_order_failure_after_restore_fast_forward() {
    let world = economy_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(1), Money(0)).unwrap();
    completed_schedule(&mut context, 5);
    register_work_definition(
        &mut context,
        WorkDefinition {
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
        },
    )
    .unwrap();
    register_work_income(&mut context, WorkUnitId(1), Money(75)).unwrap();
    apply_transaction(
        &world,
        &mut context,
        transaction(99, 8, EconomicDirection::Income, 10),
    )
    .unwrap();
    context.economy.next_transaction_id = EconomicTransactionId(1);
    let key = EconomicEventKey::WorkCompletion(WorkTransitionKey {
        schedule_id: ScheduleId(1),
        transition: WorkTransition::WorkCompleted,
    });
    // Legacy snapshot shape: settlement previously died OutOfOrder and was
    // recorded in the failed ledger.
    context
        .economy
        .failed_events
        .insert(key, EconomicFailureCode::OutOfOrder);

    settle_work_income(&world, &mut context, ScheduleId(1));

    assert_eq!(account_balance(&context, HouseholdId(1)), Money(85));
    assert!(context.economy.failed_events.is_empty());
    assert!(context.economy.applied_events.contains_key(&key));
    assert_eq!(validate_economy_state(&world, &context), Ok(()));

    // Negative control: a terminal failure code is not retried by settle.
    let mut terminal = SimulationContext::new(SimulationSeed(43));
    open_account(&world, &mut terminal, HouseholdId(1), Money(0)).unwrap();
    completed_schedule(&mut terminal, 5);
    register_work_income(&mut terminal, WorkUnitId(1), Money(75)).unwrap();
    terminal
        .economy
        .failed_events
        .insert(key, EconomicFailureCode::UnknownAccount);
    settle_work_income(&world, &mut terminal, ScheduleId(1));
    assert_eq!(account_balance(&terminal, HouseholdId(1)), Money(0));
    assert_eq!(
        terminal.economy.failed_events.get(&key),
        Some(&EconomicFailureCode::UnknownAccount)
    );
    assert!(terminal.economy.transactions.is_empty());
}

#[test]
fn work_income_ahead_of_restored_clock_settles_at_current_tick() {
    let mut world = economy_world();
    world.time = GameTime::new(Tick(3));
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(1), Money(0)).unwrap();
    completed_schedule(&mut context, 5);

    let result = apply_work_income(
        &world,
        &mut context,
        ScheduleId(1),
        EconomicTransactionId(1),
        Money(50),
    )
    .unwrap();
    assert_eq!(result, EconomicApplyResult::Applied { balance: Money(50) });
    assert_eq!(
        context.economy.transactions[&EconomicTransactionId(1)].tick,
        Tick(3)
    );
    assert_eq!(
        context.economy.last_transaction_order,
        Some((Tick(3), EconomicTransactionId(1)))
    );
    assert_eq!(validate_economy_state(&world, &context), Ok(()));

    // Legacy poisoned marker ahead of world time: settlement still lands
    // at the marker tick and the marker does not move.
    let mut legacy = SimulationContext::new(SimulationSeed(44));
    open_account(&world, &mut legacy, HouseholdId(1), Money(10)).unwrap();
    completed_schedule(&mut legacy, 5);
    legacy.economy.transactions.insert(
        EconomicTransactionId(99),
        transaction(99, 9, EconomicDirection::Income, 10),
    );
    legacy.economy.applied_events.insert(
        EconomicEventKey::External(EconomicTransactionId(99)),
        EconomicTransactionId(99),
    );
    legacy.economy.last_transaction_order = Some((Tick(9), EconomicTransactionId(99)));
    legacy.economy.next_transaction_id = EconomicTransactionId(1);
    let result = apply_work_income(
        &world,
        &mut legacy,
        ScheduleId(1),
        EconomicTransactionId(1),
        Money(50),
    )
    .unwrap();
    assert_eq!(result, EconomicApplyResult::Applied { balance: Money(60) });
    assert_eq!(
        legacy.economy.transactions[&EconomicTransactionId(1)].tick,
        Tick(9)
    );
    assert_eq!(
        legacy.economy.last_transaction_order,
        Some((Tick(9), EconomicTransactionId(99)))
    );
    assert_eq!(validate_economy_state(&world, &legacy), Ok(()));
}
