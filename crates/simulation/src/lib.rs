//! Headless, renderer-independent simulation spine.
#![forbid(unsafe_code)]

pub use replatform_world::{
    AffordanceId, CellId, HouseLayout, LotId, ObjectId, Portal, PortalId, RegionId, WorldObject,
    WorldObjectKind,
};

pub const SIMULATION_VERSION: &str = "0.2.0-needs";
/// Simulation versions accepted only by the persistence migration path.
///
/// Current artifacts must carry [`SIMULATION_VERSION`]; these strings are
/// recognized solely while migrating schema versions that predate `needs`.
pub const LEGACY_SIMULATION_VERSIONS: &[&str] = &["0.1.0-spine"];
pub const TICKS_PER_SECOND: u64 = 20;
pub const TICKS_PER_DAY: u64 = TICKS_PER_SECOND * 60 * 60 * 24;
const SOCIAL_INTERACTION_WINDOW_TICKS: u64 = TICKS_PER_SECOND * 60;
// The active input window is bounded by both TTL and capacity.
const SOCIAL_INTERACTION_WINDOW_CAPACITY: usize = 4_096;
const SOCIAL_RELATIONSHIP_CAPACITY: usize = 4_096;
const SCHEDULED_WORK_CAPACITY: usize = 4_096;

mod replay;
pub use replay::*;
mod needs;
pub use needs::*;
mod affordance;
pub use affordance::*;
mod social;
pub use social::*;
mod activity;
#[cfg(test)]
pub(crate) use activity::scheduled_work_len;
pub use activity::*;
#[cfg(test)]
pub(crate) use social::add_emotion;
mod scheduler;
pub use scheduler::*;
mod movement;
pub use movement::*;
mod household;
pub use household::*;
mod lifecycle;
pub use lifecycle::*;
mod genealogy;
pub use genealogy::*;
mod population;
pub use population::*;
mod policy;
pub use policy::*;
mod career;
pub use career::*;
mod economy;
pub use economy::register_initial_ownership;
pub use economy::*;
mod household_economy;
pub use household_economy::*;
mod estate;
pub use estate::*;
mod work;
pub use work::*;
mod actions;
pub use actions::*;

mod types;
pub use types::*;
mod identity;
pub use identity::*;
mod fixtures;
pub use fixtures::*;

#[cfg(test)]
mod tests;
