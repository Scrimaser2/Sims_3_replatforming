use super::*;

#[test]
fn save_roundtrip_preserves_pending_household_split_event() {
    let (mut world, mut context) = fixture();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        needs: Needs::default(),
        actions: replatform_simulation::ActionQueue::new(),
        next_action_id: 1,
    });
    context.population.policy.topology_epoch = Some(1);
    context.population.pending.insert(
        replatform_simulation::PopulationEventId(1),
        replatform_simulation::PopulationEvent {
            id: replatform_simulation::PopulationEventId(1),
            due_tick: Tick(0),
            kind: replatform_simulation::PopulationEventKind::SplitHousehold {
                source_household: HouseholdId(1),
                member_ids: vec![SimId(2)],
                destination_household: HouseholdId(2),
                destination_home: LotId(2),
                topology_epoch: Some(1),
            },
        },
    );
    context.population.next_event_id = 2;

    let restored =
        restore(decode(&encode(snapshot(&world, &context, None, None)).unwrap()).unwrap()).unwrap();

    assert_eq!(
        restored.context.population.pending,
        context.population.pending
    );
    assert_eq!(restored.context.population.next_event_id, 2);
}

#[test]
fn save_rejects_oversized_autonomous_birth_cooldown_ledger() {
    let (world, mut context) = fixture();
    for index in 0..=replatform_simulation::AUTONOMOUS_BIRTH_PAIR_CAPACITY {
        context.autonomous_birth_last.insert(
            RelationshipKey::new(SimId(index as u64 * 2 + 1), SimId(index as u64 * 2 + 2)).unwrap(),
            Tick(index as u64),
        );
    }

    assert!(encode(snapshot(&world, &context, None, None)).is_err());
}

#[test]
fn save_rejects_autonomous_birth_cooldown_with_unknown_parent_or_future_tick() {
    let (world, mut context) = fixture();
    context
        .autonomous_birth_last
        .insert(RelationshipKey::new(SimId(1), SimId(99)).unwrap(), Tick(1));

    assert!(encode(snapshot(&world, &context, None, None)).is_err());
}

#[test]
fn save_rejects_social_relationship_with_unknown_endpoint() {
    let (world, mut context) = fixture();
    context.relationships.insert(
        RelationshipKey::new(SimId(1), SimId(99)).unwrap(),
        RelationshipState {
            interaction_count: 1,
            last_interaction: Some(Tick(0)),
            ..RelationshipState::default()
        },
    );

    assert!(encode(snapshot(&world, &context, None, None)).is_err());
}

#[test]
fn save_rejects_malformed_applied_social_history() {
    let (mut world, context) = fixture();
    world.time = GameTime::new(Tick(10));
    let mut payload = snapshot(&world, &context, None, None);
    payload.context.applied_interactions =
        BTreeSet::from([replatform_simulation::InteractionId(1)]);
    payload.context.applied_interaction_order = VecDeque::from([
        (Tick(2), replatform_simulation::InteractionId(1)),
        (Tick(1), replatform_simulation::InteractionId(1)),
    ]);

    assert!(encode(payload).is_err());
}

#[test]
fn save_roundtrip_preserves_social_decay_marker() {
    let (mut world, mut context) = fixture();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        needs: Needs::default(),
        actions: replatform_simulation::ActionQueue::new(),
        next_action_id: 1,
    });
    let key = RelationshipKey::new(SimId(1), SimId(2)).unwrap();
    context
        .relationships
        .insert(key, RelationshipState::default());
    context.social_decay_last.insert(key, Tick(0));
    let restored =
        restore(decode(&encode(snapshot(&world, &context, None, None)).unwrap()).unwrap()).unwrap();

    assert_eq!(
        restored.context.social_decay_last,
        context.social_decay_last
    );
}

#[test]
fn save_rejects_decay_marker_older_than_last_interaction() {
    let (mut world, mut context) = fixture();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        needs: Needs::default(),
        actions: replatform_simulation::ActionQueue::new(),
        next_action_id: 1,
    });
    let key = RelationshipKey::new(SimId(1), SimId(2)).unwrap();
    context.relationships.insert(
        key,
        RelationshipState {
            last_interaction: Some(Tick(10)),
            ..RelationshipState::default()
        },
    );
    context.social_decay_last.insert(key, Tick(5));

    assert!(encode(snapshot(&world, &context, None, None)).is_err());
}

#[test]
fn save_rejects_pending_household_event_with_unknown_member() {
    let (world, mut context) = fixture();
    context.population.policy.topology_epoch = Some(1);
    context.population.pending.insert(
        replatform_simulation::PopulationEventId(1),
        replatform_simulation::PopulationEvent {
            id: replatform_simulation::PopulationEventId(1),
            due_tick: Tick(0),
            kind: replatform_simulation::PopulationEventKind::SplitHousehold {
                source_household: HouseholdId(1),
                member_ids: vec![SimId(999)],
                destination_household: HouseholdId(2),
                destination_home: LotId(2),
                topology_epoch: Some(1),
            },
        },
    );
    context.population.next_event_id = 2;

    assert!(encode(snapshot(&world, &context, None, None)).is_err());
}

#[test]
fn save_roundtrip_preserves_autonomous_career_config_and_missing_field_defaults_disabled() {
    let (world, mut context) = fixture();
    context.autonomous_career = replatform_simulation::AutonomousCareerConfig {
        enabled: true,
        max_candidates_per_step: 3,
        max_assignments_per_step: 2,
        schedule_duration_ticks: 9,
        ..Default::default()
    };
    let payload = snapshot(&world, &context, None, None);
    let restored = restore(decode(&encode(payload).unwrap()).unwrap()).unwrap();
    assert_eq!(
        restored.context.autonomous_career,
        context.autonomous_career
    );

    let mut legacy = serde_json::to_value(snapshot(&world, &context, None, None)).unwrap();
    legacy["context"]
        .as_object_mut()
        .unwrap()
        .remove("autonomous_career");
    let economy = legacy["context"]["economy"]
        .as_object_mut()
        .expect("economy object");
    economy.remove("household_debts");
    economy.remove("expense_ledger");
    let decoded: SavePayload = serde_json::from_value(legacy).unwrap();
    assert_eq!(
        decoded.context.autonomous_career,
        replatform_simulation::AutonomousCareerConfig::default()
    );
    assert!(decoded.context.economy.household_debts.is_empty());
    assert!(decoded.context.economy.expense_ledger.is_empty());
    let restored_context =
        replatform_simulation::SimulationContext::from_snapshot(decoded.context.clone());
    assert!(
        replatform_simulation::validate_economy_state(&decoded.world, &restored_context).is_ok(),
        "old save without the new economy fields must load with defaults and validate"
    );
}

#[test]
fn save_roundtrip_preserves_world_and_context_continuation_state() {
    let (world, mut context) = fixture();
    let _ = context.next_u64();
    let payload = snapshot(&world, &context, None, None);
    let encoded = encode(payload).unwrap();
    let decoded = decode(&encoded).unwrap();
    let mut restored = restore(decoded).unwrap();

    assert_eq!(restored.world, world);
    assert_eq!(restored.context.snapshot(), context.snapshot());
    assert_eq!(restored.context.next_u64(), context.next_u64());
}

#[test]
fn save_roundtrip_preserves_populated_relationship_and_disposition() {
    let (mut world, mut context) = fixture();
    world.time = GameTime::new(Tick(12));
    world.sims[0].needs.social =
        replatform_simulation::Motive::new(0.2, 0.0, GameTime::new(Tick(0)));
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        needs: Needs::default(),
        actions: replatform_simulation::ActionQueue::new(),
        next_action_id: 1,
    });
    let key = RelationshipKey::new(SimId(1), SimId(2)).unwrap();
    context.relationships.insert(
        key,
        RelationshipState {
            affinity: 25,
            trust: 30,
            respect: 10,
            tension: 0,
            interaction_count: 3,
            last_interaction: Some(Tick(12)),
        },
    );
    let payload = snapshot(&world, &context, None, None);
    let restored = restore(decode(&encode(payload).unwrap()).unwrap()).unwrap();

    assert_eq!(
        restored.context.relationships.get(&key),
        context.relationships.get(&key)
    );
    assert_eq!(
        replatform_simulation::relationship_disposition(&restored.context, SimId(2), SimId(1)),
        replatform_simulation::RelationshipDisposition::Positive
    );
    assert_eq!(restored.world.sims[0].needs.social.value, 0.2);
}

#[test]
fn save_validation_rejects_oversized_autonomous_policy_queue() {
    let (world, mut context) = fixture();
    context.autonomous_policy_requests = vec![
        replatform_simulation::AutonomousPolicyRequest {
            stage: replatform_simulation::AutonomousPolicyStage::Career,
            due_tick: Tick(0),
            kind: replatform_simulation::PopulationEventKind::Deferred {
                subject_id: SimId(1),
                domain: replatform_simulation::PopulationDomain::Career,
            },
        };
        replatform_simulation::AUTONOMOUS_POLICY_REQUEST_CAPACITY
            + 1
    ];
    assert!(encode(snapshot(&world, &context, None, None)).is_err());
}

#[test]
fn replay_fixture_roundtrip_preserves_versioned_inputs_and_rejects_wrong_version() {
    let (world, context) = fixture();
    let fixture = ReplayFixture {
        schema_version: CURRENT_REPLAY_FIXTURE_VERSION,
        simulation_version: SIMULATION_VERSION.to_owned(),
        world,
        context: context.snapshot(),
        district: None,
        streaming: None,
        events: vec![
            replatform_simulation::ReplayExternalEvent::TerminalOutcome {
                tick: Tick(10),
                sim_id: SimId(1),
                outcome: replatform_simulation::ReplayTerminalOutcome::Success,
            },
            replatform_simulation::ReplayExternalEvent::NavigationRequest {
                tick: Tick(11),
                sim_id: SimId(1),
                origin: replatform_simulation::CellId(1),
                target: replatform_simulation::CellId(2),
                request_tick: Tick(11),
                request_sequence: 0,
                action_id: None,
            },
        ],
    };
    let encoded = encode_replay_fixture(&fixture).expect("fixture should encode");
    let decoded = decode_replay_fixture(&encoded).expect("fixture should decode");
    assert_eq!(decoded, fixture);

    let mut incompatible_simulation = fixture.clone();
    incompatible_simulation.simulation_version = "incompatible".to_owned();
    assert_eq!(
        encode_replay_fixture(&incompatible_simulation),
        Err(ReplayFixtureError::IncompatibleSimulationVersion)
    );

    let mut wrong_version = fixture.clone();
    wrong_version.schema_version = CURRENT_REPLAY_FIXTURE_VERSION + 1;
    assert_eq!(
        encode_replay_fixture(&wrong_version),
        Err(ReplayFixtureError::UnsupportedVersion(
            CURRENT_REPLAY_FIXTURE_VERSION + 1
        ))
    );

    let mut invalid_context = fixture.clone();
    invalid_context.context.version = "incompatible".to_owned();
    assert!(matches!(
        encode_replay_fixture(&invalid_context),
        Err(ReplayFixtureError::InvalidPayload(message))
            if message.contains("context version")
    ));
    let invalid_context_bytes =
        serde_json::to_vec(&invalid_context).expect("invalid fixture should serialize");
    assert!(matches!(
        decode_replay_fixture(&invalid_context_bytes),
        Err(ReplayFixtureError::InvalidPayload(message))
            if message.contains("context version")
    ));

    let mut incompatible_decoded = fixture.clone();
    incompatible_decoded.simulation_version = "incompatible".to_owned();
    let incompatible_bytes =
        serde_json::to_vec(&incompatible_decoded).expect("fixture should serialize");
    assert_eq!(
        decode_replay_fixture(&incompatible_bytes),
        Err(ReplayFixtureError::IncompatibleSimulationVersion)
    );

    let mut wrong_version_decoded = fixture.clone();
    wrong_version_decoded.schema_version = CURRENT_REPLAY_FIXTURE_VERSION + 1;
    let wrong_version_bytes =
        serde_json::to_vec(&wrong_version_decoded).expect("fixture should serialize");
    assert_eq!(
        decode_replay_fixture(&wrong_version_bytes),
        Err(ReplayFixtureError::UnsupportedVersion(
            CURRENT_REPLAY_FIXTURE_VERSION + 1
        ))
    );

    let mut changed_initial = fixture.clone();
    changed_initial.world.sims[0].needs.hunger.value = 0.5;
    assert_ne!(
        encode_replay_fixture(&changed_initial).expect("changed initial state should encode"),
        encode_replay_fixture(&fixture).expect("fixture should encode")
    );

    let mut changed_event = fixture.clone();
    if let replatform_simulation::ReplayExternalEvent::NavigationRequest { target, .. } =
        &mut changed_event.events[1]
    {
        *target = replatform_simulation::CellId(3);
    }
    assert_ne!(
        encode_replay_fixture(&changed_event).expect("changed event should encode"),
        encode_replay_fixture(&fixture).expect("fixture should encode")
    );

    let mut reordered = fixture.clone();
    reordered.events.swap(0, 1);
    assert_ne!(
        encode_replay_fixture(&reordered).expect("reordered fixture should encode"),
        encode_replay_fixture(&fixture).expect("fixture should encode")
    );
}

#[test]
fn replay_fixture_v2_roundtrips_interaction_events_and_rejects_v1_artifacts() {
    let (world, context) = fixture();
    let fixture = ReplayFixture {
        schema_version: CURRENT_REPLAY_FIXTURE_VERSION,
        simulation_version: SIMULATION_VERSION.to_owned(),
        world,
        context: context.snapshot(),
        district: None,
        streaming: None,
        events: vec![
            replatform_simulation::ReplayExternalEvent::InteractionIntent {
                tick: Tick(0),
                interaction_id: replatform_simulation::InteractionId(1),
                actor: SimId(1),
                target: SimId(2),
                kind: replatform_simulation::SocialInteractionKind::Greet,
            },
            replatform_simulation::ReplayExternalEvent::InteractionReservation {
                tick: Tick(0),
                interaction_id: replatform_simulation::InteractionId(1),
                actor: SimId(1),
                target: SimId(2),
            },
            replatform_simulation::ReplayExternalEvent::InteractionOutcome {
                tick: Tick(2),
                interaction_id: replatform_simulation::InteractionId(1),
                actor: SimId(1),
                target: SimId(2),
                outcome: replatform_simulation::ReplayInteractionOutcome::Completed,
            },
            replatform_simulation::ReplayExternalEvent::InteractionCleanup {
                tick: Tick(2),
                interaction_id: replatform_simulation::InteractionId(1),
                actor: SimId(1),
                target: SimId(2),
                reason: replatform_simulation::ReplayInteractionCleanup::Completed,
            },
        ],
    };
    let encoded = encode_replay_fixture(&fixture).expect("v2 fixture should encode");
    assert_eq!(decode_replay_fixture(&encoded).unwrap(), fixture);

    let mut legacy = fixture;
    legacy.schema_version = 1;
    let legacy_bytes = serde_json::to_vec(&legacy).unwrap();
    assert_eq!(
        decode_replay_fixture(&legacy_bytes),
        Err(ReplayFixtureError::UnsupportedVersion(1))
    );
}

#[test]
fn checksum_and_schema_rejections_happen_before_restore() {
    let (world, context) = fixture();
    let payload = snapshot(&world, &context, None, None);
    let encoded = encode(payload).unwrap();
    let mut envelope: SaveEnvelope = serde_json::from_slice(&encoded).unwrap();
    envelope.checksum = envelope.checksum.wrapping_add(1);
    let corrupted = serde_json::to_vec(&envelope).unwrap();
    assert!(matches!(
        decode(&corrupted),
        Err(SaveError::IntegrityFailure)
    ));

    let mut envelope: SaveEnvelope = serde_json::from_slice(&encoded).unwrap();
    envelope.schema_version = CURRENT_SCHEMA_VERSION + 1;
    let future = serde_json::to_vec(&envelope).unwrap();
    assert!(matches!(
        decode(&future),
        Err(SaveError::UnsupportedVersion(version))
            if version == u64::from(CURRENT_SCHEMA_VERSION) + 1
    ));

    let mut oversized: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
    oversized["schema_version"] = serde_json::json!(65_536_u64);
    let oversized = serde_json::to_vec(&oversized).unwrap();
    assert!(matches!(
        decode(&oversized),
        Err(SaveError::UnsupportedVersion(65_536))
    ));

    let current: SaveEnvelope = serde_json::from_slice(&encoded).unwrap();
    let legacy_payload = SavePayloadV0 {
        world: current.payload.world.clone(),
        context: current.payload.context.clone(),
    };
    let legacy = SaveEnvelopeV0 {
        schema_version: 0,
        simulation_version: SIMULATION_VERSION.to_owned(),
        checksum: 0,
        payload: legacy_payload,
    };
    let mut migrated_value = serde_json::to_value(legacy).unwrap();
    let legacy_payload_value = migrated_value["payload"].as_object_mut().unwrap();
    legacy_payload_value["context"]
        .as_object_mut()
        .unwrap()
        .remove("autonomous_mortality");
    legacy_payload_value["context"]
        .as_object_mut()
        .unwrap()
        .remove("autonomous_policy");
    legacy_payload_value["context"]
        .as_object_mut()
        .unwrap()
        .remove("autonomous_policy_requests");
    let legacy_payload_bytes = serde_json::to_vec(&migrated_value["payload"]).unwrap();
    let consistent_checksum = checksum(&legacy_payload_bytes);

    // A checksum that does not match the stored payload bytes stays unverified.
    let unverified = serde_json::to_vec(&migrated_value).unwrap();
    assert!(matches!(
        decode(&unverified),
        Err(SaveError::LegacyChecksumUnverified(0))
    ));

    // A self-consistent legacy artifact is migratable: the checksum covers
    // exactly the stored payload bytes and serde defaults fill the removed
    // policy fields after the raw rewrite.
    migrated_value["checksum"] = serde_json::json!(consistent_checksum);
    let migrated = serde_json::to_vec(&migrated_value).unwrap();
    assert!(decode(&migrated).is_ok());
}

#[test]
fn decode_distinguishes_incompatible_simulation_version_from_invalid_payload() {
    let (world, context) = fixture();
    let encoded = encode(snapshot(&world, &context, None, None)).unwrap();

    let mut incompatible: SaveEnvelope = serde_json::from_slice(&encoded).unwrap();
    incompatible.simulation_version = "incompatible".to_owned();
    assert!(matches!(
        decode(&serde_json::to_vec(&incompatible).unwrap()),
        Err(SaveError::IncompatibleSimulationVersion)
    ));

    let mut invalid: SaveEnvelope = serde_json::from_slice(&encoded).unwrap();
    invalid.payload.context.version = "incompatible".to_owned();
    invalid.checksum = checksum(&serde_json::to_vec(&invalid.payload).unwrap());
    assert!(matches!(
        decode(&serde_json::to_vec(&invalid).unwrap()),
        Err(SaveError::InvalidPayload(message)) if message.contains("context version")
    ));
}

#[test]
fn missing_policy_fields_use_defaults_only_with_canonical_checksum() {
    let (world, context) = fixture();
    let encoded = encode(snapshot(&world, &context, None, None)).unwrap();
    let mut legacy: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
    let payload = legacy["payload"].as_object_mut().unwrap();
    payload["context"]
        .as_object_mut()
        .unwrap()
        .remove("autonomous_policy");
    payload["context"]
        .as_object_mut()
        .unwrap()
        .remove("autonomous_policy_requests");
    payload["context"]
        .as_object_mut()
        .unwrap()
        .remove("autonomous_mortality");

    // Positive contract: serde defaults re-create the canonical payload, so a
    // stored canonical checksum still verifies.
    let restored = decode(&serde_json::to_vec(&legacy).unwrap()).unwrap();
    assert!(restored.context.autonomous_policy.enabled_stages.is_empty());
    assert!(restored.context.autonomous_policy_requests.is_empty());

    // Negative control: a checksum over the stripped payload is the artifact
    // shape the removed fallback used to accept. It is not historical evidence
    // and must be rejected as unverified, not silently accepted.
    let stripped_payload_bytes = serde_json::to_vec(&legacy["payload"]).unwrap();
    legacy["checksum"] = serde_json::json!(checksum(&stripped_payload_bytes));
    assert!(matches!(
        decode(&serde_json::to_vec(&legacy).unwrap()),
        Err(SaveError::LegacyChecksumUnverified(version)) if version == u64::from(CURRENT_SCHEMA_VERSION)
    ));
}

#[test]
fn save_rejects_policy_tampering_with_field_omitted_checksum() {
    let (world, mut context) = fixture();
    context
        .autonomous_policy
        .enabled_stages
        .insert(replatform_simulation::AutonomousPolicyStage::Career);
    let encoded = encode(snapshot(&world, &context, None, None)).unwrap();
    let mut envelope: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
    let mut checksum_payload = envelope["payload"].clone();
    checksum_payload["context"]
        .as_object_mut()
        .unwrap()
        .remove("autonomous_policy");
    checksum_payload["context"]
        .as_object_mut()
        .unwrap()
        .remove("autonomous_policy_requests");
    checksum_payload["context"]
        .as_object_mut()
        .unwrap()
        .remove("autonomous_mortality");
    envelope["checksum"] =
        serde_json::json!(checksum(&serde_json::to_vec(&checksum_payload).unwrap()));
    envelope["payload"]["context"]["autonomous_policy"]["max_candidates_per_stage"] =
        serde_json::json!(1);

    assert!(matches!(
        decode(&serde_json::to_vec(&envelope).unwrap()),
        Err(SaveError::IntegrityFailure)
    ));
}

#[test]
fn save_roundtrip_preserves_opt_in_mortality_config_and_stage() {
    let (world, mut context) = fixture();
    context.autonomous_mortality.max_deaths_per_step = 2;
    context
        .autonomous_policy
        .enabled_stages
        .insert(replatform_simulation::AutonomousPolicyStage::Mortality);

    let restored =
        restore(decode(&encode(snapshot(&world, &context, None, None)).unwrap()).unwrap()).unwrap();

    assert_eq!(
        restored.context.autonomous_mortality,
        context.autonomous_mortality
    );
    assert!(restored
        .context
        .autonomous_policy
        .enabled_stages
        .contains(&replatform_simulation::AutonomousPolicyStage::Mortality));
}

#[test]
fn v0_migration_rejects_policy_tampering_with_field_omitted_checksum() {
    let (world, mut context) = fixture();
    context
        .autonomous_policy
        .enabled_stages
        .insert(replatform_simulation::AutonomousPolicyStage::Career);
    let current = snapshot(&world, &context, None, None);
    let legacy = SaveEnvelopeV0 {
        schema_version: 0,
        simulation_version: SIMULATION_VERSION.to_owned(),
        checksum: 0,
        payload: SavePayloadV0 {
            world: current.world,
            context: current.context,
        },
    };
    let mut envelope: serde_json::Value = serde_json::to_value(legacy).unwrap();
    let mut checksum_payload = envelope["payload"].clone();
    checksum_payload["context"]
        .as_object_mut()
        .unwrap()
        .remove("autonomous_policy");
    checksum_payload["context"]
        .as_object_mut()
        .unwrap()
        .remove("autonomous_policy_requests");
    checksum_payload["context"]
        .as_object_mut()
        .unwrap()
        .remove("autonomous_mortality");
    envelope["checksum"] =
        serde_json::json!(checksum(&serde_json::to_vec(&checksum_payload).unwrap()));
    envelope["payload"]["context"]["autonomous_policy"]["max_candidates_per_stage"] =
        serde_json::json!(1);

    assert!(matches!(
        decode(&serde_json::to_vec(&envelope).unwrap()),
        Err(SaveError::IntegrityFailure)
    ));
}

#[test]
fn invalid_payload_does_not_mutate_live_state() {
    let (mut world, mut context) = fixture();
    let original_world = world.clone();
    let original_context = context.snapshot();
    let mut payload = snapshot(&world, &context, None, None);
    payload.context.traits.insert(SimId(999), Traits::default());

    assert!(restore_into(&mut world, &mut context, payload).is_err());
    assert_eq!(world, original_world);
    assert_eq!(context.snapshot(), original_context);
}

#[test]
fn identity_roundtrips_and_stays_absent_when_empty() {
    let (world, mut context) = fixture();
    let empty = encode(snapshot(&world, &context, None, None)).unwrap();
    let empty_value: serde_json::Value = serde_json::from_slice(&empty).unwrap();
    assert!(empty_value["payload"]["context"]
        .get("identities")
        .is_none());
    assert!(decode(&empty).unwrap().context.identities.is_empty());

    context.identities.insert(
        SimId(1),
        SimIdentity {
            display_name: "Ada".to_owned(),
        },
    );
    let restored =
        restore(decode(&encode(snapshot(&world, &context, None, None)).unwrap()).unwrap()).unwrap();
    assert_eq!(restored.context.identities, context.identities);
}

#[test]
fn save_rejects_unknown_or_malformed_identity() {
    let (world, mut context) = fixture();
    context.identities.insert(
        SimId(99),
        SimIdentity {
            display_name: "Ghost".to_owned(),
        },
    );
    assert!(matches!(
        encode(snapshot(&world, &context, None, None)),
        Err(SaveError::InvalidPayload(_))
    ));

    context.identities.clear();
    context.identities.insert(
        SimId(1),
        SimIdentity {
            display_name: "x".repeat(replatform_simulation::MAX_DISPLAY_NAME_CHARS + 1),
        },
    );
    assert!(matches!(
        encode(snapshot(&world, &context, None, None)),
        Err(SaveError::InvalidPayload(_))
    ));

    context.identities.insert(
        SimId(1),
        SimIdentity {
            display_name: "bad\nname".to_owned(),
        },
    );
    assert!(matches!(
        encode(snapshot(&world, &context, None, None)),
        Err(SaveError::InvalidPayload(_))
    ));
}
