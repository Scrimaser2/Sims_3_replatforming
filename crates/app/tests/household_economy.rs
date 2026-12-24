//! TASK-126 integration: playable new game, work/expenses, purchases, career
//! change and save/load continuation with a populated economy.

use std::collections::BTreeMap;

use replatform_app::{
    household_economy::household_ledger_report,
    session::{GameSession, PlayerCommand, MAX_TICKS_PER_ADVANCE},
    setup::{build_new_game_session, StarterNeighborhoodManifest},
};
use replatform_persistence::{decode, encode, restore, snapshot};
use replatform_presentation::{IntentOutcome, SetupIntent, SetupNameEdit, UiIntent};
use replatform_simulation::{
    next_work_window_start, shop_items_for_home, CareerId, EconomicDirection, EconomicSource,
    EconomicTransaction, HouseholdId, Money, PurchaseOutcome, SimId, Tick, WorkStatus,
    WorkTransition, WorkTransitionKey, WorkUnitId, TICKS_PER_DAY,
};

fn advance(session: &mut GameSession, ticks: u64) {
    let mut remaining = ticks;
    while remaining > 0 {
        let chunk = remaining.min(MAX_TICKS_PER_ADVANCE);
        session
            .advance_ticks(chunk)
            .unwrap_or_else(|error| panic!("advance failed: {error:?}"));
        remaining -= chunk;
    }
}

fn start_new_game(career: Option<CareerId>) -> (GameSession, HouseholdId, SimId) {
    let mut session = build_new_game_session(StarterNeighborhoodManifest::default()).unwrap();
    assert!(matches!(
        session.apply_intent(UiIntent::Setup(SetupIntent::Name(SetupNameEdit::Push('A')))),
        IntentOutcome::SetupChanged
    ));
    if let Some(career) = career {
        assert!(matches!(
            session.apply_intent(UiIntent::Setup(SetupIntent::Career(career))),
            IntentOutcome::SetupChanged
        ));
    }
    match session.apply_intent(UiIntent::Setup(SetupIntent::Start)) {
        IntentOutcome::SetupCompleted {
            household,
            controlled,
        } => (session, household, controlled),
        other => panic!("new-game setup rejected: {other:?}"),
    }
}

fn opening_balance_map(household: HouseholdId, balance: Money) -> BTreeMap<HouseholdId, Money> {
    let mut map = BTreeMap::new();
    map.insert(household, balance);
    map
}

fn work_income_transactions(
    context: &replatform_simulation::SimulationContext,
) -> Vec<&EconomicTransaction> {
    context
        .economy
        .transactions
        .values()
        .filter(|transaction| {
            transaction.direction == EconomicDirection::Income
                && matches!(
                    transaction.source,
                    replatform_simulation::EconomicSource::WorkCompletion { .. }
                )
        })
        .collect()
}

#[test]
fn full_day_work_expenses_and_purchase_are_canonical() {
    let (mut session, household, sim) = start_new_game(Some(CareerId(1)));
    {
        let state = session.state();
        let schedule = state
            .context
            .work_schedules
            .values()
            .find(|schedule| schedule.sim_id == sim && schedule.career_id == CareerId(1))
            .expect("founder has a Worker schedule");
        assert_eq!(schedule.start_tick.0 % TICKS_PER_DAY, 9 * 60 * 60 * 20);
        assert_eq!(
            schedule.completion_tick,
            Tick(schedule.start_tick.0 + 8 * 60 * 60 * 20)
        );
        assert_eq!(schedule.status, WorkStatus::Scheduled);
        assert_eq!(
            state.context.economy.work_income[&replatform_simulation::WorkUnitId(1)],
            Money(80)
        );
        assert_eq!(state.context.economy.accounts[&household], Money(1_000));
        let home_lot = state.context.household_homes[&household];
        for item in shop_items_for_home(home_lot) {
            assert!(
                !state
                    .context
                    .economy
                    .ownership
                    .contains_key(&item.object_id),
                "shop object {:?} must be unowned before purchase",
                item.object_id
            );
        }
        // Starter contents are initial ownership, not purchases.
        assert!(!state.context.economy.ownership.is_empty());
    }

    advance(&mut session, TICKS_PER_DAY);

    let state = session.state();
    // The starter epoch is 08:00, so a full tick-day crosses one midnight:
    // day 7 and day 8 each contribute one rent/utilities/basics sweep.
    assert_eq!(state.context.economy.accounts[&household], Money(880));
    let income = work_income_transactions(&state.context);
    assert_eq!(income.len(), 1, "work income settles exactly once");
    assert_eq!(income[0].amount, Money(80));
    assert_eq!(income[0].household, household);
    assert_eq!(state.context.economy.household_debts.get(&household), None);

    let ledger = household_ledger_report(
        &state.world,
        &state.context,
        &opening_balance_map(household, Money(1_000)),
    );
    assert_eq!(ledger.len(), 1);
    assert_eq!(ledger[0].income, Money(80));
    assert_eq!(ledger[0].expenses, Money(200));
    assert_eq!(ledger[0].balance, Money(880));
    assert_eq!(ledger[0].debt, Money(0));
    assert!(
        ledger[0].cash_conservation,
        "opening + income - expenses = balance"
    );
    assert!(ledger[0].debt_conservation);
    assert_eq!(ledger[0].expense_entries, 6);

    let frame = session.frame();
    let finances = frame
        .finances
        .get(&household)
        .expect("controlled household finances projection");
    assert_eq!(finances.balance, 880);
    assert_eq!(finances.income_total, 80);
    assert_eq!(finances.expense_total, 200);
    assert_eq!(finances.debt, 0);
    assert_eq!(finances.catalog.len(), 3);
    assert!(finances.catalog.iter().all(|item| !item.owned));

    let home_lot = state.context.household_homes[&household];
    let tv = shop_items_for_home(home_lot)[0];
    match session.apply_command(PlayerCommand::PurchaseObject {
        household,
        object: tv.object_id,
    }) {
        IntentOutcome::PurchaseApplied(PurchaseOutcome::Purchased { balance, .. }) => {
            assert_eq!(balance, Money(660));
        }
        other => panic!("unexpected purchase result: {other:?}"),
    }
    assert_eq!(
        session.state().context.economy.ownership[&tv.object_id],
        household
    );
    let transactions_before = session.state().context.economy.transactions.len();
    match session.apply_command(PlayerCommand::PurchaseObject {
        household,
        object: tv.object_id,
    }) {
        IntentOutcome::PurchaseApplied(PurchaseOutcome::AlreadyOwned {
            owner: Some(owner),
            ..
        }) => assert_eq!(owner, household),
        other => panic!("expected idempotent ownership rejection: {other:?}"),
    }
    assert_eq!(
        session.state().context.economy.transactions.len(),
        transactions_before,
        "replayed purchase must not add a transaction"
    );
    assert_eq!(
        session.state().context.economy.accounts[&household],
        Money(660)
    );

    // Unknown/non-catalog targets are rejected without mutation.
    let before_unknown = session.state().context.economy.clone();
    assert!(matches!(
        session.apply_command(PlayerCommand::PurchaseObject {
            household,
            object: replatform_simulation::ObjectId(999_999),
        }),
        IntentOutcome::PurchaseRejected(replatform_simulation::PurchaseError::UnknownObject(_))
    ));
    assert_eq!(
        session.state().context.economy,
        before_unknown,
        "rejected purchase must not mutate the ledger"
    );
}

#[test]
fn career_change_interrupts_old_block_and_pays_new_wage_once() {
    let (mut session, household, sim) = start_new_game(Some(CareerId(1)));
    advance(&mut session, 200);

    let old_schedule = session
        .state()
        .context
        .work_schedules
        .values()
        .find(|schedule| schedule.sim_id == sim && schedule.career_id == CareerId(1))
        .unwrap()
        .id;
    match session.apply_command(PlayerCommand::AssignCareer {
        sim,
        career: CareerId(3),
    }) {
        IntentOutcome::CareerAssigned {
            schedule_id,
            career,
            ..
        } => {
            assert_eq!(career, CareerId(3));
            assert_ne!(schedule_id, old_schedule);
        }
        other => panic!("unexpected career change: {other:?}"),
    }
    {
        let state = session.state();
        assert_eq!(
            state.context.work_schedules[&old_schedule].status,
            WorkStatus::Interrupted
        );
        assert!(state
            .context
            .applied_work_transitions
            .contains(&WorkTransitionKey {
                schedule_id: old_schedule,
                transition: WorkTransition::WorkInterrupted,
            }));
        let new_schedule = state
            .context
            .work_schedules
            .values()
            .find(|schedule| schedule.sim_id == sim && schedule.career_id == CareerId(3))
            .unwrap();
        assert_eq!(new_schedule.start_tick.0 % TICKS_PER_DAY, 9 * 60 * 60 * 20);
        assert_eq!(
            new_schedule.completion_tick,
            Tick(new_schedule.start_tick.0 + 8 * 60 * 60 * 20)
        );
    }

    // Advance past the new 17:00 completion; the old block must not pay.
    let completion = {
        let state = session.state();
        state
            .context
            .work_schedules
            .values()
            .find(|schedule| schedule.sim_id == sim && schedule.career_id == CareerId(3))
            .unwrap()
            .completion_tick
    };
    let current = session.state().world.time.tick;
    advance(&mut session, completion.0 - current.0 + 1);
    let state = session.state();
    let income = work_income_transactions(&state.context);
    assert_eq!(income.len(), 1, "only the new block pays");
    assert_eq!(income[0].amount, Money(200));
    assert!(state
        .context
        .economy
        .transactions
        .values()
        .all(|transaction| {
            match transaction.source {
                replatform_simulation::EconomicSource::WorkCompletion { schedule_id } => {
                    schedule_id != old_schedule
                }
                EconomicSource::External => true,
            }
        }));
    assert_eq!(state.context.economy.accounts[&household], Money(1_100));
    let ledger = household_ledger_report(
        &state.world,
        &state.context,
        &opening_balance_map(household, Money(1_000)),
    );
    assert_eq!(ledger[0].income, Money(200));
    assert_eq!(ledger[0].expenses, Money(100));
    assert_eq!(ledger[0].balance, Money(1_100));
    assert!(ledger[0].cash_conservation);

    // Next day: the autonomous catalog must preserve the explicit Professional
    // instead of replacing it with the per-Sim catalog pick (F-1 regression).
    let next_start = next_work_window_start(session.state().world.time.tick, 9);
    let current = session.state().world.time.tick;
    advance(&mut session, next_start.0 - current.0 + 1);
    let state = session.state();
    assert_eq!(state.context.work_assignments[&sim], CareerId(3));
    let next_schedule = state
        .context
        .work_schedules
        .values()
        .find(|schedule| {
            schedule.sim_id == sim
                && schedule.career_id == CareerId(3)
                && schedule.start_tick == next_start
        })
        .expect("catalog-preserved Professional block for the next day");
    assert_eq!(next_schedule.work_unit_id, WorkUnitId(3));
    let next_schedule_id = next_schedule.id;
    let next_completion = next_schedule.completion_tick;

    // The preserved block also pays the Professional wage once.
    let current = session.state().world.time.tick;
    advance(&mut session, next_completion.0 - current.0 + 1);
    let state = session.state();
    let income = work_income_transactions(&state.context);
    assert_eq!(income.len(), 2, "day-7 and day-8 blocks both pay");
    assert_eq!(income[0].amount, Money(200));
    assert_eq!(income[1].amount, Money(200));
    match income[1].source {
        EconomicSource::WorkCompletion { schedule_id } => {
            assert_eq!(schedule_id, next_schedule_id)
        }
        other => panic!("expected the day-8 work completion, got {other:?}"),
    }
    assert_eq!(state.context.work_assignments[&sim], CareerId(3));
}

#[test]
fn save_and_load_continue_equal_with_populated_economy() {
    let (mut session, household, _sim) = start_new_game(Some(CareerId(2)));
    advance(&mut session, 300);
    let state = session.state();
    let payload = snapshot(
        &state.world,
        &state.context,
        Some(state.district.clone()),
        Some(state.streaming.clone()),
    );
    let bytes = encode(payload).expect("encode");
    let restored = restore(decode(&bytes).expect("decode")).expect("restore");

    // Rebuild an equivalent session and replace its canonical state with the
    // restored payload; both then run the same remaining ticks.
    let (mut restored_session, _, _) = start_new_game(Some(CareerId(2)));
    advance(&mut restored_session, 300);
    {
        let target = restored_session.state_mut();
        target.world = restored.world;
        target.context = restored.context;
        target.district = restored.district.expect("district");
        target.streaming = restored.streaming.expect("streaming");
    }

    let before_original = session.state().context.snapshot();
    let before_restored = restored_session.state().context.snapshot();
    assert_eq!(before_original, before_restored);
    assert_eq!(
        session.state().context.economy.accounts[&household],
        Money(900),
        "day 0 expenses applied once before the checkpoint"
    );

    advance(&mut session, 5_000);
    advance(&mut restored_session, 5_000);

    let original = session.state();
    let restored = restored_session.state();
    assert_eq!(original.world, restored.world);
    assert_eq!(original.context.snapshot(), restored.context.snapshot());
    assert_eq!(
        original.context.economy.accounts[&household],
        restored.context.economy.accounts[&household]
    );
    assert_eq!(
        original.context.economy.expense_ledger.len(),
        restored.context.economy.expense_ledger.len()
    );
    // No day-0 double charge after restore/continue.
    assert_eq!(
        original.context.economy.accounts[&household],
        Money(900),
        "expenses must not be reapplied after restore"
    );

    // Extend past the first work completion and into a new day on both the
    // uninterrupted and restored runs: work income and new-day expense keys
    // must match, and the full-run conservation must hold (F-5).
    advance(&mut session, 2 * TICKS_PER_DAY);
    advance(&mut restored_session, 2 * TICKS_PER_DAY);
    let original = session.state();
    let restored = restored_session.state();
    assert_eq!(original.world, restored.world);
    assert_eq!(original.context.snapshot(), restored.context.snapshot());
    assert_eq!(
        original.context.economy.accounts[&household],
        restored.context.economy.accounts[&household]
    );
    assert_eq!(
        original.context.economy.expense_ledger.len(),
        restored.context.economy.expense_ledger.len()
    );
    let service_income = original
        .context
        .economy
        .transactions
        .values()
        .filter(|transaction| {
            transaction.direction == EconomicDirection::Income && transaction.amount == Money(120)
        })
        .count();
    assert!(
        service_income >= 1,
        "Service work income after the checkpoint"
    );
    let checkpoint_day = 5_300 / TICKS_PER_DAY;
    assert!(
        original
            .context
            .economy
            .expense_ledger
            .keys()
            .any(|key| key.day > checkpoint_day),
        "a new day must be charged after restore"
    );
    let mut opening = BTreeMap::new();
    opening.insert(household, Money(1_000));
    let report = household_ledger_report(&original.world, &original.context, &opening)
        .into_iter()
        .find(|report| report.household == household)
        .expect("household report");
    assert!(report.cash_conservation, "full-run cash conservation");
    assert_eq!(
        report.balance,
        original.context.economy.accounts[&household]
    );
}
