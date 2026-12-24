use super::household_economy::{
    apply_household_expense, household_expense_key, household_ledger_summary, purchase_shop_object,
    shop_items_for_home, ExpenseKind, HouseholdExpenseOutcome, PurchaseError, PurchaseOutcome,
    RecordedExpense,
};
use super::*;
use crate::LotId;

fn economy_world() -> WorldState {
    let mut world = demo_world();
    world.time = GameTime::new(Tick(100));
    world.households.push(Household { id: HouseholdId(1) });
    world.households.push(Household { id: HouseholdId(2) });
    world.objects.push(WorldObject {
        id: ObjectId(7),
        kind: WorldObjectKind::Bed,
    });
    world.objects.push(WorldObject {
        id: ObjectId(8),
        kind: WorldObjectKind::Desk,
    });
    world
}

fn open_both(world: &WorldState, context: &mut SimulationContext) {
    open_account(world, context, HouseholdId(1), Money(1_000)).unwrap();
    open_account(world, context, HouseholdId(2), Money(100)).unwrap();
}

#[test]
fn recurring_expense_is_idempotent_per_day_and_kind() {
    let world = economy_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_both(&world, &mut context);

    let rent = household_expense_key(HouseholdId(1), Tick(100), ExpenseKind::Rent);
    let first = apply_household_expense(&world, &mut context, rent, Money(50)).unwrap();
    assert!(matches!(
        first,
        HouseholdExpenseOutcome::Applied {
            financed_by_debt: false,
            ..
        }
    ));
    assert_eq!(account_balance(&context, HouseholdId(1)), Money(950));
    assert_eq!(context.economy.expense_ledger.len(), 1);

    let replay = apply_household_expense(&world, &mut context, rent, Money(50)).unwrap();
    assert!(matches!(
        replay,
        HouseholdExpenseOutcome::AlreadyApplied { .. }
    ));
    assert_eq!(account_balance(&context, HouseholdId(1)), Money(950));
    assert_eq!(context.economy.transactions.len(), 1);
    assert_eq!(context.economy.expense_ledger.len(), 1);

    let utilities = household_expense_key(HouseholdId(1), Tick(100), ExpenseKind::Utilities);
    apply_household_expense(&world, &mut context, utilities, Money(20)).unwrap();
    assert_eq!(account_balance(&context, HouseholdId(1)), Money(930));

    let next_day_rent =
        household_expense_key(HouseholdId(1), Tick(1_728_000 + 100), ExpenseKind::Rent);
    apply_household_expense(&world, &mut context, next_day_rent, Money(50)).unwrap();
    assert_eq!(account_balance(&context, HouseholdId(1)), Money(880));
    assert_eq!(context.economy.expense_ledger.len(), 3);
}

#[test]
fn expense_uses_fixed_debt_then_rejects_beyond_limit_without_mutation() {
    let world = economy_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(2), Money(0)).unwrap();

    let key = household_expense_key(HouseholdId(2), Tick(100), ExpenseKind::Basics);
    let first = apply_household_expense(&world, &mut context, key, Money(400)).unwrap();
    assert!(matches!(
        first,
        HouseholdExpenseOutcome::Applied {
            financed_by_debt: true,
            balance: Money(0),
            debt: Money(400),
            ..
        }
    ));
    assert_eq!(account_balance(&context, HouseholdId(2)), Money(0));
    assert_eq!(context.economy.household_debts[&HouseholdId(2)], Money(400));
    assert_eq!(
        context.economy.transactions[&context.economy.expense_ledger[&key].transaction].direction,
        EconomicDirection::Debt
    );

    let state_before = context.economy.clone();
    let over_limit = household_expense_key(HouseholdId(2), Tick(101), ExpenseKind::Utilities);
    let error = apply_household_expense(&world, &mut context, over_limit, Money(900)).unwrap_err();
    assert!(matches!(
        error,
        EconomicError::DebtLimitExceeded {
            debt: Money(400),
            amount: Money(900),
            limit: Money(1_000),
            ..
        }
    ));
    assert_eq!(context.economy, state_before);
    assert_eq!(context.economy.household_debts[&HouseholdId(2)], Money(400));
    assert_eq!(context.economy.expense_ledger.len(), 1);
}

#[test]
fn expense_ledger_and_debt_survive_snapshot_restore_and_do_not_double_charge() {
    let world = economy_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_both(&world, &mut context);
    let key = household_expense_key(HouseholdId(1), Tick(100), ExpenseKind::Rent);
    apply_household_expense(&world, &mut context, key, Money(50)).unwrap();

    let mut restored = SimulationContext::from_snapshot(context.snapshot());
    let replay = apply_household_expense(&world, &mut restored, key, Money(50)).unwrap();
    assert!(matches!(
        replay,
        HouseholdExpenseOutcome::AlreadyApplied { .. }
    ));
    assert_eq!(account_balance(&restored, HouseholdId(1)), Money(950));
    assert_eq!(restored.economy.expense_ledger.len(), 1);
    assert_eq!(restored.economy.household_debts.get(&HouseholdId(1)), None);
    assert!(validate_economy_state(&world, &restored).is_ok());
}

#[test]
fn expense_ledger_round_trip_preserves_every_entry() {
    let world = economy_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(1), Money(1_000)).unwrap();
    apply_household_expense(
        &world,
        &mut context,
        household_expense_key(HouseholdId(1), Tick(100), ExpenseKind::Rent),
        Money(50),
    )
    .unwrap();
    apply_household_expense(
        &world,
        &mut context,
        household_expense_key(HouseholdId(1), Tick(200), ExpenseKind::Utilities),
        Money(70),
    )
    .unwrap();

    let before_ledger = context.economy.expense_ledger.clone();
    let before_transactions = context.economy.transactions.clone();
    let before_debts = context.economy.household_debts.clone();

    let restored = SimulationContext::from_snapshot(context.snapshot());
    assert_eq!(restored.economy.expense_ledger, before_ledger);
    assert_eq!(restored.economy.transactions, before_transactions);
    assert_eq!(restored.economy.household_debts, before_debts);
    assert_eq!(restored.economy.expense_ledger.len(), 2);
    assert!(validate_economy_state(&world, &restored).is_ok());
}

#[test]
fn expense_ledger_rejects_duplicate_keys_on_deserialize() {
    let world = economy_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(1), Money(100)).unwrap();
    apply_household_expense(
        &world,
        &mut context,
        household_expense_key(HouseholdId(1), Tick(100), ExpenseKind::Rent),
        Money(50),
    )
    .unwrap();

    let mut value = serde_json::to_value(&context.economy).unwrap();
    let ledger = value["expense_ledger"]
        .as_array_mut()
        .expect("ledger serializes as a list");
    let duplicate = ledger[0].clone();
    ledger.push(duplicate);
    let error = serde_json::from_value::<crate::EconomicState>(value)
        .expect_err("duplicate ledger key must be rejected");
    assert!(error.to_string().contains("duplicate expense ledger key"));
}

#[test]
fn purchase_is_atomic_and_replay_does_not_double_charge() {
    let world = economy_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(1), Money(1_000)).unwrap();

    let purchase = EconomicTransaction {
        id: EconomicTransactionId(1),
        tick: Tick(100),
        household: HouseholdId(1),
        direction: EconomicDirection::Expense,
        amount: Money(200),
        source: EconomicSource::External,
        event_key: EconomicEventKey::External(EconomicTransactionId(1)),
    };
    assert_eq!(
        acquire_object(&world, &mut context, purchase, ObjectId(7)).unwrap(),
        EconomicApplyResult::Applied {
            balance: Money(800)
        }
    );
    assert_eq!(context.economy.ownership[&ObjectId(7)], HouseholdId(1));

    assert_eq!(
        acquire_object(&world, &mut context, purchase, ObjectId(7)).unwrap(),
        EconomicApplyResult::AlreadyApplied {
            balance: Money(800)
        }
    );
    assert_eq!(context.economy.transactions.len(), 1);
    assert_eq!(account_balance(&context, HouseholdId(1)), Money(800));

    let different = EconomicTransaction {
        id: EconomicTransactionId(2),
        tick: Tick(100),
        household: HouseholdId(1),
        direction: EconomicDirection::Expense,
        amount: Money(200),
        source: EconomicSource::External,
        event_key: EconomicEventKey::External(EconomicTransactionId(2)),
    };
    assert_eq!(
        acquire_object(&world, &mut context, different, ObjectId(7)),
        Err(EconomicError::AlreadyOwned(ObjectId(7)))
    );
    assert_eq!(context.economy.transactions.len(), 1);
    assert_eq!(account_balance(&context, HouseholdId(1)), Money(800));
}

#[test]
fn purchase_with_insufficient_funds_leaves_no_ownership_or_transaction() {
    let world = economy_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(1), Money(100)).unwrap();

    let purchase = EconomicTransaction {
        id: EconomicTransactionId(1),
        tick: Tick(100),
        household: HouseholdId(1),
        direction: EconomicDirection::Expense,
        amount: Money(200),
        source: EconomicSource::External,
        event_key: EconomicEventKey::External(EconomicTransactionId(1)),
    };
    assert_eq!(
        acquire_object(&world, &mut context, purchase, ObjectId(8)),
        Err(EconomicError::InsufficientFunds {
            household: HouseholdId(1),
            balance: Money(100),
            amount: Money(200),
        })
    );
    assert!(!context.economy.ownership.contains_key(&ObjectId(8)));
    assert!(context.economy.transactions.is_empty());
    assert_eq!(account_balance(&context, HouseholdId(1)), Money(100));
    assert!(validate_economy_state(&world, &context).is_ok());
}

#[test]
fn ledger_validation_rejects_tampered_debt_or_expense_records() {
    let world = economy_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_both(&world, &mut context);
    let key = household_expense_key(HouseholdId(1), Tick(100), ExpenseKind::Rent);
    apply_household_expense(&world, &mut context, key, Money(50)).unwrap();
    assert!(validate_economy_state(&world, &context).is_ok());

    context
        .economy
        .household_debts
        .insert(HouseholdId(1), Money(1));
    assert!(validate_economy_state(&world, &context).is_err());

    context.economy.household_debts.remove(&HouseholdId(1));
    let record = context.economy.expense_ledger[&key];
    context.economy.expense_ledger.insert(
        key,
        RecordedExpense {
            amount: Money(51),
            ..record
        },
    );
    assert!(validate_economy_state(&world, &context).is_err());
}

#[test]
fn shop_purchase_catalog_is_deterministic_and_atomic() {
    let mut world = economy_world();
    world.households.push(Household { id: HouseholdId(2) });
    let home = LotId(7);
    for (index, item) in shop_items_for_home(home).iter().enumerate() {
        world.objects.push(WorldObject {
            id: item.object_id,
            kind: item.kind,
        });
        let _ = index;
    }
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(1), Money(1_000)).unwrap();
    open_account(&world, &mut context, HouseholdId(2), Money(100)).unwrap();

    let tv = shop_items_for_home(home)[0];
    assert_eq!(
        purchase_shop_object(&world, &mut context, HouseholdId(1), home, tv.object_id).unwrap(),
        PurchaseOutcome::Purchased {
            object_id: tv.object_id,
            balance: Money(780)
        }
    );
    assert_eq!(context.economy.ownership[&tv.object_id], HouseholdId(1));
    assert_eq!(account_balance(&context, HouseholdId(1)), Money(780));

    // Replay of the same object is owned, not charged twice.
    assert_eq!(
        purchase_shop_object(&world, &mut context, HouseholdId(1), home, tv.object_id).unwrap(),
        PurchaseOutcome::AlreadyOwned {
            object_id: tv.object_id,
            owner: Some(HouseholdId(1)),
            balance: Money(780)
        }
    );
    assert_eq!(account_balance(&context, HouseholdId(1)), Money(780));
    assert_eq!(context.economy.transactions.len(), 1);

    let desk = shop_items_for_home(home)[1];
    assert_eq!(
        purchase_shop_object(&world, &mut context, HouseholdId(1), home, desk.object_id).unwrap(),
        PurchaseOutcome::Purchased {
            object_id: desk.object_id,
            balance: Money(640)
        }
    );

    // Another household cannot buy an owned object, and a poor household
    // cannot buy an unowned one without a partial mutation.
    let bed = shop_items_for_home(home)[2];
    assert!(matches!(
        purchase_shop_object(&world, &mut context, HouseholdId(2), home, bed.object_id),
        Err(PurchaseError::Economic(EconomicError::InsufficientFunds {
            household: HouseholdId(2),
            balance: Money(100),
            amount: Money(250),
        }))
    ));
    assert!(!context.economy.ownership.contains_key(&bed.object_id));
    assert_eq!(account_balance(&context, HouseholdId(2)), Money(100));
    assert_eq!(
        purchase_shop_object(&world, &mut context, HouseholdId(2), home, tv.object_id).unwrap(),
        PurchaseOutcome::AlreadyOwned {
            object_id: tv.object_id,
            owner: Some(HouseholdId(1)),
            balance: Money(100)
        }
    );

    // An object outside the catalog is rejected before mutation.
    assert!(matches!(
        purchase_shop_object(&world, &mut context, HouseholdId(1), home, ObjectId(999)),
        Err(PurchaseError::UnknownObject(ObjectId(999)))
    ));
    assert!(validate_economy_state(&world, &context).is_ok());
}

#[test]
fn household_ledger_summary_reports_cash_flows_without_debt() {
    let world = economy_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(1), Money(1_000)).unwrap();
    apply_transaction(
        &world,
        &mut context,
        EconomicTransaction {
            id: EconomicTransactionId(1),
            tick: Tick(100),
            household: HouseholdId(1),
            direction: EconomicDirection::Income,
            amount: Money(200),
            source: EconomicSource::External,
            event_key: EconomicEventKey::External(EconomicTransactionId(1)),
        },
    )
    .unwrap();
    apply_household_expense(
        &world,
        &mut context,
        household_expense_key(HouseholdId(1), Tick(100), ExpenseKind::Rent),
        Money(150),
    )
    .unwrap();
    apply_household_expense(
        &world,
        &mut context,
        household_expense_key(HouseholdId(1), Tick(100), ExpenseKind::Utilities),
        Money(900),
    )
    .unwrap();

    let summary = household_ledger_summary(&context, HouseholdId(1));
    assert_eq!(summary.balance, Money(150));
    assert_eq!(summary.debt, Money(0));
    assert_eq!(summary.income, Money(200));
    assert_eq!(summary.expenses, Money(1_050));
    assert_eq!(summary.debt_increases, Money(0));
    assert_eq!(summary.transactions, 3);
    assert_eq!(summary.expense_entries, 2);
    // Cash conservation: opening + income - expenses = balance.
    assert_eq!(
        1_000 + summary.income.0 - summary.expenses.0,
        summary.balance.0
    );
    // Debt equals the accumulated debt-side transactions (no repayments yet).
    assert_eq!(summary.debt, summary.debt_increases);
}

#[test]
fn household_ledger_summary_separates_cash_expenses_from_debt_increases() {
    let world = economy_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    open_account(&world, &mut context, HouseholdId(1), Money(1_000)).unwrap();

    // Cash-funded 500, then a debt-financed 800 (balance 500 < 800, debt
    // 800 is within the fixed 1000 limit).
    apply_household_expense(
        &world,
        &mut context,
        household_expense_key(HouseholdId(1), Tick(100), ExpenseKind::Rent),
        Money(500),
    )
    .unwrap();
    apply_household_expense(
        &world,
        &mut context,
        household_expense_key(HouseholdId(1), Tick(100), ExpenseKind::Utilities),
        Money(800),
    )
    .unwrap();

    let summary = household_ledger_summary(&context, HouseholdId(1));
    assert_eq!(summary.balance, Money(500));
    assert_eq!(summary.debt, Money(800));
    assert_eq!(summary.income, Money(0));
    assert_eq!(summary.expenses, Money(500));
    assert_eq!(summary.debt_increases, Money(800));
    assert_eq!(summary.expense_entries, 2);
    // Total charges are cash expenses plus debt increases; the conservation
    // identity includes both and the debt delta.
    assert_eq!(summary.expenses.0 + summary.debt_increases.0, 1_300);
    let income = summary.income.0 as i64;
    let cash = summary.expenses.0 as i64;
    let debt_increase = summary.debt_increases.0 as i64;
    let delta_balance = summary.balance.0 as i64 - 1_000;
    let delta_debt = summary.debt.0 as i64;
    assert_eq!(income, cash + debt_increase + delta_balance - delta_debt);
    assert_eq!(summary.debt, summary.debt_increases);
}
