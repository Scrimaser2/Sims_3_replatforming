//! Bounded household expenses and the fixed debt policy (TASK-126).
//!
//! Recurring charges are keyed by `(household, day, kind)` so a retry, a
//! restore or a repeated daily step cannot charge twice. An expense that
//! exceeds the cash account may use the canonical debt ledger up to
//! [`HOUSEHOLD_DEBT_LIMIT`]; beyond that it returns a typed error without any
//! mutation. Purchases intentionally do not use this path.

use super::{
    account_balance, acquire_object, allocate_transaction_id, apply_transaction,
    EconomicApplyResult, EconomicDirection, EconomicError, EconomicEventKey, EconomicSource,
    EconomicTransaction, EconomicTransactionId, HouseholdId, Money, ObjectId, SimulationContext,
    Tick, WorldObjectKind, WorldState,
};
use replatform_world::LotId;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;

/// Upper bound on recorded expense keys per economy state.
pub const HOUSEHOLD_EXPENSE_CAPACITY: usize = 4_096;

/// One mandatory recurring charge category.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
pub enum ExpenseKind {
    Rent,
    Utilities,
    Basics,
}

/// Idempotency key for one household charge in one calendar day.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
pub struct HouseholdExpenseKey {
    pub household: HouseholdId,
    pub day: u64,
    pub kind: ExpenseKind,
}

/// The transaction and amount recorded for a charged expense key.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RecordedExpense {
    pub transaction: EconomicTransactionId,
    pub amount: Money,
}

/// Typed outcome of a recurring expense attempt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HouseholdExpenseOutcome {
    Applied {
        key: HouseholdExpenseKey,
        balance: Money,
        debt: Money,
        transaction: EconomicTransactionId,
        financed_by_debt: bool,
    },
    AlreadyApplied {
        key: HouseholdExpenseKey,
        balance: Money,
        debt: Money,
        transaction: EconomicTransactionId,
        financed_by_debt: bool,
    },
    Rejected {
        key: HouseholdExpenseKey,
        error: EconomicError,
    },
}

impl HouseholdExpenseOutcome {
    /// Whether the charge is persisted exactly once (applied or replayed).
    pub fn is_applied(&self) -> bool {
        matches!(
            self,
            HouseholdExpenseOutcome::Applied { .. }
                | HouseholdExpenseOutcome::AlreadyApplied { .. }
        )
    }
}

/// Calendar day owning a tick.
pub const fn expense_day(tick: Tick) -> u64 {
    tick.0 / crate::TICKS_PER_DAY
}

/// Builds the idempotency key for one charge at `tick`.
pub const fn household_expense_key(
    household: HouseholdId,
    tick: Tick,
    kind: ExpenseKind,
) -> HouseholdExpenseKey {
    HouseholdExpenseKey {
        household,
        day: expense_day(tick),
        kind,
    }
}

/// Applies one mandatory expense, recording it exactly once.
///
/// The account is charged when funds suffice; otherwise the full amount is
/// added to the fixed debt ledger. A debt-limit breach is returned before any
/// transaction/key insertion, so the state is unchanged.
///
/// The key must be built for the current tick (`expense_day(key) ==
/// expense_day(world.time.tick)`); the app always does this. A mismatched key
/// is an API precondition — the resulting ledger would fail validation.
pub fn apply_household_expense(
    world: &WorldState,
    context: &mut SimulationContext,
    key: HouseholdExpenseKey,
    amount: Money,
) -> Result<HouseholdExpenseOutcome, EconomicError> {
    if amount.0 == 0 {
        return Err(EconomicError::InvalidAmount);
    }
    if !world
        .households
        .iter()
        .any(|household| household.id == key.household)
    {
        return Err(EconomicError::UnknownHousehold(key.household));
    }
    if !context.economy.accounts.contains_key(&key.household) {
        return Err(EconomicError::UnknownAccount(key.household));
    }
    if context.economy.expense_ledger.len() >= HOUSEHOLD_EXPENSE_CAPACITY {
        return Err(EconomicError::TransactionCapacityExceeded);
    }
    if let Some(record) = context.economy.expense_ledger.get(&key) {
        let balance = account_balance(context, key.household);
        let debt = context
            .economy
            .household_debts
            .get(&key.household)
            .copied()
            .unwrap_or(Money(0));
        let financed_by_debt = matches!(
            context
                .economy
                .transactions
                .get(&record.transaction)
                .map(|transaction| transaction.direction),
            Some(EconomicDirection::Debt)
        );
        return Ok(HouseholdExpenseOutcome::AlreadyApplied {
            key,
            balance,
            debt,
            transaction: record.transaction,
            financed_by_debt,
        });
    }

    let balance = account_balance(context, key.household);
    let debt = context
        .economy
        .household_debts
        .get(&key.household)
        .copied()
        .unwrap_or(Money(0));
    let financed_by_debt = balance.0 < amount.0;
    if financed_by_debt && debt.0.saturating_add(amount.0) > super::HOUSEHOLD_DEBT_LIMIT {
        return Err(EconomicError::DebtLimitExceeded {
            household: key.household,
            debt,
            amount,
            limit: Money(super::HOUSEHOLD_DEBT_LIMIT),
        });
    }
    let transaction_id = allocate_transaction_id(context)?;
    let direction = if financed_by_debt {
        EconomicDirection::Debt
    } else {
        EconomicDirection::Expense
    };
    let transaction = EconomicTransaction {
        id: transaction_id,
        tick: world.time.tick,
        household: key.household,
        direction,
        amount,
        source: EconomicSource::External,
        event_key: EconomicEventKey::External(transaction_id),
    };
    match apply_transaction(world, context, transaction) {
        Ok(EconomicApplyResult::Applied { balance }) => {
            let debt = context
                .economy
                .household_debts
                .get(&key.household)
                .copied()
                .unwrap_or(Money(0));
            context.economy.expense_ledger.insert(
                key,
                RecordedExpense {
                    transaction: transaction_id,
                    amount,
                },
            );
            Ok(HouseholdExpenseOutcome::Applied {
                key,
                balance,
                debt,
                transaction: transaction_id,
                financed_by_debt,
            })
        }
        Ok(EconomicApplyResult::AlreadyApplied { balance }) => {
            Ok(HouseholdExpenseOutcome::AlreadyApplied {
                key,
                balance,
                debt: context
                    .economy
                    .household_debts
                    .get(&key.household)
                    .copied()
                    .unwrap_or(Money(0)),
                transaction: transaction_id,
                financed_by_debt,
            })
        }
        Err(error) => Ok(HouseholdExpenseOutcome::Rejected { key, error }),
    }
}

/// Read-only aggregate flows for one household, derived from canonical
/// transactions and the debt ledger (never a second source of truth).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HouseholdLedgerSummary {
    pub balance: Money,
    pub debt: Money,
    pub income: Money,
    pub expenses: Money,
    pub debt_increases: Money,
    pub transactions: usize,
    pub expense_entries: usize,
}

pub fn household_ledger_summary(
    context: &SimulationContext,
    household: HouseholdId,
) -> HouseholdLedgerSummary {
    let mut summary = HouseholdLedgerSummary {
        balance: account_balance(context, household),
        debt: context
            .economy
            .household_debts
            .get(&household)
            .copied()
            .unwrap_or(Money(0)),
        ..HouseholdLedgerSummary::default()
    };
    for transaction in context.economy.transactions.values() {
        if transaction.household != household {
            continue;
        }
        summary.transactions += 1;
        match transaction.direction {
            EconomicDirection::Income => {
                summary.income = summary.income.saturating_add(transaction.amount)
            }
            EconomicDirection::Expense => {
                summary.expenses = summary.expenses.saturating_add(transaction.amount)
            }
            EconomicDirection::Debt => {
                summary.debt_increases = summary.debt_increases.saturating_add(transaction.amount)
            }
        }
    }
    summary.expense_entries = context
        .economy
        .expense_ledger
        .values()
        .filter(|record| {
            context
                .economy
                .transactions
                .get(&record.transaction)
                .is_some_and(|transaction| transaction.household == household)
        })
        .count();
    summary
}

/// Recent transactions for one household, newest-first and bounded by
/// `limit`; used by the read-only budget projection.
pub fn recent_household_transactions(
    context: &SimulationContext,
    household: HouseholdId,
    limit: usize,
) -> Vec<crate::EconomicTransaction> {
    let mut transactions: Vec<_> = context
        .economy
        .transactions
        .values()
        .filter(|transaction| transaction.household == household)
        .copied()
        .collect();
    transactions.sort_by_key(|transaction| (transaction.tick, transaction.id));
    transactions.truncate(limit);
    transactions.into_iter().rev().collect()
}

/// Deterministic shop object ids for a home lot: base + lot*stride + index.
pub const SHOP_OBJECT_BASE_ID: u64 = 20_000;
pub const SHOP_OBJECT_STRIDE: u64 = 10;
pub const SHOP_OBJECT_COUNT: usize = 3;

/// One purchasable object and its canonical price.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShopItem {
    pub object_id: ObjectId,
    pub kind: WorldObjectKind,
    pub price: Money,
}

/// The minimal purchase catalog for a home: TV, desk and a second bed.
pub fn shop_items_for_home(home_lot: LotId) -> [ShopItem; SHOP_OBJECT_COUNT] {
    [
        ShopItem {
            object_id: ObjectId(SHOP_OBJECT_BASE_ID + u64::from(home_lot.0) * SHOP_OBJECT_STRIDE),
            kind: WorldObjectKind::Tv,
            price: Money(220),
        },
        ShopItem {
            object_id: ObjectId(
                SHOP_OBJECT_BASE_ID + u64::from(home_lot.0) * SHOP_OBJECT_STRIDE + 1,
            ),
            kind: WorldObjectKind::Desk,
            price: Money(140),
        },
        ShopItem {
            object_id: ObjectId(
                SHOP_OBJECT_BASE_ID + u64::from(home_lot.0) * SHOP_OBJECT_STRIDE + 2,
            ),
            kind: WorldObjectKind::Bed,
            price: Money(250),
        },
    ]
}

/// Typed purchase failure. Every variant is returned before any mutation for
/// unknown/non-catalog targets; economic failures carry the owner error.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PurchaseError {
    UnknownObject(ObjectId),
    NotACatalogObject {
        object_id: ObjectId,
        home_lot: LotId,
    },
    UnknownHome(HouseholdId),
    NoControlledHousehold,
    Economic(EconomicError),
}

impl From<EconomicError> for PurchaseError {
    fn from(error: EconomicError) -> Self {
        PurchaseError::Economic(error)
    }
}

/// Outcome of an atomic shop purchase.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PurchaseOutcome {
    Purchased {
        object_id: ObjectId,
        balance: Money,
    },
    AlreadyOwned {
        object_id: ObjectId,
        owner: Option<HouseholdId>,
        balance: Money,
    },
    AlreadyApplied {
        object_id: ObjectId,
        balance: Money,
    },
}

/// Atomically buys a catalog object for `household` with a canonical Expense
/// transaction and `acquire_object` ownership in one operation. Insufficient
/// funds returns the typed economic error with no ownership/transaction.
pub fn purchase_shop_object(
    world: &WorldState,
    context: &mut SimulationContext,
    household: HouseholdId,
    home_lot: LotId,
    object_id: ObjectId,
) -> Result<PurchaseOutcome, PurchaseError> {
    let Some(object) = world.objects.iter().find(|object| object.id == object_id) else {
        return Err(PurchaseError::UnknownObject(object_id));
    };
    let Some(item) = shop_items_for_home(home_lot)
        .into_iter()
        .find(|item| item.object_id == object_id)
    else {
        return Err(PurchaseError::NotACatalogObject {
            object_id,
            home_lot,
        });
    };
    if object.kind != item.kind {
        return Err(PurchaseError::NotACatalogObject {
            object_id,
            home_lot,
        });
    }
    if let Some(owner) = context.economy.ownership.get(&object_id).copied() {
        return Ok(PurchaseOutcome::AlreadyOwned {
            object_id,
            owner: Some(owner),
            balance: account_balance(context, household),
        });
    }
    let transaction_id = allocate_transaction_id(context)?;
    let transaction = EconomicTransaction {
        id: transaction_id,
        tick: world.time.tick,
        household,
        direction: EconomicDirection::Expense,
        amount: item.price,
        source: EconomicSource::External,
        event_key: EconomicEventKey::External(transaction_id),
    };
    match acquire_object(world, context, transaction, object_id) {
        Ok(EconomicApplyResult::Applied { balance }) => {
            Ok(PurchaseOutcome::Purchased { object_id, balance })
        }
        Ok(EconomicApplyResult::AlreadyApplied { balance }) => {
            Ok(PurchaseOutcome::AlreadyApplied { object_id, balance })
        }
        Err(error) => Err(PurchaseError::Economic(error)),
    }
}

pub mod serde_expense_ledger {
    use super::*;

    pub fn serialize<S>(
        ledger: &BTreeMap<HouseholdExpenseKey, RecordedExpense>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        ledger.iter().collect::<Vec<_>>().serialize(serializer)
    }

    pub fn deserialize<'de, D>(
        deserializer: D,
    ) -> Result<BTreeMap<HouseholdExpenseKey, RecordedExpense>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let entries = Vec::<(HouseholdExpenseKey, RecordedExpense)>::deserialize(deserializer)?;
        let mut ledger = BTreeMap::new();
        for (key, record) in entries {
            if ledger.insert(key, record).is_some() {
                return Err(serde::de::Error::custom("duplicate expense ledger key"));
            }
        }
        Ok(ledger)
    }
}

/// Deterministic per-household expense ledger report used by the day harness.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HouseholdExpenseReport {
    pub household: HouseholdId,
    pub charges: usize,
    pub applied: usize,
    pub already_applied: usize,
    pub rejected: usize,
    pub skipped_no_account: usize,
    pub outcomes: Vec<HouseholdExpenseOutcome>,
}

impl HouseholdExpenseReport {
    pub fn total_charges(&self) -> usize {
        self.applied + self.already_applied
    }
}
