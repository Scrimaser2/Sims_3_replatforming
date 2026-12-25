//! TASK-127 M2 acceptance: seven autonomous days through `GameSession`,
//! mid-week canonical save/restore continuation, equal-seed repeat, per-day
//! budget/naturalness receipts and disabled-career negative controls.
//!
//! The heavy acceptance run is deterministic and takes several minutes in
//! debug; cheap manifest/negative-control tests run in the normal suite.

use replatform_app::m2_week::{
    budget_negative_check, control_manifest, run_m2_acceptance, run_m2_week,
    run_m2_week_with_restore, M2Error, M2GateFailure, M2ManifestError, M2WeekManifest,
    M2_WEEK_TICKS,
};
use replatform_simulation::{career_catalog, career_definition, TICKS_PER_DAY};

fn short_day_manifest() -> M2WeekManifest {
    M2WeekManifest {
        ticks: TICKS_PER_DAY,
        restore_day: 0,
        ..M2WeekManifest::default()
    }
}

#[test]
fn manifest_rejects_invalid_shapes() {
    assert!(M2WeekManifest::default().validate().is_ok());

    let invalid = |name: &str, manifest: M2WeekManifest| {
        let error = manifest.validate().unwrap_err();
        assert!(
            std::mem::discriminant(&error) == std::mem::discriminant(&invalid_error(name)),
            "{name}: unexpected {error:?}"
        );
    };

    invalid(
        "zero ticks",
        M2WeekManifest {
            ticks: 0,
            ..Default::default()
        },
    );
    invalid(
        "partial day",
        M2WeekManifest {
            ticks: 1_000,
            ..Default::default()
        },
    );
    invalid(
        "zero checkpoint",
        M2WeekManifest {
            checkpoint_interval_ticks: 0,
            ..Default::default()
        },
    );
    invalid(
        "restore outside week",
        M2WeekManifest {
            restore_day: 7,
            ..Default::default()
        },
    );
    invalid(
        "wrong needs",
        M2WeekManifest {
            needs: vec![replatform_simulation::NeedKind::Hunger],
            ..Default::default()
        },
    );
    invalid(
        "comfortable below low",
        M2WeekManifest {
            comfortable_threshold: 0.4,
            ..Default::default()
        },
    );
    invalid(
        "critical at or above comfortable",
        M2WeekManifest {
            critical_threshold: 0.9,
            ..Default::default()
        },
    );
    invalid(
        "zero expense",
        M2WeekManifest {
            expense_policy: replatform_app::m2_week::M2ExpensePolicy {
                rent: 0,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    invalid(
        "invalid work window",
        M2WeekManifest {
            work_window_start_hour: 17,
            work_window_end_hour: 9,
            ..Default::default()
        },
    );

    // A whole-day control length is valid; the M2 gate (not the manifest)
    // rejects a non-seven-day main run.
    assert!(short_day_manifest().validate().is_ok());
    fn invalid_error(name: &str) -> M2ManifestError {
        let manifest = match name {
            "zero ticks" => M2WeekManifest {
                ticks: 0,
                ..Default::default()
            },
            "partial day" => M2WeekManifest {
                ticks: 1_000,
                ..Default::default()
            },
            "zero checkpoint" => M2WeekManifest {
                checkpoint_interval_ticks: 0,
                ..Default::default()
            },
            "restore outside week" => M2WeekManifest {
                restore_day: 7,
                ..Default::default()
            },
            "wrong needs" => M2WeekManifest {
                needs: vec![replatform_simulation::NeedKind::Hunger],
                ..Default::default()
            },
            "comfortable below low" => M2WeekManifest {
                comfortable_threshold: 0.4,
                ..Default::default()
            },
            "critical at or above comfortable" => M2WeekManifest {
                critical_threshold: 0.9,
                ..Default::default()
            },
            "zero expense" => M2WeekManifest {
                expense_policy: replatform_app::m2_week::M2ExpensePolicy {
                    rent: 0,
                    ..Default::default()
                },
                ..Default::default()
            },
            "invalid work window" => M2WeekManifest {
                work_window_start_hour: 17,
                work_window_end_hour: 9,
                ..Default::default()
            },
            _ => unreachable!(),
        };
        manifest.validate().unwrap_err()
    }
}

#[test]
fn manifest_validation_covers_bounds_intervals_and_last_day() {
    use replatform_app::m2_week::M2ExpensePolicy;

    let cases: Vec<(&str, M2WeekManifest, M2ManifestError)> = vec![
        (
            "zero recovery bound",
            M2WeekManifest {
                recovery_bound_ticks: 0,
                ..Default::default()
            },
            M2ManifestError::ZeroBound {
                field: "recovery_bound_ticks",
            },
        ),
        (
            "zero critical-unserved bound",
            M2WeekManifest {
                max_critical_unserved_ticks: 0,
                ..Default::default()
            },
            M2ManifestError::ZeroBound {
                field: "max_critical_unserved_ticks",
            },
        ),
        (
            "non-dividing checkpoint",
            M2WeekManifest {
                ticks: 3 * TICKS_PER_DAY,
                checkpoint_interval_ticks: 100_000,
                ..Default::default()
            },
            M2ManifestError::InvalidCheckpointInterval {
                found: 100_000,
                ticks: 3 * TICKS_PER_DAY,
            },
        ),
        (
            "beyond week",
            M2WeekManifest {
                ticks: 8 * TICKS_PER_DAY,
                ..Default::default()
            },
            M2ManifestError::WrongDayLength {
                found: 8 * TICKS_PER_DAY,
                days: 8,
            },
        ),
        (
            "zero utilities",
            M2WeekManifest {
                expense_policy: M2ExpensePolicy {
                    utilities: 0,
                    ..Default::default()
                },
                ..Default::default()
            },
            M2ManifestError::NonPositiveExpense {
                field: "expense_policy",
            },
        ),
    ];
    for (name, manifest, expected) in cases {
        assert_eq!(manifest.validate(), Err(expected), "{name}");
    }
    // The last day is a valid restore target; only the main gate requires a
    // seven-day run.
    assert!(M2WeekManifest {
        restore_day: 6,
        ..Default::default()
    }
    .validate()
    .is_ok());
}

#[test]
fn budget_negative_control_is_typed_and_non_duplicating() {
    let receipt = budget_negative_check().expect("budget negative check should run");
    assert_eq!(receipt.rejected_charges, 2);
    assert_eq!(receipt.debt_limit_rejections, 2);
    assert!(receipt.rent_applied, "rent must be debt-financed");
    assert!(
        !receipt.second_call_added_transaction,
        "retry must not double-charge"
    );
    assert_eq!(receipt.ledger_entries, 1, "only the rent key is recorded");
    assert_eq!(receipt.final_debt, 1_000);
    assert_eq!(receipt.final_balance, 0);
    assert!(receipt.ok, "receipt: {receipt:?}");
}

#[test]
fn short_day_per_day_table_is_exhaustive() {
    let run = run_m2_week(&short_day_manifest()).expect("short day should run");
    assert_eq!(run.per_day.len(), 1);
    let day = &run.per_day[0];
    assert_eq!(day.start_tick, 0);
    assert_eq!(day.end_tick, TICKS_PER_DAY);
    let allocated: u64 = day.allocation.values().sum();
    assert_eq!(
        allocated, TICKS_PER_DAY,
        "per-day allocation must be exhaustive"
    );
    for need in replatform_simulation::NeedKind::ALL {
        let metric = day.needs.get(&need).expect("per-day need");
        assert_eq!(metric.samples, TICKS_PER_DAY, "{need:?} samples");
        assert!(metric.time_weighted_average >= metric.min);
    }
    assert_eq!(run.budget.days.len(), 1);
    let budget = &run.budget.days[0];
    assert!(budget.cash_conservation, "day cash conservation");
    assert!(budget.debt_conservation, "day debt conservation");
    assert!(budget.ledger_matches_charges, "day ledger == charges");
    // The 08:00 starter epoch crosses one midnight ledger boundary, so a
    // 24h harness window can contain two canonical-day sweeps (6 charges).
    assert!(
        run.budget.work_income_transactions >= 1,
        "one work block/day"
    );
    let sim_id = run
        .projection
        .world
        .sims
        .first()
        .expect("controlled sim")
        .id;
    let career = run.projection.context.work_assignments[&sim_id];
    let wage = career_definition(career).expect("assigned career").wage.0;
    assert_eq!(
        run.budget.final_balance,
        run.manifest.starting_money + wage - 2 * run.manifest.expense_policy.total_per_day()
    );
    assert_eq!(run.budget.final_debt, 0);
    assert_eq!(run.stuck.episodes, 0, "no stuck episodes");
    assert_eq!(run.stuck.unresolved, 0);
    assert_eq!(run.invariants.violations, 0);
    assert_eq!(run.orphans.total(), 0);
    assert_eq!(run.provenance.dropped, 0);
    assert!(run.naturalness.passes(), "{:?}", run.naturalness.failures);
}

#[test]
fn disabled_career_control_fails_budget_without_poisoning_state() {
    let run = run_m2_week(&control_manifest()).expect("control should run");
    assert_eq!(run.manifest.ticks, 2 * TICKS_PER_DAY);
    assert_eq!(run.budget.work_income_transactions, 0, "career disabled");
    assert!(
        run.budget.days.iter().any(|day| day.debt_increases > 0),
        "mandatory charges must hit the debt ledger"
    );
    assert!(
        run.gate_failures()
            .iter()
            .any(|failure| matches!(failure, M2GateFailure::MissingWorkIncome)),
        "control must fail on missing work income, got {:?}",
        run.gate_failures()
    );
    assert_eq!(run.invariants.violations, 0, "{:?}", run.invariants.labels);
    assert_eq!(run.orphans.total(), 0);
    assert_eq!(run.stuck.unresolved, 0);
    assert_eq!(run.provenance.dropped, 0);
}

#[test]
fn m2_week_acceptance_is_deterministic_and_restores_midweek() {
    let report = run_m2_acceptance(&M2WeekManifest::default()).expect("M2 acceptance should run");

    assert!(
        report.passes(),
        "gate failures: {:?}",
        report.gate_failures()
    );
    assert_eq!(report.main.manifest.ticks, M2_WEEK_TICKS);
    assert_eq!(report.main.per_day.len(), 7);
    assert_eq!(report.main.budget.days.len(), 7);
    assert_eq!(
        report.main.final_tick - report.main.start_tick,
        M2_WEEK_TICKS,
        "exactly seven simulated days after the starter epoch"
    );
    assert_eq!(
        report.main.work.completed_inside_window, 7,
        "one 09:00-17:00 block/day"
    );
    assert_eq!(report.main.work.completed_outside_window, 0);
    assert_eq!(
        report
            .main
            .budget
            .days
            .iter()
            .map(|day| day.expense_entries)
            .sum::<usize>(),
        24,
        "08:00 start + seven midnights = 8 canonical days x 3 charges"
    );

    // Budget: one work completion per day, canonical conservation per day and
    // at the end, ledger == charges, no purchases in this harness.
    assert_eq!(report.main.budget.work_income_transactions, 7);
    assert_eq!(report.main.budget.owned_shop_objects, 0);
    let wage = career_catalog_wage(&report.main);
    let expenses = report.main.manifest.expense_policy.total_per_day();
    assert_eq!(
        report.main.budget.final_balance,
        report.main.manifest.starting_money + 7 * wage - 8 * expenses,
        "seven-day balance follows catalog wage minus daily charges"
    );
    assert_eq!(report.main.budget.final_debt, 0);
    assert!(report.main.budget.account_balance_matches);
    assert!(report.main.budget.debt_matches);
    assert!(report.main.budget.ledger_matches_total_charges);
    for day in &report.main.budget.days {
        assert!(day.expense_entries > 0, "day {} has charges", day.day);
        assert_eq!(day.ledger_amount, day.total_charges());
        assert!(day.cash_conservation);
        assert!(day.debt_conservation);
        assert!(day.ledger_matches_charges);
    }

    // Needs/runtime: every need cycled, clean checkpoints, no stuck/orphans.
    assert!(report.main.invariants.checkpoints > 0);
    assert_eq!(report.main.invariants.violations, 0);
    assert_eq!(report.main.stuck.episodes, 0);
    assert_eq!(report.main.stuck.unresolved, 0);
    assert_eq!(report.main.orphans.total(), 0);
    assert_eq!(report.main.provenance.dropped, 0);
    assert!(
        report.main.naturalness.passes(),
        "{:?}",
        report.main.naturalness.failures
    );
    for need in replatform_simulation::NeedKind::ALL {
        let metric = report.main.needs.get(&need).expect("need metric");
        assert!(metric.successful_cycles > 0, "{need:?} has no cycle");
        assert_eq!(metric.failed_cycles, 0, "{need:?} had typed failures");
    }

    // Mid-week checkpoint: clean, restored and continued equally.
    let receipt = &report.restore_receipt;
    assert!(receipt.all_ok(), "restore receipt: {receipt:?}");
    assert!(
        receipt.checkpoint_day >= 4 && receipt.checkpoint_day < 7,
        "mid-week checkpoint"
    );
    assert!(receipt.encoded_bytes > 0);
    assert!(receipt.pre_restore_projection_equals_baseline);
    assert!(receipt.restored_projection_equals_baseline);
    assert!(receipt.final_projection_equals_main);
    assert!(receipt.final_world_equals_main);
    assert!(receipt.final_context_equals_main);
    assert!(receipt.final_replay_hash_equals_main);
    assert!(receipt.expense_ledger_entries_equal);
    assert!(receipt.post_restore_work_income > 0, "work after restore");
    assert!(
        receipt.post_restore_new_day_expense_entries > 0,
        "new-day expenses after restore"
    );

    // Equal-seed repeat with restore at the same tick equals the main week.
    assert_eq!(report.restored.projection, report.main.projection);
    assert_eq!(report.restored.replay_hash, report.main.replay_hash);

    // Negative controls: disabled career fails the budget gate, and the
    // focused zero-cash/aggressive-rent case proves the typed limit and no
    // duplicate charge.
    assert!(report.control.expected_failure_present());
    assert_eq!(report.control.work_income_transactions, 0);
    assert!(report.control.debt_increases > 0);
    assert!(report.budget_negative.ok);
    assert_eq!(report.budget_negative.rejected_charges, 2);
    assert_eq!(report.budget_negative.debt_limit_rejections, 2);
    assert!(!report.budget_negative.second_call_added_transaction);

    // Restored continuation must be clean and metric-identical, not merely
    // equal at the final projection.
    assert!(
        report.restored.passes(),
        "restored run gate: {:?}",
        report.restored.gate_failures()
    );
    assert_eq!(report.restored.budget, report.main.budget);
    assert_eq!(report.restored.invariants, report.main.invariants);
    assert_eq!(report.restored.orphans, report.main.orphans);
    assert_eq!(report.restored.stuck, report.main.stuck);
    assert_eq!(report.restored.queue_peak, report.main.queue_peak);
    assert_eq!(report.restored.setup_audit, report.main.setup_audit);
    assert_eq!(report.restored.provenance, report.main.provenance);
    assert_eq!(report.restored.needs, report.main.needs);
    assert_eq!(report.restored.actions, report.main.actions);
    assert_eq!(
        report.restored.recovered_after_interruption,
        report.main.recovered_after_interruption
    );
    assert_eq!(
        report.restored.macro_reservation_checkpoints,
        report.main.macro_reservation_checkpoints
    );

    // Interruption/recovery and per-checkpoint macro leases are explicit.
    assert!(
        report.main.actions.interrupted + report.main.actions.preempted > 0,
        "interruption/preemption not observed: {:?}",
        report.main.actions
    );
    assert!(
        report.main.recovered_after_interruption > 0,
        "interrupted need was not recovered"
    );
    assert_eq!(
        report.main.macro_reservation_checkpoints, 0,
        "macro lease held at a checkpoint"
    );

    // Naturalness: the actual night share is reported and gated at the
    // documented 0.3 bound (the pre-existing routine is idle-heavy; 0.5 is a
    // TASK-145 tuning target, not claimed by M2).
    assert!(
        report.main.naturalness.sleep_night_share >= 0.3,
        "sleep night share {}",
        report.main.naturalness.sleep_night_share
    );
    println!(
        "M2 heavy: final_balance={} final_debt={} work_inside={} work_outside={} sleep_night_share={:.3} interruptions={} recoveries={} macro_checkpoints={} elapsed={:?}",
        report.main.budget.final_balance,
        report.main.budget.final_debt,
        report.main.work.completed_inside_window,
        report.main.work.completed_outside_window,
        report.main.naturalness.sleep_night_share,
        report.main.actions.interrupted + report.main.actions.preempted,
        report.main.recovered_after_interruption,
        report.main.macro_reservation_checkpoints,
        report.elapsed
    );

    // Per-day work-window evidence comes from schedule annotations.
    assert_eq!(
        report
            .main
            .per_day
            .iter()
            .map(|day| day.work_blocks_completed_inside)
            .sum::<u32>(),
        7
    );
    assert_eq!(
        report
            .main
            .per_day
            .iter()
            .map(|day| day.work_blocks_completed_outside)
            .sum::<u32>(),
        0
    );

    // Catalog assignment follows the existing SimId modulo rule; the balance
    // formula uses that career's wage (observed Service/120 for SimId 1).
    let sim_id = report
        .main
        .projection
        .world
        .sims
        .first()
        .expect("controlled sim")
        .id;
    let career = report.main.projection.context.work_assignments[&sim_id];
    let catalog = career_catalog();
    assert_eq!(career, catalog[(sim_id.0 as usize) % catalog.len()].id);
    assert_eq!(wage, catalog[(sim_id.0 as usize) % catalog.len()].wage.0);

    // The second run is the equal-seed repeat with the same mid-week restore;
    // its per-day table must match the main table.
    assert_eq!(report.restored.per_day, report.main.per_day);
    assert_eq!(report.restored.naturalness, report.main.naturalness);
}

fn career_catalog_wage(run: &replatform_app::m2_week::M2WeekRun) -> u64 {
    let sim_id = run
        .projection
        .world
        .sims
        .first()
        .expect("controlled sim")
        .id;
    let career = run.projection.context.work_assignments[&sim_id];
    career_definition(career).expect("assigned career").wage.0
}

#[test]
fn corrupt_checkpoint_is_rejected_without_touching_the_main_run() {
    let manifest = M2WeekManifest {
        ticks: 2 * TICKS_PER_DAY,
        restore_day: 1,
        ..M2WeekManifest::default()
    };
    let main = run_m2_week(&manifest).expect("two-day setup should run");
    let checkpoint = main
        .checkpoint
        .expect("mid-week checkpoint should be captured");
    let mut corrupted = checkpoint.encoded.clone();
    let last = corrupted
        .len()
        .checked_sub(1)
        .expect("encoded checkpoint is non-empty");
    corrupted[last] ^= 0xFF;

    let restored = run_m2_week_with_restore(
        &manifest,
        &replatform_app::m2_week::M2Checkpoint {
            tick: checkpoint.tick,
            day: checkpoint.day,
            projection: checkpoint.projection.clone(),
            encoded: corrupted,
        },
    );
    let error = restored.expect_err("corrupted checkpoint must be rejected");
    assert!(
        matches!(error, M2Error::Restore(_)),
        "corrupted checkpoint must return a typed restore error, got {error:?}"
    );
    // The main run is independent and still valid; the restore attempt failed
    // before replacing anything in a fresh session.
    assert!(main.projection.world.sims.len() == 1);
    assert_eq!(main.budget.work_income_transactions, 2);
}
