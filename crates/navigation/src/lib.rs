//! Deterministic, headless navigation and house passage reservations.

use replatform_simulation::{
    advance_movement, begin_movement, fail_action, interrupt_action, interrupt_movement,
    recover_action, set_sim_lot, set_sim_position, ActionId, SimId, SimulationContext,
    SimulationTrace, Tick, WorldState,
};
use replatform_world::{
    CellId, DistrictLayout, LotId, MacroLinkId, ObjectId, PortalId, RegionId, StreamingState,
};
use std::collections::{BTreeMap, BTreeSet};

pub const DEFAULT_EXPANSION_BOUND: usize = 4_096;
pub const MAX_REPLAN_ATTEMPTS: u32 = 3;

mod macro_routes;
#[cfg(test)]
pub(crate) use macro_routes::acquire_macro_route_lease;
pub use macro_routes::*;
mod reservations;
pub use reservations::*;
mod movement;
pub use movement::*;
mod tracing;
pub use tracing::*;

#[cfg(test)]
mod tests;
