use super::*;
use std::collections::{BTreeSet, VecDeque};

fn run_day(seed: u64) -> (WorldState, SimulationTrace) {
    run_demo(SimulationSeed(seed), TICKS_PER_DAY)
}

fn social_world() -> WorldState {
    let mut world = demo_world();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        needs: Needs::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    world
}

fn social_request(
    interaction_id: u64,
    actor: SimId,
    target: SimId,
    kind: SocialInteractionKind,
) -> SocialInteractionRequest {
    SocialInteractionRequest {
        interaction_id: InteractionId(interaction_id),
        actor,
        target,
        kind,
        context: SocialContext {
            tick: Tick(0),
            lot_id: None,
        },
    }
}

#[path = "test_modules/actions.rs"]
mod actions;
#[path = "test_modules/activity.rs"]
mod activity;
#[path = "test_modules/activity_system.rs"]
mod activity_system;
#[path = "test_modules/affordance.rs"]
mod affordance;
#[path = "test_modules/career.rs"]
mod career;
#[path = "test_modules/counters.rs"]
mod counters;
#[path = "test_modules/economy.rs"]
mod economy;
#[path = "test_modules/estate.rs"]
mod estate;
#[path = "test_modules/genealogy.rs"]
mod genealogy;
#[path = "test_modules/household.rs"]
mod household;
#[path = "test_modules/household_economy.rs"]
mod household_economy;
#[path = "test_modules/household_join.rs"]
mod household_join;
#[path = "test_modules/identity.rs"]
mod identity;
#[path = "test_modules/lifecycle.rs"]
mod lifecycle;
#[path = "test_modules/needs.rs"]
mod needs;
#[path = "test_modules/policy.rs"]
mod policy;
#[path = "test_modules/population.rs"]
mod population;
#[path = "test_modules/replay.rs"]
mod replay;
#[path = "test_modules/scheduler.rs"]
mod scheduler;
#[path = "test_modules/social.rs"]
mod social;
#[path = "test_modules/work.rs"]
mod work;
