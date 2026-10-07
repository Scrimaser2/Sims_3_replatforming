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
    let fixture: ReplayFixture = serde_json::from_slice(bytes)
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

fn validate_replay_fixture(fixture: &ReplayFixture) -> Result<(), ReplayFixtureError> {
    if fixture.context.version != fixture.simulation_version {
        return Err(ReplayFixtureError::InvalidPayload(
            "context version is incompatible with replay fixture".to_owned(),
        ));
    }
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SaveError {
    InvalidEncoding(String),
    UnsupportedVersion(u64),
    IncompatibleSimulationVersion,
    MigrationFailed(String),
    PartialRestoreRequiresFullState,
    IntegrityFailure,
    InvalidPayload(String),
}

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
    let envelope_value: serde_json::Value = serde_json::from_slice(&migrated)
        .map_err(|error| SaveError::InvalidEncoding(error.to_string()))?;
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
    let legacy_checksum =
        checksum_without_autonomous_policy(payload_value).map_err(SaveError::InvalidEncoding)?;
    if current_checksum != envelope.checksum
        && (has_autonomous_policy_fields(payload_value) || legacy_checksum != envelope.checksum)
    {
        return Err(SaveError::IntegrityFailure);
    }
    validate(&envelope.payload)?;
    Ok(envelope.payload)
}

#[derive(Debug)]
pub struct RestoredState {
    pub world: WorldState,
    pub context: SimulationContext,
    pub district: Option<DistrictLayout>,
    pub streaming: Option<StreamingState>,
}

pub fn restore(payload: SavePayload) -> Result<RestoredState, SaveError> {
    validate(&payload)?;
    Ok(RestoredState {
        world: payload.world,
        context: SimulationContext::from_snapshot(payload.context),
        district: payload.district,
        streaming: payload.streaming,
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

pub fn migrate(bytes: &[u8]) -> Result<Vec<u8>, SaveError> {
    let value: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|error| SaveError::InvalidEncoding(error.to_string()))?;
    let version = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| SaveError::MigrationFailed("missing schema_version".to_owned()))?;
    match version {
        0 => {
            let legacy_payload_value = value
                .get("payload")
                .cloned()
                .ok_or_else(|| SaveError::MigrationFailed("missing payload".to_owned()))?;
            let legacy: SaveEnvelopeV0 = serde_json::from_value(value)
                .map_err(|error| SaveError::MigrationFailed(error.to_string()))?;
            if legacy.schema_version != 0 || legacy.simulation_version != SIMULATION_VERSION {
                return Err(SaveError::MigrationFailed(
                    "invalid v0 envelope metadata".to_owned(),
                ));
            }
            let current_payload_bytes = serde_json::to_vec(&legacy.payload)
                .map_err(|error| SaveError::MigrationFailed(error.to_string()))?;
            let current_checksum = checksum(&current_payload_bytes);
            let legacy_checksum = checksum_without_autonomous_policy(&legacy_payload_value)
                .map_err(SaveError::MigrationFailed)?;
            if current_checksum != legacy.checksum
                && (has_autonomous_policy_fields(&legacy_payload_value)
                    || legacy_checksum != legacy.checksum)
            {
                return Err(SaveError::IntegrityFailure);
            }
            let payload = SavePayload {
                world: legacy.payload.world,
                context: legacy.payload.context,
                district: None,
                streaming: None,
            };
            let payload_bytes = serde_json::to_vec(&payload)
                .map_err(|error| SaveError::MigrationFailed(error.to_string()))?;
            serde_json::to_vec(&SaveEnvelope {
                schema_version: CURRENT_SCHEMA_VERSION,
                simulation_version: SIMULATION_VERSION.to_owned(),
                checksum: checksum(&payload_bytes),
                payload,
            })
            .map_err(|error| SaveError::MigrationFailed(error.to_string()))
        }
        version if version == u64::from(CURRENT_SCHEMA_VERSION) => Ok(bytes.to_vec()),
        other => Err(SaveError::UnsupportedVersion(other)),
    }
}

fn checksum_without_autonomous_policy(value: &serde_json::Value) -> Result<u64, String> {
    let mut payload = value.clone();
    if let Some(context) = payload
        .get_mut("context")
        .and_then(serde_json::Value::as_object_mut)
    {
        context.remove("autonomous_policy");
        context.remove("autonomous_policy_requests");
        context.remove("autonomous_mortality");
    }
    serde_json::to_vec(&payload)
        .map(|bytes| checksum(&bytes))
        .map_err(|error| error.to_string())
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
    let known_lots = payload
        .district
        .as_ref()
        .map(|district| district.lots.keys().copied().collect::<BTreeSet<_>>());
    validate_work_state(
        &payload.world,
        &SimulationContext::from_snapshot(payload.context.clone()),
    )
    .map_err(|error| SaveError::InvalidPayload(error.to_owned()))?;
    validate_economy_state(
        &payload.world,
        &SimulationContext::from_snapshot(payload.context.clone()),
    )
    .map_err(|error| SaveError::InvalidPayload(error.to_owned()))?;
    validate_lifecycle_state(
        &payload.world,
        &SimulationContext::from_snapshot(payload.context.clone()),
    )
    .map_err(|error| SaveError::InvalidPayload(error.to_owned()))?;
    validate_genealogy_state(
        &payload.world,
        &SimulationContext::from_snapshot(payload.context.clone()),
    )
    .map_err(|error| SaveError::InvalidPayload(error.to_owned()))?;
    replatform_simulation::validate_estate_decisions(
        &payload.world,
        &SimulationContext::from_snapshot(payload.context.clone()),
    )
    .map_err(|error| SaveError::InvalidPayload(error.to_owned()))?;
    replatform_simulation::validate_population_with_known_lots(
        &payload.world,
        &SimulationContext::from_snapshot(payload.context.clone()),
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
        if !sim.hunger.value.is_finite()
            || !(0.0..=1.0).contains(&sim.hunger.value)
            || !sim.hunger.rate_per_tick.is_finite()
            || sim.hunger.updated_at.tick > payload.world.time.tick
        {
            return Err(SaveError::InvalidPayload(
                "motive state is outside its valid range".to_owned(),
            ));
        }
        if !sim.social_need.value.is_finite()
            || !(0.0..=1.0).contains(&sim.social_need.value)
            || !sim.social_need.rate_per_tick.is_finite()
            || sim.social_need.updated_at.tick > payload.world.time.tick
        {
            return Err(SaveError::InvalidPayload(
                "social need state is outside its valid range".to_owned(),
            ));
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
            if action.kind == ActionKind::UseObject {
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
            } else if action.target.is_some() {
                return Err(SaveError::InvalidPayload(
                    "non-object action has an object target".to_owned(),
                ));
            }
        }
    }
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
    validate_sim_map(&sim_ids, payload.context.emotions.keys(), "emotion")?;
    validate_sim_map(&sim_ids, payload.context.sim_lots.keys(), "lot")?;
    for key in payload.context.relationships.keys() {
        if key.0 >= key.1 || !sim_ids.contains(&key.0) || !sim_ids.contains(&key.1) {
            return Err(SaveError::InvalidPayload(
                "relationship key is not canonical or references invalid Sims".to_owned(),
            ));
        }
    }
    validate_social_state(
        &payload.world,
        &SimulationContext::from_snapshot(payload.context.clone()),
    )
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
    if let (Some(district), Some(streaming)) = (&payload.district, &payload.streaming) {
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
