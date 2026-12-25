//! M2 acceptance harness: seven playable days through the shared `GameSession`,
//! a clean mid-week canonical checkpoint/restore, equal-seed continuation,
//! per-day budget/naturalness receipts and disabled-career negative controls.
//!
//! The harness never mutates needs/actions/state mid-week. The only setup
//! choices are the starter household and the autonomous career policy.

use replatform_autonomy::AutonomyManifestError;
use std::time::Instant;

use replatform_persistence::{decode, encode, restore, snapshot};
use replatform_simulation::{
    validate_economy_state, validate_genealogy_state, validate_identity_state,
    validate_lifecycle_state, validate_needs, validate_population_with_known_lots,
    validate_work_state, ActionKind, ActionStatus, ObjectSlotTable, WorldState, TICKS_PER_DAY,
};
use replatform_world::validate_district_layout as validate_world_district_layout;

use crate::daily::DailyRuntime;
use crate::household_economy::advance_household_expenses;
use crate::m1_day::M1DayManifest;
use crate::m1_day::{
    audit_setup, DaySampler, InvariantCounters, OrphanCounters, SetupAuditReport, StuckCounters,
};
use crate::session::{GameSession, SemanticProjection};
use crate::setup::{
    apply_new_game, build_new_game_session, free_residential_lots, HouseholdChoice, NewGameRequest,
    SimDraft,
};

use super::manifest::{control_manifest, M2WeekManifest};
use super::overview::{annotate_work_days, WeekObserver};
use super::report::{
    build_budget_report, build_gui_receipt, build_naturalness, build_work_schedule_report,
    BudgetNegativeReceipt, M2AcceptanceReport, M2Checkpoint, M2ControlRun, M2WeekRun,
    RestoreApplication, SaveRestoreReceipt,
};

/// Typed M2 harness failure.
#[derive(Debug)]
pub enum M2Error {
    Manifest(super::manifest::M2ManifestError),
    Setup(String),
    Advance(String),
    Autonomy(AutonomyManifestError),
    Persistence(String),
    Restore(String),
    MissingCheckpoint,
}

/// Builds the playable new-game session exactly like the GUI composition root,
/// then applies the canonical setup transaction with no explicit career so the
/// setup audit stays clean (the autonomous catalog assigns work at runtime).
pub fn build_m2_session(manifest: &M2WeekManifest) -> Result<GameSession, M2Error> {
    let starter = crate::setup::StarterNeighborhoodManifest {
        seed: manifest.seed,
        ..crate::setup::StarterNeighborhoodManifest::default()
    };
    let mut session =
        build_new_game_session(starter).map_err(|error| M2Error::Setup(format!("{error:?}")))?;
    let home_lot = free_residential_lots(session.state())
        .first()
        .copied()
        .ok_or_else(|| M2Error::Setup("no free residential lot".to_owned()))?;
    let request = NewGameRequest {
        household: HouseholdChoice::New,
        home_lot: Some(home_lot),
        members: vec![SimDraft {
            display_name: "M2 Founder".to_owned(),
            traits: Default::default(),
            career: None,
        }],
        starting_money: replatform_simulation::Money(manifest.starting_money),
        controlled: Some(0),
        background_households: 0,
    };
    apply_new_game(&mut session, request).map_err(|error| M2Error::Setup(format!("{error:?}")))?;
    if manifest.disable_autonomous_career {
        session.state_mut().context.autonomous_career.enabled = false;
    }
    let daily = DailyRuntime::new(manifest.autonomy.clone())
        .map_err(M2Error::Autonomy)?
        .with_expense_policy(manifest.expense_policy.to_household_policy());
    session.transients_mut().daily = daily;
    Ok(session)
}

fn transients_clean(session: &GameSession) -> bool {
    session.transients().reservations.reservations().is_empty()
        && session.transients().macro_reservations.is_empty()
        && !session.transients().interactions.is_active()
}

fn check_invariants(counters: &mut InvariantCounters, state: &crate::session::SessionState) {
    counters.checkpoints = counters.checkpoints.saturating_add(1);
    let known: std::collections::BTreeSet<replatform_world::LotId> =
        state.district.lots.keys().copied().collect();
    let world = &state.world;
    let context = &state.context;
    counters.record(
        "households",
        validate_households(world, &context.household_homes, Some(&known)).is_ok(),
    );
    counters.record(
        "genealogy",
        validate_genealogy_state(world, context).is_ok(),
    );
    counters.record("work", validate_work_state(world, context).is_ok());
    counters.record("economy", validate_economy_state(world, context).is_ok());
    counters.record(
        "population",
        validate_population_with_known_lots(world, context, Some(&known)).is_ok(),
    );
    counters.record(
        "lifecycle",
        validate_lifecycle_state(world, context).is_ok(),
    );
    counters.record("identity", validate_identity_state(world, context).is_ok());
    counters.record(
        "district",
        validate_world_district_layout(&state.district).is_ok(),
    );
    counters.record(
        "object_slots",
        ObjectSlotTable::from_world(world).validate(world).is_ok(),
    );
    counters.record(
        "group_sessions",
        context.group_sessions.validate(world).is_ok(),
    );
    counters.record(
        "needs",
        world
            .sims
            .iter()
            .all(|sim| validate_needs(&sim.needs, world.time.tick).is_ok()),
    );
}

fn validate_households(
    world: &WorldState,
    homes: &std::collections::BTreeMap<replatform_simulation::HouseholdId, replatform_world::LotId>,
    known: Option<&std::collections::BTreeSet<replatform_world::LotId>>,
) -> Result<(), replatform_simulation::HouseholdValidationError> {
    replatform_simulation::validate_households(world, homes, known)
}

fn check_orphans(counters: &mut OrphanCounters, session: &GameSession, final_checkpoint: bool) {
    counters.checkpoints = counters.checkpoints.saturating_add(1);
    let world = &session.state().world;
    for reservation in session.transients().reservations.reservations() {
        let known = world.sims.iter().any(|sim| sim.id == reservation.sim_id);
        let moving = world.movements.contains_key(&reservation.sim_id);
        if !known || !moving {
            counters.reservation_orphans = counters.reservation_orphans.saturating_add(1);
        }
    }
    for sim_id in world.movements.keys() {
        if !world.sims.iter().any(|sim| sim.id == *sim_id) {
            counters.movement_orphans = counters.movement_orphans.saturating_add(1);
        }
    }
    for group in session.state().context.group_sessions.sessions.values() {
        for sim_id in &group.participants {
            let matches = world
                .sims
                .iter()
                .find(|sim| sim.id == *sim_id)
                .is_some_and(|sim| {
                    sim.actions.front().is_some_and(|action| {
                        action.status == ActionStatus::Running
                            && action.kind == ActionKind::Interact(group.affordance)
                            && action.target == Some(group.object)
                    })
                });
            if !matches {
                counters.group_member_orphans = counters.group_member_orphans.saturating_add(1);
            }
        }
    }
    if final_checkpoint && !session.transients().macro_reservations.is_empty() {
        counters.macro_reservation_orphans = counters.macro_reservation_orphans.saturating_add(1);
    }
}

fn sampler_manifest(manifest: &M2WeekManifest) -> M1DayManifest {
    M1DayManifest {
        schema_version: crate::m1_day::M1_DAY_SCHEMA_VERSION,
        seed: manifest.seed,
        ticks: manifest.ticks,
        checkpoint_interval_ticks: manifest.checkpoint_interval_ticks,
        needs: manifest.needs.clone(),
        low_thresholds: crate::m1_day::NeedLowThresholds {
            hunger: manifest.low_thresholds.hunger,
            social: manifest.low_thresholds.social,
            energy: manifest.low_thresholds.energy,
            hygiene: manifest.low_thresholds.hygiene,
            bladder: manifest.low_thresholds.bladder,
            fun: manifest.low_thresholds.fun,
        },
        comfortable_threshold: manifest.comfortable_threshold,
        recovery_bound_ticks: manifest.recovery_bound_ticks,
        max_typed_failure_ratio: manifest.max_typed_failure_ratio,
        max_queue_peak: manifest.max_queue_peak,
        max_provenance_events: manifest.max_provenance_events,
        autonomy: manifest.autonomy.clone(),
    }
}

fn run_m2_week_inner(
    manifest: &M2WeekManifest,
    restore_checkpoint: Option<&M2Checkpoint>,
    capture_checkpoint: bool,
) -> Result<M2WeekRun, M2Error> {
    manifest.validate().map_err(M2Error::Manifest)?;
    let mut session = build_m2_session(manifest)?;
    let start_tick = session.state().world.time.tick.0;
    let setup_audit: SetupAuditReport = audit_setup(session.state());
    let mut sampler = DaySampler::new(&sampler_manifest(manifest));
    let mut observer = WeekObserver::new(manifest, start_tick);
    let mut invariants = InvariantCounters::default();
    let mut orphans = OrphanCounters::default();
    let mut macro_reservation_checkpoints = 0_u32;
    let mut checkpoint: Option<M2Checkpoint> = None;
    let mut restore_application: Option<RestoreApplication> = None;

    let restore_tick = restore_checkpoint.map(|checkpoint| checkpoint.tick);
    let capture_target = if capture_checkpoint && manifest.restore_day > 0 {
        Some(manifest.restore_day * TICKS_PER_DAY)
    } else {
        None
    };

    let mut elapsed = 0_u64;
    while elapsed < manifest.ticks {
        session
            .advance_ticks(1)
            .map_err(|error| M2Error::Advance(format!("{error:?}")))?;
        elapsed += 1;
        let world = &session.state().world;
        sampler.observe(world);
        observer.observe(world);

        let is_checkpoint =
            elapsed.is_multiple_of(manifest.checkpoint_interval_ticks) || elapsed == manifest.ticks;
        if !is_checkpoint {
            continue;
        }
        check_invariants(&mut invariants, session.state());
        check_orphans(&mut orphans, &session, elapsed == manifest.ticks);
        if !session.transients().macro_reservations.is_empty() {
            macro_reservation_checkpoints = macro_reservation_checkpoints.saturating_add(1);
        }

        if restore_tick == Some(elapsed) {
            let checkpoint = restore_checkpoint.ok_or(M2Error::MissingCheckpoint)?;
            let payload = decode(&checkpoint.encoded)
                .map_err(|error| M2Error::Restore(format!("decode: {error:?}")))?;
            let restored = restore(payload)
                .map_err(|error| M2Error::Restore(format!("restore: {error:?}")))?;
            let before = SemanticProjection::capture(&session);
            {
                let state = session.state_mut();
                state.world = restored.world;
                state.context = restored.context;
                state.district = restored.district.expect("restored district");
                state.streaming = restored.streaming.expect("restored streaming");
            }
            let restored_projection = SemanticProjection::capture(&session);
            restore_application = Some(RestoreApplication {
                tick: elapsed,
                before_projection: before,
                restored_projection,
            });
        }

        if capture_checkpoint && checkpoint.is_none() {
            if let Some(target) = capture_target {
                if elapsed >= target && elapsed < manifest.ticks && transients_clean(&session) {
                    let state = session.state();
                    let payload = snapshot(
                        &state.world,
                        &state.context,
                        Some(state.district.clone()),
                        Some(state.streaming.clone()),
                    );
                    let encoded = encode(payload)
                        .map_err(|error| M2Error::Persistence(format!("encode: {error:?}")))?;
                    let projection = SemanticProjection::capture(&session);
                    checkpoint = Some(M2Checkpoint {
                        tick: elapsed,
                        day: elapsed / TICKS_PER_DAY,
                        projection,
                        encoded,
                    });
                }
            }
        }
    }

    let sampler_result = sampler.finish();
    let mut overview = observer.finish();
    let household = session
        .controlled_household()
        .ok_or_else(|| M2Error::Setup("no controlled household".to_owned()))?;
    let home_lot = session
        .state()
        .context
        .household_homes
        .get(&household)
        .copied()
        .ok_or_else(|| M2Error::Setup("controlled household has no home".to_owned()))?;
    let budget = build_budget_report(
        &session.state().context,
        household,
        home_lot,
        manifest.days(),
        manifest.starting_money,
        start_tick,
    );
    let work = build_work_schedule_report(&session.state().context, manifest);
    annotate_work_days(&mut overview, &work, start_tick);
    let fast_forward_path_ok = check_fast_forward_path(&mut session);
    let gui = build_gui_receipt(
        &session,
        checkpoint.is_some() || restore_application.is_some(),
        fast_forward_path_ok,
        &budget,
    );
    let projection = SemanticProjection::capture(&session);

    Ok(M2WeekRun {
        schema_version: super::report::M2_WEEK_REPORT_SCHEMA_VERSION,
        manifest: manifest.clone(),
        household: household.0,
        ticks: manifest.ticks,
        start_tick,
        final_tick: session.state().world.time.tick.0,
        replay_hash: session.trace().replay_hash(),
        projection,
        needs: sampler_result.needs,
        per_day: overview.days.clone(),
        allocation: overview.allocation.clone(),
        actions: sampler_result.actions,
        recovered_after_interruption: sampler_result.recovered_after_interruption,
        macro_reservation_checkpoints,
        budget,
        invariants,
        orphans,
        stuck: StuckCounters {
            episodes: sampler_result.stuck_episodes,
            resolved: sampler_result.stuck_resolved,
            unresolved: sampler_result.unresolved_stuck,
        },
        provenance: sampler_result.provenance,
        setup_audit,
        naturalness: build_naturalness(&overview, manifest, &work),
        work,
        gui,
        sampler_samples: sampler_result.samples,
        sampler_sim_samples: sampler_result.sim_samples,
        queue_peak: sampler_result.queue_peak,
        checkpoint,
        restore_application,
    })
}

pub fn run_m2_week(manifest: &M2WeekManifest) -> Result<M2WeekRun, M2Error> {
    run_m2_week_inner(manifest, None, true)
}

pub fn run_m2_week_with_restore(
    manifest: &M2WeekManifest,
    checkpoint: &M2Checkpoint,
) -> Result<M2WeekRun, M2Error> {
    run_m2_week_inner(manifest, Some(checkpoint), false)
}

fn check_fast_forward_path(session: &mut GameSession) -> bool {
    let before = session.time_control();
    if !matches!(before, replatform_presentation::TimeControl::X1) {
        return false;
    }
    let applied = matches!(
        session.apply_command(crate::session::PlayerCommand::SetFastForward(100)),
        replatform_presentation::IntentOutcome::TimeControlChanged(
            replatform_presentation::TimeControl::FastForward {
                ticks_per_step: 100
            }
        )
    );
    let restored = matches!(
        session.apply_command(crate::session::PlayerCommand::SetSpeed(1)),
        replatform_presentation::IntentOutcome::TimeControlChanged(
            replatform_presentation::TimeControl::X1
        )
    );
    applied && restored && session.time_control() == replatform_presentation::TimeControl::X1
}

/// Focused budget-negative control: zero cash, aggressive rent, career
/// disabled. The first sweep must apply rent through debt and reject
/// utilities/basics with typed `DebtLimitExceeded` without mutation; the
/// second sweep must not add transactions or ledger entries.
pub fn budget_negative_check() -> Result<BudgetNegativeReceipt, M2Error> {
    let manifest = control_manifest();
    let mut session = build_m2_session(&manifest)?;
    let policy = manifest.expense_policy.to_household_policy();
    let world = session.state().world.clone();
    let mut trace = replatform_simulation::SimulationTrace::default();
    let context = session.state_mut();

    let first = advance_household_expenses(&world, &mut context.context, &policy, &mut trace);
    let rejected_charges = first.rejected;
    let debt_limit_rejections = first
        .outcomes()
        .iter()
        .filter(|outcome| {
            matches!(
                outcome,
                replatform_simulation::HouseholdExpenseOutcome::Rejected {
                    error: replatform_simulation::EconomicError::DebtLimitExceeded { .. },
                    ..
                }
            )
        })
        .count();
    let rent_applied = first.outcomes().iter().any(|outcome| {
        matches!(
            outcome,
            replatform_simulation::HouseholdExpenseOutcome::Applied { .. }
        )
    });
    let transactions_after_first = context.context.economy.transactions.len();
    let ledger_after_first = context.context.economy.expense_ledger.len();
    let debt_after_first = context
        .context
        .economy
        .household_debts
        .get(&replatform_simulation::HouseholdId(1))
        .copied()
        .unwrap_or(replatform_simulation::Money(0))
        .0;

    let second = advance_household_expenses(&world, &mut context.context, &policy, &mut trace);
    let second_added = context.context.economy.transactions.len() != transactions_after_first
        || context.context.economy.expense_ledger.len() != ledger_after_first;
    let final_debt = context
        .context
        .economy
        .household_debts
        .get(&replatform_simulation::HouseholdId(1))
        .copied()
        .unwrap_or(replatform_simulation::Money(0))
        .0;
    let final_balance = context
        .context
        .economy
        .accounts
        .get(&replatform_simulation::HouseholdId(1))
        .copied()
        .unwrap_or(replatform_simulation::Money(0))
        .0;

    Ok(BudgetNegativeReceipt {
        rejected_charges,
        debt_limit_rejections,
        rent_applied,
        second_call_added_transaction: second_added,
        ledger_entries: ledger_after_first,
        final_debt,
        final_balance,
        ok: rejected_charges == 2
            && debt_limit_rejections == 2
            && rent_applied
            && !second_added
            && ledger_after_first == 1
            && debt_after_first == 1_000
            && final_debt == 1_000
            && final_balance == 0
            && second.rejected == 2,
    })
}

/// Full M2 acceptance: main week, mid-week canonical restore continuation,
/// disabled-career control and focused debt-limit/no-duplicate receipt.
pub fn run_m2_acceptance(manifest: &M2WeekManifest) -> Result<M2AcceptanceReport, M2Error> {
    let started = Instant::now();
    let main = run_m2_week(manifest)?;
    let checkpoint = main.checkpoint.clone().ok_or(M2Error::MissingCheckpoint)?;
    let restored = run_m2_week_with_restore(manifest, &checkpoint)?;

    let pre_restore_equals_baseline = restored
        .restore_application
        .as_ref()
        .is_some_and(|application| application.before_projection == checkpoint.projection);
    let restored_projection_equals_baseline = restored
        .restore_application
        .as_ref()
        .is_some_and(|application| application.restored_projection == checkpoint.projection);
    let final_projection_equals_main = restored.projection == main.projection;
    let final_world_equals_main = restored.projection.world == main.projection.world;
    let final_context_equals_main = restored.projection.context == main.projection.context;
    let final_replay_hash_equals_main =
        restored.projection.replay_hash == main.projection.replay_hash;
    let expense_ledger_entries_equal = restored.projection.context.economy.expense_ledger.len()
        == main.projection.context.economy.expense_ledger.len();
    let checkpoint_day = checkpoint.day;
    let post_restore_work_income = restored
        .projection
        .context
        .economy
        .transactions
        .values()
        .filter(|transaction| {
            transaction.tick.0 > checkpoint.tick
                && transaction.direction == replatform_simulation::EconomicDirection::Income
                && matches!(
                    transaction.source,
                    replatform_simulation::EconomicSource::WorkCompletion { .. }
                )
        })
        .count();
    let post_restore_new_day_expense_entries = restored
        .projection
        .context
        .economy
        .expense_ledger
        .values()
        .filter(|record| {
            restored
                .projection
                .context
                .economy
                .transactions
                .get(&record.transaction)
                .is_some_and(|transaction| transaction.tick.0 > checkpoint.tick)
        })
        .count();

    let restore_receipt = SaveRestoreReceipt {
        checkpoint_tick: checkpoint.tick,
        checkpoint_day,
        encoded_bytes: checkpoint.encoded.len(),
        decode_ok: replatform_persistence::decode(&checkpoint.encoded).is_ok(),
        restored_projection_equals_baseline,
        pre_restore_projection_equals_baseline: pre_restore_equals_baseline,
        final_projection_equals_main,
        final_world_equals_main,
        final_context_equals_main,
        final_replay_hash_equals_main,
        expense_ledger_entries_equal,
        post_restore_work_income,
        post_restore_new_day_expense_entries,
        failure: None,
    };

    let control_manifest = control_manifest();
    let control_run = run_m2_week(&control_manifest)?;
    let control_work_income = control_run.budget.work_income_transactions;
    let control_final_balance = control_run.budget.final_balance;
    let control_final_debt = control_run.budget.final_debt;
    let control_expenses: u64 = control_run.budget.days.iter().map(|day| day.expenses).sum();
    let control_debt: u64 = control_run
        .budget
        .days
        .iter()
        .map(|day| day.debt_increases)
        .sum();
    let control = M2ControlRun {
        manifest: control_manifest,
        run: control_run,
        work_income_transactions: control_work_income,
        expenses: control_expenses,
        debt_increases: control_debt,
        final_balance: control_final_balance,
        final_debt: control_final_debt,
    };
    let budget_negative = budget_negative_check()?;

    Ok(M2AcceptanceReport {
        manifest: manifest.clone(),
        main,
        restored,
        restore_receipt,
        control,
        budget_negative,
        elapsed: started.elapsed(),
    })
}
