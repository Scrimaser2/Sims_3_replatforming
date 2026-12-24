use super::*;
use replatform_simulation::{
    Action, ActionId, ActionKind, ActionQueue, ActionStatus, GameTime, Household, HouseholdId,
    LotId, Motive, Needs, ObjectId, Sim, SimulationSeed, Tick, WorldObject, WorldObjectKind,
};

fn world_at(tick: u64, hunger: f32, object: WorldObjectKind) -> WorldState {
    WorldState {
        time: GameTime::new(Tick(tick)),
        sims: vec![Sim {
            id: SimId(1),
            household: HouseholdId(1),
            needs: Needs {
                hunger: Motive::new(hunger, 0.0, GameTime::new(Tick(tick))),
                ..Needs::default()
            },
            actions: ActionQueue::new(),
            next_action_id: 1,
        }],
        households: vec![Household { id: HouseholdId(1) }],
        objects: vec![WorldObject {
            id: ObjectId(1),
            kind: object,
        }],
        ..WorldState::default()
    }
}

#[test]
fn choose_daily_plan_exposes_phase_without_changing_existing_hunger_plan() {
    let world = world_at(
        9 * 60 * 60 * replatform_simulation::TICKS_PER_SECOND,
        0.1,
        WorldObjectKind::Fridge,
    );
    let context = SimulationContext::new(SimulationSeed(42));

    let (phase, plan) = Planner
        .choose_daily_plan(&world, SimId(1), &context)
        .expect("fridge should produce the existing hunger plan");

    assert_eq!(phase, DailyPhase::Day);
    assert_eq!(plan.explanation.selected_goal, Some(Goal::SatisfyHunger));
    assert_eq!(plan.actions.len(), 3);
}

#[test]
fn active_action_blocks_a_second_daily_plan() {
    let mut world = world_at(0, 0.1, WorldObjectKind::Fridge);
    let mut action = Action::new(ActionId(7), ActionKind::Eat, 2);
    action.status = ActionStatus::Running;
    world.sims[0].actions.push_back(action);
    let context = SimulationContext::new(SimulationSeed(42));

    assert_eq!(
        Planner.choose_daily_decision(&world, SimId(1), &context),
        Some(DailyDecision::ContinueCurrent {
            phase: DailyPhase::Night
        })
    );
}

#[test]
fn different_current_lot_returns_a_deterministic_home_intent() {
    let world = world_at(0, 1.0, WorldObjectKind::Bed);
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.household_homes.insert(HouseholdId(1), LotId(7));
    context.sim_lots.insert(SimId(1), LotId(9));

    assert_eq!(
        Planner.choose_daily_decision(&world, SimId(1), &context),
        Some(DailyDecision::ReturnHome {
            phase: DailyPhase::Night,
            household: HouseholdId(1),
            from: LotId(9),
            target: LotId(7),
        })
    );
}

#[test]
fn sociability_and_expiring_joy_change_social_decision_threshold() {
    let mut world = world_at(0, 0.8, WorldObjectKind::Fridge);
    world.sims[0].needs.social.value = 0.605;
    let mut target = world.sims[0].clone();
    target.id = SimId(2);
    target.needs.social.value = 0.9;
    world.sims.push(target);
    world
        .sim_positions
        .insert(SimId(1), replatform_simulation::CellId(1));
    world
        .sim_positions
        .insert(SimId(2), replatform_simulation::CellId(2));

    let mut context = SimulationContext::new(SimulationSeed(42));
    context.sim_lots.insert(SimId(1), LotId(1));
    context.sim_lots.insert(SimId(2), LotId(1));
    assert_eq!(
        Planner
            .choose_daily_decision_with_diagnostic(&world, SimId(1), &context)
            .unwrap()
            .diagnostic
            .reason,
        DecisionReason::NoEligibleAction
    );

    context
        .traits
        .insert(SimId(1), replatform_simulation::Traits::new(0, 0, 80, 0, 0));
    let sociable = Planner
        .choose_daily_decision_with_diagnostic(&world, SimId(1), &context)
        .unwrap();
    assert_eq!(sociable.diagnostic.reason, DecisionReason::SocialNeed);

    context
        .traits
        .insert(SimId(1), replatform_simulation::Traits::default());
    context.emotions.insert(
        SimId(1),
        vec![replatform_simulation::EmotionState {
            kind: replatform_simulation::EmotionKind::Joy,
            intensity: 20,
            updated_at: Tick(0),
            expires_at: Some(Tick(2)),
        }],
    );
    let joyful = Planner
        .choose_daily_decision_with_diagnostic(&world, SimId(1), &context)
        .unwrap();
    assert_eq!(joyful.diagnostic.reason, DecisionReason::SocialNeed);
    assert_eq!(joyful.diagnostic.emotion_pressure, -20);

    world.time = GameTime::new(Tick(2));
    let expired = Planner
        .choose_daily_decision_with_diagnostic(&world, SimId(1), &context)
        .unwrap();
    assert_eq!(expired.diagnostic.reason, DecisionReason::NoEligibleAction);
    assert_eq!(expired.diagnostic.emotion_pressure, 0);
}

#[test]
fn temper_changes_hunger_priority_and_diagnostic_is_typed() {
    let world = world_at(0, 0.43, WorldObjectKind::Fridge);
    let mut context = SimulationContext::new(SimulationSeed(42));
    let baseline = Planner
        .choose_daily_decision_with_diagnostic(&world, SimId(1), &context)
        .unwrap();
    assert_eq!(baseline.diagnostic.reason, DecisionReason::NoEligibleAction);

    context
        .traits
        .insert(SimId(1), replatform_simulation::Traits::new(0, 0, 0, 0, 80));
    let urgent = Planner
        .choose_daily_decision_with_diagnostic(&world, SimId(1), &context)
        .unwrap();
    assert_eq!(urgent.diagnostic.reason, DecisionReason::HungerNeed);
    let DailyDecision::Action { plan, .. } = urgent.decision else {
        panic!("typed hunger reason must accompany an action plan");
    };
    assert_eq!(plan.actions.len(), MAX_PLAN_LENGTH);
}

#[test]
fn full_action_queue_returns_typed_bounded_idle_decision() {
    let mut world = world_at(0, 0.1, WorldObjectKind::Fridge);
    world.sims[0].actions = (1..=MAX_ACTION_QUEUE_LENGTH)
        .map(|id| {
            let mut action = Action::new(ActionId(id as u64), ActionKind::Eat, 1);
            action.status = ActionStatus::Failed;
            action
        })
        .collect();
    let context = SimulationContext::new(SimulationSeed(42));

    let result = Planner
        .choose_daily_decision_with_diagnostic(&world, SimId(1), &context)
        .unwrap();

    assert_eq!(result.diagnostic.reason, DecisionReason::ActionQueueFull);
    assert!(matches!(result.decision, DailyDecision::Idle { .. }));
}

#[test]
fn interrupted_front_action_returns_recovery_intent_in_diagnostic_mode() {
    let mut world = world_at(0, 0.1, WorldObjectKind::Fridge);
    let mut action = Action::new(ActionId(7), ActionKind::Eat, 2);
    action.status = ActionStatus::Interrupted;
    world.sims[0].actions.push_back(action);
    let context = SimulationContext::new(SimulationSeed(42));

    let result = Planner
        .choose_daily_decision_with_diagnostic(&world, SimId(1), &context)
        .unwrap();

    assert_eq!(
        result.diagnostic.reason,
        DecisionReason::RecoverInterruptedAction
    );
    assert!(matches!(
        result.decision,
        DailyDecision::RecoverInterrupted {
            phase: DailyPhase::Night
        }
    ));
}

#[test]
fn proposed_plan_cannot_overfill_a_partially_occupied_action_queue() {
    let mut world = world_at(0, 0.1, WorldObjectKind::Fridge);
    let mut existing = Action::new(ActionId(7), ActionKind::Eat, 2);
    existing.status = ActionStatus::Failed;
    world.sims[0].actions.push_back(existing);
    let context = SimulationContext::new(SimulationSeed(42));

    let result = Planner
        .choose_daily_decision_with_diagnostic(&world, SimId(1), &context)
        .unwrap();

    assert_eq!(result.diagnostic.reason, DecisionReason::ActionQueueFull);
    assert!(matches!(result.decision, DailyDecision::Idle { .. }));
    assert_eq!(world.sims[0].actions.len(), 1);
}

#[test]
fn missing_food_object_has_a_typed_candidate_and_decision_reason() {
    let world = world_at(0, 0.1, WorldObjectKind::Bed);
    let context = SimulationContext::new(SimulationSeed(42));

    let result = Planner
        .choose_daily_decision_with_diagnostic(&world, SimId(1), &context)
        .unwrap();

    assert_eq!(result.diagnostic.reason, DecisionReason::NoFoodObject);
    let DailyDecision::Action { plan, .. } = result.decision else {
        panic!("missing food is returned as an explained rejected candidate");
    };
    assert!(plan.actions.is_empty());
    assert!(plan
        .explanation
        .typed_rejection_reasons
        .contains(&CandidateRejectionReason::NoFoodObject));
    assert!(plan
        .explanation
        .rejection_reasons
        .contains(&"no_food_object"));
}

#[test]
fn legacy_daily_decision_recovers_interrupted_front_action() {
    // I-18: the non-diagnostic entrypoint used by the daily step must not
    // bypass Interrupted recovery behind no new plans or another decision.
    let mut world = world_at(0, 0.1, WorldObjectKind::Fridge);
    let mut action = Action::new(ActionId(7), ActionKind::Eat, 2);
    action.status = ActionStatus::Interrupted;
    world.sims[0].actions.push_back(action);
    let context = SimulationContext::new(SimulationSeed(42));

    assert!(matches!(
        Planner.choose_daily_decision(&world, SimId(1), &context),
        Some(DailyDecision::RecoverInterrupted { .. })
    ));
}

#[test]
fn legacy_daily_decision_bounds_full_and_overflowing_action_queues() {
    let context = SimulationContext::new(SimulationSeed(42));

    let mut full = world_at(0, 0.1, WorldObjectKind::Fridge);
    full.sims[0].actions = (1..=MAX_ACTION_QUEUE_LENGTH)
        .map(|id| {
            let mut action = Action::new(ActionId(id as u64), ActionKind::Eat, 1);
            action.status = ActionStatus::Failed;
            action
        })
        .collect();
    assert!(matches!(
        Planner.choose_daily_decision(&full, SimId(1), &context),
        Some(DailyDecision::Idle { .. })
    ));
    let explained = Planner
        .choose_daily_decision_with_diagnostic(&full, SimId(1), &context)
        .unwrap();
    assert_eq!(explained.diagnostic.reason, DecisionReason::ActionQueueFull);

    // Negative control for the plan-admission bound: one queued action plus a
    // fresh three-step hunger plan would exceed the cap, so no Action plan is
    // admitted on either entrypoint.
    let mut partial = world_at(0, 0.1, WorldObjectKind::Fridge);
    let mut existing = Action::new(ActionId(7), ActionKind::Eat, 2);
    existing.status = ActionStatus::Failed;
    partial.sims[0].actions.push_back(existing);
    assert!(matches!(
        Planner.choose_daily_decision(&partial, SimId(1), &context),
        Some(DailyDecision::Idle { .. })
    ));
}

fn emotion(
    kind: replatform_simulation::EmotionKind,
    intensity: i16,
) -> replatform_simulation::EmotionState {
    replatform_simulation::EmotionState {
        kind,
        intensity,
        updated_at: Tick(0),
        expires_at: None,
    }
}

#[test]
fn diagnostic_emotion_pressure_matches_hunger_decision_input() {
    use replatform_simulation::EmotionKind;

    let mut world = world_at(0, 0.45, WorldObjectKind::Fridge);
    let mut context = SimulationContext::new(SimulationSeed(42));
    // Per-kind maxima: anger 50, fear 20, joy 40 -> pressure 70 - 40 = 30,
    // so the hunger threshold is 0.43 and hunger 0.45 earns no food plan.
    context.emotions.insert(
        SimId(1),
        vec![
            emotion(EmotionKind::Anger, 30),
            emotion(EmotionKind::Anger, 50),
            emotion(EmotionKind::Fear, 20),
            emotion(EmotionKind::Joy, 10),
            emotion(EmotionKind::Joy, 40),
            emotion(EmotionKind::Sadness, 90),
        ],
    );
    let pressured = Planner
        .choose_daily_decision_with_diagnostic(&world, SimId(1), &context)
        .unwrap();
    assert_eq!(pressured.diagnostic.emotion_pressure, 30);
    assert_ne!(
        pressured.diagnostic.reason,
        DecisionReason::HungerNeed,
        "diagnostic pressure must be the value feeding the hunger threshold"
    );

    // Negative control: without Joy the same maxima give pressure 70, the
    // threshold rises to 0.47, and the same hunger value earns the plan.
    world.sims[0].needs.hunger = Motive::new(0.45, 0.0, world.time);
    context.emotions.insert(
        SimId(1),
        vec![
            emotion(EmotionKind::Anger, 30),
            emotion(EmotionKind::Anger, 50),
            emotion(EmotionKind::Fear, 20),
        ],
    );
    let control = Planner
        .choose_daily_decision_with_diagnostic(&world, SimId(1), &context)
        .unwrap();
    assert_eq!(control.diagnostic.emotion_pressure, 70);
    assert_eq!(control.diagnostic.reason, DecisionReason::HungerNeed);
}

#[test]
fn stale_plans_are_rejected_typed_without_mutation() {
    let context = SimulationContext::new(SimulationSeed(42));

    // Positive control: a freshly planned hunger plan revalidates.
    let hunger_world = world_at(0, 0.1, WorldObjectKind::Fridge);
    let hunger_plan = Planner
        .choose_plan(&hunger_world, SimId(1), &context)
        .expect("hunger plan");
    assert_eq!(
        revalidate_action_plan(&hunger_world, SimId(1), &hunger_plan),
        Ok(())
    );

    // Fridge removed between planning and execution.
    let mut stale = hunger_world.clone();
    stale.objects.clear();
    let before = stale.clone();
    assert_eq!(
        revalidate_action_plan(&stale, SimId(1), &hunger_plan),
        Err(PlanRevalidationFailure::MissingFoodObject)
    );
    assert_eq!(stale, before);

    // Participant removed between planning and execution.
    let mut orphaned = hunger_world;
    orphaned.sims.retain(|sim| sim.id != SimId(1));
    assert_eq!(
        revalidate_action_plan(&orphaned, SimId(1), &hunger_plan),
        Err(PlanRevalidationFailure::MissingSim)
    );

    // Rest plan: bed object removed, then bed kind changed under the plan.
    // Energy must be urgent for the affordance path to produce a rest plan.
    let mut rest_world = world_at(0, 0.9, WorldObjectKind::Fridge);
    rest_world.sims[0].needs.energy = Motive::new(0.1, 0.0, rest_world.time);
    rest_world.objects.push(WorldObject {
        id: ObjectId(2),
        kind: WorldObjectKind::Bed,
    });
    let rest_plan = Planner
        .choose_plan(&rest_world, SimId(1), &context)
        .expect("rest plan");
    assert_eq!(
        revalidate_action_plan(&rest_world, SimId(1), &rest_plan),
        Ok(())
    );

    let mut bed_gone = rest_world.clone();
    bed_gone.objects.retain(|object| object.id != ObjectId(2));
    assert_eq!(
        revalidate_action_plan(&bed_gone, SimId(1), &rest_plan),
        Err(PlanRevalidationFailure::MissingTargetObject)
    );

    let mut bed_changed = rest_world;
    bed_changed
        .objects
        .iter_mut()
        .find(|object| object.id == ObjectId(2))
        .expect("bed fixture")
        .kind = WorldObjectKind::Fridge;
    // The target still exists but no longer matches the Bed affordance kind:
    // the plan is stale per action, not via a blanket "Rest needs a Bed"
    // rule (TASK-125 M1: that rule rejected valid CribSoothe Energy plans).
    assert_eq!(
        revalidate_action_plan(&bed_changed, SimId(1), &rest_plan),
        Err(PlanRevalidationFailure::MissingTargetObject)
    );
}
