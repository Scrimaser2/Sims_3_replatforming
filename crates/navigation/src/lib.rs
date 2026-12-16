//! Deterministic, headless navigation and house passage reservations.
#![forbid(unsafe_code)]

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
/// Maximum number of cells settled while building the reverse-cost heuristic
/// for one `find_route` call. Cells beyond the bound simply have no heuristic
/// entry (treated as `0`), so the bound limits heuristic work without
/// affecting route correctness (TASK-101 M-N-03).
pub const MAX_REVERSE_COST_EXPANSIONS: usize = DEFAULT_EXPANSION_BOUND;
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
