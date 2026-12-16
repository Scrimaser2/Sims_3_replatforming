use super::*;

fn district_with_region(region_id: replatform_world::RegionId) -> DistrictLayout {
    let lot_id = LotId(1);
    let zone_id = replatform_world::ZoneId(1);
    DistrictLayout {
        regions: BTreeMap::from([(
            region_id,
            replatform_world::RegionSnapshot {
                id: region_id,
                lot_ids: vec![lot_id],
                macro_link_ids: Vec::new(),
            },
        )]),
        lots: BTreeMap::from([(
            lot_id,
            replatform_world::Lot {
                id: lot_id,
                region_id,
                building_id: None,
                public_place_id: None,
                zone_id,
            },
        )]),
        zones: BTreeMap::from([(
            zone_id,
            replatform_world::Zone {
                id: zone_id,
                kind: replatform_world::ZoneKind::Public,
            },
        )]),
        ..DistrictLayout::default()
    }
}

fn legacy_v0_value(world: &WorldState, context: &SimulationContext) -> serde_json::Value {
    let payload = SavePayloadV0 {
        world: world.clone(),
        context: context.snapshot(),
    };
    let checksum =
        checksum(&serde_json::to_vec(&payload).expect("legacy payload should serialize"));
    serde_json::to_value(SaveEnvelopeV0 {
        schema_version: 0,
        simulation_version: SIMULATION_VERSION.to_owned(),
        checksum,
        payload,
    })
    .expect("legacy envelope should serialize")
}

#[test]
fn migrate_validates_v0_and_v1_payloads_before_returning() {
    let (world, context) = fixture();

    // Negative control: a consistent v0 artifact migrates.
    let legacy = legacy_v0_value(&world, &context);
    assert!(migrate(&serde_json::to_vec(&legacy).unwrap()).is_ok());

    // v0 with a payload that fails domain validation must not be returned.
    let mut invalid_context = context.snapshot();
    invalid_context.version = "incompatible".to_owned();
    let invalid_payload = SavePayloadV0 {
        world: world.clone(),
        context: invalid_context,
    };
    let invalid = SaveEnvelopeV0 {
        schema_version: 0,
        simulation_version: SIMULATION_VERSION.to_owned(),
        checksum: checksum(&serde_json::to_vec(&invalid_payload).unwrap()),
        payload: invalid_payload,
    };
    assert!(matches!(
        migrate(&serde_json::to_vec(&invalid).unwrap()),
        Err(SaveError::InvalidPayload(message)) if message.contains("context version")
    ));

    // Current envelope: same contract on the v1 path.
    let mut payload = snapshot(&world, &context, None, None);
    payload.context.version = "incompatible".to_owned();
    let envelope = SaveEnvelope {
        schema_version: CURRENT_SCHEMA_VERSION,
        simulation_version: SIMULATION_VERSION.to_owned(),
        checksum: checksum(&serde_json::to_vec(&payload).unwrap()),
        payload,
    };
    assert!(matches!(
        migrate(&serde_json::to_vec(&envelope).unwrap()),
        Err(SaveError::InvalidPayload(message)) if message.contains("context version")
    ));
}

#[test]
fn migrate_uses_shared_error_typing_for_v0_and_v1() {
    let (world, context) = fixture();

    // Undecodable bytes are an encoding error on both paths.
    assert!(matches!(migrate(b"{"), Err(SaveError::InvalidEncoding(_))));

    // Missing version metadata is a migration failure, not an encoding error.
    assert!(matches!(
        migrate(br#"{"payload":{}}"#),
        Err(SaveError::MigrationFailed(_))
    ));

    // Unsupported schema is the same typed error regardless of envelope age.
    assert_eq!(
        migrate(br#"{"schema_version":7,"simulation_version":"x","checksum":0,"payload":{}}"#),
        Err(SaveError::UnsupportedVersion(7))
    );

    // Foreign simulation version is the same typed error on both paths.
    let mut legacy = legacy_v0_value(&world, &context);
    legacy["simulation_version"] = serde_json::json!("incompatible");
    assert_eq!(
        migrate(&serde_json::to_vec(&legacy).unwrap()),
        Err(SaveError::IncompatibleSimulationVersion)
    );

    let mut envelope: SaveEnvelope =
        serde_json::from_slice(&encode(snapshot(&world, &context, None, None)).unwrap()).unwrap();
    envelope.simulation_version = "incompatible".to_owned();
    assert_eq!(
        migrate(&serde_json::to_vec(&envelope).unwrap()),
        Err(SaveError::IncompatibleSimulationVersion)
    );
}

#[test]
fn checked_snapshot_boundary_rejects_foreign_version() {
    let (_world, context) = fixture();
    let snapshot = context.snapshot();
    assert!(try_from_snapshot(snapshot.clone()).is_ok());

    let mut foreign = snapshot;
    foreign.version = "foreign".to_owned();
    assert!(matches!(
        try_from_snapshot(foreign),
        Err(SaveError::IncompatibleSimulationVersion)
    ));
}

#[test]
fn streaming_requires_district_and_is_validated_whenever_present() {
    let (world, context) = fixture();
    let lease = |status, lease_count| replatform_world::RegionLease {
        status,
        lease_count,
        last_interest_tick: 0,
    };

    // Streaming without topology must not restore.
    assert!(matches!(
        encode(snapshot(
            &world,
            &context,
            None,
            Some(replatform_world::StreamingState::default())
        )),
        Err(SaveError::InvalidPayload(message)) if message.contains("requires a district")
    ));
    assert!(matches!(
        restore(SavePayload {
            world: world.clone(),
            context: context.snapshot(),
            district: None,
            streaming: Some(replatform_world::StreamingState::default()),
        }),
        Err(SaveError::InvalidPayload(message)) if message.contains("requires a district")
    ));

    // Lease/status invariants are checked even when the region map is empty of
    // loaded regions.
    let district = district_with_region(replatform_world::RegionId(1));
    let invalid_lease = replatform_world::StreamingState {
        budget: 1,
        regions: BTreeMap::from([(
            replatform_world::RegionId(1),
            lease(replatform_world::RegionResidency::Unloaded, 1),
        )]),
    };
    assert!(matches!(
        encode(snapshot(
            &world,
            &context,
            Some(district.clone()),
            Some(invalid_lease)
        )),
        Err(SaveError::InvalidPayload(message)) if message.contains("lease/status")
    ));

    // An evicting region cannot still own leases.
    let evicting_with_lease = replatform_world::StreamingState {
        budget: 1,
        regions: BTreeMap::from([(
            replatform_world::RegionId(1),
            lease(replatform_world::RegionResidency::Evicting, 1),
        )]),
    };
    assert!(matches!(
        encode(snapshot(
            &world,
            &context,
            Some(district.clone()),
            Some(evicting_with_lease)
        )),
        Err(SaveError::InvalidPayload(message)) if message.contains("lease/status")
    ));

    let over_budget = replatform_world::StreamingState {
        budget: 0,
        regions: BTreeMap::from([(
            replatform_world::RegionId(1),
            lease(replatform_world::RegionResidency::Loaded, 0),
        )]),
    };
    assert!(matches!(
        encode(snapshot(
            &world,
            &context,
            Some(district.clone()),
            Some(over_budget)
        )),
        Err(SaveError::InvalidPayload(message)) if message.contains("exceed budget")
    ));

    // Negative control: a consistent district + streaming state restores.
    // Residency survives restore, but runtime lease counts do not.
    let valid = replatform_world::StreamingState {
        budget: 1,
        regions: BTreeMap::from([(
            replatform_world::RegionId(1),
            lease(replatform_world::RegionResidency::Loaded, 1),
        )]),
    };
    let encoded = encode(snapshot(
        &world,
        &context,
        Some(district.clone()),
        Some(valid),
    ))
    .expect("consistent streaming state should encode");
    let mut restored = restore(decode(&encoded).expect("consistent save should decode"))
        .expect("consistent save should restore");
    assert!(restored.district.is_some());
    let mut streaming = restored
        .streaming
        .take()
        .expect("streaming state should restore");
    assert_eq!(
        streaming.regions[&replatform_world::RegionId(1)].status,
        replatform_world::RegionResidency::Loaded
    );
    assert_eq!(
        streaming.regions[&replatform_world::RegionId(1)].lease_count,
        0,
        "runtime leases are not authoritative across restore"
    );

    // The restored region is evictable and can be leased again by a new owner.
    streaming
        .begin_eviction(replatform_world::RegionId(1))
        .expect("restored region has no runtime lease");
    streaming
        .complete_eviction(replatform_world::RegionId(1), 1)
        .expect("evicting region completes");
    streaming
        .acquire_interest(&district, replatform_world::RegionId(1), 2)
        .expect("new owner can acquire the region");
    assert_eq!(
        streaming.regions[&replatform_world::RegionId(1)].lease_count,
        1
    );

    // Restore is deterministic: the same artifact yields the same normalized state.
    let first = restore(decode(&encoded).unwrap()).unwrap().streaming;
    let second = restore(decode(&encoded).unwrap()).unwrap().streaming;
    assert_eq!(first, second);
}

#[test]
fn district_topology_is_validated_at_persistence_boundary() {
    let (world, context) = fixture();
    let district = district_with_region(replatform_world::RegionId(1));

    // Positive control: a consistent topology encodes.
    assert!(encode(snapshot(&world, &context, Some(district.clone()), None)).is_ok());

    // A region without lots cannot own streaming residency.
    let mut empty_region = district.clone();
    empty_region
        .regions
        .get_mut(&replatform_world::RegionId(1))
        .unwrap()
        .lot_ids
        .clear();
    assert!(matches!(
        encode(snapshot(&world, &context, Some(empty_region.clone()), None)),
        Err(SaveError::InvalidPayload(message))
            if message.contains("invalid district topology")
    ));

    // A lot must belong to an existing region.
    let mut unknown_region = district.clone();
    unknown_region.lots.get_mut(&LotId(1)).unwrap().region_id = replatform_world::RegionId(2);
    assert!(matches!(
        encode(snapshot(&world, &context, Some(unknown_region), None)),
        Err(SaveError::InvalidPayload(message))
            if message.contains("invalid district topology")
    ));

    // One cell cannot be assigned to two lots.
    let mut shared_cell = district.clone();
    shared_cell.lots.insert(
        LotId(2),
        replatform_world::Lot {
            id: LotId(2),
            region_id: replatform_world::RegionId(1),
            building_id: None,
            public_place_id: None,
            zone_id: replatform_world::ZoneId(1),
        },
    );
    shared_cell
        .regions
        .get_mut(&replatform_world::RegionId(1))
        .unwrap()
        .lot_ids
        .push(LotId(2));
    shared_cell.lot_cells.insert(LotId(1), vec![CellId(5)]);
    shared_cell.lot_cells.insert(LotId(2), vec![CellId(5)]);
    assert!(matches!(
        encode(snapshot(&world, &context, Some(shared_cell), None)),
        Err(SaveError::InvalidPayload(message))
            if message.contains("invalid district topology")
    ));

    // The compacted boundary applies the same topology contract.
    let payload = snapshot(&world, &context, Some(district), None);
    let mut compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    compacted.district = Some(empty_region);
    assert!(matches!(
        encode_compacted(&compacted),
        Err(CompactionError::InvalidSnapshot(message))
            if message.contains("invalid compacted district topology")
    ));
}

#[test]
fn action_queue_validation_covers_identity_status_and_bound() {
    let (world, context) = fixture();

    // id must be below next_action_id.
    let mut payload = snapshot(&world, &context, None, None);
    payload.world.sims[0]
        .actions
        .push_back(Action::new(ActionId(1), ActionKind::Sleep, 1));
    payload.world.sims[0].next_action_id = 1;
    assert!(matches!(
        encode(payload),
        Err(SaveError::InvalidPayload(message)) if message.contains("next action ID")
    ));

    // ids must be unique.
    let mut payload = snapshot(&world, &context, None, None);
    payload.world.sims[0]
        .actions
        .push_back(Action::new(ActionId(1), ActionKind::Sleep, 1));
    payload.world.sims[0]
        .actions
        .push_back(Action::new(ActionId(1), ActionKind::Sleep, 1));
    payload.world.sims[0].next_action_id = 2;
    assert!(matches!(
        encode(payload),
        Err(SaveError::InvalidPayload(message)) if message.contains("duplicate action ID")
    ));

    // An applied effect requires a completed action.
    let mut payload = snapshot(&world, &context, None, None);
    let mut inconsistent = Action::new(ActionId(1), ActionKind::Eat, 1);
    inconsistent.effect_applied = true;
    payload.world.sims[0].actions.push_back(inconsistent);
    payload.world.sims[0].next_action_id = 2;
    assert!(matches!(
        encode(payload),
        Err(SaveError::InvalidPayload(message)) if message.contains("effect is applied")
    ));

    // The queue length has an explicit bound.
    let mut payload = snapshot(&world, &context, None, None);
    for id in 0..=MAX_SAVED_ACTIONS as u64 {
        payload.world.sims[0]
            .actions
            .push_back(Action::new(ActionId(id), ActionKind::Sleep, 1));
    }
    payload.world.sims[0].next_action_id = MAX_SAVED_ACTIONS as u64 + 1;
    assert!(matches!(
        encode(payload),
        Err(SaveError::InvalidPayload(message)) if message.contains("action queue exceeds")
    ));

    // Negative control: a completed action that applied its effect is valid.
    let mut payload = snapshot(&world, &context, None, None);
    let mut completed = Action::new(ActionId(1), ActionKind::Eat, 0);
    completed.status = replatform_simulation::ActionStatus::Completed;
    completed.effect_applied = true;
    payload.world.sims[0].actions.push_back(completed);
    payload.world.sims[0].next_action_id = 2;
    assert!(encode(payload).is_ok());
}

#[test]
fn save_envelope_unknown_fields_are_version_scoped() {
    let (world, context) = fixture();
    let encoded = encode(snapshot(&world, &context, None, None)).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&encoded).unwrap();

    // Negative control: the canonical envelope decodes.
    assert!(decode(&encoded).is_ok());

    // Current-version envelope fields are closed.
    let mut unknown_envelope = value.clone();
    unknown_envelope["unexpected"] = serde_json::json!(true);
    assert!(matches!(
        decode(&serde_json::to_vec(&unknown_envelope).unwrap()),
        Err(SaveError::InvalidEncoding(message))
            if message.contains("unknown save envelope field")
    ));

    // v0 gets the same envelope policy, with its own payload field set.
    let mut legacy = legacy_v0_value(&world, &context);
    legacy["unexpected"] = serde_json::json!(true);
    assert!(matches!(
        migrate(&serde_json::to_vec(&legacy).unwrap()),
        Err(SaveError::InvalidEncoding(message))
            if message.contains("unknown save envelope field")
                && message.contains("schema version 0")
    ));

    // A v1-only payload field is unknown for v0.
    let mut legacy = legacy_v0_value(&world, &context);
    legacy["payload"]["district"] = serde_json::Value::Null;
    assert!(matches!(
        migrate(&serde_json::to_vec(&legacy).unwrap()),
        Err(SaveError::InvalidEncoding(message))
            if message.contains("unknown save payload field `district`")
    ));

    // Nested unknown fields stay forward compatible: the policy is bounded to
    // the envelope and payload keys.
    let mut nested = value.clone();
    nested["payload"]["context"]["future_field"] = serde_json::json!(1);
    assert!(decode(&serde_json::to_vec(&nested).unwrap()).is_ok());

    // A newer schema with new fields is reported as unsupported, not as an
    // unknown field of the current version.
    let mut future = value;
    future["schema_version"] = serde_json::json!(CURRENT_SCHEMA_VERSION + 1);
    future["future_envelope_field"] = serde_json::json!(1);
    assert!(matches!(
        decode(&serde_json::to_vec(&future).unwrap()),
        Err(SaveError::UnsupportedVersion(version))
            if version == u64::from(CURRENT_SCHEMA_VERSION) + 1
    ));
}

#[test]
fn duplicate_json_keys_are_rejected_before_serde_collapses_them() {
    let (world, context) = fixture();
    let encoded = encode(snapshot(&world, &context, None, None)).unwrap();
    let text = String::from_utf8(encoded).unwrap();

    // Negative control: the canonical document has no duplicate keys.
    assert!(decode(text.as_bytes()).is_ok());

    // Duplicate inside a nested payload object.
    let duplicated_seed = text.replacen("\"seed\":", "\"seed\":1,\"seed\":", 1);
    assert!(matches!(
        decode(duplicated_seed.as_bytes()),
        Err(SaveError::InvalidEncoding(message))
            if message.contains("duplicate JSON object key `seed`")
    ));

    // Duplicate at the envelope level.
    let duplicated_envelope = text.replacen(
        "\"schema_version\":",
        "\"schema_version\":1,\"schema_version\":",
        1,
    );
    assert!(matches!(
        decode(duplicated_envelope.as_bytes()),
        Err(SaveError::InvalidEncoding(message))
            if message.contains("duplicate JSON object key `schema_version`")
    ));
}

#[test]
fn replay_fixture_validation_rejects_tampered_event_lifecycles() {
    let (world, context) = fixture();
    let fixture = ReplayFixture {
        schema_version: CURRENT_REPLAY_FIXTURE_VERSION,
        simulation_version: SIMULATION_VERSION.to_owned(),
        world,
        context: context.snapshot(),
        district: None,
        streaming: None,
        events: vec![
            ReplayExternalEvent::InteractionIntent {
                tick: Tick(0),
                interaction_id: replatform_simulation::InteractionId(1),
                actor: SimId(1),
                target: SimId(2),
                kind: replatform_simulation::SocialInteractionKind::Greet,
            },
            ReplayExternalEvent::InteractionReservation {
                tick: Tick(0),
                interaction_id: replatform_simulation::InteractionId(1),
                actor: SimId(1),
                target: SimId(2),
            },
            ReplayExternalEvent::InteractionOutcome {
                tick: Tick(2),
                interaction_id: replatform_simulation::InteractionId(1),
                actor: SimId(1),
                target: SimId(2),
                outcome: replatform_simulation::ReplayInteractionOutcome::Completed,
            },
            ReplayExternalEvent::InteractionCleanup {
                tick: Tick(2),
                interaction_id: replatform_simulation::InteractionId(1),
                actor: SimId(1),
                target: SimId(2),
                reason: replatform_simulation::ReplayInteractionCleanup::Completed,
            },
        ],
    };

    // Negative control: a consistent fixture roundtrips.
    let encoded = encode_replay_fixture(&fixture).expect("consistent fixture should encode");
    assert_eq!(decode_replay_fixture(&encoded).unwrap(), fixture);

    // Tampered participant identity.
    let mut tampered = fixture.clone();
    if let ReplayExternalEvent::InteractionOutcome { actor, .. } = &mut tampered.events[2] {
        *actor = SimId(3);
    }
    let tampered_bytes = serde_json::to_vec(&tampered).unwrap();
    assert!(matches!(
        decode_replay_fixture(&tampered_bytes),
        Err(ReplayFixtureError::InvalidPayload(message))
            if message.contains("different participants")
    ));

    // Tampered order: cleanup before outcome.
    let mut reordered = fixture.clone();
    reordered.events.swap(2, 3);
    assert!(matches!(
        encode_replay_fixture(&reordered),
        Err(ReplayFixtureError::InvalidPayload(message)) if message.contains("out of order")
    ));

    // Tampered navigation request tick.
    let mut navigation = fixture.clone();
    navigation
        .events
        .push(ReplayExternalEvent::NavigationRequest {
            tick: Tick(5),
            sim_id: SimId(1),
            origin: replatform_simulation::CellId(1),
            target: replatform_simulation::CellId(2),
            request_tick: Tick(6),
            request_sequence: 0,
            action_id: None,
        });
    assert!(matches!(
        encode_replay_fixture(&navigation),
        Err(ReplayFixtureError::InvalidPayload(message)) if message.contains("future")
    ));

    // Tampered reservation decision.
    let mut decision = fixture.clone();
    decision
        .events
        .push(ReplayExternalEvent::ReservationDecision {
            tick: Tick(3),
            winner: SimId(1),
            preempted: vec![SimId(1), SimId(2), SimId(2)],
        });
    assert!(matches!(
        encode_replay_fixture(&decision),
        Err(ReplayFixtureError::InvalidPayload(message))
            if message.contains("inconsistent participants")
    ));

    // Tampered streaming transition against a saved topology.
    let mut streaming = fixture.clone();
    streaming.district = Some(district_with_region(replatform_world::RegionId(1)));
    streaming
        .events
        .push(ReplayExternalEvent::StreamingTransition {
            tick: Tick(3),
            region_id: replatform_world::RegionId(9),
            transition: replatform_simulation::ReplayStreamingTransition::Requested,
        });
    assert!(matches!(
        encode_replay_fixture(&streaming),
        Err(ReplayFixtureError::InvalidPayload(message))
            if message.contains("unknown district region")
    ));
}

#[test]
fn replay_fixture_decode_rejects_duplicate_json_keys() {
    let (world, context) = fixture();
    let fixture = ReplayFixture {
        schema_version: CURRENT_REPLAY_FIXTURE_VERSION,
        simulation_version: SIMULATION_VERSION.to_owned(),
        world,
        context: context.snapshot(),
        district: None,
        streaming: None,
        events: Vec::new(),
    };
    let encoded = encode_replay_fixture(&fixture).unwrap();
    let text = String::from_utf8(encoded).unwrap();
    assert!(decode_replay_fixture(text.as_bytes()).is_ok());

    let duplicated = text.replacen("\"seed\":", "\"seed\":1,\"seed\":", 1);
    assert!(matches!(
        decode_replay_fixture(duplicated.as_bytes()),
        Err(ReplayFixtureError::InvalidEncoding(message))
            if message.contains("duplicate JSON object key `seed`")
    ));
}

#[test]
fn compacted_decode_rejects_duplicate_json_keys() {
    let (world, context) = fixture();
    let payload = snapshot(&world, &context, None, None);
    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let encoded = encode_compacted(&compacted).unwrap();
    let text = String::from_utf8(encoded).unwrap();
    assert!(decode_compacted(text.as_bytes()).is_ok());

    let duplicated = text.replacen("\"seed\":", "\"seed\":1,\"seed\":", 1);
    assert!(matches!(
        decode_compacted(duplicated.as_bytes()),
        Err(CompactionError::InvalidEncoding(message))
            if message.contains("duplicate JSON object key `seed`")
    ));
}
