use super::*;
use replatform_simulation::{
    Action, ActionId, ActionKind, ActionQueue, ActionStatus, GameTime, Household, HouseholdId,
    LotId, Motive, ObjectId, Sim, SimulationSeed, Tick, WorldObject, WorldObjectKind,
};

fn world_at(tick: u64, hunger: f32, object: WorldObjectKind) -> WorldState {
    WorldState {
        time: GameTime::new(Tick(tick)),
        sims: vec![Sim {
            id: SimId(1),
            household: HouseholdId(1),
            hunger: Motive::new(hunger, 0.0, GameTime::new(Tick(tick))),
            social_need: Motive::default(),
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
    world.sims[0].social_need.value = 0.605;
    let mut target = world.sims[0].clone();
    target.id = SimId(2);
    target.social_need.value = 0.9;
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
