//! App-owned household expense policy, ledger reports and shop purchase glue.
//!
//! Canonical money movement stays in `replatform_simulation`; this module owns
//! the daily cadence, the bounded report projection and the command-facing
//! purchase wrapper. Presentation remains read-only.

use replatform_simulation::{
    apply_household_expense, household_ledger_summary, purchase_shop_object, HouseholdId, Money,
    SimulationContext, WorldState,
};
use std::collections::BTreeMap;

/// Daily mandatory charges (calibration belongs to TASK-145; defaults are
/// fixed here so a run is reproducible before balancing).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HouseholdExpensePolicy {
    pub rent: Money,
    pub utilities: Money,
    pub basics: Money,
    /// Charge day 0 as well as later days. Default true: the starter
    /// household's first ledger entry is visible immediately.
    pub charge_day_zero: bool,
}

impl Default for HouseholdExpensePolicy {
    fn default() -> Self {
        Self {
            rent: Money(50),
            utilities: Money(20),
            basics: Money(30),
            charge_day_zero: true,
        }
    }
}

impl HouseholdExpensePolicy {
    pub fn total_per_day(self) -> Money {
        Money(self.rent.0 + self.utilities.0 + self.basics.0)
    }
}

/// Bounded outcomes of one expense sweep; counters are exhaustive.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ExpenseStepReport {
    pub charges: usize,
    pub applied: usize,
    pub already_applied: usize,
    pub rejected: usize,
    pub skipped_no_account: usize,
    outcomes: Vec<replatform_simulation::HouseholdExpenseOutcome>,
}

impl ExpenseStepReport {
    pub fn outcomes(&self) -> &[replatform_simulation::HouseholdExpenseOutcome] {
        &self.outcomes
    }
}

/// Applies one deterministic daily expense sweep.
///
/// Households are processed in canonical order and kinds in fixed order
/// (rent, utilities, basics). A household without an account is skipped
/// silently so legacy fixtures without economy do not gain trace events.
pub fn advance_household_expenses(
    world: &WorldState,
    context: &mut SimulationContext,
    policy: &HouseholdExpensePolicy,
    trace: &mut replatform_simulation::SimulationTrace,
) -> ExpenseStepReport {
    let mut report = ExpenseStepReport::default();
    let mut households = world.households.clone();
    households.sort_by_key(|household| household.id);
    let tick = world.time.tick;
    let day = tick.0 / replatform_simulation::TICKS_PER_DAY;
    for household in households {
        if !context.economy.accounts.contains_key(&household.id) {
            report.skipped_no_account += 1;
            continue;
        }
        if day == 0 && !policy.charge_day_zero {
            continue;
        }
        for kind in [
            replatform_simulation::ExpenseKind::Rent,
            replatform_simulation::ExpenseKind::Utilities,
            replatform_simulation::ExpenseKind::Basics,
        ] {
            let amount = match kind {
                replatform_simulation::ExpenseKind::Rent => policy.rent,
                replatform_simulation::ExpenseKind::Utilities => policy.utilities,
                replatform_simulation::ExpenseKind::Basics => policy.basics,
            };
            let key = replatform_simulation::household_expense_key(household.id, tick, kind);
            match apply_household_expense(world, context, key, amount) {
                Ok(outcome) => {
                    report.charges += 1;
                    let applied = matches!(
                        &outcome,
                        replatform_simulation::HouseholdExpenseOutcome::Applied { .. }
                    );
                    match &outcome {
                        replatform_simulation::HouseholdExpenseOutcome::Applied { .. } => {
                            report.applied += 1;
                        }
                        replatform_simulation::HouseholdExpenseOutcome::AlreadyApplied {
                            ..
                        } => {
                            report.already_applied += 1;
                        }
                        replatform_simulation::HouseholdExpenseOutcome::Rejected { .. } => {}
                    }
                    if report.outcomes.len() < 64 {
                        report.outcomes.push(outcome);
                    }
                    // Emit the trace only for an actual charge: repeated
                    // same-day sweeps are already-applied and must not pollute
                    // the replay hash/trace (F-7).
                    if applied {
                        trace.push(replatform_simulation::TraceEvent {
                            tick,
                            name: "household_expense",
                            value: household.id.0,
                        });
                    }
                }
                Err(error) => {
                    // UnknownAccount is handled by the account check above;
                    // any other error is a typed, non-mutating rejection.
                    if matches!(
                        error,
                        replatform_simulation::EconomicError::UnknownAccount(_)
                    ) {
                        report.skipped_no_account += 1;
                    } else {
                        report.rejected += 1;
                        if report.outcomes.len() < 64 {
                            report.outcomes.push(
                                replatform_simulation::HouseholdExpenseOutcome::Rejected {
                                    key,
                                    error,
                                },
                            );
                        }
                        trace.push(replatform_simulation::TraceEvent {
                            tick,
                            name: "household_expense_rejected",
                            value: household.id.0,
                        });
                    }
                }
            }
        }
    }
    report
}

/// One household's ledger at a report boundary, with opening balance supplied
/// by the harness so cash conservation is an assertion, not an assumption.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HouseholdLedgerReport {
    pub household: HouseholdId,
    pub opening_balance: Money,
    pub balance: Money,
    pub debt: Money,
    pub income: Money,
    /// Cash-funded `Expense` transactions only; total charges are
    /// `expenses + debt_increases` (Debt transactions).
    pub expenses: Money,
    /// `Debt`-direction transactions that increased the household debt.
    pub debt_increases: Money,
    pub transactions: usize,
    pub expense_entries: usize,
    pub cash_conservation: bool,
    pub debt_conservation: bool,
}

fn ledger_report(
    household: HouseholdId,
    opening_balance: Money,
    summary: replatform_simulation::HouseholdLedgerSummary,
) -> HouseholdLedgerReport {
    let cash_conservation = opening_balance
        .0
        .saturating_add(summary.income.0)
        .saturating_sub(summary.expenses.0)
        == summary.balance.0;
    HouseholdLedgerReport {
        household,
        opening_balance,
        balance: summary.balance,
        debt: summary.debt,
        income: summary.income,
        expenses: summary.expenses,
        debt_increases: summary.debt_increases,
        transactions: summary.transactions,
        expense_entries: summary.expense_entries,
        cash_conservation,
        debt_conservation: summary.debt == summary.debt_increases,
    }
}

/// Builds a bounded ledger report for every household in canonical order.
pub fn household_ledger_report(
    world: &WorldState,
    context: &SimulationContext,
    opening_balances: &BTreeMap<HouseholdId, Money>,
) -> Vec<HouseholdLedgerReport> {
    let mut households = world.households.clone();
    households.sort_by_key(|household| household.id);
    households
        .into_iter()
        .map(|household| {
            let opening = opening_balances
                .get(&household.id)
                .copied()
                .unwrap_or_else(|| replatform_simulation::account_balance(context, household.id));
            ledger_report(
                household.id,
                opening,
                household_ledger_summary(context, household.id),
            )
        })
        .collect()
}

/// Command-facing purchase wrapper around the canonical shop purchase.
pub fn purchase_household_object(
    world: &WorldState,
    context: &mut SimulationContext,
    household: HouseholdId,
    object_id: replatform_simulation::ObjectId,
) -> Result<replatform_simulation::PurchaseOutcome, replatform_simulation::PurchaseError> {
    let home_lot = context
        .household_homes
        .get(&household)
        .copied()
        .ok_or(replatform_simulation::PurchaseError::UnknownHome(household))?;
    purchase_shop_object(world, context, household, home_lot, object_id)
}

#[cfg(test)]
mod life_events_tests {
    use super::*;
    use crate::session::{GameSession, MAX_TICKS_PER_ADVANCE};
    use crate::setup::{apply_new_game, HouseholdChoice, NewGameRequest, SimDraft};
    use replatform_simulation::{
        allocate_household_id, next_sim_id, register_birth, retire_sim, set_sim_position,
        split_household, ActionQueue, DeathCause, HouseholdSplitRequest, LotId, Needs, Sim,
        SimIdentity, Traits,
    };
    use std::collections::{BTreeMap, BTreeSet};

    fn free_residential_lots(session: &GameSession) -> Vec<LotId> {
        session
            .state()
            .district
            .lots
            .values()
            .filter(|lot| lot.building_id.is_some())
            .map(|lot| lot.id)
            .collect()
    }

    #[test]
    fn death_split_and_birth_keep_the_household_ledger_with_its_owner() {
        let mut session = crate::setup::build_new_game_session(Default::default()).unwrap();
        let home = free_residential_lots(&session)
            .into_iter()
            .next()
            .expect("starter home lot");
        let request = NewGameRequest {
            household: HouseholdChoice::New,
            home_lot: Some(home),
            members: vec![
                SimDraft {
                    display_name: "Worker".to_owned(),
                    traits: Traits::default(),
                    career: Some(replatform_simulation::CareerId(1)),
                },
                SimDraft {
                    display_name: "IdleOne".to_owned(),
                    traits: Traits::default(),
                    career: None,
                },
                SimDraft {
                    display_name: "IdleTwo".to_owned(),
                    traits: Traits::default(),
                    career: None,
                },
            ],
            starting_money: Money(1_000),
            controlled: Some(0),
            background_households: 0,
        };
        let outcome = apply_new_game(&mut session, request).expect("setup");
        let household = outcome.household;
        let worker = outcome.members[0];
        let idle_one = outcome.members[1];
        let idle_two = outcome.members[2];

        let account_before = session.state().context.economy.accounts[&household];
        let ownership_before = session.state().context.economy.ownership.clone();

        // Разъезд: the source keeps its account; the new household gets no
        // automatic transfer (TASK-139 owns inheritance/transfer).
        let epoch = session
            .state()
            .context
            .population
            .policy
            .topology_epoch
            .expect("topology epoch");
        let known: BTreeSet<LotId> = session.state().district.lots.keys().copied().collect();
        let destination_home = known
            .iter()
            .copied()
            .find(|lot| {
                *lot != home
                    && session
                        .state()
                        .world
                        .sims
                        .iter()
                        .all(|sim| session.state().context.sim_lots.get(&sim.id) != Some(lot))
            })
            .expect("free destination lot");
        let destination = allocate_household_id(&session.state().world).expect("household id");
        let split = HouseholdSplitRequest {
            source_household: household,
            member_ids: vec![idle_one],
            destination_household: destination,
            destination_home,
            topology_epoch: epoch,
        };
        let state = session.state_mut();
        split_household(&mut state.world, &mut state.context, &split, Some(&known)).expect("split");
        assert_eq!(
            session.state().context.economy.accounts[&household],
            account_before,
            "split must not move the source account"
        );
        assert_eq!(
            session.state().context.economy.ownership,
            ownership_before,
            "split must not move ownership"
        );
        assert!(
            !session
                .state()
                .context
                .economy
                .accounts
                .contains_key(&destination),
            "new household starts without an inherited account (TASK-139)"
        );

        // Death of a non-last member: the household ledger and contents stay.
        let state = session.state_mut();
        let tick = state.world.time.tick;
        let mut trace = replatform_simulation::SimulationTrace::default();
        retire_sim(
            &mut state.world,
            &mut state.context,
            idle_two,
            DeathCause::Scenario,
            tick,
            &mut trace,
        )
        .expect("retire non-last member");
        assert_eq!(
            session.state().context.economy.accounts[&household],
            account_before
        );
        assert_eq!(session.state().context.economy.ownership, ownership_before);
        assert!(session
            .state()
            .world
            .sims
            .iter()
            .any(|sim| sim.id == worker && sim.household == household));

        // Birth adds a member to the same household; the account is shared and
        // unchanged, and the new Sim is positioned in the home.
        let state = session.state_mut();
        let world = &mut state.world;
        let context = &mut state.context;
        let building_id = state.district.lots[&home]
            .building_id
            .expect("home building");
        let cell = state.district.buildings[&building_id]
            .layout
            .portals
            .iter()
            .flat_map(|portal| [portal.from, portal.to])
            .find(|cell| {
                !world
                    .sim_positions
                    .values()
                    .any(|position| position == cell)
            })
            .expect("free home cell");
        let sim_id = next_sim_id(world, context).expect("next Sim id");
        let baby = Sim {
            id: sim_id,
            household,
            needs: Needs::full_at(world.time),
            actions: ActionQueue::new(),
            next_action_id: 1,
        };
        register_birth(world, context, baby, world.time.tick).expect("register birth");
        context.population.next_sim_id = sim_id.0.saturating_add(1);
        context.identities.insert(
            sim_id,
            SimIdentity {
                display_name: "Baby".to_owned(),
            },
        );
        context.traits.insert(sim_id, Traits::default());
        context.sim_lots.insert(sim_id, home);
        assert!(set_sim_position(world, sim_id, cell));
        assert_eq!(
            session.state().context.economy.accounts[&household],
            account_before,
            "birth shares the household account without changing it"
        );
        assert_eq!(session.state().context.economy.ownership, ownership_before);
        assert!(session
            .state()
            .world
            .sims
            .iter()
            .any(|sim| sim.id == sim_id && sim.household == household));
        assert!(replatform_simulation::validate_economy_state(
            &session.state().world,
            &session.state().context
        )
        .is_ok());

        // Expenses keep flowing after the life events: one full day charges
        // the surviving household and conservation still holds.
        let account_after_life = session.state().context.economy.accounts[&household];
        let mut remaining = replatform_simulation::TICKS_PER_DAY;
        while remaining > 0 {
            let chunk = remaining.min(MAX_TICKS_PER_ADVANCE);
            session.advance_ticks(chunk).expect("advance a full day");
            remaining -= chunk;
        }
        let account_after_day = session.state().context.economy.accounts[&household];
        let ownership_after_day = session.state().context.economy.ownership.clone();
        let mut opening = BTreeMap::new();
        opening.insert(household, account_after_life);
        let report =
            household_ledger_report(&session.state().world, &session.state().context, &opening)
                .into_iter()
                .find(|report| report.household == household)
                .expect("source household ledger report");
        assert!(
            report.expenses.0 > 0,
            "expenses continue after death/birth for the surviving household"
        );
        assert!(report.cash_conservation, "day expenses conserve cash");
        assert!(report.debt_conservation, "day expenses conserve debt");
        assert_eq!(report.balance, account_after_day);
        assert_eq!(
            report.expense_entries,
            session.state().context.economy.expense_ledger.len()
        );

        // A household move changes the home but must not move the account or
        // ownership; transfer/inheritance is TASK-139.
        let free_home = known
            .iter()
            .copied()
            .find(|lot| {
                *lot != home
                    && *lot != destination_home
                    && !session
                        .state()
                        .context
                        .household_homes
                        .values()
                        .any(|current| current == lot)
            })
            .expect("free lot for household move");
        let epoch = session
            .state()
            .context
            .population
            .policy
            .topology_epoch
            .expect("topology epoch");
        {
            let state = session.state_mut();
            replatform_simulation::move_household_home(
                &state.world,
                &mut state.context,
                household,
                free_home,
                Some(epoch),
                Some(&known),
            )
            .expect("move household home");
        }
        assert_eq!(
            session.state().context.household_homes[&household],
            free_home
        );
        assert_eq!(
            session.state().context.economy.accounts[&household],
            account_after_day
        );
        assert_eq!(
            session.state().context.economy.ownership,
            ownership_after_day
        );

        // The moved home has no installed shop objects, and the projection must
        // not offer a phantom Buy for the old home's catalog item (F-3).
        let projection = replatform_presentation::project_household_finances(
            &session.state().world,
            &session.state().context,
            household,
        )
        .expect("finances projection");
        assert!(
            projection.catalog.iter().all(|item| session
                .state()
                .world
                .objects
                .iter()
                .any(|object| { object.id == replatform_simulation::ObjectId(item.object_id) })),
            "catalog must not contain objects missing from the world"
        );
        assert!(
            projection.catalog.is_empty(),
            "moved home has no installed shop objects"
        );
        let phantom = replatform_simulation::shop_items_for_home(home)
            .into_iter()
            .next()
            .expect("old home catalog item")
            .object_id;
        let account_before_rejected = session.state().context.economy.accounts[&household];
        let ownership_before_rejected = session.state().context.economy.ownership.clone();
        {
            let state = session.state_mut();
            let error = crate::household_economy::purchase_household_object(
                &state.world,
                &mut state.context,
                household,
                phantom,
            )
            .expect_err("phantom purchase must be rejected");
            assert!(matches!(
                error,
                replatform_simulation::PurchaseError::NotACatalogObject { .. }
            ));
        }
        assert_eq!(
            session.state().context.economy.accounts[&household],
            account_before_rejected
        );
        assert_eq!(
            session.state().context.economy.ownership,
            ownership_before_rejected
        );
        assert!(replatform_simulation::validate_economy_state(
            &session.state().world,
            &session.state().context
        )
        .is_ok());
        assert!(replatform_simulation::validate_households(
            &session.state().world,
            &session.state().context.household_homes,
            Some(&known),
        )
        .is_ok());
    }
}

#[cfg(test)]
mod debt_report_tests {
    use super::household_ledger_report;
    use crate::setup::{apply_new_game, HouseholdChoice, NewGameRequest, SimDraft};
    use replatform_simulation::{
        apply_household_expense, household_expense_key, ExpenseKind, Money,
    };
    use std::collections::BTreeMap;

    #[test]
    fn debt_financed_expense_is_reported_separately_from_cash_expenses() {
        let mut session = crate::setup::build_new_game_session(Default::default()).unwrap();
        let home = session
            .state()
            .district
            .lots
            .values()
            .find(|lot| lot.building_id.is_some())
            .map(|lot| lot.id)
            .expect("starter home lot");
        let request = NewGameRequest {
            household: HouseholdChoice::New,
            home_lot: Some(home),
            members: vec![SimDraft {
                display_name: "Hedger".to_owned(),
                traits: Default::default(),
                career: None,
            }],
            starting_money: Money(1_000),
            controlled: Some(0),
            background_households: 0,
        };
        let household = apply_new_game(&mut session, request)
            .expect("setup")
            .household;

        let tick = session.state().world.time.tick;
        {
            let state = session.state_mut();
            apply_household_expense(
                &state.world,
                &mut state.context,
                household_expense_key(household, tick, ExpenseKind::Rent),
                Money(500),
            )
            .expect("cash expense");
            apply_household_expense(
                &state.world,
                &mut state.context,
                household_expense_key(household, tick, ExpenseKind::Utilities),
                Money(800),
            )
            .expect("debt-financed expense");
        }

        let mut opening = BTreeMap::new();
        opening.insert(household, Money(1_000));
        let report =
            household_ledger_report(&session.state().world, &session.state().context, &opening)
                .into_iter()
                .find(|report| report.household == household)
                .expect("household report");

        assert_eq!(report.expenses, Money(500));
        assert_eq!(report.debt_increases, Money(800));
        assert_eq!(report.balance, Money(500));
        assert_eq!(report.debt, Money(800));
        assert_eq!(report.income, Money(0));
        assert!(report.cash_conservation);
        assert!(report.debt_conservation);
        // income = cash expenses + debt increases + delta(balance) - delta(debt)
        let income = report.income.0 as i64;
        let cash = report.expenses.0 as i64;
        let debt_increase = report.debt_increases.0 as i64;
        let delta_balance = report.balance.0 as i64 - 1_000;
        let delta_debt = report.debt.0 as i64;
        assert_eq!(income, cash + debt_increase + delta_balance - delta_debt);
    }
}
