use super::*;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ReplayFixture {
    pub schema_version: u16,
    pub simulation_version: String,
    pub world: WorldState,
    pub context: SimulationContextSnapshot,
    pub district: Option<DistrictLayout>,
    pub streaming: Option<StreamingState>,
    pub events: Vec<ReplayExternalEvent>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReplayFixtureError {
    InvalidEncoding(String),
    UnsupportedVersion(u16),
    IncompatibleSimulationVersion,
    InvalidPayload(String),
}

pub fn encode_replay_fixture(fixture: &ReplayFixture) -> Result<Vec<u8>, ReplayFixtureError> {
    if fixture.schema_version != CURRENT_REPLAY_FIXTURE_VERSION {
        return Err(ReplayFixtureError::UnsupportedVersion(
            fixture.schema_version,
        ));
    }
    if fixture.simulation_version != SIMULATION_VERSION {
        return Err(ReplayFixtureError::IncompatibleSimulationVersion);
    }
    validate_replay_fixture(fixture)?;
    serde_json::to_vec(fixture)
        .map_err(|error| ReplayFixtureError::InvalidEncoding(error.to_string()))
}

pub fn decode_replay_fixture(bytes: &[u8]) -> Result<ReplayFixture, ReplayFixtureError> {
    let mut value = parse_json_unique(bytes).map_err(ReplayFixtureError::InvalidEncoding)?;
    let version = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| {
            ReplayFixtureError::InvalidPayload("replay fixture has no schema_version".to_owned())
        })?;
    if version == u64::from(CURRENT_REPLAY_FIXTURE_VERSION - 1) {
        migrate_replay_fixture(&mut value)?;
    } else if version != u64::from(CURRENT_REPLAY_FIXTURE_VERSION) {
        return Err(ReplayFixtureError::UnsupportedVersion(
            u16::try_from(version).unwrap_or(u16::MAX),
        ));
    }
    let fixture: ReplayFixture = serde_json::from_value(value)
        .map_err(|error| ReplayFixtureError::InvalidEncoding(error.to_string()))?;
    if fixture.schema_version != CURRENT_REPLAY_FIXTURE_VERSION {
        return Err(ReplayFixtureError::UnsupportedVersion(
            fixture.schema_version,
        ));
    }
    if fixture.simulation_version != SIMULATION_VERSION {
        return Err(ReplayFixtureError::IncompatibleSimulationVersion);
    }
    validate_replay_fixture(&fixture)?;
    Ok(fixture)
}

/// Rewrites a schema-(current-1) replay fixture in place.
///
/// Replay fixtures carry no checksum, so the legacy Sim shape is migrated
/// directly on the parsed value: motives are converted to `needs`, and the
/// embedded schema/simulation version fields are stamped with the current
/// values before typed decode.
fn migrate_replay_fixture(value: &mut serde_json::Value) -> Result<(), ReplayFixtureError> {
    let simulation_version = value
        .get("simulation_version")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    if simulation_version != SIMULATION_VERSION
        && !LEGACY_SIMULATION_VERSIONS.contains(&simulation_version)
    {
        return Err(ReplayFixtureError::IncompatibleSimulationVersion);
    }
    let world_tick = migration::world_tick(value)
        .map_err(|error| ReplayFixtureError::InvalidPayload(error.message().to_owned()))?;
    migration::migrate_legacy_sims(value, world_tick)
        .map_err(|error| ReplayFixtureError::InvalidPayload(error.message().to_owned()))?;
    value["schema_version"] = serde_json::json!(CURRENT_REPLAY_FIXTURE_VERSION);
    value["simulation_version"] = serde_json::json!(SIMULATION_VERSION);
    let context = value
        .get_mut("context")
        .and_then(serde_json::Value::as_object_mut)
        .ok_or_else(|| {
            ReplayFixtureError::InvalidPayload("replay fixture has no context".to_owned())
        })?;
    let context_version = context
        .get("version")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    if context_version == SIMULATION_VERSION
        || LEGACY_SIMULATION_VERSIONS.contains(&context_version)
    {
        context.insert(
            "version".to_owned(),
            serde_json::Value::String(SIMULATION_VERSION.to_owned()),
        );
    }
    Ok(())
}

fn validate_replay_fixture(fixture: &ReplayFixture) -> Result<(), ReplayFixtureError> {
    if fixture.context.version != fixture.simulation_version {
        return Err(ReplayFixtureError::InvalidPayload(
            "context version is incompatible with replay fixture".to_owned(),
        ));
    }
    validate_replay_events(fixture)?;
    validate(&SavePayload {
        world: fixture.world.clone(),
        context: fixture.context.clone(),
        district: fixture.district.clone(),
        streaming: fixture.streaming.clone(),
    })
    .map_err(|error| match error {
        SaveError::InvalidPayload(message) => ReplayFixtureError::InvalidPayload(message),
        SaveError::IncompatibleSimulationVersion => {
            ReplayFixtureError::IncompatibleSimulationVersion
        }
        other => ReplayFixtureError::InvalidPayload(format!("save validation failed: {other:?}")),
    })
}

/// Validates replay event semantics that a checksum could not express.
///
/// The fixture format has no checksum field, so integrity is established by
/// cross-checking the external event stream: interaction lifecycles must be
/// ordered and consistent per interaction id, reservation decisions must not
/// list a winner as preempted, navigation requests cannot predate their request
/// tick, and streaming transitions must name a region of the saved district
/// when a district is present.
fn validate_replay_events(fixture: &ReplayFixture) -> Result<(), ReplayFixtureError> {
    struct InteractionLifecycle {
        actor: SimId,
        target: SimId,
        last_tick: Tick,
        reservation: bool,
        outcome: bool,
        cleanup: bool,
    }

    impl InteractionLifecycle {
        fn check_pair(&self, actor: SimId, target: SimId) -> Result<(), ReplayFixtureError> {
            if self.actor != actor || self.target != target {
                return Err(ReplayFixtureError::InvalidPayload(
                    "replay interaction events reference different participants".to_owned(),
                ));
            }
            Ok(())
        }

        fn check_tick(&mut self, tick: Tick) -> Result<(), ReplayFixtureError> {
            if tick < self.last_tick {
                return Err(ReplayFixtureError::InvalidPayload(
                    "replay interaction events are not in tick order".to_owned(),
                ));
            }
            self.last_tick = tick;
            Ok(())
        }
    }

    let mut interactions = BTreeMap::new();
    for event in &fixture.events {
        match event {
            ReplayExternalEvent::InteractionIntent {
                tick,
                interaction_id,
                actor,
                target,
                ..
            } => {
                if interactions.contains_key(interaction_id) {
                    return Err(ReplayFixtureError::InvalidPayload(
                        "duplicate replay interaction intent".to_owned(),
                    ));
                }
                interactions.insert(
                    *interaction_id,
                    InteractionLifecycle {
                        actor: *actor,
                        target: *target,
                        last_tick: *tick,
                        reservation: false,
                        outcome: false,
                        cleanup: false,
                    },
                );
            }
            ReplayExternalEvent::InteractionReservation {
                tick,
                interaction_id,
                actor,
                target,
            } => {
                let lifecycle = interactions.get_mut(interaction_id).ok_or_else(|| {
                    ReplayFixtureError::InvalidPayload(
                        "replay interaction reservation has no intent".to_owned(),
                    )
                })?;
                lifecycle.check_pair(*actor, *target)?;
                lifecycle.check_tick(*tick)?;
                if lifecycle.reservation || lifecycle.outcome || lifecycle.cleanup {
                    return Err(ReplayFixtureError::InvalidPayload(
                        "replay interaction reservation is out of order".to_owned(),
                    ));
                }
                lifecycle.reservation = true;
            }
            ReplayExternalEvent::InteractionOutcome {
                tick,
                interaction_id,
                actor,
                target,
                ..
            } => {
                let lifecycle = interactions.get_mut(interaction_id).ok_or_else(|| {
                    ReplayFixtureError::InvalidPayload(
                        "replay interaction outcome has no intent".to_owned(),
                    )
                })?;
                lifecycle.check_pair(*actor, *target)?;
                lifecycle.check_tick(*tick)?;
                if lifecycle.outcome || lifecycle.cleanup {
                    return Err(ReplayFixtureError::InvalidPayload(
                        "replay interaction outcome is out of order".to_owned(),
                    ));
                }
                lifecycle.outcome = true;
            }
            ReplayExternalEvent::InteractionCleanup {
                tick,
                interaction_id,
                actor,
                target,
                ..
            } => {
                let lifecycle = interactions.get_mut(interaction_id).ok_or_else(|| {
                    ReplayFixtureError::InvalidPayload(
                        "replay interaction cleanup has no intent".to_owned(),
                    )
                })?;
                lifecycle.check_pair(*actor, *target)?;
                lifecycle.check_tick(*tick)?;
                if lifecycle.cleanup {
                    return Err(ReplayFixtureError::InvalidPayload(
                        "duplicate replay interaction cleanup".to_owned(),
                    ));
                }
                lifecycle.cleanup = true;
            }
            ReplayExternalEvent::ReservationDecision {
                winner, preempted, ..
            } => {
                let unique = preempted.iter().collect::<BTreeSet<_>>();
                if unique.len() != preempted.len() || preempted.contains(winner) {
                    return Err(ReplayFixtureError::InvalidPayload(
                        "replay reservation decision has inconsistent participants".to_owned(),
                    ));
                }
            }
            ReplayExternalEvent::NavigationRequest {
                tick, request_tick, ..
            } => {
                if request_tick > tick {
                    return Err(ReplayFixtureError::InvalidPayload(
                        "replay navigation request tick is in the future".to_owned(),
                    ));
                }
            }
            ReplayExternalEvent::StreamingTransition { region_id, .. } => {
                if let Some(district) = &fixture.district {
                    if !district.regions.contains_key(region_id) {
                        return Err(ReplayFixtureError::InvalidPayload(
                            "replay streaming transition references an unknown district region"
                                .to_owned(),
                        ));
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum SaveError {
    InvalidEncoding(String),
    UnsupportedVersion(u64),
    IncompatibleSimulationVersion,
    MigrationFailed(String),
    PartialRestoreRequiresFullState,
    IntegrityFailure,
    /// The stored checksum does not match the canonical encoding and the
    /// payload has no autonomous-policy fields, so it may have been written by
    /// a pre-policy legacy writer. No authentic legacy fixture proves that
    /// format, so it is rejected instead of being accepted through a
    /// self-derived fallback. The value is the schema version that was read.
    ///
    /// Supported artifacts are listed by [`SUPPORTED_SAVE_SCHEMA_VERSIONS`]:
    /// their checksum must match the canonical encoding.
    LegacyChecksumUnverified(u64),
    InvalidPayload(String),
}

/// Save schema versions this crate can read.
///
/// Version 0 and version 1 are migrated to the current envelope, which is
/// version 2. All versions are accepted only when the stored checksum matches
/// the exact payload bytes; artifacts that predate later payload fields are
/// rejected as [`SaveError::LegacyChecksumUnverified`] because their checksum
/// cannot be verified without an authentic historical fixture.
pub const SUPPORTED_SAVE_SCHEMA_VERSIONS: &[u16] = &[0, 1, CURRENT_SCHEMA_VERSION];

pub fn snapshot(
    world: &WorldState,
    context: &SimulationContext,
    district: Option<DistrictLayout>,
    streaming: Option<StreamingState>,
) -> SavePayload {
    SavePayload {
        world: world.clone(),
        context: context.snapshot(),
        district,
        streaming,
    }
}

pub fn encode(payload: SavePayload) -> Result<Vec<u8>, SaveError> {
    validate(&payload)?;
    let payload_bytes = serde_json::to_vec(&payload)
        .map_err(|error| SaveError::InvalidEncoding(error.to_string()))?;
    let envelope = SaveEnvelope {
        schema_version: CURRENT_SCHEMA_VERSION,
        simulation_version: SIMULATION_VERSION.to_owned(),
        checksum: checksum(&payload_bytes),
        payload,
    };
    serde_json::to_vec(&envelope).map_err(|error| SaveError::InvalidEncoding(error.to_string()))
}

pub fn decode(bytes: &[u8]) -> Result<SavePayload, SaveError> {
    let migrated = migrate(bytes)?;
    let envelope_value = parse_json_unique(&migrated).map_err(SaveError::InvalidEncoding)?;
    let envelope: SaveEnvelope = serde_json::from_slice(&migrated)
        .map_err(|error| SaveError::InvalidEncoding(error.to_string()))?;
    if envelope.schema_version != CURRENT_SCHEMA_VERSION {
        return Err(SaveError::UnsupportedVersion(u64::from(
            envelope.schema_version,
        )));
    }
    if envelope.simulation_version != SIMULATION_VERSION {
        return Err(SaveError::IncompatibleSimulationVersion);
    }
    let payload_bytes = serde_json::to_vec(&envelope.payload)
        .map_err(|error| SaveError::InvalidEncoding(error.to_string()))?;
    let current_checksum = checksum(&payload_bytes);
    let payload_value = envelope_value
        .get("payload")
        .ok_or_else(|| SaveError::InvalidEncoding("missing payload".to_owned()))?;
    if current_checksum != envelope.checksum {
        // A payload with autonomous-policy fields cannot predate them, so a
        // mismatch there is tampering. Without those fields the artifact could
        // be an older writer whose exact bytes are unknown; guessing its
        // checksum would hide real corruption.
        if has_autonomous_policy_fields(payload_value) {
            return Err(SaveError::IntegrityFailure);
        }
        return Err(SaveError::LegacyChecksumUnverified(u64::from(
            envelope.schema_version,
        )));
    }
    validate(&envelope.payload)?;
    Ok(envelope.payload)
}

/// Fully materialized continuation state.
///
/// `streaming` preserves the saved residency picture but not runtime lease
/// ownership: every `lease_count` is normalized to zero by [`restore`].
#[derive(Debug)]
pub struct RestoredState {
    pub world: WorldState,
    pub context: SimulationContext,
    pub district: Option<DistrictLayout>,
    pub streaming: Option<StreamingState>,
}

/// Restores a persisted context snapshot through a checked version boundary.
///
/// [`SimulationContext::from_snapshot`] is the unchecked constructor: it trusts
/// the persisted `version` field and always stamps the current
/// [`SIMULATION_VERSION`] onto the restored context. This boundary verifies the
/// persisted version first, so a snapshot written by another simulation version
/// is rejected before any state is materialized. Keep using `from_snapshot`
/// directly only for snapshots that were already validated in-process.
pub fn try_from_snapshot(
    snapshot: SimulationContextSnapshot,
) -> Result<SimulationContext, SaveError> {
    if snapshot.version != SIMULATION_VERSION {
        return Err(SaveError::IncompatibleSimulationVersion);
    }
    Ok(SimulationContext::from_snapshot(snapshot))
}

/// Restores a validated payload into live state.
///
/// Streaming residency is persisted, but region leases are runtime-only: a
/// process boundary cannot restore the owners behind a `lease_count`, so every
/// restored lease count is reset to zero while `RegionResidency` is preserved.
/// Restored `Loaded` regions can therefore be evicted or re-leased by their new
/// owners instead of pinning the saved process's budget forever (TASK-098
/// I-12). Invalid lease/status combinations are rejected by [`validate`]
/// before normalization.
pub fn restore(payload: SavePayload) -> Result<RestoredState, SaveError> {
    validate(&payload)?;
    Ok(RestoredState {
        world: payload.world,
        context: try_from_snapshot(payload.context)?,
        district: payload.district,
        streaming: payload.streaming.map(|mut streaming| {
            for lease in streaming.regions.values_mut() {
                lease.lease_count = 0;
            }
            streaming
        }),
    })
}

pub fn restore_into(
    world: &mut WorldState,
    context: &mut SimulationContext,
    payload: SavePayload,
) -> Result<(), SaveError> {
    if payload.district.is_some() || payload.streaming.is_some() {
        return Err(SaveError::PartialRestoreRequiresFullState);
    }
    let restored = restore(payload)?;
    *world = restored.world;
    *context = restored.context;
    Ok(())
}

pub fn restore_into_full(
    world: &mut WorldState,
    context: &mut SimulationContext,
    district: &mut Option<DistrictLayout>,
    streaming: &mut Option<StreamingState>,
    payload: SavePayload,
) -> Result<(), SaveError> {
    let restored = restore(payload)?;
    *world = restored.world;
    *context = restored.context;
    *district = restored.district;
    *streaming = restored.streaming;
    Ok(())
}

const SAVE_ENVELOPE_FIELDS: [&str; 4] = [
    "schema_version",
    "simulation_version",
    "checksum",
    "payload",
];
const SAVE_PAYLOAD_V0_FIELDS: [&str; 2] = ["world", "context"];
const SAVE_PAYLOAD_V1_FIELDS: [&str; 4] = ["world", "context", "district", "streaming"];

/// Applies the version-scoped unknown-field policy at the save envelope boundary.
///
/// Envelope and payload keys are closed for the detected schema version so a
/// typo or a field from another version is diagnosed instead of silently
/// dropped. Fields nested inside `world`, `context`, `district` and `streaming`
/// stay open: legacy payloads rely on `#[serde(default)]` for fields that were
/// added later, and closing nested structs would break forward compatibility
/// for every simulation-owned type. Unknown nested fields are therefore
/// tolerated and, as before, dropped when the payload is re-serialized.
/// Duplicate keys are rejected before this check by `parse_json_unique`.
fn validate_save_envelope_shape(
    value: &serde_json::Value,
    schema_version: u64,
) -> Result<(), SaveError> {
    let envelope = value.as_object().ok_or_else(|| {
        SaveError::InvalidEncoding("save envelope must be a JSON object".to_owned())
    })?;
    if let Some(field) = envelope
        .keys()
        .find(|field| !SAVE_ENVELOPE_FIELDS.contains(&field.as_str()))
    {
        return Err(SaveError::InvalidEncoding(format!(
            "unknown save envelope field `{field}` for schema version {schema_version}"
        )));
    }
    let payload = envelope
        .get("payload")
        .ok_or_else(|| SaveError::InvalidEncoding("save envelope has no payload".to_owned()))?;
    let payload = payload.as_object().ok_or_else(|| {
        SaveError::InvalidEncoding("save payload must be a JSON object".to_owned())
    })?;
    let allowed: &[&str] = if schema_version == 0 {
        &SAVE_PAYLOAD_V0_FIELDS
    } else {
        // v1 and v2 share the four-field payload; v2 only changes the Sim shape.
        &SAVE_PAYLOAD_V1_FIELDS
    };
    if let Some(field) = payload
        .keys()
        .find(|field| !allowed.contains(&field.as_str()))
    {
        return Err(SaveError::InvalidEncoding(format!(
            "unknown save payload field `{field}` for schema version {schema_version}"
        )));
    }
    Ok(())
}

/// Migrates a save artifact to the current schema and validates the result.
///
/// Legacy payloads (schema 0 and 1) are rewritten on the raw JSON before
/// typed decode: the stored checksum is verified against the exact payload
/// bytes, every legacy Sim shape is converted to `needs`, and the envelope is
/// re-encoded with the current schema version and a fresh checksum. Error
/// typing keeps the previous policy: undecodable bytes and shape violations
/// are [`SaveError::InvalidEncoding`], unsupported schema
/// [`SaveError::UnsupportedVersion`], foreign simulation version
/// [`SaveError::IncompatibleSimulationVersion`], checksum mismatch
/// [`SaveError::IntegrityFailure`] when the payload carries later policy
/// fields and [`SaveError::LegacyChecksumUnverified`] otherwise, and payloads
/// failing domain validation [`SaveError::InvalidPayload`].
pub fn migrate(bytes: &[u8]) -> Result<Vec<u8>, SaveError> {
    let value = parse_json_unique(bytes).map_err(SaveError::InvalidEncoding)?;
    let version = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| SaveError::MigrationFailed("missing schema_version".to_owned()))?;
    if version == u64::from(CURRENT_SCHEMA_VERSION) {
        validate_save_envelope_shape(&value, version)?;
        let envelope: SaveEnvelope = serde_json::from_value(value)
            .map_err(|error| SaveError::InvalidEncoding(error.to_string()))?;
        if envelope.simulation_version != SIMULATION_VERSION {
            return Err(SaveError::IncompatibleSimulationVersion);
        }
        validate(&envelope.payload)?;
        return Ok(bytes.to_vec());
    }
    if version > 1 {
        return Err(SaveError::UnsupportedVersion(version));
    }
    validate_save_envelope_shape(&value, version)?;
    let raw: RawSaveEnvelope<'_> = serde_json::from_slice(bytes)
        .map_err(|error| SaveError::InvalidEncoding(error.to_string()))?;
    if raw.schema_version != version {
        return Err(SaveError::MigrationFailed(
            "schema_version changed while parsing".to_owned(),
        ));
    }
    let mut payload_value = migration::payload_value(raw.payload)?;
    // Raw-byte verification first: the legacy writer hashed the payload exactly
    // as stored, and no typed view of the old Sim shape exists anymore.
    if !migration::verify_raw_checksum(raw.payload, raw.checksum) {
        if has_autonomous_policy_fields(&payload_value) {
            return Err(SaveError::IntegrityFailure);
        }
        return Err(SaveError::LegacyChecksumUnverified(version));
    }
    let version_is_current = raw.simulation_version == SIMULATION_VERSION;
    let version_is_legacy = LEGACY_SIMULATION_VERSIONS.contains(&raw.simulation_version.as_str());
    if !version_is_current && !version_is_legacy {
        return Err(SaveError::IncompatibleSimulationVersion);
    }
    let world_tick = migration::world_tick(&payload_value)?;
    migration::migrate_legacy_sims(&mut payload_value, world_tick)?;
    let context = payload_value
        .get_mut("context")
        .and_then(serde_json::Value::as_object_mut)
        .ok_or_else(|| SaveError::MigrationFailed("legacy payload has no context".to_owned()))?;
    let context_version = context
        .get("version")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    if context_version == SIMULATION_VERSION
        || LEGACY_SIMULATION_VERSIONS.contains(&context_version)
    {
        context.insert(
            "version".to_owned(),
            serde_json::Value::String(SIMULATION_VERSION.to_owned()),
        );
    }
    let payload = if version == 0 {
        let legacy: SavePayloadV0 = serde_json::from_value(payload_value)
            .map_err(|error| SaveError::InvalidEncoding(error.to_string()))?;
        SavePayload {
            world: legacy.world,
            context: legacy.context,
            district: None,
            streaming: None,
        }
    } else {
        serde_json::from_value::<SavePayload>(payload_value)
            .map_err(|error| SaveError::InvalidEncoding(error.to_string()))?
    };
    validate(&payload)?;
    let payload_bytes = serde_json::to_vec(&payload)
        .map_err(|error| SaveError::InvalidEncoding(error.to_string()))?;
    serde_json::to_vec(&SaveEnvelope {
        schema_version: CURRENT_SCHEMA_VERSION,
        simulation_version: SIMULATION_VERSION.to_owned(),
        checksum: checksum(&payload_bytes),
        payload,
    })
    .map_err(|error| SaveError::InvalidEncoding(error.to_string()))
}

#[derive(Deserialize)]
struct RawSaveEnvelope<'a> {
    schema_version: u64,
    simulation_version: String,
    checksum: u64,
    #[serde(borrow)]
    payload: &'a serde_json::value::RawValue,
}

impl From<migration::MigrationError> for SaveError {
    fn from(error: migration::MigrationError) -> Self {
        Self::MigrationFailed(error.message().to_owned())
    }
}

fn has_autonomous_policy_fields(value: &serde_json::Value) -> bool {
    value
        .get("context")
        .and_then(serde_json::Value::as_object)
        .is_some_and(|context| {
            context.contains_key("autonomous_policy")
                || context.contains_key("autonomous_policy_requests")
                || context.get("autonomous_birth").is_some_and(|birth| {
                    serde_json::to_value(replatform_simulation::AutonomousBirthConfig::default())
                        .map_or(true, |default| *birth != default)
                })
                || context
                    .get("autonomous_birth_last")
                    .and_then(serde_json::Value::as_object)
                    .is_some_and(|births| !births.is_empty())
                || context
                    .get("autonomous_mortality")
                    .is_some_and(|mortality| {
                        serde_json::to_value(
                            replatform_simulation::AutonomousMortalityConfig::default(),
                        )
                        .map_or(true, |default| *mortality != default)
                    })
        })
}

#[derive(Deserialize, Serialize)]
pub(crate) struct SavePayloadV0 {
    pub(crate) world: WorldState,
    pub(crate) context: SimulationContextSnapshot,
}

#[cfg(test)]
#[derive(Deserialize, Serialize)]
pub(crate) struct SaveEnvelopeV0 {
    pub(crate) schema_version: u16,
    pub(crate) simulation_version: String,
    pub(crate) checksum: u64,
    pub(crate) payload: SavePayloadV0,
}

pub fn validate(payload: &SavePayload) -> Result<(), SaveError> {
    let household_ids = payload
        .world
        .households
        .iter()
        .map(|household| household.id)
        .collect::<BTreeSet<_>>();
    if household_ids.len() != payload.world.households.len() {
        return Err(SaveError::InvalidPayload(
            "duplicate HouseholdId".to_owned(),
        ));
    }
    let object_ids = payload
        .world
        .objects
        .iter()
        .map(|object| object.id)
        .collect::<BTreeSet<_>>();
    if object_ids.len() != payload.world.objects.len() {
        return Err(SaveError::InvalidPayload("duplicate ObjectId".to_owned()));
    }
    let sim_ids = payload
        .world
        .sims
        .iter()
        .map(|sim| sim.id)
        .collect::<BTreeSet<_>>();
    if sim_ids.len() != payload.world.sims.len() {
        return Err(SaveError::InvalidPayload("duplicate SimId".to_owned()));
    }
    if !replatform_simulation::has_canonical_sim_order(&payload.world) {
        return Err(SaveError::InvalidPayload(
            "Sims are not in canonical SimId order".to_owned(),
        ));
    }
    let known_birth_ids = sim_ids
        .iter()
        .copied()
        .chain(payload.context.lifecycle.records.keys().copied())
        .collect::<BTreeSet<_>>();
    if payload
        .context
        .autonomous_birth_last
        .iter()
        .any(|(pair, tick)| {
            !known_birth_ids.contains(&pair.0)
                || !known_birth_ids.contains(&pair.1)
                || *tick > payload.world.time.tick
        })
    {
        return Err(SaveError::InvalidPayload(
            "autonomous birth cooldown ledger has invalid endpoint or tick".to_owned(),
        ));
    }
    if payload.context.version != SIMULATION_VERSION {
        return Err(SaveError::InvalidPayload(
            "context version is incompatible".to_owned(),
        ));
    }
    // Validated above; build one context instead of cloning the snapshot for
    // every domain validator.
    let context = SimulationContext::from_snapshot(payload.context.clone());
    if let Some(district) = &payload.district {
        replatform_world::validate_district_layout(district).map_err(|error| {
            SaveError::InvalidPayload(format!("invalid district topology: {error:?}"))
        })?;
    }
    let known_lots = payload
        .district
        .as_ref()
        .map(|district| district.lots.keys().copied().collect::<BTreeSet<_>>());
    validate_work_state(&payload.world, &context)
        .map_err(|error| SaveError::InvalidPayload(error.to_owned()))?;
    replatform_simulation::validate_identity_state(&payload.world, &context)
        .map_err(|error| SaveError::InvalidPayload(error.to_owned()))?;
    validate_economy_state(&payload.world, &context)
        .map_err(|error| SaveError::InvalidPayload(error.to_owned()))?;
    validate_lifecycle_state(&payload.world, &context)
        .map_err(|error| SaveError::InvalidPayload(error.to_owned()))?;
    validate_genealogy_state(&payload.world, &context)
        .map_err(|error| SaveError::InvalidPayload(error.to_owned()))?;
    replatform_simulation::validate_estate_decisions(&payload.world, &context)
        .map_err(|error| SaveError::InvalidPayload(error.to_owned()))?;
    replatform_simulation::validate_population_with_known_lots(
        &payload.world,
        &context,
        known_lots.as_ref(),
    )
    .map_err(|error| SaveError::InvalidPayload(format!("invalid population state: {error:?}")))?;
    replatform_simulation::validate_households(
        &payload.world,
        &payload.context.household_homes,
        known_lots.as_ref(),
    )
    .map_err(|error| SaveError::InvalidPayload(format!("invalid household state: {error:?}")))?;
    for sim in &payload.world.sims {
        if !household_ids.contains(&sim.household) {
            return Err(SaveError::InvalidPayload(
                "Sim references an unknown household".to_owned(),
            ));
        }
        validate_needs(&sim.needs, payload.world.time.tick)
            .map_err(|error| SaveError::InvalidPayload(error.to_owned()))?;
        if sim.actions.len() > MAX_SAVED_ACTIONS {
            return Err(SaveError::InvalidPayload(format!(
                "action queue exceeds {MAX_SAVED_ACTIONS} entries"
            )));
        }
        let mut action_ids = BTreeSet::new();
        for action in &sim.actions {
            if !action_ids.insert(action.id) {
                return Err(SaveError::InvalidPayload(
                    "duplicate action ID in queue".to_owned(),
                ));
            }
            if matches!(
                action.status,
                replatform_simulation::ActionStatus::Queued
                    | replatform_simulation::ActionStatus::Running
            ) && action.remaining_ticks == 0
            {
                return Err(SaveError::InvalidPayload(
                    "active action has no remaining ticks".to_owned(),
                ));
            }
            if action.effect_applied
                && action.status != replatform_simulation::ActionStatus::Completed
            {
                return Err(SaveError::InvalidPayload(
                    "action effect is applied but the action is not completed".to_owned(),
                ));
            }
            if action.id.0 >= sim.next_action_id {
                return Err(SaveError::InvalidPayload(
                    "action ID is not below the Sim next action ID".to_owned(),
                ));
            }
            match action.kind {
                ActionKind::UseObject => {
                    let Some(target) = action.target else {
                        return Err(SaveError::InvalidPayload(
                            "object action has no target".to_owned(),
                        ));
                    };
                    if !object_ids.contains(&target) {
                        return Err(SaveError::InvalidPayload(
                            "action references an unknown object".to_owned(),
                        ));
                    }
                }
                ActionKind::Interact(affordance) => {
                    let Some(target) = action.target else {
                        return Err(SaveError::InvalidPayload(
                            "interact action has no target".to_owned(),
                        ));
                    };
                    let Some(object) = payload
                        .world
                        .objects
                        .iter()
                        .find(|object| object.id == target)
                    else {
                        return Err(SaveError::InvalidPayload(
                            "interact action references an unknown object".to_owned(),
                        ));
                    };
                    let Some(definition) = replatform_simulation::affordance_definition(affordance)
                    else {
                        return Err(SaveError::InvalidPayload(
                            "interact action references an unknown affordance".to_owned(),
                        ));
                    };
                    if object.kind != definition.object_kind {
                        return Err(SaveError::InvalidPayload(
                            "interact affordance does not match the object kind".to_owned(),
                        ));
                    }
                }
                _ => {
                    if action.target.is_some() {
                        return Err(SaveError::InvalidPayload(
                            "non-object action has an object target".to_owned(),
                        ));
                    }
                }
            }
        }
    }
    // Slots are transient and derived from front running actions, so a
    // restored payload must agree with `Sim.actions` instead of carrying a
    // second occupancy owner.
    replatform_simulation::ObjectSlotTable::from_world(&payload.world)
        .validate(&payload.world)
        .map_err(|error| SaveError::InvalidPayload(error.to_owned()))?;
    payload
        .context
        .group_sessions
        .validate(&payload.world)
        .map_err(|error| SaveError::InvalidPayload(error.to_owned()))?;
    if payload
        .world
        .sim_positions
        .keys()
        .any(|sim_id| !sim_ids.contains(sim_id))
        || payload
            .world
            .movements
            .keys()
            .any(|sim_id| !sim_ids.contains(sim_id))
    {
        return Err(SaveError::InvalidPayload(
            "world runtime state references an unknown Sim".to_owned(),
        ));
    }
    if payload
        .world
        .movements
        .values()
        .any(|movement| movement.route.is_empty() || movement.next_step > movement.route.len())
    {
        return Err(SaveError::InvalidPayload(
            "movement state has an invalid route cursor".to_owned(),
        ));
    }
    if payload.context.applied_interaction_order.len() > MAX_SAVED_INTERACTIONS
        || payload.context.applied_interactions.len() > MAX_SAVED_INTERACTIONS
    {
        return Err(SaveError::InvalidPayload(
            "interaction dedup state exceeds bound".to_owned(),
        ));
    }
    if payload.context.autonomous_policy_requests.len()
        > replatform_simulation::AUTONOMOUS_POLICY_REQUEST_CAPACITY
    {
        return Err(SaveError::InvalidPayload(
            "autonomous policy request queue exceeds capacity".to_owned(),
        ));
    }
    if payload.context.autonomous_birth_last.len()
        > replatform_simulation::AUTONOMOUS_BIRTH_PAIR_CAPACITY
    {
        return Err(SaveError::InvalidPayload(
            "autonomous birth cooldown ledger exceeds capacity".to_owned(),
        ));
    }
    validate_sim_map(&sim_ids, payload.context.activities.keys(), "activity")?;
    validate_sim_map(&sim_ids, payload.context.traits.keys(), "trait")?;
    validate_sim_map(&sim_ids, payload.context.identities.keys(), "identity")?;
    validate_sim_map(&sim_ids, payload.context.emotions.keys(), "emotion")?;
    validate_sim_map(&sim_ids, payload.context.sim_lots.keys(), "lot")?;
    for key in payload.context.relationships.keys() {
        if key.0 >= key.1 || !sim_ids.contains(&key.0) || !sim_ids.contains(&key.1) {
            return Err(SaveError::InvalidPayload(
                "relationship key is not canonical or references invalid Sims".to_owned(),
            ));
        }
    }
    validate_social_state(&payload.world, &context)
        .map_err(|error| SaveError::InvalidPayload(error.to_owned()))?;
    if payload.context.traits.values().any(|traits| {
        [
            traits.empathy,
            traits.assertiveness,
            traits.sociability,
            traits.honesty,
            traits.temper,
        ]
        .iter()
        .any(|value| !(-100..=100).contains(value))
    }) || payload
        .context
        .emotions
        .values()
        .flatten()
        .any(|emotion| !(-100..=100).contains(&emotion.intensity))
    {
        return Err(SaveError::InvalidPayload(
            "social state is outside its valid range".to_owned(),
        ));
    }
    for sim_ids_at_tick in payload.context.due_activities.values() {
        validate_sim_map(&sim_ids, sim_ids_at_tick.iter(), "due activity")?;
    }
    for sim_ids_at_tick in payload.context.background_events.values() {
        validate_sim_map(&sim_ids, sim_ids_at_tick.iter(), "background event")?;
    }
    if let Some(streaming) = &payload.streaming {
        // Streaming is runtime state over a loaded topology: restoring it
        // without a district would create region leases without an owner.
        let district = payload.district.as_ref().ok_or_else(|| {
            SaveError::InvalidPayload("streaming state requires a district layout".to_owned())
        })?;
        if streaming
            .regions
            .keys()
            .any(|region_id| !district.regions.contains_key(region_id))
        {
            return Err(SaveError::InvalidPayload(
                "streaming references an unknown district region".to_owned(),
            ));
        }
        if streaming.loaded_count() > streaming.budget {
            return Err(SaveError::InvalidPayload(
                "streaming loaded regions exceed budget".to_owned(),
            ));
        }
        if streaming.regions.values().any(|lease| {
            (lease.lease_count > 0 && lease.status != replatform_world::RegionResidency::Loaded)
                || (lease.status == replatform_world::RegionResidency::Evicting
                    && lease.lease_count != 0)
        }) {
            return Err(SaveError::InvalidPayload(
                "streaming lease/status invariant is invalid".to_owned(),
            ));
        }
    }
    Ok(())
}

fn validate_sim_map<'a, I>(sim_ids: &BTreeSet<SimId>, ids: I, label: &str) -> Result<(), SaveError>
where
    I: IntoIterator<Item = &'a SimId>,
{
    if ids.into_iter().any(|id| !sim_ids.contains(id)) {
        return Err(SaveError::InvalidPayload(format!(
            "{label} references an unknown Sim"
        )));
    }
    Ok(())
}
