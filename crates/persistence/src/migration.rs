//! Raw-JSON migration from the pre-`needs` Sim shape.
//!
//! Legacy artifacts carry flat `hunger`/`social_need` objects on every `Sim`,
//! including Sims embedded in population events. Migration therefore happens
//! on the raw JSON before typed decode: checksum verification uses the exact
//! stored payload bytes, and the rewrite is shape-driven instead of being
//! duplicated for each container type.

use super::*;
use serde_json::Value;

/// Typed failure while rewriting a legacy payload.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MigrationError {
    MissingWorldTick,
    InvalidPayload,
    AmbiguousNeedShape,
    MissingHunger,
}

impl MigrationError {
    pub(crate) const fn message(self) -> &'static str {
        match self {
            Self::MissingWorldTick => "legacy payload has no world tick",
            Self::InvalidPayload => "legacy payload is not valid JSON",
            Self::AmbiguousNeedShape => "legacy Sim carries both needs and legacy fields",
            Self::MissingHunger => "legacy Sim has social_need without hunger",
        }
    }
}

/// Verifies a stored checksum against the exact raw payload bytes.
///
/// Authentic artifacts are written by the canonical encoder, so their
/// payload span is byte-identical to what the checksum covers. Non-canonical
/// (pretty-printed or key-sorted) envelopes are rejected rather than guessed.
pub(crate) fn verify_raw_checksum(raw: &serde_json::value::RawValue, expected: u64) -> bool {
    checksum(raw.get().as_bytes()) == expected
}

/// Extracts `world.time.tick` from a legacy save/replay payload.
pub(crate) fn world_tick(value: &Value) -> Result<u64, MigrationError> {
    let time = value
        .get("world")
        .and_then(|world| world.get("time"))
        .ok_or(MigrationError::MissingWorldTick)?;
    tick_of(time)
}

/// Extracts a `tick` field from a legacy time object.
pub(crate) fn tick_of(time: &Value) -> Result<u64, MigrationError> {
    time.get("tick")
        .and_then(Value::as_u64)
        .ok_or(MigrationError::MissingWorldTick)
}

/// Parses a raw payload while rejecting duplicate object keys.
pub(crate) fn payload_value(raw: &serde_json::value::RawValue) -> Result<Value, MigrationError> {
    parse_json_unique(raw.get().as_bytes()).map_err(|_| MigrationError::InvalidPayload)
}

/// Legacy `social_need` serde default: satisfied, social decay, epoch anchor.
fn legacy_social_default() -> Value {
    serde_json::json!({
        "value": 1.0,
        "rate_per_tick": NeedKind::Social.profile().decay_per_tick,
        "updated_at": { "tick": 0 },
    })
}

fn fresh_motive(kind: NeedKind, world_tick: u64) -> Value {
    serde_json::json!({
        "value": 1.0,
        "rate_per_tick": kind.profile().decay_per_tick,
        "updated_at": { "tick": world_tick },
    })
}

/// Whether an object is a legacy `Sim`: it owns the legacy motive fields and
/// the Sim identity/action fields. A `needs` container also has a `hunger`
/// key, so the identity fields are what disambiguate the two shapes.
fn is_legacy_sim(map: &serde_json::Map<String, Value>) -> bool {
    (map.contains_key("hunger") || map.contains_key("social_need"))
        && map.contains_key("id")
        && (map.contains_key("actions") || map.contains_key("next_action_id"))
}

/// Recursively rewrites every legacy Sim object into the `needs` owner shape.
///
/// A Sim is any JSON object carrying `hunger` or `social_need`; this covers
/// `world.sims` and Sims embedded in population/lifecycle payloads without
/// mirroring every container type. Existing motives are moved verbatim so
/// their values, rates and anchors survive byte-for-byte.
pub(crate) fn migrate_legacy_sims(
    value: &mut Value,
    world_tick: u64,
) -> Result<(), MigrationError> {
    match value {
        Value::Object(map) => {
            // Descend first, then rewrite: the generated `needs` object itself
            // contains `hunger`, so visiting it afterwards would recurse forever.
            for child in map.values_mut() {
                migrate_legacy_sims(child, world_tick)?;
            }
            if is_legacy_sim(map) {
                if map.contains_key("needs") {
                    return Err(MigrationError::AmbiguousNeedShape);
                }
                let hunger = map.remove("hunger").ok_or(MigrationError::MissingHunger)?;
                let social = map
                    .remove("social_need")
                    .unwrap_or_else(legacy_social_default);
                let mut needs = serde_json::Map::new();
                needs.insert(NeedKind::Hunger.field_name().to_owned(), hunger);
                needs.insert(NeedKind::Social.field_name().to_owned(), social);
                for kind in NeedKind::ALL {
                    if matches!(kind, NeedKind::Hunger | NeedKind::Social) {
                        continue;
                    }
                    needs.insert(kind.field_name().to_owned(), fresh_motive(kind, world_tick));
                }
                map.insert("needs".to_owned(), Value::Object(needs));
            }
        }
        Value::Array(items) => {
            for item in items {
                migrate_legacy_sims(item, world_tick)?;
            }
        }
        _ => {}
    }
    Ok(())
}
