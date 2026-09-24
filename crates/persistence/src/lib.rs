//! Versioned snapshots, content registries and read-only inspection surfaces.

use replatform_simulation::{
    validate_economy_state, validate_genealogy_state, validate_lifecycle_state,
    validate_social_state, validate_work_state, Action, ActionId, ActionKind, ActivityLevel,
    ActivityState, CareerId, EconomicState, EmotionState, GameTime, GenealogyState, Household,
    HouseholdId, LifecycleState, Motive, PopulationState, RelationshipKey, RelationshipState,
    ReplayExternalEvent, ScheduleId, Sim, SimId, SimulationContext, SimulationContextSnapshot,
    SimulationSeed, SimulationTrace, Tick, Traits, WorkDefinition, WorkEffect, WorkSchedule,
    WorkTransitionKey, WorkUnitId, WorldState, SIMULATION_VERSION,
};
use replatform_world::{
    CellId, DistrictLayout, HouseLayout, LotId, ObjectId, StreamingState, WorldObject,
    WorldObjectKind,
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::collections::{BTreeMap, BTreeSet};

pub const CURRENT_SCHEMA_VERSION: u16 = 1;
pub const CURRENT_REPLAY_FIXTURE_VERSION: u16 = 2;
const MAX_SAVED_INTERACTIONS: usize = 4_096;

fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(14695981039346656037, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(1099511628211)
    })
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SavePayload {
    pub world: WorldState,
    pub context: SimulationContextSnapshot,
    pub district: Option<DistrictLayout>,
    pub streaming: Option<StreamingState>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SaveEnvelope {
    pub schema_version: u16,
    pub simulation_version: String,
    pub checksum: u64,
    pub payload: SavePayload,
}

mod compacted;
pub use compacted::*;
mod content;
pub use content::*;
mod inspection;
pub use inspection::*;
mod save;
pub use save::*;
mod storage;
#[cfg(test)]
pub(crate) use save::{SaveEnvelopeV0, SavePayloadV0};
pub use storage::*;

#[cfg(test)]
mod tests;
