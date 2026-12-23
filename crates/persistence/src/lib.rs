//! Versioned snapshots, content registries and read-only inspection surfaces.
#![forbid(unsafe_code)]

use replatform_simulation::{
    validate_economy_state, validate_genealogy_state, validate_lifecycle_state, validate_needs,
    validate_social_state, validate_work_state, Action, ActionId, ActionKind, ActivityLevel,
    ActivityState, AffordanceDefinition, CareerId, EconomicState, EmotionState, GameTime,
    GenealogyState, Household, HouseholdId, LifecycleState, NeedKind, Needs, PopulationState,
    RelationshipKey, RelationshipState, ReplayExternalEvent, ScheduleId, Sim, SimId,
    SimulationContext, SimulationContextSnapshot, SimulationSeed, SimulationTrace, Tick, Traits,
    WorkDefinition, WorkEffect, WorkSchedule, WorkTransitionKey, WorkUnitId, WorldState,
    LEGACY_SIMULATION_VERSIONS, SIMULATION_VERSION,
};
use replatform_world::{
    AffordanceId, CellId, DistrictLayout, HouseLayout, LotId, ObjectId, StreamingState,
    WorldObject, WorldObjectKind,
};
use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::VecDeque;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const CURRENT_SCHEMA_VERSION: u16 = 2;
pub const CURRENT_REPLAY_FIXTURE_VERSION: u16 = 3;
const MAX_SAVED_INTERACTIONS: usize = 4_096;
/// Defensive restore bound for one Sim action queue.
///
/// The runtime planner keeps queues far shorter than this; the explicit limit
/// exists so a hand-edited or corrupted save cannot force unbounded allocation
/// and validation work during restore.
const MAX_SAVED_ACTIONS: usize = 1_024;

/// FNV-1a 64-bit checksum over canonical payload bytes.
///
/// Non-cryptographic: it detects accidental corruption, not deliberate
/// tampering (an attacker can recompute it). It covers only the serialized
/// payload; envelope metadata (`schema_version`, `simulation_version`) is
/// validated separately against supported values. The bounded input
/// (`MAX_SAVE_FILE_BYTES`) and duplicate-key rejection are part of the same
/// input contract. Callers that require authenticity must provide it at a
/// different layer (there is no signing in this workspace).
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(14695981039346656037, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(1099511628211)
    })
}

/// Parses one JSON document while rejecting duplicate object keys at any depth.
///
/// `serde_json::Value` silently keeps the last value of a duplicated key, so an
/// envelope could otherwise mean something different after parsing than it did
/// on disk. The policy is deliberately bounded: this is a single linear parse
/// of the envelope document, and no duplicate-key state is retained beyond the
/// current object. Callers reading artifacts from storage remain responsible
/// for bounding the input size before parsing.
pub(crate) fn parse_json_unique(bytes: &[u8]) -> Result<serde_json::Value, String> {
    struct UniqueValue(serde_json::Value);

    impl<'de> Deserialize<'de> for UniqueValue {
        fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
        where
            D: Deserializer<'de>,
        {
            deserializer.deserialize_any(UniqueVisitor)
        }
    }

    struct UniqueVisitor;

    impl<'de> Visitor<'de> for UniqueVisitor {
        type Value = UniqueValue;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a JSON value without duplicate object keys")
        }

        fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
            Ok(UniqueValue(serde_json::Value::Bool(value)))
        }

        fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E> {
            Ok(UniqueValue(serde_json::Value::Number(value.into())))
        }

        fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E> {
            Ok(UniqueValue(serde_json::Value::Number(value.into())))
        }

        fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
        where
            E: de::Error,
        {
            serde_json::Number::from_f64(value)
                .map(|number| UniqueValue(serde_json::Value::Number(number)))
                .ok_or_else(|| E::custom("non-finite JSON number"))
        }

        fn visit_str<E>(self, value: &str) -> Result<Self::Value, E> {
            Ok(UniqueValue(serde_json::Value::String(value.to_owned())))
        }

        fn visit_string<E>(self, value: String) -> Result<Self::Value, E> {
            Ok(UniqueValue(serde_json::Value::String(value)))
        }

        fn visit_none<E>(self) -> Result<Self::Value, E> {
            Ok(UniqueValue(serde_json::Value::Null))
        }

        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(UniqueValue(serde_json::Value::Null))
        }

        fn visit_some<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
        where
            D: Deserializer<'de>,
        {
            UniqueValue::deserialize(deserializer)
        }

        fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
        where
            A: SeqAccess<'de>,
        {
            let mut values = Vec::new();
            while let Some(UniqueValue(value)) = sequence.next_element()? {
                values.push(value);
            }
            Ok(UniqueValue(serde_json::Value::Array(values)))
        }

        fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
        where
            A: MapAccess<'de>,
        {
            let mut values = serde_json::Map::new();
            while let Some(key) = map.next_key::<String>()? {
                if values.contains_key(&key) {
                    return Err(de::Error::custom(format!(
                        "duplicate JSON object key `{key}`"
                    )));
                }
                let UniqueValue(value) = map.next_value()?;
                values.insert(key, value);
            }
            Ok(UniqueValue(serde_json::Value::Object(values)))
        }
    }

    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    let UniqueValue(value) =
        UniqueValue::deserialize(&mut deserializer).map_err(|error| error.to_string())?;
    deserializer.end().map_err(|error| error.to_string())?;
    Ok(value)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[non_exhaustive]
pub struct SavePayload {
    pub world: WorldState,
    pub context: SimulationContextSnapshot,
    pub district: Option<DistrictLayout>,
    pub streaming: Option<StreamingState>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[non_exhaustive]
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
mod migration;
mod save;
pub use save::*;
mod storage;
#[cfg(test)]
pub(crate) use save::{SaveEnvelopeV0, SavePayloadV0};
pub use storage::*;

#[cfg(test)]
mod tests;
