//! TASK-125 M1 unit evidence: manifest validation, metric derivation/sensitivity,
//! and setup-audit mutation. Full-day evidence lives in `tests/m1_day.rs`.
//!
//! Test scaffolding reassigns a few manifest fields on a `Default` value to
//! build invalid manifests; the lint is allowed here for brevity.

#![allow(clippy::field_reassign_with_default)]

use crate::m1_day::{
    audit_setup, build_m1_session, run_m1_day_with_controls, CycleFailureKind, DaySampler,
    ForbiddenSetupFact, M1DayControls, M1DayManifest, M1ManifestError, M1Phase, NeedLowThresholds,
    NeedMetric,
};
use replatform_simulation::{
    Action, ActionId, ActionKind, ActionQueue, CellId, GameTime, Household, HouseholdId, Motive,
    Needs, ObjectId, RelationshipKey, RelationshipState, Sim, SimId, Tick, WorldObject,
    WorldObjectKind, WorldState, AFFORDANCE_FRIDGE_SNACK,
};

fn sensitivity_manifest() -> M1DayManifest {
    M1DayManifest {
        comfortable_threshold: 0.6,
        low_thresholds: NeedLowThresholds {
            hunger: 0.4,
            ..Default::default()
        },
        recovery_bound_ticks: 50,
        ..M1DayManifest::default()
    }
}

fn fridge_objects() -> Vec<WorldObject> {
    vec![WorldObject {
        id: ObjectId(10100),
        kind: WorldObjectKind::Fridge,
    }]
}

fn snack() -> Action {
    Action::new_targeted(
        ActionId(1),
        ActionKind::Interact(AFFORDANCE_FRIDGE_SNACK),
        ObjectId(10100),
        5,
    )
}

fn world(tick: u64, hunger: f32, front: Option<Action>) -> WorldState {
    let time = GameTime::new(Tick(tick));
    let mut needs = Needs::full_at(time);
    needs.hunger = Motive::new(hunger, 0.0, time);
    let mut actions = ActionQueue::new();
    if let Some(action) = front {
        actions.push_front(action);
    }
    WorldState {
        time,
        sims: vec![Sim {
            id: SimId(1),
            household: HouseholdId(1),
            needs,
            actions,
            next_action_id: 2,
        }],
        households: vec![Household { id: HouseholdId(1) }],
        objects: fridge_objects(),
        layout: Default::default(),
        sim_positions: Default::default(),
        movements: Default::default(),
    }
}

fn metric(sampler: &DaySampler) -> NeedMetric {
    sampler.need_metric(replatform_simulation::NeedKind::Hunger)
}

#[test]
fn manifest_default_validates() {
    assert!(M1DayManifest::default().validate().is_ok());
}

#[test]
fn manifest_rejects_wrong_need_set() {
    let mut manifest = M1DayManifest::default();
    manifest.needs = vec![replatform_simulation::NeedKind::Hunger];
    assert!(matches!(
        manifest.validate(),
        Err(M1ManifestError::WrongNeedSet)
    ));
}

#[test]
fn manifest_rejects_zero_and_over_day_ticks() {
    let mut zero = M1DayManifest::default();
    zero.ticks = 0;
    assert!(matches!(
        zero.validate(),
        Err(M1ManifestError::WrongDayLength { .. })
    ));
    let mut over = M1DayManifest::default();
    over.ticks = replatform_simulation::TICKS_PER_DAY + 1;
    assert!(matches!(
        over.validate(),
        Err(M1ManifestError::WrongDayLength { .. })
    ));
}

#[test]
fn manifest_rejects_indivisible_checkpoint_interval() {
    let mut manifest = M1DayManifest::default();
    manifest.checkpoint_interval_ticks = 0;
    assert!(matches!(
        manifest.validate(),
        Err(M1ManifestError::InvalidCheckpointInterval { .. })
    ));
    let mut indivisible = M1DayManifest::default();
    indivisible.checkpoint_interval_ticks = 1_000_001; // does not divide the day
    assert!(matches!(
        indivisible.validate(),
        Err(M1ManifestError::InvalidCheckpointInterval { .. })
    ));
}

#[test]
fn manifest_rejects_comfortable_not_above_low() {
    let mut manifest = M1DayManifest::default();
    manifest.comfortable_threshold = 0.3; // below every Low threshold
    assert!(matches!(
        manifest.validate(),
        Err(M1ManifestError::ThresholdOutOfRange { .. })
    ));
}

#[test]
fn manifest_rejects_zero_bounds_and_invalid_autonomy() {
    let mut zero_peak = M1DayManifest::default();
    zero_peak.max_queue_peak = 0;
    assert!(matches!(
        zero_peak.validate(),
        Err(M1ManifestError::ZeroBound { .. })
    ));
    let mut bad_autonomy = M1DayManifest::default();
    bad_autonomy.autonomy.routine.night.fill(f32::NAN);
    assert!(matches!(
        bad_autonomy.validate(),
        Err(M1ManifestError::Autonomy(_))
    ));
}

#[test]
fn metrics_are_derived_with_attributed_successful_cycle() {
    let manifest = sensitivity_manifest();
    let mut sampler = DaySampler::new(&manifest);
    let mut tick = 0_u64;
    sampler.observe(&world(tick, 1.0, None));
    tick += 1;
    // Low crossing with a serving affordance queued.
    sampler.observe(&world(tick, 0.35, Some(snack())));
    tick += 1;
    for _ in 0..3 {
        sampler.observe(&world(tick, 0.40, Some(snack())));
        tick += 1;
    }
    // Recovered above comfortable after the served action.
    sampler.observe(&world(tick, 0.80, None));

    let result = sampler.finish();
    let hunger = metric(&sampler);
    assert_eq!(hunger.successful_cycles, 1);
    assert_eq!(hunger.failed_cycles, 0);
    let receipt = hunger.receipts.first().expect("receipt");
    assert_eq!(receipt.need, replatform_simulation::NeedKind::Hunger);
    assert_eq!(receipt.affordance, Some(AFFORDANCE_FRIDGE_SNACK));
    assert_eq!(receipt.object, Some(ObjectId(10100)));
    assert_eq!(receipt.low_tick, Tick(1));
    assert_eq!(receipt.recovered_tick, Tick(5));
    // Allocation is exhaustive over every Sim-tick.
    assert_eq!(result.allocation.values().sum::<u64>(), result.sim_samples);
    assert!(hunger.time_weighted_average > hunger.min);
}

#[test]
fn metrics_count_recovery_timeout_as_typed_failure() {
    let manifest = sensitivity_manifest();
    let mut sampler = DaySampler::new(&manifest);
    let mut tick = 0_u64;
    sampler.observe(&world(tick, 1.0, None));
    tick += 1;
    sampler.observe(&world(tick, 0.35, Some(snack())));
    tick += 1;
    // Served but not recovered past the bound; stay low, no re-arm.
    for _ in 0..200 {
        sampler.observe(&world(tick, 0.45, Some(snack())));
        tick += 1;
    }
    let hunger = metric(&sampler);
    assert_eq!(hunger.successful_cycles, 0);
    assert_eq!(hunger.failed_cycles, 1);
    assert_eq!(
        hunger
            .typed_failures
            .get(&CycleFailureKind::RecoveryTimeout),
        Some(&1)
    );
}

#[test]
fn recovery_without_a_serving_action_is_not_a_success() {
    let manifest = sensitivity_manifest();
    let mut sampler = DaySampler::new(&manifest);
    let mut tick = 0_u64;
    sampler.observe(&world(tick, 1.0, None));
    tick += 1;
    // Low but the front action serves Hygiene/Energy, not Hunger: no
    // attributable service, and the recovery happens with that same
    // non-hunger action still front, so it must not count as a cycle.
    sampler.observe(&world(
        tick,
        0.35,
        Some(Action::new(ActionId(2), ActionKind::Sleep, 5)),
    ));
    tick += 1;
    for _ in 0..3 {
        sampler.observe(&world(
            tick,
            0.40,
            Some(Action::new(ActionId(2), ActionKind::Sleep, 5)),
        ));
        tick += 1;
    }
    sampler.observe(&world(
        tick,
        0.80,
        Some(Action::new(ActionId(2), ActionKind::Sleep, 5)),
    ));
    let hunger = metric(&sampler);
    assert_eq!(
        hunger.successful_cycles, 0,
        "recovery without a hunger-serving action must not count"
    );
}

#[test]
fn metrics_respond_to_observation_change_sensitivity() {
    // Same shape, one tick of different data must change the derived value:
    // a served low crosses comfortable (1 cycle), an unserved one stays armed.
    let manifest = sensitivity_manifest();
    let mut served = DaySampler::new(&manifest);
    served.observe(&world(0, 1.0, None));
    served.observe(&world(1, 0.35, Some(snack())));
    served.observe(&world(2, 0.80, None));
    let served_metric = served.need_metric(replatform_simulation::NeedKind::Hunger);
    assert_eq!(served_metric.successful_cycles, 1);

    let mut unserved = DaySampler::new(&manifest);
    unserved.observe(&world(0, 1.0, None));
    unserved.observe(&world(1, 0.35, None));
    unserved.observe(&world(2, 0.80, None));
    let unserved_metric = unserved.need_metric(replatform_simulation::NeedKind::Hunger);
    assert_eq!(unserved_metric.successful_cycles, 0);
    assert_ne!(served_metric, unserved_metric);
}

#[test]
fn setup_audit_is_clean_and_mutates_on_forbidden_facts() {
    let mut session = build_m1_session(&M1DayManifest::default()).expect("M1 session");
    let clean = audit_setup(session.state());
    assert!(
        clean.is_clean(),
        "clean setup flagged: {:?}",
        clean.forbidden
    );

    // Inject a queued future action -> forbidden.
    session.state_mut().world.sims[0]
        .actions
        .push_back(Action::new(ActionId(50), ActionKind::Eat, 10));
    let queued = audit_setup(session.state());
    assert!(!queued.is_clean());
    assert!(queued
        .forbidden
        .contains(&ForbiddenSetupFact::QueuedActions(1)));

    // Inject an active movement -> forbidden.
    session.state_mut().world.sims[0].actions.clear();
    session.state_mut().world.movements.insert(
        SimId(1),
        replatform_simulation::MovementState {
            route: vec![CellId(0), CellId(1)],
            next_step: 0,
        },
    );
    let moving = audit_setup(session.state());
    assert!(moving
        .forbidden
        .contains(&ForbiddenSetupFact::ActiveMovements(1)));

    // Inject a relationship -> forbidden.
    session.state_mut().world.movements.clear();
    session.state_mut().context.relationships.insert(
        RelationshipKey(SimId(1), SimId(2)),
        RelationshipState {
            affinity: 0,
            trust: 0,
            respect: 0,
            tension: 0,
            interaction_count: 0,
            last_interaction: None,
        },
    );
    let related = audit_setup(session.state());
    assert!(related
        .forbidden
        .contains(&ForbiddenSetupFact::Relationships(1)));
}

#[test]
fn phase_labels_are_stable() {
    // Phase enum is the report key space; keep the labels deterministic.
    assert_eq!(M1Phase::Night.label(), "night");
    assert_eq!(M1Phase::Evening.label(), "evening");
}

#[test]
fn negative_control_short_manifest_runs_and_fails() {
    // Cheap control through the public runner: a short horizon with autonomy
    // disabled must fail the gate without panicking or corrupting state.
    let report = run_m1_day_with_controls(
        M1DayManifest {
            ticks: 20_000,
            checkpoint_interval_ticks: 5_000,
            ..M1DayManifest::default()
        },
        M1DayControls {
            strip_affordances: false,
            disable_autonomy: true,
        },
    )
    .expect("control completes");
    assert!(!report.passes());
    assert_eq!(report.invariants.violations, 0);
    assert_eq!(report.orphans.total(), 0);
}
