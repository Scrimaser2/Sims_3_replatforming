use super::*;
use replatform_simulation::{
    decay_social_state, PopulationEvent, PopulationEventId, PopulationEventKind, SocialDecayReport,
};

#[test]
fn compacted_emotion_boundary_accepts_coherent_expired_and_rejects_tampered() {
    let (mut world, mut context) = fixture();
    world.time.tick = Tick(10);
    // Coherent but expired: expires_at (5) is already past now (10), yet it is
    // after updated_at (0), so maintenance may still remove it later.
    context.emotions.insert(
        SimId(1),
        vec![replatform_simulation::EmotionState {
            kind: replatform_simulation::EmotionKind::Joy,
            intensity: 10,
            updated_at: Tick(0),
            expires_at: Some(Tick(5)),
        }],
    );
    let payload = snapshot(&world, &context, None, None);
    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    assert_eq!(compacted.emotions, context.emotions);
    assert!(materialize_compacted(&compacted).is_ok());

    // Tampered: expiry is not after the update tick -> the compacted
    // boundary must reject instead of silently dropping the emotion.
    let mut tampered = compacted;
    tampered.emotions.get_mut(&SimId(1)).unwrap()[0].expires_at = Some(Tick(0));
    assert!(materialize_compacted(&tampered).is_err());
}

#[test]
fn compacted_roundtrip_preserves_pending_household_split_event() {
    let (mut world, mut context) = fixture();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: VecDeque::new(),
        next_action_id: 1,
    });
    context.population.policy.topology_epoch = Some(1);
    context.population.pending.insert(
        PopulationEventId(1),
        PopulationEvent {
            id: PopulationEventId(1),
            due_tick: Tick(0),
            kind: PopulationEventKind::SplitHousehold {
                source_household: HouseholdId(1),
                member_ids: vec![SimId(2)],
                destination_household: HouseholdId(2),
                destination_home: LotId(2),
                topology_epoch: Some(1),
            },
        },
    );
    context.population.next_event_id = 2;
    let payload = snapshot(&world, &context, None, None);

    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let restored = materialize_compacted(&compacted).unwrap();

    assert_eq!(
        restored.context.population.pending,
        context.population.pending
    );
    assert_eq!(restored.context.population.next_event_id, 2);
}

#[test]
fn compacted_rejects_oversized_autonomous_birth_cooldown_ledger() {
    let (world, mut context) = fixture();
    for index in 0..=replatform_simulation::AUTONOMOUS_BIRTH_PAIR_CAPACITY {
        context.autonomous_birth_last.insert(
            RelationshipKey::new(SimId(index as u64 * 2 + 1), SimId(index as u64 * 2 + 2)).unwrap(),
            Tick(index as u64),
        );
    }
    let payload = snapshot(&world, &context, None, None);

    assert!(compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .is_err());
}

#[test]
fn compacted_rejects_autonomous_birth_cooldown_with_unknown_parent_or_future_tick() {
    let (world, mut context) = fixture();
    context
        .autonomous_birth_last
        .insert(RelationshipKey::new(SimId(1), SimId(99)).unwrap(), Tick(1));
    let payload = snapshot(&world, &context, None, None);

    assert!(compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .is_err());
}

#[test]
fn compacted_roundtrip_materializes_meaningful_state_without_runtime_churn() {
    let (world, mut context) = fixture();
    let _ = context.next_u64();
    let payload = snapshot(&world, &context, None, None);
    let sim_id = world.sims[0].id;
    let historical = vec![HistoricalSummary {
        sim_id,
        household: world.sims[0].household,
        activity: ActivityLevel::Historical,
        last_tick: Tick(10),
    }];
    let events = vec![
        SignificantEvent {
            id: 2,
            tick: Tick(20),
            kind: "milestone".to_owned(),
            subjects: vec![sim_id],
            content_id: Some(ContentId(7)),
        },
        SignificantEvent {
            id: 1,
            tick: Tick(19),
            kind: "arrival".to_owned(),
            subjects: vec![sim_id],
            content_id: None,
        },
    ];
    let compacted = compact(
        &payload,
        historical,
        events,
        CompactionPolicy {
            retain_significant_events: true,
        },
    )
    .unwrap();
    assert_eq!(compacted.significant_events[0].id, 1);
    assert_eq!(compacted.significant_events[1].id, 2);

    let decoded = decode_compacted(&encode_compacted(&compacted).unwrap()).unwrap();
    let materialized = materialize_compacted(&decoded).unwrap();
    assert_eq!(materialized.world.sims[0].id, sim_id);
    assert_eq!(
        materialized.world.sims[0].hunger,
        payload.world.sims[0].hunger
    );
    assert!(materialized.world.sims[0].actions.is_empty());
    assert!(materialized.world.movements.is_empty());
    assert_eq!(materialized.context.activities, payload.context.activities);
    assert_eq!(materialized.context.rng_draws, payload.context.rng_draws);
    assert!(materialized.context.due_activities.is_empty());
    assert!(materialized.context.applied_interactions.is_empty());
}

#[test]
fn legacy_compacted_payload_without_work_effects_uses_empty_ledger() {
    let (world, context) = fixture();
    let payload = snapshot(&world, &context, None, None);
    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let mut legacy =
        serde_json::from_slice::<serde_json::Value>(&encode_compacted(&compacted).unwrap())
            .unwrap();
    legacy[3].as_object_mut().unwrap().remove("work_effects");

    let decoded = decode_compacted(&serde_json::to_vec(&legacy).unwrap()).unwrap();

    assert!(decoded.work_effects.is_empty());
}

#[test]
fn missing_policy_fields_use_defaults_only_with_canonical_checksum() {
    let (world, context) = fixture();
    let compacted = compact(
        &snapshot(&world, &context, None, None),
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let encoded = encode_compacted(&compacted).unwrap();
    let mut legacy: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
    let snapshot = legacy[3].as_object_mut().unwrap();
    snapshot.remove("autonomous_policy");
    snapshot.remove("autonomous_policy_requests");
    snapshot.remove("autonomous_mortality");

    // Positive contract: serde defaults re-create the canonical snapshot, so
    // the stored canonical checksum still verifies.
    let decoded = decode_compacted(&serde_json::to_vec(&legacy).unwrap()).unwrap();
    assert!(decoded.autonomous_policy.enabled_stages.is_empty());
    assert!(decoded.autonomous_policy_requests.is_empty());

    // Negative control: a checksum over the stripped snapshot is the artifact
    // shape the removed fallback used to accept. It is not historical evidence
    // and must be rejected as unverified, not silently accepted.
    let stripped_snapshot_bytes = serde_json::to_vec(&legacy[3]).unwrap();
    legacy[2] = serde_json::json!(checksum(&stripped_snapshot_bytes));
    assert_eq!(
        decode_compacted(&serde_json::to_vec(&legacy).unwrap()),
        Err(CompactionError::LegacyChecksumUnverified(1))
    );
}

#[test]
fn compacted_rejects_policy_tampering_with_field_omitted_checksum() {
    let (world, mut context) = fixture();
    context
        .autonomous_policy
        .enabled_stages
        .insert(replatform_simulation::AutonomousPolicyStage::Career);
    let compacted = compact(
        &snapshot(&world, &context, None, None),
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let mut envelope: serde_json::Value =
        serde_json::from_slice(&encode_compacted(&compacted).unwrap()).unwrap();
    let mut checksum_snapshot = envelope[3].clone();
    checksum_snapshot
        .as_object_mut()
        .unwrap()
        .remove("autonomous_policy");
    checksum_snapshot
        .as_object_mut()
        .unwrap()
        .remove("autonomous_policy_requests");
    checksum_snapshot
        .as_object_mut()
        .unwrap()
        .remove("autonomous_mortality");
    envelope[2] = serde_json::json!(checksum(&serde_json::to_vec(&checksum_snapshot).unwrap()));
    envelope[3]["autonomous_policy"]["max_candidates_per_stage"] = serde_json::json!(1);

    assert!(matches!(
        decode_compacted(&serde_json::to_vec(&envelope).unwrap()),
        Err(CompactionError::InvalidSnapshot(message))
            if message == "compacted checksum mismatch"
    ));
}

#[test]
fn compacted_roundtrip_preserves_populated_relationship_and_disposition() {
    let (mut world, mut context) = fixture();
    world.time = GameTime::new(Tick(12));
    world.sims[0].social_need = Motive::new(0.2, 0.0, GameTime::new(Tick(0)));
    world.sims.push(replatform_simulation::Sim {
        id: SimId(2),
        household: replatform_simulation::HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: replatform_simulation::ActionQueue::new(),
        next_action_id: 1,
    });
    let key = RelationshipKey::new(SimId(1), SimId(2)).unwrap();
    let state = RelationshipState {
        affinity: 25,
        trust: 30,
        respect: 10,
        tension: 0,
        interaction_count: 3,
        last_interaction: Some(Tick(12)),
    };
    context.relationships.insert(key, state);
    let payload = snapshot(&world, &context, None, None);
    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let materialized =
        materialize_compacted(&decode_compacted(&encode_compacted(&compacted).unwrap()).unwrap())
            .unwrap();

    assert_eq!(materialized.context.relationships.get(&key), Some(&state));
    let restored_context =
        replatform_simulation::SimulationContext::from_snapshot(materialized.context.clone());
    assert_eq!(
        replatform_simulation::relationship_disposition(&restored_context, SimId(1), SimId(2)),
        replatform_simulation::RelationshipDisposition::Positive
    );
    assert_eq!(materialized.world.sims[0].social_need.value, 0.2);
}

#[test]
fn compacted_roundtrip_preserves_decay_marker_for_continuation() {
    let (mut world, mut context) = fixture();
    world.time = GameTime::new(Tick(20));
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: VecDeque::new(),
        next_action_id: 1,
    });
    let key = RelationshipKey::new(SimId(1), SimId(2)).unwrap();
    context.relationships.insert(
        key,
        RelationshipState {
            affinity: 10,
            last_interaction: Some(Tick(0)),
            ..RelationshipState::default()
        },
    );
    context.social_decay_last.insert(key, Tick(10));
    let payload = snapshot(&world, &context, None, None);
    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let materialized =
        materialize_compacted(&decode_compacted(&encode_compacted(&compacted).unwrap()).unwrap())
            .unwrap();
    let mut restored_context = SimulationContext::from_snapshot(materialized.context);

    assert_eq!(restored_context.social_decay_last[&key], Tick(10));
    assert_eq!(
        decay_social_state(&mut restored_context, Tick(20), 10, 1).relationships_changed,
        1
    );
    assert_eq!(
        decay_social_state(&mut restored_context, Tick(20), 10, 1),
        SocialDecayReport::default()
    );
}

#[test]
fn compaction_preserves_historical_ids_and_is_idempotent_after_materialization() {
    let (world, context) = fixture();
    let payload = snapshot(&world, &context, None, None);
    let historical = vec![HistoricalSummary {
        sim_id: SimId(900),
        household: replatform_simulation::HouseholdId(900),
        activity: ActivityLevel::Historical,
        last_tick: Tick(40),
    }];
    let events = vec![SignificantEvent {
        id: 3,
        tick: Tick(41),
        kind: "departure".to_owned(),
        subjects: vec![SimId(900)],
        content_id: None,
    }];
    let first = compact(
        &payload,
        historical.clone(),
        events.clone(),
        CompactionPolicy {
            retain_significant_events: true,
        },
    )
    .unwrap();
    let materialized = materialize_compacted(&first).unwrap();
    let second = compact(
        &materialized,
        historical,
        events,
        CompactionPolicy {
            retain_significant_events: true,
        },
    )
    .unwrap();
    assert_eq!(first, second);
}

#[test]
fn compaction_ignores_transient_runtime_churn_and_reports_raw_growth() {
    let (world, context) = fixture();
    let base = snapshot(&world, &context, None, None);
    let mut churned = base.clone();
    churned.world.sims[0]
        .actions
        .push_back(Action::new(ActionId(0), ActionKind::Sleep, 4));
    churned.world.movements.insert(
        world.sims[0].id,
        replatform_simulation::MovementState {
            route: vec![
                replatform_simulation::CellId(1),
                replatform_simulation::CellId(2),
            ],
            next_step: 1,
        },
    );

    let policy = CompactionPolicy::default();
    let first = compact(&base, Vec::new(), Vec::new(), policy).unwrap();
    let second = compact(&churned, Vec::new(), Vec::new(), policy).unwrap();
    assert_eq!(first, second);

    let first_report = compaction_size_report(&base, &first).unwrap();
    let second_report = compaction_size_report(&churned, &second).unwrap();
    assert!(second_report.raw_bytes > first_report.raw_bytes);
    assert_eq!(first_report.compacted_bytes, second_report.compacted_bytes);
}

#[test]
fn compacted_roundtrip_preserves_autonomous_policy_config_and_requests() {
    let (world, mut context) = fixture();
    context.autonomous_policy = replatform_simulation::AutonomousPolicyConfig {
        enabled_stages: [replatform_simulation::AutonomousPolicyStage::Career]
            .into_iter()
            .collect(),
        ..Default::default()
    };
    replatform_simulation::queue_autonomous_policy_request(
        &mut context,
        replatform_simulation::AutonomousPolicyRequest {
            stage: replatform_simulation::AutonomousPolicyStage::Career,
            due_tick: Tick(3),
            kind: replatform_simulation::PopulationEventKind::Deferred {
                subject_id: SimId(1),
                domain: replatform_simulation::PopulationDomain::Career,
            },
        },
    )
    .unwrap();
    let payload = snapshot(&world, &context, None, None);
    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let materialized = materialize_compacted(&compacted).unwrap();

    assert_eq!(
        materialized.context.autonomous_policy,
        context.autonomous_policy
    );
    assert_eq!(
        materialized.context.autonomous_policy_requests,
        context.autonomous_policy_requests
    );
}

#[test]
fn compacted_validation_rejects_oversized_autonomous_policy_queue() {
    let (world, context) = fixture();
    let payload = snapshot(&world, &context, None, None);
    let mut compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    compacted.autonomous_policy_requests = vec![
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
    assert!(encode_compacted(&compacted).is_err());
}

#[test]
fn compacted_codec_rejects_corruption_and_dangling_references() {
    let (world, context) = fixture();
    let payload = snapshot(&world, &context, None, None);
    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let mut encoded = encode_compacted(&compacted).unwrap();
    let last = encoded.len() - 2;
    encoded[last] ^= 1;
    assert!(matches!(
        decode_compacted(&encoded),
        Err(CompactionError::InvalidEncoding(_)) | Err(CompactionError::InvalidSnapshot(_))
    ));

    let mut invalid = compacted.clone();
    invalid
        .sim_positions
        .insert(SimId(999), replatform_simulation::CellId(1));
    assert!(matches!(
        materialize_compacted(&invalid),
        Err(CompactionError::InvalidSnapshot(_))
    ));
    assert!(!compacted.sim_positions.contains_key(&SimId(999)));
}

#[test]
fn compacted_codec_rejects_unknown_schema_and_simulation_versions() {
    let (world, context) = fixture();
    let payload = snapshot(&world, &context, None, None);
    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let unknown_schema = serde_json::to_vec(&(
        CURRENT_COMPACTED_SCHEMA_VERSION + 1,
        SIMULATION_VERSION,
        0_u64,
        compacted.clone(),
    ))
    .unwrap();
    assert_eq!(
        decode_compacted(&unknown_schema),
        Err(CompactionError::UnsupportedVersion(
            CURRENT_COMPACTED_SCHEMA_VERSION + 1
        ))
    );

    let incompatible_simulation = serde_json::to_vec(&(
        CURRENT_COMPACTED_SCHEMA_VERSION,
        "incompatible",
        0_u64,
        compacted,
    ))
    .unwrap();
    assert_eq!(
        decode_compacted(&incompatible_simulation),
        Err(CompactionError::IncompatibleSimulationVersion)
    );
}

#[test]
fn legacy_compacted_sim_without_social_need_uses_social_default() {
    let (world, context) = fixture();
    let payload = snapshot(&world, &context, None, None);
    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let mut legacy = serde_json::to_value(&compacted).unwrap();
    legacy["sims"][0]
        .as_object_mut()
        .unwrap()
        .remove("social_need");
    let decoded: CompactedSnapshot = serde_json::from_value(legacy).unwrap();

    let materialized = materialize_compacted(&decoded).unwrap();
    let social_need = materialized.world.sims[0].social_need;
    assert_eq!(social_need.value, 1.0);
    assert_eq!(social_need.rate_per_tick, -0.00005);
}

#[test]
fn compacted_roundtrip_preserves_identity_and_rejects_unknown_sim() {
    let (world, mut context) = fixture();
    context.identities.insert(
        SimId(1),
        SimIdentity {
            display_name: "Ada".to_owned(),
        },
    );
    let payload = snapshot(&world, &context, None, None);
    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    assert_eq!(compacted.identities, context.identities);
    let materialized = materialize_compacted(&compacted).unwrap();
    assert_eq!(materialized.context.identities, context.identities);

    let mut tampered = compacted;
    tampered.identities.insert(
        SimId(99),
        SimIdentity {
            display_name: "Ghost".to_owned(),
        },
    );
    assert!(materialize_compacted(&tampered).is_err());
}
