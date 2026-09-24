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
