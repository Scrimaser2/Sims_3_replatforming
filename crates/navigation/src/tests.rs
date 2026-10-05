use super::*;
use replatform_simulation::{
    demo_world, Action, ActionKind, ActionStatus, HouseLayout, Scheduler, SimulationPhase,
};
use replatform_world::{
    HouseLayout as WorldHouseLayout, Lot, MacroLink, Portal, RegionSnapshot, Zone, ZoneId, ZoneKind,
};
use std::collections::{BTreeMap, VecDeque};

fn world_with_portals(portals: Vec<Portal>) -> WorldState {
    WorldState {
        layout: WorldHouseLayout {
            portals,
            ..WorldHouseLayout::default()
        },
        sims: vec![replatform_simulation::Sim {
            id: SimId(1),
            household: replatform_simulation::HouseholdId(1),
            hunger: replatform_simulation::Motive::default(),
            social_need: replatform_simulation::Motive::default(),
            actions: VecDeque::new(),
            next_action_id: 1,
        }],
        ..WorldState::default()
    }
}

fn request(sim_id: u64, origin: u32, target: u32) -> RouteRequest {
    RouteRequest {
        sim_id: SimId(sim_id),
        origin: CellId(origin),
        target: CellId(target),
        object_id: None,
        action_id: Some(ActionId(1)),
        request_tick: Tick(0),
        request_sequence: 0,
    }
}

#[path = "test_modules/macro_progress.rs"]
mod macro_progress;
#[path = "test_modules/macro_routes.rs"]
mod macro_routes;
#[path = "test_modules/movement.rs"]
mod movement;
#[path = "test_modules/replan.rs"]
mod replan;
#[path = "test_modules/reservations.rs"]
mod reservations;
#[path = "test_modules/routes.rs"]
mod routes;
