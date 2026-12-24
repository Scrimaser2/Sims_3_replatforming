use super::*;
use replatform_simulation::{
    Action, ActionId, ActionKind, ActionQueue, CellId, GameTime, Household, HouseholdId, LotId,
    Motive, Needs, ObjectId, Sim, SimLifecycle, SimulationSeed, Tick, WorkSchedule, WorkStatus,
    WorldObject, WorldObjectKind, TICKS_PER_SECOND,
};

fn sim_with(needs: Needs) -> Sim {
    Sim {
        id: SimId(1),
        household: HouseholdId(1),
        needs,
        actions: ActionQueue::new(),
        next_action_id: 1,
    }
}

fn world_at(tick: u64, needs: Needs, objects: Vec<WorldObject>) -> WorldState {
    WorldState {
        time: GameTime::new(Tick(tick)),
        sims: vec![sim_with(needs)],
        households: vec![Household { id: HouseholdId(1) }],
        objects,
        ..WorldState::default()
    }
}

fn object(id: u64, kind: WorldObjectKind) -> WorldObject {
    WorldObject {
        id: ObjectId(id),
        kind,
    }
}

fn need_at(value: f32, time: GameTime) -> Motive {
    Motive::new(value, 0.0, time)
}

fn neutral_manifest() -> AutonomyManifest {
    let mut manifest = AutonomyManifest::default();
    for row in [
        &mut manifest.routine.night,
        &mut manifest.routine.morning,
        &mut manifest.routine.day,
        &mut manifest.routine.evening,
    ] {
        row.fill(1.0);
    }
    manifest.stage = StageWeights {
        newborn: 1.0,
        adult: 1.0,
        elder: 1.0,
    };
    manifest.goal = GoalWeights {
        survival: 1.0,
        work: 1.0,
        relationships: 1.0,
        family: 1.0,
    };
    manifest.trait_influence = 0.0;
    manifest.work_window_weight = 1.0;
    manifest.path_cost_per_cell = 0.0;
    manifest
}

fn candidate(selection: &UtilitySelection, need: NeedKind) -> &NeedUtility {
    selection
        .candidates
        .iter()
        .find(|candidate| candidate.need == need)
        .expect("candidate must be present")
}

#[test]
fn manifest_roundtrips_and_rejects_invalid_values() {
    let manifest = AutonomyManifest::default();
    manifest.validate().expect("default manifest is valid");
    let encoded = serde_json::to_string(&manifest).expect("manifest serializes");
    let decoded: AutonomyManifest = serde_json::from_str(&encoded).expect("manifest decodes");
    assert_eq!(decoded, manifest);

    let mut bad = manifest.clone();
    bad.schema_version = 99;
    assert_eq!(
        bad.validate(),
        Err(AutonomyManifestError::UnsupportedSchema { found: 99 })
    );

    let mut bad = manifest.clone();
    bad.routine.night[0] = f32::NAN;
    assert_eq!(
        bad.validate(),
        Err(AutonomyManifestError::NonFiniteWeight {
            field: "routine.night"
        })
    );

    let mut bad = manifest.clone();
    bad.critical_need_threshold = 1.5;
    assert_eq!(
        bad.validate(),
        Err(AutonomyManifestError::ThresholdOutOfRange {
            field: "critical_need_threshold"
        })
    );

    let mut bad = manifest;
    bad.stuck_ticks = 0;
    assert_eq!(
        bad.validate(),
        Err(AutonomyManifestError::ZeroBound {
            field: "stuck_ticks"
        })
    );
}

#[test]
fn equal_scores_tie_break_by_need_index_and_ignore_object_order() {
    let manifest = neutral_manifest();
    let context = SimulationContext::new(SimulationSeed(42));
    let time = GameTime::new(Tick(0));
    let needs = Needs {
        hunger: need_at(0.2, time),
        energy: need_at(0.2, time),
        ..Needs::default()
    };
    let world = world_at(
        0,
        needs,
        vec![
            object(2, WorldObjectKind::Bed),
            object(1, WorldObjectKind::Fridge),
        ],
    );

    let selection = arbitrate_needs(&world, &world.sims[0], &context, &manifest);

    assert_eq!(
        selection.selected.map(|selected| selected.need),
        Some(NeedKind::Hunger)
    );
    let scores = selection
        .candidates
        .iter()
        .map(|candidate| candidate.score)
        .collect::<Vec<_>>();
    assert!(scores.windows(2).all(|pair| pair[0] >= pair[1]));
}

#[test]
fn routine_matrix_flips_contested_choice_by_phase() {
    // Realistic urgency gap, not equal values: Energy just crossed Low
    // (0.39) while Social is mid (0.60). At night Energy must win; in
    // the evening Social must win, proving the routine matrix observably
    // flips contested choice instead of only multiplying scores.
    let manifest = AutonomyManifest::default();
    let night_tick = 2 * 60 * 60 * TICKS_PER_SECOND;
    let evening_tick = 20 * 60 * 60 * TICKS_PER_SECOND;
    let needs = |value: f32, tick: u64| {
        let mut needs = Needs::full_at(GameTime::new(Tick(tick)));
        needs.energy = need_at(0.39, GameTime::new(Tick(tick)));
        needs.social = need_at(value, GameTime::new(Tick(tick)));
        needs
    };
    let night = world_at(
        night_tick,
        needs(0.59, night_tick),
        vec![
            object(1, WorldObjectKind::Bed),
            object(2, WorldObjectKind::Sofa),
        ],
    );
    let evening = world_at(
        evening_tick,
        needs(0.59, evening_tick),
        vec![
            object(1, WorldObjectKind::Bed),
            object(2, WorldObjectKind::Sofa),
        ],
    );
    let context = SimulationContext::new(SimulationSeed(1));
    let night_selection = arbitrate_needs(&night, &night.sims[0], &context, &manifest);
    let evening_selection = arbitrate_needs(&evening, &evening.sims[0], &context, &manifest);
    assert_eq!(
        night_selection.selected.map(|selected| selected.need),
        Some(NeedKind::Energy)
    );
    assert_eq!(
        evening_selection.selected.map(|selected| selected.need),
        Some(NeedKind::Social)
    );
}

#[test]
fn routine_phase_weights_change_competition_deterministically() {
    let manifest = AutonomyManifest::default();
    let context = SimulationContext::new(SimulationSeed(42));
    let night_tick = 2 * 60 * 60 * TICKS_PER_SECOND;
    let mut needs = Needs::full_at(GameTime::new(Tick(night_tick)));
    needs.energy = need_at(0.3, GameTime::new(Tick(night_tick)));
    needs.fun = need_at(0.3, GameTime::new(Tick(night_tick)));
    let objects = vec![
        object(1, WorldObjectKind::Bed),
        object(2, WorldObjectKind::Sofa),
    ];

    let night = world_at(night_tick, needs, objects.clone());
    let night_selection = arbitrate_needs(&night, &night.sims[0], &context, &manifest);
    assert_eq!(
        night_selection.selected.map(|selected| selected.need),
        Some(NeedKind::Energy)
    );

    let day_tick = 12 * 60 * 60 * TICKS_PER_SECOND;
    let mut day_needs = Needs::full_at(GameTime::new(Tick(day_tick)));
    day_needs.energy = need_at(0.3, GameTime::new(Tick(day_tick)));
    day_needs.fun = need_at(0.3, GameTime::new(Tick(day_tick)));
    let day = world_at(day_tick, day_needs, objects);
    let day_selection = arbitrate_needs(&day, &day.sims[0], &context, &manifest);
    assert!(
        candidate(&night_selection, NeedKind::Energy).score
            > candidate(&day_selection, NeedKind::Fun).score,
        "night Energy must outrank daytime Fun at equal urgency"
    );

    let morning_tick = 7 * 60 * 60 * TICKS_PER_SECOND;
    let evening_tick = 20 * 60 * 60 * TICKS_PER_SECOND;
    let mut morning_needs = Needs::full_at(GameTime::new(Tick(morning_tick)));
    morning_needs.fun = need_at(0.3, GameTime::new(Tick(morning_tick)));
    let mut evening_needs = Needs::full_at(GameTime::new(Tick(evening_tick)));
    evening_needs.fun = need_at(0.3, GameTime::new(Tick(evening_tick)));
    let morning = world_at(morning_tick, morning_needs, Vec::new());
    let evening = world_at(evening_tick, evening_needs, Vec::new());
    let morning_selection = arbitrate_needs(&morning, &morning.sims[0], &context, &manifest);
    let evening_selection = arbitrate_needs(&evening, &evening.sims[0], &context, &manifest);
    assert!(
        candidate(&morning_selection, NeedKind::Fun).routine_weight
            < candidate(&evening_selection, NeedKind::Fun).routine_weight
    );
}

#[test]
fn stage_trait_and_work_window_weights_are_applied() {
    let context = SimulationContext::new(SimulationSeed(42));
    let time = GameTime::new(Tick(0));
    let needs = Needs {
        hunger: need_at(0.2, time),
        ..Needs::default()
    };
    let world = world_at(0, needs, vec![object(1, WorldObjectKind::Fridge)]);

    let manifest = neutral_manifest();
    let adult = arbitrate_needs(&world, &world.sims[0], &context, &manifest);
    assert_eq!(candidate(&adult, NeedKind::Hunger).stage_weight, 1.0);

    let mut elder_context = SimulationContext::new(SimulationSeed(42));
    elder_context.lifecycle.policy.newborn_ticks = 0;
    elder_context.lifecycle.policy.elder_ticks = 0;
    elder_context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: replatform_simulation::LifeStage::Elder,
            death_tick: None,
            death_cause: None,
        },
    );
    let mut elder_manifest = manifest.clone();
    elder_manifest.stage.elder = 2.0;
    let elder = arbitrate_needs(&world, &world.sims[0], &elder_context, &elder_manifest);
    assert_eq!(candidate(&elder, NeedKind::Hunger).stage_weight, 2.0);

    let social_needs = Needs {
        social: need_at(0.3, time),
        ..Needs::default()
    };
    let social_world = world_at(0, social_needs, vec![object(1, WorldObjectKind::Sofa)]);
    let mut trait_context = SimulationContext::new(SimulationSeed(42));
    trait_context.sim_lots.insert(SimId(1), LotId(1));
    trait_context.traits.insert(
        SimId(1),
        replatform_simulation::Traits::new(0, 0, 100, 0, 0),
    );
    let mut trait_manifest = neutral_manifest();
    trait_manifest.trait_influence = 0.5;
    let sociable = arbitrate_needs(
        &social_world,
        &social_world.sims[0],
        &trait_context,
        &trait_manifest,
    );
    assert!(candidate(&sociable, NeedKind::Social).trait_weight > 1.0);

    let mut work_context = SimulationContext::new(SimulationSeed(42));
    work_context.work_schedules.insert(
        replatform_simulation::ScheduleId(1),
        WorkSchedule {
            id: replatform_simulation::ScheduleId(1),
            sim_id: SimId(1),
            career_id: replatform_simulation::CareerId(1),
            work_unit_id: replatform_simulation::WorkUnitId(1),
            start_tick: Tick(0),
            completion_tick: Tick(1_000),
            status: WorkStatus::Running,
        },
    );
    let mut work_manifest = neutral_manifest();
    work_manifest.work_window_weight = 2.0;
    let working = arbitrate_needs(&world, &world.sims[0], &work_context, &work_manifest);
    assert_eq!(
        candidate(&working, NeedKind::Hunger).work_window_weight,
        2.0
    );
}

#[test]
fn path_cost_lowers_the_score_for_a_distant_object() {
    let context = SimulationContext::new(SimulationSeed(42));
    let time = GameTime::new(Tick(0));
    let needs = Needs {
        bladder: need_at(0.3, time),
        ..Needs::default()
    };
    let mut world = world_at(0, needs, vec![object(1, WorldObjectKind::Toilet)]);
    world.sim_positions.insert(SimId(1), CellId(1));
    world.layout.object_cells.insert(ObjectId(1), CellId(1));
    let mut manifest = neutral_manifest();
    manifest.path_cost_per_cell = 0.5;

    let near = arbitrate_needs(&world, &world.sims[0], &context, &manifest);
    world.layout.object_cells.insert(ObjectId(1), CellId(10));
    let far = arbitrate_needs(&world, &world.sims[0], &context, &manifest);

    assert!(candidate(&near, NeedKind::Bladder).score > candidate(&far, NeedKind::Bladder).score);
    assert_eq!(candidate(&far, NeedKind::Bladder).path_cost, 4.5);
}

#[test]
fn occupied_affordance_is_unavailable_and_never_selected() {
    let context = SimulationContext::new(SimulationSeed(42));
    let time = GameTime::new(Tick(0));
    let needs = Needs {
        bladder: need_at(0.3, time),
        ..Needs::default()
    };
    let mut world = world_at(0, needs, vec![object(1, WorldObjectKind::Toilet)]);
    let mut busy = Action::new_targeted(
        ActionId(1),
        ActionKind::Interact(replatform_simulation::AFFORDANCE_TOILET_USE),
        ObjectId(1),
        5,
    );
    busy.status = replatform_simulation::ActionStatus::Running;
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        needs: Needs::default(),
        actions: ActionQueue::from([busy]),
        next_action_id: 2,
    });

    let selection = arbitrate_needs(
        &world,
        &world.sims[0],
        &context,
        &AutonomyManifest::default(),
    );

    assert_eq!(selection.candidates.len(), 1);
    assert!(!selection.candidates[0].availability);
    assert!(selection.selected.is_none());
    assert!(crate::planning::plan_for_selection(&selection).is_none());
}

#[test]
fn candidates_are_bounded_to_the_six_m1_needs() {
    let context = SimulationContext::new(SimulationSeed(42));
    let time = GameTime::new(Tick(0));
    let mut needs = Needs::default();
    for kind in NeedKind::ALL {
        *needs.get_mut(kind) = need_at(0.2, time);
    }
    let world = world_at(0, needs, Vec::new());

    let selection = arbitrate_needs(
        &world,
        &world.sims[0],
        &context,
        &AutonomyManifest::default(),
    );

    assert_eq!(selection.candidates.len(), MAX_UTILITY_CANDIDATES);
    assert!(selection.selected.is_none(), "no affordance is available");
}

#[test]
fn critical_need_is_the_lowest_value_with_stable_tie_break() {
    let time = GameTime::new(Tick(0));
    let needs = Needs {
        hunger: need_at(0.05, time),
        bladder: need_at(0.02, time),
        hygiene: need_at(0.02, time),
        ..Needs::default()
    };
    let sim = sim_with(needs);

    // Equal values tie-break by canonical NeedKind order (Hygiene < Bladder).
    assert_eq!(
        critical_need(&sim, time, &AutonomyManifest::default()),
        Some(NeedKind::Hygiene)
    );

    let mut lower = sim.clone();
    lower.needs.bladder = need_at(0.01, time);
    assert_eq!(
        critical_need(&lower, time, &AutonomyManifest::default()),
        Some(NeedKind::Bladder)
    );
}

#[test]
fn critical_need_preempts_a_non_serving_action_but_not_the_serving_one() {
    let context = SimulationContext::new(SimulationSeed(42));
    let time = GameTime::new(Tick(0));
    let needs = Needs {
        bladder: need_at(0.05, time),
        ..Needs::default()
    };
    let mut world = world_at(0, needs, vec![object(1, WorldObjectKind::Toilet)]);
    let mut running = Action::new(ActionId(7), ActionKind::Sleep, 10);
    running.status = replatform_simulation::ActionStatus::Running;
    world.sims[0].actions.push_back(running);
    // Keep the stuck bound out of the way so this test isolates preemption.
    let manifest = AutonomyManifest {
        stuck_ticks: 1_000_000,
        ..AutonomyManifest::default()
    };
    let mut memory = ActionMemory::default();

    let preempted = Planner
        .choose_daily_decision_with_runtime(&world, SimId(1), &context, &manifest, &mut memory)
        .expect("decision");
    assert!(matches!(
        preempted.decision,
        DailyDecision::Preempt {
            need: NeedKind::Bladder,
            ..
        }
    ));
    assert_eq!(memory.interrupt_attempts, 1);

    // Cooldown blocks a second preemption on the next tick.
    world.time = GameTime::new(Tick(1));
    let cooldown = Planner
        .choose_daily_decision_with_runtime(&world, SimId(1), &context, &manifest, &mut memory)
        .expect("decision");
    assert!(matches!(
        cooldown.decision,
        DailyDecision::ContinueCurrent { .. }
    ));

    // After the cooldown the bounded second attempt is allowed...
    world.time = GameTime::new(Tick(manifest.interrupt_cooldown_ticks));
    let retried = Planner
        .choose_daily_decision_with_runtime(&world, SimId(1), &context, &manifest, &mut memory)
        .expect("decision");
    assert!(matches!(retried.decision, DailyDecision::Preempt { .. }));
    assert_eq!(memory.interrupt_attempts, 2);

    // ...and the retry limit then stops the cycle.
    world.time = GameTime::new(Tick(manifest.interrupt_cooldown_ticks * 2));
    let bounded = Planner
        .choose_daily_decision_with_runtime(&world, SimId(1), &context, &manifest, &mut memory)
        .expect("decision");
    assert!(matches!(
        bounded.decision,
        DailyDecision::ContinueCurrent { .. }
    ));

    // A serving action is never preempted for the need it serves.
    let mut serving_world = world_at(
        0,
        Needs {
            bladder: need_at(0.05, time),
            ..Needs::default()
        },
        vec![object(1, WorldObjectKind::Toilet)],
    );
    let mut serving = Action::new_targeted(
        ActionId(9),
        ActionKind::Interact(replatform_simulation::AFFORDANCE_TOILET_USE),
        ObjectId(1),
        5,
    );
    serving.status = replatform_simulation::ActionStatus::Running;
    serving_world.sims[0].actions.push_back(serving);
    let mut serving_memory = ActionMemory::default();
    let decision = Planner
        .choose_daily_decision_with_runtime(
            &serving_world,
            SimId(1),
            &context,
            &manifest,
            &mut serving_memory,
        )
        .expect("decision");
    assert!(matches!(
        decision.decision,
        DailyDecision::ContinueCurrent { .. }
    ));
}

#[test]
fn stuck_action_interrupts_once_then_abandons_after_the_retry_limit() {
    let context = SimulationContext::new(SimulationSeed(42));
    let world = world_at(0, Needs::default(), Vec::new());
    let mut world = world;
    let mut running = Action::new(ActionId(5), ActionKind::Sleep, 10);
    running.status = replatform_simulation::ActionStatus::Running;
    world.sims[0].actions.push_back(running);
    let manifest = AutonomyManifest::default();
    let mut memory = ActionMemory::default();

    let first = Planner
        .choose_daily_decision_with_runtime(&world, SimId(1), &context, &manifest, &mut memory)
        .expect("decision");
    assert!(matches!(
        first.decision,
        DailyDecision::ContinueCurrent { .. }
    ));

    world.time = GameTime::new(Tick(manifest.stuck_ticks));
    let interrupt = Planner
        .choose_daily_decision_with_runtime(&world, SimId(1), &context, &manifest, &mut memory)
        .expect("decision");
    assert!(matches!(
        interrupt.decision,
        DailyDecision::InterruptStuck {
            action: ActionId(5),
            ..
        }
    ));
    assert_eq!(memory.interrupt_attempts, 1);

    // The app interrupts the front action; the next decision recovers it.
    world.sims[0].actions.front_mut().unwrap().status =
        replatform_simulation::ActionStatus::Interrupted;
    let recover = Planner
        .choose_daily_decision_with_runtime(&world, SimId(1), &context, &manifest, &mut memory)
        .expect("decision");
    assert!(matches!(
        recover.decision,
        DailyDecision::RecoverInterrupted { .. }
    ));

    // Recovered and running again without progress: the stuck retry is spent.
    world.sims[0].actions.front_mut().unwrap().status =
        replatform_simulation::ActionStatus::Running;
    world.time = GameTime::new(Tick(manifest.stuck_ticks + 1));
    let abandon = Planner
        .choose_daily_decision_with_runtime(&world, SimId(1), &context, &manifest, &mut memory)
        .expect("decision");
    assert!(matches!(
        abandon.decision,
        DailyDecision::AbandonStuck {
            action: ActionId(5),
            ..
        }
    ));
}

#[test]
fn interrupt_recovery_is_bounded_by_the_retry_limit() {
    let context = SimulationContext::new(SimulationSeed(42));
    let mut world = world_at(0, Needs::default(), Vec::new());
    let mut interrupted = Action::new(ActionId(3), ActionKind::Eat, 5);
    interrupted.status = replatform_simulation::ActionStatus::Interrupted;
    world.sims[0].actions.push_back(interrupted);
    let manifest = AutonomyManifest::default();
    let mut memory = ActionMemory::default();

    let recover = Planner
        .choose_daily_decision_with_runtime(&world, SimId(1), &context, &manifest, &mut memory)
        .expect("decision");
    assert!(matches!(
        recover.decision,
        DailyDecision::RecoverInterrupted { .. }
    ));

    memory.interrupt_attempts = manifest.max_interrupt_retries;
    let abandon = Planner
        .choose_daily_decision_with_runtime(&world, SimId(1), &context, &manifest, &mut memory)
        .expect("decision");
    assert!(matches!(
        abandon.decision,
        DailyDecision::AbandonInterrupted {
            action: ActionId(3),
            ..
        }
    ));
}

#[test]
fn progress_resets_stuck_elapsed() {
    let mut memory = ActionMemory::default();
    let mut sim = sim_with(Needs::default());
    let mut action = Action::new(ActionId(1), ActionKind::Sleep, 10);
    action.status = replatform_simulation::ActionStatus::Running;
    sim.actions.push_back(action);
    memory.observe(&sim, Tick(0));
    assert_eq!(memory.stuck_elapsed(Tick(10)), 10);

    sim.actions.front_mut().unwrap().remaining_ticks = 9;
    memory.observe(&sim, Tick(10));
    assert_eq!(memory.stuck_elapsed(Tick(10)), 0);
}
