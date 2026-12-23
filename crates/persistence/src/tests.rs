use super::*;
use replatform_simulation::{trace_tick, Scheduler, SimIdentity, TraceEvent, TICKS_PER_SECOND};

fn fixture() -> (WorldState, SimulationContext) {
    (
        WorldState {
            time: GameTime::new(Tick(0)),
            sims: vec![Sim {
                id: SimId(1),
                household: HouseholdId(1),
                needs: Needs::default(),
                actions: VecDeque::new(),
                next_action_id: 1,
            }],
            households: vec![Household { id: HouseholdId(1) }],
            ..WorldState::default()
        },
        SimulationContext::new(SimulationSeed(42)),
    )
}

#[path = "test_modules/affordance.rs"]
mod affordance;
#[path = "test_modules/compaction.rs"]
mod compaction;
#[path = "test_modules/content_validation.rs"]
mod content_validation;
#[path = "test_modules/economy.rs"]
mod economy;
#[path = "test_modules/estate.rs"]
mod estate;
#[path = "test_modules/genealogy.rs"]
mod genealogy;
#[path = "test_modules/household.rs"]
mod household;
#[path = "test_modules/household_join.rs"]
mod household_join;
#[path = "test_modules/lifecycle.rs"]
mod lifecycle;
#[path = "test_modules/migration.rs"]
mod migration;
#[path = "test_modules/replay.rs"]
mod replay;
#[path = "test_modules/save.rs"]
mod save;
#[path = "test_modules/save_contracts.rs"]
mod save_contracts;
#[path = "test_modules/storage.rs"]
mod storage;
#[path = "test_modules/work.rs"]
mod work;
