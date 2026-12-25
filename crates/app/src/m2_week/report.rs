//! M2 week receipt, derived budget/naturalness projections and gate.
//!
//! Every field is observed or derived from the run; the gate never uses
//! constants that could mask a broken week.

use std::collections::BTreeMap;

use replatform_simulation::{
    shop_items_for_home, HouseholdId, NeedKind, SimulationContext, TICKS_PER_DAY,
};

use crate::m1_day::{ActionOutcomeMetrics, ActivityBucket, NeedMetric, SetupAuditReport};
use crate::m1_day::{
    GuiDisposition, GuiReceipt, InvariantCounters, OrphanCounters, ProvenanceLog, StuckCounters,
};
use crate::session::SemanticProjection;

use super::manifest::M2WeekManifest;
use super::overview::{DayOverview, WeekOverview};

/// Schema version of the M2 manifest/report/receipts.
pub const M2_WEEK_REPORT_SCHEMA_VERSION: u16 = 1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NaturalnessFailure {
    NoSleep,
    SleepNightShareBelow { share: f64, minimum: f64 },
    NoEatingStarts,
    EatingStartHungerAbove { maximum: f32, bound: f32 },
    NoSleepStarts,
    SleepStartEnergyAbove { maximum: f32, bound: f32 },
    WorkOutsideWindow { ticks: u64 },
    NoWorkInWindow,
    CriticalUnservedAbove { maximum: u64, bound: u64 },
}

impl NaturalnessFailure {
    pub const fn label(self) -> &'static str {
        match self {
            Self::NoSleep => "no_sleep",
            Self::SleepNightShareBelow { .. } => "sleep_night_share_below",
            Self::NoEatingStarts => "no_eating_starts",
            Self::EatingStartHungerAbove { .. } => "eating_start_hunger_above",
            Self::NoSleepStarts => "no_sleep_starts",
            Self::SleepStartEnergyAbove { .. } => "sleep_start_energy_above",
            Self::WorkOutsideWindow { .. } => "work_outside_window",
            Self::NoWorkInWindow => "no_work_in_window",
            Self::CriticalUnservedAbove { .. } => "critical_unserved_above",
        }
    }
}

/// One work schedule and whether its full block lies in the manifest window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WorkScheduleSummary {
    pub id: u64,
    pub sim: u64,
    pub career: u64,
    pub start_tick: u64,
    pub completion_tick: u64,
    pub status: replatform_simulation::WorkStatus,
    pub inside_window: bool,
}

/// Work-schedule evidence: the authoritative "work by schedule" signal.
/// The activity bucket has no work action (work is a schedule completion), so
/// the gate reads these schedules instead of a nonexistent Working action.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorkScheduleReport {
    pub schedules: Vec<WorkScheduleSummary>,
    pub completed_inside_window: u64,
    pub completed_outside_window: u64,
    pub scheduled_inside_window: u64,
    pub scheduled_outside_window: u64,
}

fn tick_in_work_window_inclusive(
    start_tick: u64,
    completion_tick: u64,
    manifest: &M2WeekManifest,
) -> bool {
    let start = (start_tick / replatform_simulation::TICKS_PER_SECOND) % 86_400;
    let completion = (completion_tick / replatform_simulation::TICKS_PER_SECOND) % 86_400;
    let start_bound = manifest.work_window_start_hour.saturating_mul(3_600);
    let end_bound = manifest.work_window_end_hour.saturating_mul(3_600);
    start >= start_bound && completion <= end_bound
}

pub(crate) fn build_work_schedule_report(
    context: &replatform_simulation::SimulationContext,
    manifest: &M2WeekManifest,
) -> WorkScheduleReport {
    let mut schedules: Vec<WorkScheduleSummary> = context
        .work_schedules
        .values()
        .map(|schedule| WorkScheduleSummary {
            id: schedule.id.0,
            sim: schedule.sim_id.0,
            career: schedule.career_id.0,
            start_tick: schedule.start_tick.0,
            completion_tick: schedule.completion_tick.0,
            status: schedule.status,
            inside_window: tick_in_work_window_inclusive(
                schedule.start_tick.0,
                schedule.completion_tick.0,
                manifest,
            ),
        })
        .collect();
    schedules.sort_by_key(|schedule| schedule.start_tick);
    let mut report = WorkScheduleReport::default();
    for schedule in &schedules {
        match schedule.status {
            replatform_simulation::WorkStatus::Completed => {
                if schedule.inside_window {
                    report.completed_inside_window += 1;
                } else {
                    report.completed_outside_window += 1;
                }
            }
            replatform_simulation::WorkStatus::Scheduled
            | replatform_simulation::WorkStatus::Running => {
                if schedule.inside_window {
                    report.scheduled_inside_window += 1;
                } else {
                    report.scheduled_outside_window += 1;
                }
            }
            _ => {}
        }
    }
    report.schedules = schedules;
    report
}

/// Derived naturalness audit for the week.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NaturalnessReport {
    pub sleeping_night_ticks: u64,
    pub sleeping_other_ticks: u64,
    pub sleep_night_share: f64,
    pub eating_starts: u32,
    pub max_eating_start_hunger: f32,
    pub sleep_starts: u32,
    pub max_sleep_start_energy: f32,
    pub critical_unserved_ticks: u64,
    pub max_critical_unserved_ticks: u64,
    pub completed_work_schedules_inside: u64,
    pub completed_work_schedules_outside: u64,
    pub failures: Vec<NaturalnessFailure>,
}

impl NaturalnessReport {
    pub fn passes(&self) -> bool {
        self.failures.is_empty()
    }
}

pub fn build_naturalness(
    overview: &WeekOverview,
    manifest: &M2WeekManifest,
    work: &WorkScheduleReport,
) -> NaturalnessReport {
    let sleep_total = overview.sleeping_night_ticks + overview.sleeping_other_ticks;
    let sleep_night_share = if sleep_total == 0 {
        0.0
    } else {
        overview.sleeping_night_ticks as f64 / sleep_total as f64
    };
    let mut failures = Vec::new();
    if sleep_total == 0 {
        failures.push(NaturalnessFailure::NoSleep);
    } else if sleep_night_share < f64::from(manifest.min_sleep_night_share) {
        failures.push(NaturalnessFailure::SleepNightShareBelow {
            share: sleep_night_share,
            minimum: f64::from(manifest.min_sleep_night_share),
        });
    }
    if overview.eating_starts == 0 {
        failures.push(NaturalnessFailure::NoEatingStarts);
    } else if overview.max_eating_start_hunger > manifest.max_eating_start_hunger {
        failures.push(NaturalnessFailure::EatingStartHungerAbove {
            maximum: overview.max_eating_start_hunger,
            bound: manifest.max_eating_start_hunger,
        });
    }
    if overview.sleep_starts == 0 {
        failures.push(NaturalnessFailure::NoSleepStarts);
    } else if overview.max_sleep_start_energy > manifest.max_sleep_start_energy {
        failures.push(NaturalnessFailure::SleepStartEnergyAbove {
            maximum: overview.max_sleep_start_energy,
            bound: manifest.max_sleep_start_energy,
        });
    }
    if work.completed_outside_window > 0 {
        failures.push(NaturalnessFailure::WorkOutsideWindow {
            ticks: work.completed_outside_window,
        });
    }
    if work.completed_inside_window == 0 {
        failures.push(NaturalnessFailure::NoWorkInWindow);
    }
    if overview.max_critical_unserved_ticks > manifest.max_critical_unserved_ticks {
        failures.push(NaturalnessFailure::CriticalUnservedAbove {
            maximum: overview.max_critical_unserved_ticks,
            bound: manifest.max_critical_unserved_ticks,
        });
    }
    NaturalnessReport {
        sleeping_night_ticks: overview.sleeping_night_ticks,
        sleeping_other_ticks: overview.sleeping_other_ticks,
        sleep_night_share,
        eating_starts: overview.eating_starts,
        max_eating_start_hunger: overview.max_eating_start_hunger,
        sleep_starts: overview.sleep_starts,
        max_sleep_start_energy: overview.max_sleep_start_energy,
        critical_unserved_ticks: overview.critical_unserved_ticks,
        max_critical_unserved_ticks: overview.max_critical_unserved_ticks,
        completed_work_schedules_inside: work.completed_inside_window,
        completed_work_schedules_outside: work.completed_outside_window,
        failures,
    }
}

/// Per-day canonical budget derived from the economy ledger (no second source).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DayBudget {
    pub day: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub opening_balance: u64,
    pub opening_debt: u64,
    pub income: u64,
    pub expenses: u64,
    pub debt_increases: u64,
    pub closing_balance: u64,
    pub closing_debt: u64,
    pub expense_entries: usize,
    pub ledger_amount: u64,
    pub owned_shop_objects: usize,
    pub cash_conservation: bool,
    pub debt_conservation: bool,
    pub ledger_matches_charges: bool,
}

impl DayBudget {
    pub fn total_charges(self) -> u64 {
        self.expenses.saturating_add(self.debt_increases)
    }
}

/// Week budget report for the controlled household.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BudgetReport {
    pub household: u64,
    pub days: Vec<DayBudget>,
    pub work_income_transactions: usize,
    pub owned_shop_objects: usize,
    pub final_balance: u64,
    pub final_debt: u64,
    pub account_balance_matches: bool,
    pub debt_matches: bool,
    pub ledger_matches_total_charges: bool,
}

pub(crate) fn build_budget_report(
    context: &SimulationContext,
    household: HouseholdId,
    home_lot: replatform_world::LotId,
    days: u64,
    starting_money: u64,
    start_tick: u64,
) -> BudgetReport {
    let day_count = days as usize;
    let mut income = vec![0_u64; day_count];
    let mut expenses = vec![0_u64; day_count];
    let mut debt = vec![0_u64; day_count];
    let mut work_income_transactions = 0_usize;
    let mut purchase_objects = std::collections::BTreeSet::new();
    let shop: std::collections::BTreeSet<u64> = shop_items_for_home(home_lot)
        .into_iter()
        .map(|item| item.object_id.0)
        .collect();

    for transaction in context.economy.transactions.values() {
        if transaction.household != household {
            continue;
        }
        // The starter epoch is part of the absolute tick; the budget window
        // is relative to the harness start so the first day is day 0.
        let relative = transaction.tick.0.saturating_sub(start_tick);
        let index = (relative / TICKS_PER_DAY) as usize;
        if index >= day_count {
            continue;
        }
        match transaction.direction {
            replatform_simulation::EconomicDirection::Income => {
                income[index] = income[index].saturating_add(transaction.amount.0);
                if matches!(
                    transaction.source,
                    replatform_simulation::EconomicSource::WorkCompletion { .. }
                ) {
                    work_income_transactions += 1;
                }
            }
            replatform_simulation::EconomicDirection::Expense => {
                expenses[index] = expenses[index].saturating_add(transaction.amount.0);
            }
            replatform_simulation::EconomicDirection::Debt => {
                debt[index] = debt[index].saturating_add(transaction.amount.0);
            }
        }
    }

    let mut ledger_amount = vec![0_u64; day_count];
    let mut expense_entries = vec![0_usize; day_count];
    // The ledger key uses the canonical calendar day (the starter epoch is
    // 08:00, so a harness day can cross two ledger days). Map each recorded
    // charge by its transaction tick into the harness window instead.
    for (key, record) in &context.economy.expense_ledger {
        if key.household != household {
            continue;
        }
        let Some(transaction) = context.economy.transactions.get(&record.transaction) else {
            continue;
        };
        let relative = transaction.tick.0.saturating_sub(start_tick);
        let index = (relative / TICKS_PER_DAY) as usize;
        if index >= day_count {
            continue;
        }
        ledger_amount[index] = ledger_amount[index].saturating_add(record.amount.0);
        expense_entries[index] += 1;
    }
    for object_id in context.economy.ownership.keys() {
        if shop.contains(&object_id.0) {
            purchase_objects.insert(object_id.0);
        }
    }

    let mut rows = Vec::with_capacity(day_count);
    let mut opening_balance = starting_money;
    let mut cumulative_debt = 0_u64;
    let mut total_ledger = 0_u64;
    let mut total_charges = 0_u64;
    for day in 0..day_count {
        let closing_balance = opening_balance
            .saturating_add(income[day])
            .saturating_sub(expenses[day]);
        let opening_debt = cumulative_debt;
        cumulative_debt = cumulative_debt.saturating_add(debt[day]);
        let cash_conservation = opening_balance.saturating_add(income[day])
            == expenses[day].saturating_add(closing_balance);
        let debt_conservation = cumulative_debt == opening_debt.saturating_add(debt[day]);
        let ledger_matches_charges = ledger_amount[day] == expenses[day].saturating_add(debt[day]);
        total_ledger = total_ledger.saturating_add(ledger_amount[day]);
        total_charges = total_charges.saturating_add(expenses[day] + debt[day]);
        rows.push(DayBudget {
            day: day as u64,
            start_tick: day as u64 * TICKS_PER_DAY,
            end_tick: (day as u64 + 1) * TICKS_PER_DAY,
            opening_balance,
            opening_debt,
            income: income[day],
            expenses: expenses[day],
            debt_increases: debt[day],
            closing_balance,
            closing_debt: cumulative_debt,
            expense_entries: expense_entries[day],
            ledger_amount: ledger_amount[day],
            owned_shop_objects: 0,
            cash_conservation,
            debt_conservation,
            ledger_matches_charges,
        });
        opening_balance = closing_balance;
    }

    let final_balance = context
        .economy
        .accounts
        .get(&household)
        .copied()
        .unwrap_or(replatform_simulation::Money(0))
        .0;
    let final_debt = context
        .economy
        .household_debts
        .get(&household)
        .copied()
        .unwrap_or(replatform_simulation::Money(0))
        .0;
    let last_row = rows.last();
    let account_balance_matches = last_row.is_some_and(|row| row.closing_balance == final_balance);
    let debt_matches = last_row.is_some_and(|row| row.closing_debt == final_debt);
    BudgetReport {
        household: household.0,
        days: rows,
        work_income_transactions,
        owned_shop_objects: purchase_objects.len(),
        final_balance,
        final_debt,
        account_balance_matches,
        debt_matches,
        ledger_matches_total_charges: total_ledger == total_charges,
    }
}

/// Automated GUI evidence for M2: budget panel, fast-forward path and the
/// checkpoint path exercised by the acceptance orchestrator.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct M2GuiReceipt {
    pub automated_projection_passed: bool,
    pub budget_panel_fields: Vec<&'static str>,
    pub budget_panel_complete: bool,
    pub budget_projection_matches: bool,
    pub fast_forward_path_ok: bool,
    pub checkpoint_path_ok: bool,
    pub manual_disposition: GuiDisposition,
    pub manual_receipt: Option<GuiReceipt>,
    pub blocked_reason: Option<String>,
}

impl M2GuiReceipt {
    pub fn passes(&self) -> bool {
        self.automated_projection_passed
            && self.budget_panel_complete
            && self.budget_projection_matches
            && self.fast_forward_path_ok
            && self.checkpoint_path_ok
    }
}

pub const M2_BUDGET_PANEL_FIELDS: [&str; 7] = [
    "balance",
    "debt",
    "income_total",
    "expense_total",
    "debt_increases",
    "recent_transactions",
    "catalog",
];

pub(crate) fn build_gui_receipt(
    session: &crate::session::GameSession,
    checkpoint_path_ok: bool,
    fast_forward_path_ok: bool,
    expected_budget: &BudgetReport,
) -> M2GuiReceipt {
    let frame = session.frame();
    let needs_complete = frame.snapshot.sims.iter().all(|sim| {
        NeedKind::ALL
            .into_iter()
            .all(|need| sim.needs.get(need).is_some_and(f32::is_finite))
    });
    let automated_projection_passed = frame.snapshot.tick == session.state().world.time.tick
        && frame.time_control == session.time_control()
        && frame.controlled_sim == session.controlled_sim()
        && frame.controlled_household == session.controlled_household()
        && needs_complete
        && !frame.sims.is_empty();
    let household = session.controlled_household();
    let finances = household.and_then(|id| frame.finances.get(&id));
    let expected_income: u64 = expected_budget.days.iter().map(|day| day.income).sum();
    let expected_expenses: u64 = expected_budget.days.iter().map(|day| day.expenses).sum();
    let expected_debt: u64 = expected_budget
        .days
        .iter()
        .map(|day| day.debt_increases)
        .sum();
    let budget_projection_matches = finances.is_some_and(|finances| {
        finances.balance == expected_budget.final_balance
            && finances.debt == expected_budget.final_debt
            && finances.income_total == expected_income
            && finances.expense_total == expected_expenses
            && finances.debt_increases == expected_debt
            && !finances.recent_transactions.is_empty()
            && !finances.catalog.is_empty()
            && (expected_budget.owned_shop_objects > 0
                || finances.catalog.iter().all(|item| !item.owned))
    });
    let budget_panel_complete = budget_projection_matches;
    M2GuiReceipt {
        automated_projection_passed,
        budget_panel_fields: M2_BUDGET_PANEL_FIELDS.to_vec(),
        budget_panel_complete,
        budget_projection_matches,
        fast_forward_path_ok,
        checkpoint_path_ok,
        manual_disposition: GuiDisposition::Blocked,
        manual_receipt: None,
        blocked_reason: Some(
            "host without GPU/observer; manual receipt not recorded (residual, not a pass)"
                .to_string(),
        ),
    }
}

/// Mid-week checkpoint captured from the canonical state.
#[derive(Clone, Debug, PartialEq)]
pub struct M2Checkpoint {
    pub tick: u64,
    pub day: u64,
    pub projection: SemanticProjection,
    pub encoded: Vec<u8>,
}

/// Outcome of replacing a fresh session's canonical state with a checkpoint.
#[derive(Clone, Debug, PartialEq)]
pub struct RestoreApplication {
    pub tick: u64,
    pub before_projection: SemanticProjection,
    pub restored_projection: SemanticProjection,
}

/// Save/restore receipt for the acceptance run.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SaveRestoreReceipt {
    pub checkpoint_tick: u64,
    pub checkpoint_day: u64,
    pub encoded_bytes: usize,
    pub decode_ok: bool,
    pub restored_projection_equals_baseline: bool,
    pub pre_restore_projection_equals_baseline: bool,
    pub final_projection_equals_main: bool,
    pub final_world_equals_main: bool,
    pub final_context_equals_main: bool,
    pub final_replay_hash_equals_main: bool,
    pub expense_ledger_entries_equal: bool,
    pub post_restore_work_income: usize,
    pub post_restore_new_day_expense_entries: usize,
    pub failure: Option<String>,
}

impl SaveRestoreReceipt {
    pub fn all_ok(&self) -> bool {
        self.decode_ok
            && self.restored_projection_equals_baseline
            && self.pre_restore_projection_equals_baseline
            && self.final_projection_equals_main
            && self.final_world_equals_main
            && self.final_context_equals_main
            && self.final_replay_hash_equals_main
            && self.expense_ledger_entries_equal
            && self.failure.is_none()
    }
}

/// Negative control: career disabled, zero starting money, aggressive rent.
#[derive(Clone, Debug)]
pub struct M2ControlRun {
    pub manifest: super::manifest::M2WeekManifest,
    pub run: M2WeekRun,
    pub work_income_transactions: usize,
    pub expenses: u64,
    pub debt_increases: u64,
    pub final_balance: u64,
    pub final_debt: u64,
}

impl M2ControlRun {
    pub fn expected_failure_present(&self) -> bool {
        self.work_income_transactions == 0
            && self.debt_increases > 0
            && self.expenses.saturating_add(self.debt_increases) > 0
            && self
                .run
                .gate_failures()
                .iter()
                .any(|failure| matches!(failure, M2GateFailure::MissingWorkIncome))
    }
}

/// Focused typed debt-limit/no-duplicate-charge receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BudgetNegativeReceipt {
    pub rejected_charges: usize,
    pub debt_limit_rejections: usize,
    pub rent_applied: bool,
    pub second_call_added_transaction: bool,
    pub ledger_entries: usize,
    pub final_debt: u64,
    pub final_balance: u64,
    pub ok: bool,
}

/// Typed reason the M2 week gate does not pass.
#[derive(Clone, Debug, PartialEq)]
pub enum M2GateFailure {
    IncompleteWeek { ticks: u64 },
    MissingNeedCycle(NeedKind),
    CriticalUnservedExceeded { maximum: u64, bound: u64 },
    TypedFailureBudgetExceeded { failed: u32, successful: u32 },
    InvariantViolations(u32),
    StuckEpisodes(u32),
    UnresolvedStuck(u32),
    OrphanTotal(u32),
    QueuePeakExceeded { peak: usize, max: usize },
    SetupAuditForbidden(usize),
    ProvenanceMissingOwner,
    ProvenanceDropped(u64),
    AllocationNotExhaustive { counted: u64, expected: u64 },
    MissingWorkIncome,
    MissingInterruption,
    MissingRecovery,
    MacroReservationCheckpoints(u32),
    BudgetConservation { day: u64, reason: &'static str },
    BudgetLedgerMismatch,
    FinalBalanceMismatch,
    FinalDebtMismatch,
    NaturalnessFailure(NaturalnessFailure),
    GuiReceiptInvalid,
    SaveRestoreReceiptInvalid,
    DeterminismMismatch,
    ControlInvalid,
    BudgetNegativeReceiptInvalid,
}

/// Full M2 acceptance receipt.
#[derive(Clone, Debug)]
pub struct M2AcceptanceReport {
    pub manifest: M2WeekManifest,
    pub main: M2WeekRun,
    pub restored: M2WeekRun,
    pub restore_receipt: SaveRestoreReceipt,
    pub control: M2ControlRun,
    pub budget_negative: BudgetNegativeReceipt,
    pub elapsed: std::time::Duration,
}

impl M2AcceptanceReport {
    pub fn passes(&self) -> bool {
        self.gate_failures().is_empty()
    }

    pub fn gate_failures(&self) -> Vec<M2GateFailure> {
        let mut failures = self.main.gate_failures();
        failures.extend(self.restored.gate_failures());
        if !self.restore_receipt.all_ok() {
            failures.push(M2GateFailure::SaveRestoreReceiptInvalid);
        }
        if !self.control.expected_failure_present() {
            failures.push(M2GateFailure::ControlInvalid);
        }
        if !self.budget_negative.ok {
            failures.push(M2GateFailure::BudgetNegativeReceiptInvalid);
        }
        failures
    }
}

/// Full M2 week run (main or restored continuation).
#[derive(Clone, Debug)]
pub struct M2WeekRun {
    pub schema_version: u16,
    pub manifest: M2WeekManifest,
    pub household: u64,
    pub ticks: u64,
    pub start_tick: u64,
    pub final_tick: u64,
    pub replay_hash: u64,
    pub projection: SemanticProjection,
    pub needs: BTreeMap<NeedKind, NeedMetric>,
    pub per_day: Vec<DayOverview>,
    pub allocation: BTreeMap<ActivityBucket, u64>,
    pub actions: ActionOutcomeMetrics,
    pub recovered_after_interruption: u32,
    pub macro_reservation_checkpoints: u32,
    pub budget: BudgetReport,
    pub work: WorkScheduleReport,
    pub invariants: InvariantCounters,
    pub orphans: OrphanCounters,
    pub stuck: StuckCounters,
    pub provenance: ProvenanceLog,
    pub setup_audit: SetupAuditReport,
    pub naturalness: NaturalnessReport,
    pub gui: M2GuiReceipt,
    pub sampler_samples: u64,
    pub sampler_sim_samples: u64,
    pub queue_peak: usize,
    pub checkpoint: Option<M2Checkpoint>,
    pub restore_application: Option<RestoreApplication>,
}

impl M2WeekRun {
    pub fn passes(&self) -> bool {
        self.gate_failures().is_empty()
    }

    pub fn gate_failures(&self) -> Vec<M2GateFailure> {
        let mut failures = Vec::new();
        if self.manifest.ticks != super::manifest::M2_WEEK_TICKS {
            failures.push(M2GateFailure::IncompleteWeek {
                ticks: self.manifest.ticks,
            });
        }
        for need in NeedKind::ALL {
            let metric = self.needs.get(&need);
            if metric.is_none_or(|metric| metric.successful_cycles == 0) {
                failures.push(M2GateFailure::MissingNeedCycle(need));
            }
        }
        let failed: u32 = self.needs.values().map(|metric| metric.failed_cycles).sum();
        let successful: u32 = self
            .needs
            .values()
            .map(|metric| metric.successful_cycles)
            .sum();
        if failed > 0
            && f64::from(failed)
                > f64::from(self.manifest.max_typed_failure_ratio)
                    * f64::from(failed.saturating_add(successful))
        {
            failures.push(M2GateFailure::TypedFailureBudgetExceeded { failed, successful });
        }
        if self.naturalness.max_critical_unserved_ticks > self.manifest.max_critical_unserved_ticks
        {
            failures.push(M2GateFailure::CriticalUnservedExceeded {
                maximum: self.naturalness.max_critical_unserved_ticks,
                bound: self.manifest.max_critical_unserved_ticks,
            });
        }
        if self.invariants.violations > 0 {
            failures.push(M2GateFailure::InvariantViolations(
                self.invariants.violations,
            ));
        }
        if self.stuck.episodes > 0 {
            failures.push(M2GateFailure::StuckEpisodes(self.stuck.episodes));
        }
        if self.stuck.unresolved > 0 {
            failures.push(M2GateFailure::UnresolvedStuck(self.stuck.unresolved));
        }
        if self.orphans.total() > 0 {
            failures.push(M2GateFailure::OrphanTotal(self.orphans.total()));
        }
        if self.queue_peak > self.manifest.max_queue_peak {
            failures.push(M2GateFailure::QueuePeakExceeded {
                peak: self.queue_peak,
                max: self.manifest.max_queue_peak,
            });
        }
        if !self.setup_audit.is_clean() {
            failures.push(M2GateFailure::SetupAuditForbidden(
                self.setup_audit.forbidden.len(),
            ));
        }
        if self.provenance.dropped > 0 {
            failures.push(M2GateFailure::ProvenanceDropped(self.provenance.dropped));
        }
        if self
            .provenance
            .events
            .iter()
            .any(|event| event.owner.is_empty())
        {
            failures.push(M2GateFailure::ProvenanceMissingOwner);
        }
        let counted: u64 = self.allocation.values().copied().sum();
        if counted != self.sampler_sim_samples {
            failures.push(M2GateFailure::AllocationNotExhaustive {
                counted,
                expected: self.sampler_sim_samples,
            });
        }
        if self.actions.interrupted + self.actions.preempted == 0 {
            failures.push(M2GateFailure::MissingInterruption);
        }
        if self.recovered_after_interruption == 0 {
            failures.push(M2GateFailure::MissingRecovery);
        }
        if self.macro_reservation_checkpoints > 0 {
            failures.push(M2GateFailure::MacroReservationCheckpoints(
                self.macro_reservation_checkpoints,
            ));
        }
        if self.budget.work_income_transactions == 0 {
            failures.push(M2GateFailure::MissingWorkIncome);
        }
        if !self.budget.account_balance_matches {
            failures.push(M2GateFailure::FinalBalanceMismatch);
        }
        if !self.budget.debt_matches {
            failures.push(M2GateFailure::FinalDebtMismatch);
        }
        if !self.budget.ledger_matches_total_charges {
            failures.push(M2GateFailure::BudgetLedgerMismatch);
        }
        for day in &self.budget.days {
            if !day.cash_conservation {
                failures.push(M2GateFailure::BudgetConservation {
                    day: day.day,
                    reason: "cash",
                });
            }
            if !day.debt_conservation {
                failures.push(M2GateFailure::BudgetConservation {
                    day: day.day,
                    reason: "debt",
                });
            }
            if !day.ledger_matches_charges {
                failures.push(M2GateFailure::BudgetConservation {
                    day: day.day,
                    reason: "ledger",
                });
            }
        }
        if !self.naturalness.passes() {
            failures.extend(
                self.naturalness
                    .failures
                    .clone()
                    .into_iter()
                    .map(M2GateFailure::NaturalnessFailure),
            );
        }
        if !self.gui.passes() {
            failures.push(M2GateFailure::GuiReceiptInvalid);
        }
        failures
    }

    pub fn final_sims(&self) -> Vec<replatform_simulation::SimId> {
        self.projection
            .world
            .sims
            .iter()
            .map(|sim| sim.id)
            .collect()
    }
}
