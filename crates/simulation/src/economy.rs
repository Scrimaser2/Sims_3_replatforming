use super::{
    HouseholdId, ObjectId, SimId, SimulationContext, Tick, WorkTransition, WorkTransitionKey,
    WorldState,
};
use crate::household_economy::{HouseholdExpenseKey, RecordedExpense};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub mod serde_economic_events {
    use super::*;

    pub fn serialize<S>(
        events: &BTreeMap<EconomicEventKey, EconomicTransactionId>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        events.iter().collect::<Vec<_>>().serialize(serializer)
    }

    pub fn deserialize<'de, D>(
        deserializer: D,
    ) -> Result<BTreeMap<EconomicEventKey, EconomicTransactionId>, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let entries = Vec::<(EconomicEventKey, EconomicTransactionId)>::deserialize(deserializer)?;
        let mut events = BTreeMap::new();
        for (key, id) in entries {
            if events.insert(key, id).is_some() {
                return Err(serde::de::Error::custom("duplicate economic event key"));
            }
        }
        Ok(events)
    }
}

pub mod serde_economic_failures {
    use super::*;

    pub fn serialize<S>(
        failures: &BTreeMap<EconomicEventKey, EconomicFailureCode>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        failures.iter().collect::<Vec<_>>().serialize(serializer)
    }

    pub fn deserialize<'de, D>(
        deserializer: D,
    ) -> Result<BTreeMap<EconomicEventKey, EconomicFailureCode>, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let entries = Vec::<(EconomicEventKey, EconomicFailureCode)>::deserialize(deserializer)?;
        let mut failures = BTreeMap::new();
        for (key, code) in entries {
            if failures.insert(key, code).is_some() {
                return Err(serde::de::Error::custom("duplicate economic failure key"));
            }
        }
        Ok(failures)
    }
}

pub const ECONOMIC_ACCOUNT_CAPACITY: usize = 4_096;
pub const ECONOMIC_TRANSACTION_CAPACITY: usize = 16_384;
pub const ECONOMIC_OWNERSHIP_CAPACITY: usize = 8_192;
pub const ECONOMIC_WAGE_REVISION_CAPACITY: usize = 4_096;
/// Fixed household debt ceiling for mandatory expenses (TASK-126).
///
/// Purchases do not use this policy; only recurring expenses may be financed
/// up to this bounded amount. The limit is canonical data, not a per-player
/// setting, so a save cannot raise it.
pub const HOUSEHOLD_DEBT_LIMIT: u64 = 1_000;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct Money(pub u64);

impl Money {
    pub const fn saturating_add(self, other: Money) -> Money {
        Money(self.0.saturating_add(other.0))
    }
}

#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize,
)]
pub struct EconomicTransactionId(pub u64);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub enum EconomicEventKey {
    External(EconomicTransactionId),
    WorkCompletion(WorkTransitionKey),
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum EconomicDirection {
    Income,
    Expense,
    /// Increases household debt without changing the cash account.
    Debt,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum EconomicSource {
    External,
    WorkCompletion { schedule_id: super::ScheduleId },
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct EconomicTransaction {
    pub id: EconomicTransactionId,
    pub tick: Tick,
    pub household: HouseholdId,
    pub direction: EconomicDirection,
    pub amount: Money,
    pub source: EconomicSource,
    pub event_key: EconomicEventKey,
}

/// Deterministic, authored wage revision for one work unit.
///
/// Revisions take effect at the supplied simulation tick. They are persisted
/// as domain data so settlement never derives income from wall-clock time or
/// schedule duration.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct WageRevision {
    pub revision: u64,
    pub effective_tick: Tick,
    pub amount: Money,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EconomicError {
    UnknownHousehold(HouseholdId),
    UnknownAccount(HouseholdId),
    DuplicateAccount(HouseholdId),
    DuplicateTransaction(EconomicTransactionId),
    ConflictingEvent(EconomicEventKey),
    InvalidAmount,
    InsufficientFunds {
        household: HouseholdId,
        balance: Money,
        amount: Money,
    },
    BalanceOverflow(HouseholdId),
    OutOfOrder {
        previous_tick: Tick,
        previous_id: EconomicTransactionId,
    },
    FutureTransaction {
        transaction_tick: Tick,
        current_tick: Tick,
    },
    TransactionCapacityExceeded,
    WageRevisionCapacityExceeded,
    AccountCapacityExceeded,
    OwnershipCapacityExceeded,
    UnknownWorkUnit(super::WorkUnitId),
    DuplicateWageRevision {
        work_unit: super::WorkUnitId,
        revision: u64,
    },
    UnknownObject(ObjectId),
    AlreadyOwned(ObjectId),
    NotOwner {
        object: ObjectId,
        household: HouseholdId,
    },
    DebtLimitExceeded {
        household: HouseholdId,
        debt: Money,
        amount: Money,
        limit: Money,
    },
    UnknownSim(SimId),
    InvalidWorkCompletion(super::ScheduleId),
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum EconomicFailureCode {
    UnknownAccount,
    DuplicateTransaction,
    ConflictingEvent,
    BalanceOverflow,
    OutOfOrder,
    FutureTransaction,
    TransactionCapacityExceeded,
    InvalidWorkCompletion,
    DebtLimitExceeded,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EconomicApplyResult {
    Applied { balance: Money },
    AlreadyApplied { balance: Money },
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct EconomicState {
    #[serde(default)]
    pub accounts: BTreeMap<HouseholdId, Money>,
    #[serde(default)]
    pub transactions: BTreeMap<EconomicTransactionId, EconomicTransaction>,
    #[serde(default)]
    #[serde(with = "serde_economic_events")]
    pub applied_events: BTreeMap<EconomicEventKey, EconomicTransactionId>,
    #[serde(default)]
    pub ownership: BTreeMap<ObjectId, HouseholdId>,
    #[serde(default)]
    pub last_transaction_order: Option<(Tick, EconomicTransactionId)>,
    #[serde(default)]
    pub work_income: BTreeMap<super::WorkUnitId, Money>,
    #[serde(default)]
    pub wage_revisions: BTreeMap<super::WorkUnitId, Vec<WageRevision>>,
    #[serde(default)]
    #[serde(with = "serde_economic_failures")]
    pub failed_events: BTreeMap<EconomicEventKey, EconomicFailureCode>,
    #[serde(default = "default_next_transaction_id")]
    pub next_transaction_id: EconomicTransactionId,
    #[serde(default)]
    pub household_debts: BTreeMap<HouseholdId, Money>,
    #[serde(default, with = "crate::household_economy::serde_expense_ledger")]
    pub expense_ledger: BTreeMap<HouseholdExpenseKey, RecordedExpense>,
}

const fn default_next_transaction_id() -> EconomicTransactionId {
    EconomicTransactionId(1)
}

pub fn open_account(
    world: &WorldState,
    context: &mut SimulationContext,
    household: HouseholdId,
    opening_balance: Money,
) -> Result<(), EconomicError> {
    require_household(world, household)?;
    if context.economy.accounts.contains_key(&household) {
        return Err(EconomicError::DuplicateAccount(household));
    }
    if context.economy.accounts.len() >= ECONOMIC_ACCOUNT_CAPACITY {
        return Err(EconomicError::AccountCapacityExceeded);
    }
    context.economy.accounts.insert(household, opening_balance);
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum TransactionOrderMode {
    /// External transactions must be dated at or before world time and in
    /// non-decreasing `(tick, id)` ledger order.
    Strict,
    /// Work-income settlement only. The caller supplies an effective tick
    /// (see `effective_work_settlement_tick`), so the future/order guards are
    /// replaced by that computation; all other validation still applies and
    /// the order marker never moves backwards.
    WorkSettlement,
}

pub fn apply_transaction(
    world: &WorldState,
    context: &mut SimulationContext,
    transaction: EconomicTransaction,
) -> Result<EconomicApplyResult, EconomicError> {
    apply_transaction_with_mode(world, context, transaction, TransactionOrderMode::Strict)
}

fn apply_transaction_with_mode(
    world: &WorldState,
    context: &mut SimulationContext,
    transaction: EconomicTransaction,
    mode: TransactionOrderMode,
) -> Result<EconomicApplyResult, EconomicError> {
    require_household(world, transaction.household)?;
    if !context
        .economy
        .accounts
        .contains_key(&transaction.household)
    {
        return Err(EconomicError::UnknownAccount(transaction.household));
    }
    if transaction.amount.0 == 0 {
        return Err(EconomicError::InvalidAmount);
    }
    if let Some(existing_id) = context.economy.applied_events.get(&transaction.event_key) {
        let Some(existing) = context.economy.transactions.get(existing_id) else {
            return Err(EconomicError::ConflictingEvent(transaction.event_key));
        };
        if existing == &transaction {
            return Ok(EconomicApplyResult::AlreadyApplied {
                balance: account_balance(context, transaction.household),
            });
        }
        return Err(EconomicError::ConflictingEvent(transaction.event_key));
    }
    // Reject future-dated transactions before any mutation (and before they
    // can poison the order marker). Idempotent replay above is exempt: it
    // does not mutate, and a restored earlier world may legitimately replay
    // a transaction that was applied at a later tick.
    if mode == TransactionOrderMode::Strict && transaction.tick > world.time.tick {
        return Err(EconomicError::FutureTransaction {
            transaction_tick: transaction.tick,
            current_tick: world.time.tick,
        });
    }
    if context.economy.transactions.contains_key(&transaction.id) {
        return Err(EconomicError::DuplicateTransaction(transaction.id));
    }
    if context.economy.transactions.len() >= ECONOMIC_TRANSACTION_CAPACITY {
        return Err(EconomicError::TransactionCapacityExceeded);
    }
    if mode == TransactionOrderMode::Strict {
        if let Some((previous_tick, previous_id)) = context.economy.last_transaction_order {
            if (transaction.tick, transaction.id) < (previous_tick, previous_id) {
                return Err(EconomicError::OutOfOrder {
                    previous_tick,
                    previous_id,
                });
            }
        }
    }
    let balance = account_balance(context, transaction.household);
    let next_debt = match transaction.direction {
        EconomicDirection::Debt => {
            let debt = context
                .economy
                .household_debts
                .get(&transaction.household)
                .copied()
                .unwrap_or(Money(0));
            let next = debt.0.checked_add(transaction.amount.0).ok_or(
                EconomicError::DebtLimitExceeded {
                    household: transaction.household,
                    debt,
                    amount: transaction.amount,
                    limit: Money(HOUSEHOLD_DEBT_LIMIT),
                },
            )?;
            if next > HOUSEHOLD_DEBT_LIMIT {
                return Err(EconomicError::DebtLimitExceeded {
                    household: transaction.household,
                    debt,
                    amount: transaction.amount,
                    limit: Money(HOUSEHOLD_DEBT_LIMIT),
                });
            }
            Some(Money(next))
        }
        EconomicDirection::Income | EconomicDirection::Expense => None,
    };
    let next_balance = match transaction.direction {
        EconomicDirection::Income => balance
            .0
            .checked_add(transaction.amount.0)
            .map(Money)
            .ok_or(EconomicError::BalanceOverflow(transaction.household))?,
        EconomicDirection::Expense => {
            if balance.0 < transaction.amount.0 {
                return Err(EconomicError::InsufficientFunds {
                    household: transaction.household,
                    balance,
                    amount: transaction.amount,
                });
            }
            Money(balance.0 - transaction.amount.0)
        }
        // Debt never changes the cash account; the debt ledger is updated
        // below only after all validations and before any insertion.
        EconomicDirection::Debt => balance,
    };
    context
        .economy
        .accounts
        .insert(transaction.household, next_balance);
    if let Some(debt) = next_debt {
        context
            .economy
            .household_debts
            .insert(transaction.household, debt);
    }
    context
        .economy
        .applied_events
        .insert(transaction.event_key, transaction.id);
    context
        .economy
        .transactions
        .insert(transaction.id, transaction);
    if transaction.id >= context.economy.next_transaction_id && transaction.id.0 < u64::MAX {
        context.economy.next_transaction_id = EconomicTransactionId(transaction.id.0 + 1);
    }
    // The marker is monotonic: work settlement at an effective tick behind
    // the marker (e.g. after restore + fast-forward) must not rewind it.
    let order = (transaction.tick, transaction.id);
    if context
        .economy
        .last_transaction_order
        .is_none_or(|previous| order >= previous)
    {
        context.economy.last_transaction_order = Some(order);
    }
    Ok(EconomicApplyResult::Applied {
        balance: next_balance,
    })
}

/// Registers initial household contents (objects that already exist in the
/// home) without a purchase transaction. Unlike [`acquire_object`] this is a
/// setup-time ownership assignment, not an economic flow; it never creates or
/// removes objects and is idempotent for the same owner.
pub fn register_initial_ownership(
    world: &WorldState,
    context: &mut SimulationContext,
    household: HouseholdId,
    objects: &[ObjectId],
) -> Result<(), EconomicError> {
    require_household(world, household)?;
    let mut added = 0_usize;
    for object in objects {
        require_object(world, *object)?;
        match context.economy.ownership.get(object) {
            Some(owner) if *owner == household => continue,
            Some(_) => return Err(EconomicError::AlreadyOwned(*object)),
            None => {}
        }
        if context.economy.ownership.len() >= ECONOMIC_OWNERSHIP_CAPACITY {
            return Err(EconomicError::OwnershipCapacityExceeded);
        }
        context.economy.ownership.insert(*object, household);
        added += 1;
    }
    let _ = added;
    Ok(())
}

pub fn acquire_object(
    world: &WorldState,
    context: &mut SimulationContext,
    transaction: EconomicTransaction,
    object: ObjectId,
) -> Result<EconomicApplyResult, EconomicError> {
    require_object(world, object)?;
    // An exact replay of the transaction that bought this object is
    // idempotent while the object is still owned; a different purchase
    // against an owned object is not. Replay after `dispose_object` must
    // likewise not mutate: ownership is inserted only for a fresh `Applied`.
    let already_applied = context
        .economy
        .applied_events
        .get(&transaction.event_key)
        .and_then(|id| context.economy.transactions.get(id))
        .is_some_and(|existing| existing == &transaction);
    if context.economy.ownership.contains_key(&object) && !already_applied {
        return Err(EconomicError::AlreadyOwned(object));
    }
    if !already_applied && context.economy.ownership.len() >= ECONOMIC_OWNERSHIP_CAPACITY {
        return Err(EconomicError::OwnershipCapacityExceeded);
    }
    if transaction.direction != EconomicDirection::Expense {
        return Err(EconomicError::InvalidAmount);
    }
    let result = apply_transaction(world, context, transaction)?;
    if matches!(result, EconomicApplyResult::Applied { .. }) {
        context
            .economy
            .ownership
            .insert(object, transaction.household);
    }
    Ok(result)
}

pub fn dispose_object(
    context: &mut SimulationContext,
    object: ObjectId,
    household: HouseholdId,
) -> Result<(), EconomicError> {
    match context.economy.ownership.get(&object).copied() {
        Some(owner) if owner == household => {
            context.economy.ownership.remove(&object);
            Ok(())
        }
        Some(_) | None => Err(EconomicError::NotOwner { object, household }),
    }
}

pub fn transfer_object(
    world: &WorldState,
    context: &mut SimulationContext,
    object: ObjectId,
    from: HouseholdId,
    to: HouseholdId,
) -> Result<(), EconomicError> {
    require_object(world, object)?;
    require_household(world, to)?;
    if from == to {
        return Err(EconomicError::NotOwner {
            object,
            household: from,
        });
    }
    if context.economy.ownership.get(&object).copied() != Some(from) {
        return Err(EconomicError::NotOwner {
            object,
            household: from,
        });
    }
    context.economy.ownership.insert(object, to);
    Ok(())
}

pub fn apply_work_income(
    world: &WorldState,
    context: &mut SimulationContext,
    schedule_id: super::ScheduleId,
    transaction_id: EconomicTransactionId,
    amount: Money,
) -> Result<EconomicApplyResult, EconomicError> {
    let schedule = context
        .work_schedules
        .get(&schedule_id)
        .copied()
        .ok_or(EconomicError::InvalidWorkCompletion(schedule_id))?;
    if schedule.status != super::WorkStatus::Completed {
        return Err(EconomicError::InvalidWorkCompletion(schedule_id));
    }
    let key = WorkTransitionKey {
        schedule_id,
        transition: WorkTransition::WorkCompleted,
    };
    if !context.applied_work_transitions.contains(&key) {
        return Err(EconomicError::InvalidWorkCompletion(schedule_id));
    }
    let household = world
        .sims
        .iter()
        .find(|sim| sim.id == schedule.sim_id)
        .ok_or(EconomicError::UnknownSim(schedule.sim_id))?
        .household;
    let event_key = EconomicEventKey::WorkCompletion(key);
    let canonical = EconomicTransaction {
        id: transaction_id,
        tick: schedule.completion_tick,
        household,
        direction: EconomicDirection::Income,
        amount,
        source: EconomicSource::WorkCompletion { schedule_id },
        event_key,
    };
    // Idempotent replay: the stored transaction may carry an effective
    // settlement tick recalculated by an earlier attempt, so identity is
    // compared ignoring `tick`. A different id/amount/source still conflicts.
    if let Some(existing_id) = context.economy.applied_events.get(&event_key) {
        let Some(existing) = context.economy.transactions.get(existing_id) else {
            return Err(EconomicError::ConflictingEvent(event_key));
        };
        let mut existing_identity = *existing;
        existing_identity.tick = canonical.tick;
        if existing_identity == canonical {
            return Ok(EconomicApplyResult::AlreadyApplied {
                balance: account_balance(context, household),
            });
        }
        return Err(EconomicError::ConflictingEvent(event_key));
    }
    // Settle by effective tick instead of losing income to `OutOfOrder`
    // (e.g. completion tick behind the ledger marker after restore +
    // fast-forward, or ahead of a rewound world clock). Wage amount
    // resolution still uses the completion tick; only the ledger tick is
    // effective. This is a single bounded internal attempt: settlement is
    // applied once in settlement mode with the effective tick, never looped.
    let mut transaction = canonical;
    transaction.tick = effective_work_settlement_tick(world, context, schedule.completion_tick);
    apply_transaction_with_mode(
        world,
        context,
        transaction,
        TransactionOrderMode::WorkSettlement,
    )
}

/// Effective ledger tick for work-income settlement.
///
/// Preserves the completion tick when it is already applicable. Otherwise
/// settles at the latest tick that does not move the ledger marker
/// backwards: clamped to world time when the marker is at or behind world
/// time, or at the marker itself when a legacy/future-poisoned marker is
/// ahead of world time (the marker is left unchanged in that case).
fn effective_work_settlement_tick(
    world: &WorldState,
    context: &SimulationContext,
    completion_tick: Tick,
) -> Tick {
    let now = world.time.tick;
    match context.economy.last_transaction_order {
        Some((previous_tick, _)) if previous_tick > now => previous_tick,
        Some((previous_tick, _)) => completion_tick.max(previous_tick).min(now),
        None => completion_tick.min(now),
    }
}

pub fn register_work_income(
    context: &mut SimulationContext,
    work_unit_id: super::WorkUnitId,
    amount: Money,
) -> Result<(), EconomicError> {
    if amount.0 == 0 {
        return Err(EconomicError::InvalidAmount);
    }
    context.economy.work_income.insert(work_unit_id, amount);
    Ok(())
}

/// Adds one explicit wage revision while preserving deterministic ordering.
/// The legacy `work_income` map remains supported for old payloads and
/// callers; a revision takes precedence when it is effective at settlement.
pub fn register_wage_revision(
    context: &mut SimulationContext,
    work_unit_id: super::WorkUnitId,
    revision: WageRevision,
) -> Result<(), EconomicError> {
    if revision.amount.0 == 0 {
        return Err(EconomicError::InvalidAmount);
    }
    if !context.work_definitions.contains_key(&work_unit_id) {
        return Err(EconomicError::UnknownWorkUnit(work_unit_id));
    }
    if context
        .economy
        .wage_revisions
        .values()
        .map(Vec::len)
        .sum::<usize>()
        >= ECONOMIC_WAGE_REVISION_CAPACITY
    {
        return Err(EconomicError::WageRevisionCapacityExceeded);
    }
    let revisions = context
        .economy
        .wage_revisions
        .entry(work_unit_id)
        .or_default();
    if revisions.iter().any(|existing| {
        existing.revision == revision.revision || existing.effective_tick == revision.effective_tick
    }) {
        return Err(EconomicError::DuplicateWageRevision {
            work_unit: work_unit_id,
            revision: revision.revision,
        });
    }
    revisions.push(revision);
    revisions.sort_by_key(|item| (item.effective_tick, item.revision));
    Ok(())
}

fn resolve_work_income(
    context: &SimulationContext,
    work_unit_id: super::WorkUnitId,
    completion_tick: Tick,
) -> Option<Money> {
    context
        .economy
        .wage_revisions
        .get(&work_unit_id)
        .and_then(|revisions| {
            revisions
                .iter()
                .filter(|revision| revision.effective_tick <= completion_tick)
                .max_by_key(|revision| (revision.effective_tick, revision.revision))
                .map(|revision| revision.amount)
        })
        .or_else(|| context.economy.work_income.get(&work_unit_id).copied())
}

pub(crate) fn allocate_transaction_id(
    context: &mut SimulationContext,
) -> Result<EconomicTransactionId, EconomicError> {
    let mut candidate = context.economy.next_transaction_id;
    while context.economy.transactions.contains_key(&candidate) {
        if candidate.0 == u64::MAX {
            return Err(EconomicError::TransactionCapacityExceeded);
        }
        candidate = EconomicTransactionId(candidate.0 + 1);
    }
    context.economy.next_transaction_id = if candidate.0 == u64::MAX {
        candidate
    } else {
        EconomicTransactionId(candidate.0 + 1)
    };
    Ok(candidate)
}

fn failure_code(error: EconomicError) -> EconomicFailureCode {
    match error {
        EconomicError::UnknownAccount(_) => EconomicFailureCode::UnknownAccount,
        EconomicError::DuplicateTransaction(_) => EconomicFailureCode::DuplicateTransaction,
        EconomicError::ConflictingEvent(_) => EconomicFailureCode::ConflictingEvent,
        EconomicError::BalanceOverflow(_) => EconomicFailureCode::BalanceOverflow,
        EconomicError::OutOfOrder { .. } => EconomicFailureCode::OutOfOrder,
        EconomicError::FutureTransaction { .. } => EconomicFailureCode::FutureTransaction,
        EconomicError::TransactionCapacityExceeded => {
            EconomicFailureCode::TransactionCapacityExceeded
        }
        EconomicError::InvalidWorkCompletion(_) | EconomicError::UnknownSim(_) => {
            EconomicFailureCode::InvalidWorkCompletion
        }
        EconomicError::UnknownWorkUnit(_) => EconomicFailureCode::InvalidWorkCompletion,
        EconomicError::DebtLimitExceeded { .. } => EconomicFailureCode::DebtLimitExceeded,
        EconomicError::UnknownHousehold(_)
        | EconomicError::InvalidAmount
        | EconomicError::InsufficientFunds { .. }
        | EconomicError::AccountCapacityExceeded
        | EconomicError::WageRevisionCapacityExceeded
        | EconomicError::DuplicateWageRevision { .. }
        | EconomicError::OwnershipCapacityExceeded
        | EconomicError::UnknownObject(_)
        | EconomicError::AlreadyOwned(_)
        | EconomicError::NotOwner { .. }
        | EconomicError::DuplicateAccount(_) => EconomicFailureCode::InvalidWorkCompletion,
    }
}

pub(crate) fn settle_work_income(
    world: &WorldState,
    context: &mut SimulationContext,
    schedule_id: super::ScheduleId,
) {
    let Some(schedule) = context.work_schedules.get(&schedule_id).copied() else {
        return;
    };
    let Some(amount) =
        resolve_work_income(context, schedule.work_unit_id, schedule.completion_tick)
    else {
        return;
    };
    let key = EconomicEventKey::WorkCompletion(WorkTransitionKey {
        schedule_id,
        transition: WorkTransition::WorkCompleted,
    });
    if context.economy.applied_events.contains_key(&key) {
        return;
    }
    // `OutOfOrder`/`FutureTransaction` failures are retryable, never
    // terminal: a legacy failed entry with one of those codes (or a fresh
    // result below) is re-attempted by effective-tick settlement on the
    // next invocation for this schedule instead of losing the income.
    // Every other failure code keeps its terminal failed-ledger semantics.
    let retryable_failure = matches!(
        context.economy.failed_events.get(&key),
        Some(EconomicFailureCode::OutOfOrder | EconomicFailureCode::FutureTransaction)
    );
    if context.economy.failed_events.contains_key(&key) && !retryable_failure {
        return;
    }
    if retryable_failure {
        context.economy.failed_events.remove(&key);
    }
    let transaction_id = match allocate_transaction_id(context) {
        Ok(transaction_id) => transaction_id,
        Err(error) => {
            context
                .economy
                .failed_events
                .insert(key, failure_code(error));
            return;
        }
    };
    if let Err(error) = apply_work_income(world, context, schedule_id, transaction_id, amount) {
        // Effective-tick settlement makes OutOfOrder/Future unreachable in
        // practice; if one ever surfaces, restore the (retryable) failed
        // marker explicitly instead of converting it to a terminal loss.
        // The next settle invocation for this schedule retries it.
        context
            .economy
            .failed_events
            .insert(key, failure_code(error));
    }
}

pub fn account_balance(context: &SimulationContext, household: HouseholdId) -> Money {
    context
        .economy
        .accounts
        .get(&household)
        .copied()
        .unwrap_or(Money(0))
}

pub fn validate_economy_state(
    world: &WorldState,
    context: &SimulationContext,
) -> Result<(), &'static str> {
    let household_ids = world
        .households
        .iter()
        .map(|household| household.id)
        .collect::<BTreeSet<_>>();
    let object_ids = world
        .objects
        .iter()
        .map(|object| object.id)
        .collect::<BTreeSet<_>>();
    let economy = &context.economy;
    if economy.accounts.len() > ECONOMIC_ACCOUNT_CAPACITY
        || economy.transactions.len() > ECONOMIC_TRANSACTION_CAPACITY
        || economy.ownership.len() > ECONOMIC_OWNERSHIP_CAPACITY
        || economy.applied_events.len() > ECONOMIC_TRANSACTION_CAPACITY
        || economy.failed_events.len() > ECONOMIC_TRANSACTION_CAPACITY
        || economy.expense_ledger.len() > ECONOMIC_TRANSACTION_CAPACITY
    {
        return Err("economy state exceeds configured capacity");
    }
    if economy
        .accounts
        .keys()
        .any(|id| !household_ids.contains(id))
        || economy
            .transactions
            .values()
            .any(|transaction| !household_ids.contains(&transaction.household))
        || economy
            .ownership
            .values()
            .any(|id| !household_ids.contains(id))
        || economy.ownership.keys().any(|id| !object_ids.contains(id))
    {
        return Err("economy state references an unknown household or object");
    }
    if economy
        .transactions
        .iter()
        .any(|(id, transaction)| *id != transaction.id || transaction.amount.0 == 0)
    {
        return Err("economy transaction identity or amount is invalid");
    }
    if economy.applied_events.len() != economy.transactions.len()
        || economy
            .transactions
            .iter()
            .any(|(id, transaction)| economy.applied_events.get(&transaction.event_key) != Some(id))
        || economy.applied_events.iter().any(|(key, id)| {
            economy
                .transactions
                .get(id)
                .is_none_or(|transaction| transaction.event_key != *key)
        })
    {
        return Err("economy applied-event index is inconsistent");
    }
    for transaction in economy.transactions.values() {
        match (transaction.source, transaction.event_key) {
            (EconomicSource::External, EconomicEventKey::External(id)) if id == transaction.id => {}
            (
                EconomicSource::WorkCompletion { schedule_id },
                EconomicEventKey::WorkCompletion(key),
            ) if key.schedule_id == schedule_id
                && key.transition == WorkTransition::WorkCompleted
                && transaction.direction == EconomicDirection::Income
                && context
                    .work_schedules
                    .get(&schedule_id)
                    .is_some_and(|schedule| {
                        schedule.status == super::WorkStatus::Completed
                            && context.applied_work_transitions.contains(&key)
                    }) => {}
            _ => return Err("economy transaction source and event key are inconsistent"),
        }
    }
    if economy
        .failed_events
        .keys()
        .any(|key| economy.applied_events.contains_key(key))
    {
        return Err("economy event is both failed and applied");
    }
    for key in economy.failed_events.keys() {
        if let EconomicEventKey::WorkCompletion(work_key) = key {
            if work_key.transition != WorkTransition::WorkCompleted
                || !context.applied_work_transitions.contains(work_key)
                || !context
                    .work_schedules
                    .get(&work_key.schedule_id)
                    .is_some_and(|schedule| schedule.status == super::WorkStatus::Completed)
            {
                return Err("economy failed work event references an invalid completion");
            }
        }
    }
    if economy.work_income.iter().any(|(work_unit_id, amount)| {
        amount.0 == 0 || !context.work_definitions.contains_key(work_unit_id)
    }) {
        return Err("economy work-income definition is invalid or unknown");
    }
    if economy.wage_revisions.values().map(Vec::len).sum::<usize>()
        > ECONOMIC_WAGE_REVISION_CAPACITY
        || economy
            .wage_revisions
            .iter()
            .any(|(work_unit_id, revisions)| {
                !context.work_definitions.contains_key(work_unit_id)
                    || revisions.is_empty()
                    || revisions.iter().any(|revision| revision.amount.0 == 0)
                    || revisions
                        .windows(2)
                        .any(|pair| pair[0].effective_tick >= pair[1].effective_tick)
                    || revisions
                        .iter()
                        .map(|revision| revision.revision)
                        .collect::<BTreeSet<_>>()
                        .len()
                        != revisions.len()
            })
    {
        return Err("economy wage revision definition is invalid or unknown");
    }
    if let Some((tick, id)) = economy.last_transaction_order {
        if economy
            .transactions
            .values()
            .any(|transaction| (transaction.tick, transaction.id) > (tick, id))
        {
            return Err("economy transaction order marker is stale");
        }
    } else if !economy.transactions.is_empty() {
        return Err("economy transaction order marker is missing");
    }
    // Debt is derived from Debt transactions and must stay within the fixed
    // canonical ceiling; the ledger must point at matching applied
    // Expense/Debt transactions in the recorded day.
    let mut debt_by_household: BTreeMap<HouseholdId, u64> = BTreeMap::new();
    for transaction in economy.transactions.values() {
        if transaction.direction == EconomicDirection::Debt {
            *debt_by_household.entry(transaction.household).or_default() += transaction.amount.0;
        }
    }
    for (household, debt) in &economy.household_debts {
        let sum = debt_by_household.get(household).copied().unwrap_or(0);
        if sum != debt.0 {
            return Err("household debt does not match Debt transactions");
        }
        if debt.0 > HOUSEHOLD_DEBT_LIMIT {
            return Err("household debt exceeds the fixed limit");
        }
    }
    if debt_by_household
        .values()
        .any(|sum| *sum > HOUSEHOLD_DEBT_LIMIT)
    {
        return Err("household debt exceeds the fixed limit");
    }
    for (key, record) in &economy.expense_ledger {
        let Some(transaction) = economy.transactions.get(&record.transaction) else {
            return Err("expense ledger references an unknown transaction");
        };
        if transaction.household != key.household
            || transaction.amount != record.amount
            || !matches!(
                transaction.direction,
                EconomicDirection::Expense | EconomicDirection::Debt
            )
            || transaction.event_key != EconomicEventKey::External(record.transaction)
            || economy.applied_events.get(&transaction.event_key) != Some(&record.transaction)
            || transaction.tick.0 / crate::TICKS_PER_DAY != key.day
        {
            return Err("expense ledger entry is inconsistent with its transaction");
        }
    }
    // Note: strict tick monotonicity is intentionally not required — work
    // income may settle at an effective tick behind the ledger marker after
    // restore (see settlement mode); the order marker above is authoritative.
    // Account balances cannot be recomputed from the ledger alone because
    // open_account may seed an initial balance that is not a transaction.
    // `next_transaction_id` is a hint, not an invariant: explicit-id
    // settlement may leave it behind the ledger, and `allocate_transaction_id`
    // deterministically skips every existing id, so it cannot overwrite
    // history (TASK-111 / TASK-105 M-S-07e disposition).
    Ok(())
}

fn require_household(world: &WorldState, household: HouseholdId) -> Result<(), EconomicError> {
    if world
        .households
        .iter()
        .any(|candidate| candidate.id == household)
    {
        Ok(())
    } else {
        Err(EconomicError::UnknownHousehold(household))
    }
}

fn require_object(world: &WorldState, object: ObjectId) -> Result<(), EconomicError> {
    if world.objects.iter().any(|candidate| candidate.id == object) {
        Ok(())
    } else {
        Err(EconomicError::UnknownObject(object))
    }
}
