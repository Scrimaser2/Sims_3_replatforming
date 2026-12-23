use super::*;

pub const CURRENT_COMPACTED_SCHEMA_VERSION: u16 = 2;

/// Archival snapshot containing meaningful state without continuation runtime queues.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct CompactedSnapshot {
    pub schema_version: u16,
    pub simulation_version: String,
    pub time: GameTime,
    pub seed: SimulationSeed,
    pub rng_draws: u64,
    pub sims: Vec<CompactedSim>,
    pub households: Vec<Household>,
    pub objects: Vec<WorldObject>,
    pub layout: HouseLayout,
    pub sim_positions: BTreeMap<SimId, CellId>,
    pub activities: BTreeMap<SimId, ActivityState>,
    pub sim_lots: BTreeMap<SimId, LotId>,
    #[serde(default)]
    pub household_homes: BTreeMap<HouseholdId, LotId>,
    #[serde(default)]
    pub work_definitions: BTreeMap<WorkUnitId, WorkDefinition>,
    #[serde(default)]
    pub work_assignments: BTreeMap<SimId, CareerId>,
    #[serde(default)]
    pub work_schedules: BTreeMap<ScheduleId, WorkSchedule>,
    #[serde(default)]
    pub due_work: BTreeMap<Tick, BTreeSet<ScheduleId>>,
    #[serde(default)]
    pub applied_work_transitions: BTreeSet<WorkTransitionKey>,
    #[serde(default, with = "replatform_simulation::serde_work_effects")]
    pub work_effects: BTreeMap<WorkTransitionKey, WorkEffect>,
    #[serde(default)]
    pub economy: EconomicState,
    #[serde(default)]
    pub lifecycle: LifecycleState,
    #[serde(default)]
    pub genealogy: GenealogyState,
    #[serde(default)]
    pub population: PopulationState,
    #[serde(default)]
    pub autonomous_policy: replatform_simulation::AutonomousPolicyConfig,
    #[serde(default)]
    pub autonomous_policy_requests: Vec<replatform_simulation::AutonomousPolicyRequest>,
    #[serde(default)]
    pub autonomous_career: replatform_simulation::AutonomousCareerConfig,
    #[serde(default)]
    pub autonomous_birth: replatform_simulation::AutonomousBirthConfig,
    #[serde(default)]
    pub autonomous_mortality: replatform_simulation::AutonomousMortalityConfig,
    #[serde(default)]
    pub autonomous_birth_last: BTreeMap<RelationshipKey, Tick>,
    #[serde(default)]
    pub estate_decisions: BTreeMap<SimId, replatform_simulation::EstateDecision>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub identities: BTreeMap<SimId, replatform_simulation::SimIdentity>,
    pub traits: BTreeMap<SimId, Traits>,
    pub relationships: BTreeMap<RelationshipKey, RelationshipState>,
    #[serde(default)]
    pub social_decay_last: BTreeMap<RelationshipKey, Tick>,
    pub emotions: BTreeMap<SimId, Vec<EmotionState>>,
    pub district: Option<DistrictLayout>,
    pub historical: Vec<HistoricalSummary>,
    pub significant_events: Vec<SignificantEvent>,
}

/// Stable meaningful state for one current Sim; actions are intentionally omitted.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct CompactedSim {
    pub id: SimId,
    pub household: HouseholdId,
    pub needs: Needs,
    pub next_action_id: u64,
}

/// Domain-provided summary for a Sim that may no longer be in the active runtime set.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct HistoricalSummary {
    pub sim_id: SimId,
    pub household: HouseholdId,
    pub activity: ActivityLevel,
    pub last_tick: Tick,
}

/// Explicitly retained gameplay event; this type is not inferred from `SimulationTrace`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SignificantEvent {
    pub id: u64,
    pub tick: Tick,
    pub kind: String,
    pub subjects: Vec<SimId>,
    pub content_id: Option<ContentId>,
}

/// Policy controlling which explicitly supplied significant events are retained.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct CompactionPolicy {
    pub retain_significant_events: bool,
}

/// Errors raised while validating, encoding, decoding, or materializing a compacted artifact.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CompactionError {
    InvalidEncoding(String),
    UnsupportedVersion(u16),
    IncompatibleSimulationVersion,
    /// The stored checksum does not match the canonical encoding and the
    /// snapshot has no autonomous-policy fields, so it may have been written
    /// by a pre-policy legacy writer. No authentic legacy fixture proves that
    /// format, so it is rejected instead of being accepted through a
    /// self-derived fallback. The value is the schema version that was read.
    ///
    /// Supported artifacts are listed by
    /// [`SUPPORTED_COMPACTED_SCHEMA_VERSIONS`]: their checksum must match the
    /// canonical encoding.
    LegacyChecksumUnverified(u16),
    InvalidSnapshot(String),
}

/// Compacted schema versions this crate can read.
///
/// Version 1 is migrated to version 2 (single `needs` owner). The current
/// version is accepted only when its stored checksum matches the canonical
/// encoding; legacy versions are accepted only when the checksum matches the
/// exact stored payload bytes.
pub const SUPPORTED_COMPACTED_SCHEMA_VERSIONS: &[u16] = &[1, CURRENT_COMPACTED_SCHEMA_VERSION];

/// Raw continuation and compacted encoded byte sizes for one compaction comparison.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompactionSizeReport {
    pub raw_bytes: usize,
    pub compacted_bytes: usize,
}

/// Builds a canonical compacted candidate without mutating the source payload.
pub fn compact(
    payload: &SavePayload,
    mut historical: Vec<HistoricalSummary>,
    significant_events: Vec<SignificantEvent>,
    policy: CompactionPolicy,
) -> Result<CompactedSnapshot, CompactionError> {
    validate(payload)
        .map_err(|error| CompactionError::InvalidSnapshot(format!("source: {error:?}")))?;
    let sim_ids = payload
        .world
        .sims
        .iter()
        .map(|sim| sim.id)
        .collect::<BTreeSet<_>>();
    historical.sort_by_key(|summary| (summary.sim_id, summary.last_tick));
    let mut selected_events = if policy.retain_significant_events {
        significant_events
    } else {
        Vec::new()
    };
    selected_events.sort_by_key(|event| event.id);
    let snapshot = CompactedSnapshot {
        schema_version: CURRENT_COMPACTED_SCHEMA_VERSION,
        simulation_version: SIMULATION_VERSION.to_owned(),
        time: payload.world.time,
        seed: payload.context.seed,
        rng_draws: payload.context.rng_draws,
        sims: payload
            .world
            .sims
            .iter()
            .map(|sim| CompactedSim {
                id: sim.id,
                household: sim.household,
                needs: sim.needs,
                next_action_id: sim.next_action_id,
            })
            .collect(),
        households: payload.world.households.clone(),
        objects: payload.world.objects.clone(),
        layout: payload.world.layout.clone(),
        sim_positions: payload.world.sim_positions.clone(),
        activities: payload.context.activities.clone(),
        sim_lots: payload.context.sim_lots.clone(),
        household_homes: payload.context.household_homes.clone(),
        work_definitions: payload.context.work_definitions.clone(),
        work_assignments: payload.context.work_assignments.clone(),
        work_schedules: payload.context.work_schedules.clone(),
        due_work: payload.context.due_work.clone(),
        applied_work_transitions: payload.context.applied_work_transitions.clone(),
        work_effects: payload.context.work_effects.clone(),
        economy: payload.context.economy.clone(),
        lifecycle: payload.context.lifecycle.clone(),
        genealogy: payload.context.genealogy.clone(),
        population: payload.context.population.clone(),
        autonomous_policy: payload.context.autonomous_policy.clone(),
        autonomous_policy_requests: payload.context.autonomous_policy_requests.clone(),
        autonomous_career: payload.context.autonomous_career.clone(),
        autonomous_birth: payload.context.autonomous_birth.clone(),
        autonomous_mortality: payload.context.autonomous_mortality.clone(),
        autonomous_birth_last: payload.context.autonomous_birth_last.clone(),
        estate_decisions: payload.context.estate_decisions.clone(),
        identities: payload.context.identities.clone(),
        traits: payload.context.traits.clone(),
        relationships: payload.context.relationships.clone(),
        social_decay_last: payload.context.social_decay_last.clone(),
        emotions: payload.context.emotions.clone(),
        district: payload.district.clone(),
        historical,
        significant_events: selected_events,
    };
    validate_compacted(&snapshot, &sim_ids)?;
    Ok(snapshot)
}

/// Encodes a validated compacted snapshot with schema, simulation version, and checksum metadata.
pub fn encode_compacted(snapshot: &CompactedSnapshot) -> Result<Vec<u8>, CompactionError> {
    let sim_ids = snapshot.sims.iter().map(|sim| sim.id).collect();
    validate_compacted(snapshot, &sim_ids)?;
    let payload = serde_json::to_vec(snapshot)
        .map_err(|error| CompactionError::InvalidEncoding(error.to_string()))?;
    let envelope = (
        snapshot.schema_version,
        snapshot.simulation_version.as_str(),
        checksum(&payload),
        snapshot,
    );
    serde_json::to_vec(&envelope)
        .map_err(|error| CompactionError::InvalidEncoding(error.to_string()))
}

/// Decodes and validates a compacted artifact before returning it to callers.
///
/// The envelope is a positional tuple, so the version-scoped unknown-field
/// policy of the save envelope does not apply here. Duplicate object keys are
/// still rejected before serde can collapse them, and fields inside the
/// snapshot remain open for forward compatibility.
pub fn decode_compacted(bytes: &[u8]) -> Result<CompactedSnapshot, CompactionError> {
    let envelope_value = parse_json_unique(bytes).map_err(CompactionError::InvalidEncoding)?;
    let (version, simulation_version, expected_checksum, raw_snapshot): (
        u16,
        String,
        u64,
        &serde_json::value::RawValue,
    ) = serde_json::from_slice(bytes)
        .map_err(|error| CompactionError::InvalidEncoding(error.to_string()))?;
    if version != CURRENT_COMPACTED_SCHEMA_VERSION {
        if version == CURRENT_COMPACTED_SCHEMA_VERSION - 1 {
            return migrate_compacted(
                version,
                &simulation_version,
                expected_checksum,
                raw_snapshot,
            );
        }
        return Err(CompactionError::UnsupportedVersion(version));
    }
    let snapshot: CompactedSnapshot = serde_json::from_str(raw_snapshot.get())
        .map_err(|error| CompactionError::InvalidEncoding(error.to_string()))?;
    if snapshot.schema_version != version {
        return Err(CompactionError::InvalidSnapshot(
            "envelope and snapshot versions differ".to_owned(),
        ));
    }
    if simulation_version != SIMULATION_VERSION || snapshot.simulation_version != SIMULATION_VERSION
    {
        return Err(CompactionError::IncompatibleSimulationVersion);
    }
    let payload = serde_json::to_vec(&snapshot)
        .map_err(|error| CompactionError::InvalidEncoding(error.to_string()))?;
    let current_checksum = checksum(&payload);
    let snapshot_value = envelope_value
        .get(3)
        .ok_or_else(|| CompactionError::InvalidEncoding("missing snapshot".to_owned()))?;
    if current_checksum != expected_checksum {
        // A snapshot with autonomous-policy fields cannot predate them, so a
        // mismatch there is tampering. Without those fields the artifact could
        // be an older writer whose exact bytes are unknown; guessing its
        // checksum would hide real corruption.
        if has_autonomous_policy_fields(snapshot_value) {
            return Err(CompactionError::InvalidSnapshot(
                "compacted checksum mismatch".to_owned(),
            ));
        }
        return Err(CompactionError::LegacyChecksumUnverified(version));
    }
    let sim_ids = snapshot.sims.iter().map(|sim| sim.id).collect();
    validate_compacted(&snapshot, &sim_ids)?;
    Ok(snapshot)
}

/// Migrates a schema-1 compacted snapshot to the single `needs` owner.
///
/// The stored checksum is verified against the exact snapshot bytes before the
/// raw rewrite; afterwards the migrated value is decoded and validated as a
/// current snapshot. No second source of truth is kept for the old fields.
fn migrate_compacted(
    version: u16,
    simulation_version: &str,
    expected_checksum: u64,
    raw_snapshot: &serde_json::value::RawValue,
) -> Result<CompactedSnapshot, CompactionError> {
    if simulation_version != SIMULATION_VERSION
        && !LEGACY_SIMULATION_VERSIONS.contains(&simulation_version)
    {
        return Err(CompactionError::IncompatibleSimulationVersion);
    }
    let mut value = parse_json_unique(raw_snapshot.get().as_bytes())
        .map_err(CompactionError::InvalidEncoding)?;
    if !migration::verify_raw_checksum(raw_snapshot, expected_checksum) {
        if has_autonomous_policy_fields(&value) {
            return Err(CompactionError::InvalidSnapshot(
                "compacted checksum mismatch".to_owned(),
            ));
        }
        return Err(CompactionError::LegacyChecksumUnverified(version));
    }
    let world_tick = value
        .get("time")
        .ok_or_else(|| {
            CompactionError::InvalidSnapshot("compacted snapshot has no time".to_owned())
        })
        .and_then(|time| {
            migration::tick_of(time)
                .map_err(|error| CompactionError::InvalidSnapshot(error.message().to_owned()))
        })?;
    migration::migrate_legacy_sims(&mut value, world_tick)
        .map_err(|error| CompactionError::InvalidSnapshot(error.message().to_owned()))?;
    value["schema_version"] = serde_json::json!(CURRENT_COMPACTED_SCHEMA_VERSION);
    value["simulation_version"] = serde_json::json!(SIMULATION_VERSION);
    let snapshot: CompactedSnapshot = serde_json::from_value(value)
        .map_err(|error| CompactionError::InvalidEncoding(error.to_string()))?;
    let sim_ids = snapshot.sims.iter().map(|sim| sim.id).collect();
    validate_compacted(&snapshot, &sim_ids)?;
    Ok(snapshot)
}

fn has_autonomous_policy_fields(value: &serde_json::Value) -> bool {
    value.as_object().is_some_and(|snapshot| {
        snapshot.contains_key("autonomous_policy")
            || snapshot.contains_key("autonomous_policy_requests")
            || snapshot.get("autonomous_birth").is_some_and(|birth| {
                serde_json::to_value(replatform_simulation::AutonomousBirthConfig::default())
                    .map_or(true, |default| *birth != default)
            })
            || snapshot.get("autonomous_mortality").is_some_and(|mortality| {
                serde_json::to_value(replatform_simulation::AutonomousMortalityConfig::default())
                    .map_or(true, |default| *mortality != default)
            })
            || snapshot
                .get("autonomous_birth_last")
                .and_then(serde_json::Value::as_object)
                .is_some_and(|births| !births.is_empty())
    })
}

/// Rebuilds a valid continuation payload with empty transient runtime structures.
pub fn materialize_compacted(snapshot: &CompactedSnapshot) -> Result<SavePayload, CompactionError> {
    let sim_ids = snapshot.sims.iter().map(|sim| sim.id).collect();
    validate_compacted(snapshot, &sim_ids)?;
    let payload = SavePayload {
        world: WorldState {
            time: snapshot.time,
            sims: snapshot
                .sims
                .iter()
                .map(|sim| Sim {
                    id: sim.id,
                    household: sim.household,
                    needs: sim.needs,
                    actions: VecDeque::new(),
                    next_action_id: sim.next_action_id,
                })
                .collect(),
            households: snapshot.households.clone(),
            objects: snapshot.objects.clone(),
            layout: snapshot.layout.clone(),
            sim_positions: snapshot.sim_positions.clone(),
            movements: BTreeMap::new(),
        },
        context: SimulationContextSnapshot {
            version: snapshot.simulation_version.clone(),
            seed: snapshot.seed,
            rng_draws: snapshot.rng_draws,
            activities: snapshot.activities.clone(),
            due_activities: BTreeMap::new(),
            background_events: BTreeMap::new(),
            sim_lots: snapshot.sim_lots.clone(),
            household_homes: snapshot.household_homes.clone(),
            work_definitions: snapshot.work_definitions.clone(),
            work_assignments: snapshot.work_assignments.clone(),
            work_schedules: snapshot.work_schedules.clone(),
            due_work: snapshot.due_work.clone(),
            applied_work_transitions: snapshot.applied_work_transitions.clone(),
            work_effects: snapshot.work_effects.clone(),
            economy: snapshot.economy.clone(),
            lifecycle: snapshot.lifecycle.clone(),
            genealogy: snapshot.genealogy.clone(),
            population: snapshot.population.clone(),
            traits: snapshot.traits.clone(),
            relationships: snapshot.relationships.clone(),
            social_decay_last: snapshot.social_decay_last.clone(),
            emotions: snapshot.emotions.clone(),
            applied_interactions: BTreeSet::new(),
            applied_interaction_order: VecDeque::new(),
            autonomous_policy: snapshot.autonomous_policy.clone(),
            autonomous_policy_requests: snapshot.autonomous_policy_requests.clone(),
            autonomous_career: snapshot.autonomous_career.clone(),
            autonomous_birth: snapshot.autonomous_birth.clone(),
            autonomous_mortality: snapshot.autonomous_mortality.clone(),
            autonomous_birth_last: snapshot.autonomous_birth_last.clone(),
            estate_decisions: snapshot.estate_decisions.clone(),
            autonomous_decision_tick: None,
            identities: snapshot.identities.clone(),
            // Transient runtime ownership: a compacted continuation has no
            // actions, so it cannot carry group sessions either.
            group_sessions: replatform_simulation::GroupAffordanceSessions::default(),
        },
        district: snapshot.district.clone(),
        streaming: None,
    };
    validate(&payload)
        .map_err(|error| CompactionError::InvalidSnapshot(format!("materialized: {error:?}")))?;
    Ok(payload)
}

/// Measures the existing continuation encoding against the compacted encoding.
pub fn compaction_size_report(
    payload: &SavePayload,
    snapshot: &CompactedSnapshot,
) -> Result<CompactionSizeReport, CompactionError> {
    let raw_bytes = encode(payload.clone())
        .map_err(|error| CompactionError::InvalidSnapshot(format!("source: {error:?}")))?
        .len();
    Ok(CompactionSizeReport {
        raw_bytes,
        compacted_bytes: encode_compacted(snapshot)?.len(),
    })
}

fn validate_compacted(
    snapshot: &CompactedSnapshot,
    sim_ids: &BTreeSet<SimId>,
) -> Result<(), CompactionError> {
    if snapshot.schema_version != CURRENT_COMPACTED_SCHEMA_VERSION {
        return Err(CompactionError::UnsupportedVersion(snapshot.schema_version));
    }
    if snapshot.simulation_version != SIMULATION_VERSION {
        return Err(CompactionError::IncompatibleSimulationVersion);
    }
    if let Some(district) = &snapshot.district {
        replatform_world::validate_district_layout(district).map_err(|error| {
            CompactionError::InvalidSnapshot(format!(
                "invalid compacted district topology: {error:?}"
            ))
        })?;
    }
    if snapshot.autonomous_policy_requests.len()
        > replatform_simulation::AUTONOMOUS_POLICY_REQUEST_CAPACITY
    {
        return Err(CompactionError::InvalidSnapshot(
            "autonomous policy request queue exceeds capacity".to_owned(),
        ));
    }
    if snapshot.autonomous_birth_last.len() > replatform_simulation::AUTONOMOUS_BIRTH_PAIR_CAPACITY
    {
        return Err(CompactionError::InvalidSnapshot(
            "autonomous birth cooldown ledger exceeds capacity".to_owned(),
        ));
    }
    if snapshot.estate_decisions.len() > replatform_simulation::ESTATE_DECISION_CAPACITY {
        return Err(CompactionError::InvalidSnapshot(
            "estate decision state exceeds capacity".to_owned(),
        ));
    }
    for (deceased, decision) in &snapshot.estate_decisions {
        if deceased != &decision.deceased
            || !matches!(
                decision.disposition,
                replatform_simulation::EstateDisposition::RetainHouseholdAssets
                    | replatform_simulation::EstateDisposition::RetainEmptyHousehold
            )
            || sim_ids.contains(deceased)
            || snapshot
                .lifecycle
                .records
                .get(deceased)
                .is_none_or(|record| record.death_tick.is_none())
            || !snapshot
                .households
                .iter()
                .any(|household| household.id == decision.household)
        {
            return Err(CompactionError::InvalidSnapshot(
                "invalid estate decision identity or household".to_owned(),
            ));
        }
        match decision.disposition {
            replatform_simulation::EstateDisposition::RetainHouseholdAssets => {
                // Stable-facts policy (I-4): the beneficiary must be a known
                // Sim (active or with a lifecycle record, e.g. later deceased),
                // but current household membership is application-time only.
                let Some(beneficiary) = decision.beneficiary else {
                    return Err(CompactionError::InvalidSnapshot(
                        "estate decision is missing a beneficiary".to_owned(),
                    ));
                };
                let known = sim_ids.contains(&beneficiary)
                    || snapshot.lifecycle.records.contains_key(&beneficiary);
                if beneficiary == *deceased || !known {
                    return Err(CompactionError::InvalidSnapshot(
                        "invalid estate decision beneficiary".to_owned(),
                    ));
                }
            }
            replatform_simulation::EstateDisposition::RetainEmptyHousehold => {
                if decision.beneficiary.is_some() {
                    return Err(CompactionError::InvalidSnapshot(
                        "invalid empty-household estate decision".to_owned(),
                    ));
                }
            }
            _ => unreachable!("rejected dispositions are handled above"),
        }
    }
    if snapshot
        .sims
        .iter()
        .map(|sim| sim.id)
        .collect::<BTreeSet<_>>()
        .len()
        != snapshot.sims.len()
    {
        return Err(CompactionError::InvalidSnapshot(
            "duplicate compacted Sim id".to_owned(),
        ));
    }
    if !snapshot.sims.windows(2).all(|sims| sims[0].id < sims[1].id) {
        return Err(CompactionError::InvalidSnapshot(
            "compacted Sims are not in canonical SimId order".to_owned(),
        ));
    }
    for sim in &snapshot.sims {
        replatform_simulation::validate_needs(&sim.needs, snapshot.time.tick).map_err(|error| {
            CompactionError::InvalidSnapshot(format!("invalid compacted needs: {error}"))
        })?;
    }
    let known_birth_ids = sim_ids
        .iter()
        .copied()
        .chain(snapshot.lifecycle.records.keys().copied())
        .collect::<BTreeSet<_>>();
    if snapshot.autonomous_birth_last.iter().any(|(pair, tick)| {
        !known_birth_ids.contains(&pair.0)
            || !known_birth_ids.contains(&pair.1)
            || *tick > snapshot.time.tick
    }) {
        return Err(CompactionError::InvalidSnapshot(
            "autonomous birth cooldown ledger has invalid endpoint or tick".to_owned(),
        ));
    }
    let mut economy_context = SimulationContext::new(snapshot.seed);
    economy_context.economy = snapshot.economy.clone();
    economy_context.lifecycle = snapshot.lifecycle.clone();
    economy_context.genealogy = snapshot.genealogy.clone();
    economy_context.population = snapshot.population.clone();
    economy_context.autonomous_policy = snapshot.autonomous_policy.clone();
    economy_context.autonomous_policy_requests = snapshot.autonomous_policy_requests.clone();
    economy_context.autonomous_career = snapshot.autonomous_career.clone();
    economy_context.autonomous_birth = snapshot.autonomous_birth.clone();
    economy_context.autonomous_mortality = snapshot.autonomous_mortality.clone();
    economy_context.autonomous_birth_last = snapshot.autonomous_birth_last.clone();
    economy_context.estate_decisions = snapshot.estate_decisions.clone();
    economy_context.work_definitions = snapshot.work_definitions.clone();
    economy_context.work_schedules = snapshot.work_schedules.clone();
    economy_context.applied_work_transitions = snapshot.applied_work_transitions.clone();
    economy_context.relationships = snapshot.relationships.clone();
    let population_world = WorldState {
        time: snapshot.time,
        sims: snapshot
            .sims
            .iter()
            .map(|sim| Sim {
                id: sim.id,
                household: sim.household,
                needs: sim.needs,
                actions: VecDeque::new(),
                next_action_id: sim.next_action_id,
            })
            .collect(),
        households: snapshot.households.clone(),
        objects: snapshot.objects.clone(),
        layout: snapshot.layout.clone(),
        sim_positions: snapshot.sim_positions.clone(),
        movements: BTreeMap::new(),
    };
    let known_lots = snapshot
        .district
        .as_ref()
        .map(|district| district.lots.keys().copied().collect::<BTreeSet<_>>());
    if replatform_simulation::validate_population_with_known_lots(
        &population_world,
        &economy_context,
        known_lots.as_ref(),
    )
    .is_err()
    {
        return Err(CompactionError::InvalidSnapshot(
            "invalid compacted population state".to_owned(),
        ));
    }
    if replatform_simulation::validate_economy_state(
        &WorldState {
            time: snapshot.time,
            sims: snapshot
                .sims
                .iter()
                .map(|sim| Sim {
                    id: sim.id,
                    household: sim.household,
                    needs: sim.needs,
                    actions: VecDeque::new(),
                    next_action_id: sim.next_action_id,
                })
                .collect(),
            households: snapshot.households.clone(),
            objects: snapshot.objects.clone(),
            layout: snapshot.layout.clone(),
            sim_positions: snapshot.sim_positions.clone(),
            movements: BTreeMap::new(),
        },
        &economy_context,
    )
    .is_err()
    {
        return Err(CompactionError::InvalidSnapshot(
            "invalid compacted economy state".to_owned(),
        ));
    }
    if replatform_simulation::validate_lifecycle_state(
        &WorldState {
            time: snapshot.time,
            sims: snapshot
                .sims
                .iter()
                .map(|sim| Sim {
                    id: sim.id,
                    household: sim.household,
                    needs: sim.needs,
                    actions: VecDeque::new(),
                    next_action_id: sim.next_action_id,
                })
                .collect(),
            households: snapshot.households.clone(),
            objects: snapshot.objects.clone(),
            layout: snapshot.layout.clone(),
            sim_positions: snapshot.sim_positions.clone(),
            movements: BTreeMap::new(),
        },
        &economy_context,
    )
    .is_err()
    {
        return Err(CompactionError::InvalidSnapshot(
            "invalid compacted lifecycle state".to_owned(),
        ));
    }
    if replatform_simulation::validate_genealogy_state(
        &WorldState {
            time: snapshot.time,
            sims: snapshot
                .sims
                .iter()
                .map(|sim| Sim {
                    id: sim.id,
                    household: sim.household,
                    needs: sim.needs,
                    actions: VecDeque::new(),
                    next_action_id: sim.next_action_id,
                })
                .collect(),
            households: snapshot.households.clone(),
            objects: snapshot.objects.clone(),
            layout: snapshot.layout.clone(),
            sim_positions: snapshot.sim_positions.clone(),
            movements: BTreeMap::new(),
        },
        &economy_context,
    )
    .is_err()
    {
        return Err(CompactionError::InvalidSnapshot(
            "invalid compacted genealogy state".to_owned(),
        ));
    }
    if snapshot
        .work_assignments
        .keys()
        .any(|id| !sim_ids.contains(id))
        || snapshot.work_schedules.values().any(|schedule| {
            // Terminal schedules of deceased Sims are retained history (S2);
            // materialization revalidates them through validate_work_state.
            if sim_ids.contains(&schedule.sim_id) {
                return false;
            }
            let retained_terminal = matches!(
                schedule.status,
                replatform_simulation::WorkStatus::Completed
                    | replatform_simulation::WorkStatus::Missed
                    | replatform_simulation::WorkStatus::Interrupted
                    | replatform_simulation::WorkStatus::Unavailable
            ) && snapshot
                .lifecycle
                .records
                .get(&schedule.sim_id)
                .is_some_and(|record| record.death_tick.is_some());
            !retained_terminal
        })
    {
        return Err(CompactionError::InvalidSnapshot(
            "compacted work state references unknown Sim".to_owned(),
        ));
    }
    if snapshot
        .work_definitions
        .iter()
        .any(|(work_unit_id, definition)| *work_unit_id != definition.work_unit_id)
        || snapshot
            .work_schedules
            .iter()
            .any(|(schedule_id, schedule)| *schedule_id != schedule.id)
        || snapshot
            .due_work
            .values()
            .flatten()
            .any(|schedule_id| !snapshot.work_schedules.contains_key(schedule_id))
        || snapshot
            .applied_work_transitions
            .iter()
            .any(|key| !snapshot.work_schedules.contains_key(&key.schedule_id))
        || snapshot
            .work_effects
            .keys()
            .any(|key| !snapshot.applied_work_transitions.contains(key))
        || snapshot
            .work_effects
            .iter()
            .any(|(key, effect)| !replatform_simulation::work_effect_matches(*key, *effect))
    {
        return Err(CompactionError::InvalidSnapshot(
            "invalid compacted work identity or effect reference".to_owned(),
        ));
    }
    let household_ids = snapshot
        .households
        .iter()
        .map(|household| household.id)
        .collect::<BTreeSet<_>>();
    if household_ids.len() != snapshot.households.len()
        || snapshot
            .sims
            .iter()
            .any(|sim| !household_ids.contains(&sim.household))
        || snapshot
            .household_homes
            .keys()
            .any(|household_id| !household_ids.contains(household_id))
    {
        return Err(CompactionError::InvalidSnapshot(
            "invalid compacted household reference".to_owned(),
        ));
    }
    if let Some(district) = &snapshot.district {
        if snapshot
            .household_homes
            .values()
            .any(|lot_id| !district.lots.contains_key(lot_id))
        {
            return Err(CompactionError::InvalidSnapshot(
                "compacted household home references unknown lot".to_owned(),
            ));
        }
    }
    if snapshot
        .sim_positions
        .keys()
        .any(|id| !sim_ids.contains(id))
        || snapshot.activities.keys().any(|id| !sim_ids.contains(id))
        || snapshot.sim_lots.keys().any(|id| !sim_ids.contains(id))
        || snapshot.traits.keys().any(|id| !sim_ids.contains(id))
        || snapshot.identities.keys().any(|id| !sim_ids.contains(id))
        || snapshot.emotions.keys().any(|id| !sim_ids.contains(id))
    {
        return Err(CompactionError::InvalidSnapshot(
            "compacted state references unknown Sim".to_owned(),
        ));
    }
    if snapshot.identities.values().any(|identity| {
        replatform_simulation::validate_persisted_display_name(&identity.display_name).is_err()
    }) {
        return Err(CompactionError::InvalidSnapshot(
            "compacted identity has an invalid display name".to_owned(),
        ));
    }
    if snapshot
        .relationships
        .keys()
        .any(|key| key.0 >= key.1 || !sim_ids.contains(&key.0) || !sim_ids.contains(&key.1))
    {
        return Err(CompactionError::InvalidSnapshot(
            "invalid compacted relationship reference".to_owned(),
        ));
    }
    replatform_simulation::validate_social_components(
        snapshot.time.tick,
        sim_ids,
        &snapshot.relationships,
        &snapshot.social_decay_last,
        &BTreeSet::new(),
        &VecDeque::new(),
    )
    .map_err(|error| CompactionError::InvalidSnapshot(error.to_owned()))?;
    // Emotions are persisted in the compacted snapshot too; validate them at
    // this boundary instead of only on the full save path (TASK-111 /
    // TASK-105 M-S-07c).
    replatform_simulation::validate_emotions(snapshot.time.tick, sim_ids, &snapshot.emotions)
        .map_err(|error| CompactionError::InvalidSnapshot(error.to_owned()))?;
    let historical_sim_ids = snapshot
        .historical
        .iter()
        .map(|summary| summary.sim_id)
        .collect::<BTreeSet<_>>();
    if historical_sim_ids.len() != snapshot.historical.len() {
        return Err(CompactionError::InvalidSnapshot(
            "historical summary has a duplicate Sim id".to_owned(),
        ));
    }
    let known_sim_ids = sim_ids
        .union(&historical_sim_ids)
        .copied()
        .collect::<BTreeSet<_>>();
    if snapshot
        .significant_events
        .windows(2)
        .any(|events| events[0].id >= events[1].id)
        || snapshot.significant_events.iter().any(|event| {
            event.kind.trim().is_empty()
                || event.subjects.iter().any(|id| !known_sim_ids.contains(id))
        })
    {
        return Err(CompactionError::InvalidSnapshot(
            "invalid significant event policy output".to_owned(),
        ));
    }
    Ok(())
}
