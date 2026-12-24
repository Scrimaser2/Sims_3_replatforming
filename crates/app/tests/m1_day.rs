//! TASK-125 M1 milestone integration evidence.
//!
//! Full playable day through the shared `GameSession` (the same runtime the
//! GUI uses), equal-seed determinism, negative controls that must fail the
//! gate instead of passing silently, and the player queue/cancel boundary.

use replatform_app::m1_day::{
    build_m1_session, run_m1_day, run_m1_day_with_controls, M1DayControls, M1DayManifest,
};
use replatform_app::session::{PlayerCommand, SemanticProjection};
use replatform_presentation::IntentOutcome;
use replatform_simulation::{ActionKind, SimId, Tick};

fn short_manifest(ticks: u64) -> M1DayManifest {
    M1DayManifest {
        ticks,
        checkpoint_interval_ticks: ticks / 4,
        ..M1DayManifest::default()
    }
}

#[test]
fn full_day_accepts_with_per_need_cycles_clean_invariants_and_provenance() {
    let report = run_m1_day(M1DayManifest::default()).expect("M1 day should build and run");

    assert_eq!(report.ticks, replatform_simulation::TICKS_PER_DAY);
    // The absolute final tick includes the starter epoch; the simulated
    // day length is the sample count.
    assert!(report.final_tick.0 >= report.ticks);
    assert!(
        report.passes(),
        "gate failures: {:?}",
        report.gate_failures()
    );
    assert!(report.gate_failures().is_empty());

    // Every need has at least one successful cycle and no typed failures.
    for need in replatform_simulation::NeedKind::ALL {
        let metric = report.needs.get(&need).expect("need metric");
        assert!(
            metric.successful_cycles > 0,
            "need {need:?} has no successful cycle"
        );
        assert_eq!(metric.failed_cycles, 0, "need {need:?} had typed failures");
        assert!(!metric.receipts.is_empty(), "need {need:?} has no receipt");
        let receipt = metric.receipts[0];
        assert!(
            receipt.recovered_tick.0 > receipt.low_tick.0,
            "need {need:?} cycle recovered after the low crossing"
        );
        assert!(
            receipt.recovered_tick.0 - receipt.service_tick.0
                <= report.manifest.recovery_bound_ticks,
            "need {need:?} cycle exceeded the recovery bound"
        );
    }

    // Time-weighted metrics are measured, not constants.
    for need in replatform_simulation::NeedKind::ALL {
        let metric = report.needs.get(&need).expect("need metric");
        assert!(
            metric.time_weighted_average > metric.min,
            "{need:?} average differs from min"
        );
    }

    // Interruption + recovery observed via preemption.
    assert!(
        report.actions.interrupted + report.actions.preempted > 0,
        "no interruption observed"
    );
    assert!(
        report.recovered_after_interruption > 0,
        "interrupted need was not recovered"
    );

    // Clean runtime state at checkpoints and at the end.
    assert_eq!(
        report.invariants.violations, 0,
        "{:?}",
        report.invariants.labels
    );
    assert!(report.invariants.checkpoints > 0, "checkpoints were taken");
    assert_eq!(report.orphans.total(), 0, "{:?}", report.orphans);
    assert_eq!(report.stuck.unresolved, 0);
    assert!(report.queue_peak <= report.manifest.max_queue_peak);

    // Setup audit clean and complete.
    assert!(report.setup_audit.is_clean());
    assert!(report.setup_audit.facts.len() >= 10);
    assert_eq!(report.setup_audit.schema_version, 1);

    // Provenance: every entry has an owner and the log is not dropped.
    assert!(!report.provenance.is_empty());
    assert_eq!(report.provenance.dropped, 0);
    assert!(report
        .provenance
        .events
        .iter()
        .all(|event| !event.owner.is_empty()));

    // Allocation is exhaustive over every observed Sim-tick.
    let counted: u64 = report.allocation.values().sum();
    assert_eq!(counted, report.sampler_sim_samples);
    assert_eq!(report.sampler_samples, report.ticks);

    // GUI automated evidence (manual stays Blocked on this host).
    assert!(report.gui.automated_projection_passed);
    assert_eq!(
        report.gui.manual_disposition,
        replatform_app::m1_day::GuiDisposition::Blocked
    );

    // Phase variation is pinned with the day's manifest.
    assert!(report.phase_variation_observed());
}

#[test]
fn equal_seed_repeat_yields_equal_projection_and_metrics() {
    let first = run_m1_day(M1DayManifest::default()).expect("first day");
    let second = run_m1_day(M1DayManifest::default()).expect("second day");

    assert_eq!(first.projection, second.projection);
    assert_eq!(first.replay_hash, second.replay_hash);
    assert_eq!(first.allocation, second.allocation);
    assert_eq!(first.actions, second.actions);
    for need in replatform_simulation::NeedKind::ALL {
        assert_eq!(
            first.needs.get(&need),
            second.needs.get(&need),
            "need {need:?}"
        );
    }
    assert_eq!(
        first.daily_decision_counters,
        second.daily_decision_counters
    );
}

#[test]
fn negative_control_without_affordances_fails_the_gate() {
    let report = run_m1_day_with_controls(
        short_manifest(120_000),
        M1DayControls {
            strip_affordances: true,
            disable_autonomy: false,
        },
    )
    .expect("control run should complete");

    assert!(!report.passes(), "control must not pass silently");
    assert!(
        report.gate_failures().iter().any(|failure| matches!(
            failure,
            replatform_app::m1_day::M1GateFailure::MissingNeedCycle(_)
        )),
        "control should fail on missing need cycles, got: {:?}",
        report.gate_failures()
    );
    // No corruption: the control only withholds affordances, it must not
    // violate canonical invariants or leak orphans.
    assert_eq!(
        report.invariants.violations, 0,
        "{:?}",
        report.invariants.labels
    );
    assert_eq!(report.orphans.total(), 0);
    assert_eq!(report.stuck.unresolved, 0);
}

#[test]
fn negative_control_without_autonomy_fails_the_gate() {
    let report = run_m1_day_with_controls(
        short_manifest(120_000),
        M1DayControls {
            strip_affordances: false,
            disable_autonomy: true,
        },
    )
    .expect("control run should complete");

    assert!(!report.passes(), "control must not pass silently");
    assert!(
        report.gate_failures().iter().any(|failure| matches!(
            failure,
            replatform_app::m1_day::M1GateFailure::MissingNeedCycle(_)
        )),
        "control should fail on missing need cycles, got: {:?}",
        report.gate_failures()
    );
    assert_eq!(report.invariants.violations, 0);
    assert_eq!(report.orphans.total(), 0);
    assert_eq!(report.stuck.unresolved, 0);
}

#[test]
fn player_queue_and_cancel_are_validated_before_mutation() {
    let mut session = build_m1_session(&M1DayManifest::default()).expect("M1 session");
    let sim = session.controlled_sim().expect("controlled Sim");
    assert!(matches!(sim, SimId(1)));

    // Queue a valid Eat: the object-backed action is accepted and visible.
    let before = SemanticProjection::capture(&session);
    let outcome = session.apply_command(PlayerCommand::QueueAction {
        sim,
        kind: ActionKind::Eat,
    });
    assert!(
        matches!(outcome, IntentOutcome::QueueApplied(_)),
        "valid queue should apply, got {outcome:?}"
    );
    assert_ne!(SemanticProjection::capture(&session), before);

    // Cancel it: the queued action is removed. (The action-id counter is not
    // rolled back by design, so the restore is asserted semantically.)
    let cancelled = session.apply_command(PlayerCommand::CancelFrontQueued { sim });
    assert!(
        matches!(cancelled, IntentOutcome::CancelApplied(_)),
        "valid cancel should apply, got {cancelled:?}"
    );
    assert!(session.state().world.sims[0].actions.is_empty());

    // Rejected commands never mutate the session (boundary validation first):
    // the projection from the post-cancel state stays byte-identical.
    let baseline = SemanticProjection::capture(&session);
    let rejected_queue = session.apply_command(PlayerCommand::QueueAction {
        sim: SimId(999_999),
        kind: ActionKind::Eat,
    });
    assert!(matches!(rejected_queue, IntentOutcome::QueueRejected(_)));
    assert_eq!(SemanticProjection::capture(&session), baseline);

    let rejected_cancel = session.apply_command(PlayerCommand::CancelFrontQueued {
        sim: SimId(999_999),
    });
    assert!(matches!(rejected_cancel, IntentOutcome::CancelRejected(_)));
    assert_eq!(SemanticProjection::capture(&session), baseline);

    // Rejected commands never mutate the session (boundary validation first).
    let baseline = SemanticProjection::capture(&session);
    let rejected_queue = session.apply_command(PlayerCommand::QueueAction {
        sim: SimId(999_999),
        kind: ActionKind::Eat,
    });
    assert!(matches!(rejected_queue, IntentOutcome::QueueRejected(_)));
    assert_eq!(SemanticProjection::capture(&session), baseline);

    let rejected_cancel = session.apply_command(PlayerCommand::CancelFrontQueued {
        sim: SimId(999_999),
    });
    assert!(matches!(rejected_cancel, IntentOutcome::CancelRejected(_)));
    assert_eq!(SemanticProjection::capture(&session), baseline);

    // The day still runs without player interference: advance and the sim
    // keeps acting autonomously.
    let start_tick = session.state().world.time.tick;
    for _ in 0..2 {
        session.advance_ticks(1_000).expect("advance");
    }
    let frame = session.frame();
    assert_eq!(frame.snapshot.tick, Tick(start_tick.0 + 2_000));
}
