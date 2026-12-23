use super::*;
use replatform_simulation::{
    advance_action_queues, advance_needs_system, NeedKind, Scheduler, SimulationPhase,
};

/// Inverse of the production migration, written independently: turns a
/// `needs` owner object back into the legacy flat motive fields.
fn demote_needs(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            if let Some(needs) = map.remove("needs") {
                let mut needs = needs.as_object().cloned().expect("needs object");
                let hunger = needs.remove("hunger").expect("hunger motive");
                let social = needs.remove("social").expect("social motive");
                map.insert("hunger".to_owned(), hunger);
                map.insert("social_need".to_owned(), social);
            }
            for child in map.values_mut() {
                demote_needs(child);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                demote_needs(item);
            }
        }
        _ => {}
    }
}

fn legacy_simulation_version() -> &'static str {
    LEGACY_SIMULATION_VERSIONS[0]
}

fn wrap_legacy_payload(payload: serde_json::Value, schema_version: u16) -> Vec<u8> {
    let payload_bytes = serde_json::to_vec(&payload).expect("payload serializes");
    serde_json::to_vec(&serde_json::json!({
        "schema_version": schema_version,
        "simulation_version": legacy_simulation_version(),
        "checksum": checksum(&payload_bytes),
        "payload": payload,
    }))
    .expect("envelope serializes")
}

fn legacy_v1_save_bytes(world: &WorldState, context: &SimulationContext) -> Vec<u8> {
    let payload = snapshot(world, context, None, None);
    let mut value = serde_json::to_value(&payload).expect("payload value");
    demote_needs(&mut value);
    value["context"]["version"] = serde_json::json!(legacy_simulation_version());
    wrap_legacy_payload(value, 1)
}

#[test]
fn legacy_v1_save_migrates_needs_and_reencodes_canonically() {
    let (world, context) = fixture();
    let legacy = legacy_v1_save_bytes(&world, &context);

    let migrated = decode(&legacy).expect("legacy save migrates");
    let time = migrated.world.time;
    let original = &world.sims[0].needs;
    let needs = &migrated.world.sims[0].needs;
    assert_eq!(needs.hunger, original.hunger);
    assert_eq!(needs.social, original.social);
    for kind in [
        NeedKind::Energy,
        NeedKind::Hygiene,
        NeedKind::Bladder,
        NeedKind::Fun,
    ] {
        let motive = needs.get(kind);
        assert_eq!(motive.value, 1.0, "{kind:?} starts satisfied");
        assert_eq!(motive.rate_per_tick, kind.profile().decay_per_tick);
        assert_eq!(
            motive.updated_at, time,
            "{kind:?} is anchored at world time"
        );
    }

    let encoded = encode(migrated.clone()).expect("migrated payload encodes");
    let redecoded = decode(&encoded).expect("re-encoded payload decodes");
    assert_eq!(redecoded.world, migrated.world);
    assert_eq!(encode(redecoded).expect("second encode"), encoded);
}

#[test]
fn migrated_legacy_save_continues_deterministically() {
    let (world, context) = fixture();
    let legacy = legacy_v1_save_bytes(&world, &context);
    let payload = decode(&legacy).expect("legacy save migrates");

    let run = |payload: SavePayload| {
        let restored = restore(payload).expect("migrated payload restores");
        let mut world = restored.world;
        let mut context = restored.context;
        let scheduler = Scheduler::default()
            .with_phase_system(SimulationPhase::Motives, advance_needs_system)
            .with_phase_system(SimulationPhase::Actions, advance_action_queues);
        let mut trace = SimulationTrace::default();
        for _ in 0..5 {
            scheduler.step(&mut world, &mut context, &mut trace);
        }
        (world, trace.replay_hash())
    };

    assert_eq!(run(payload.clone()), run(payload));
}

#[test]
fn raw_migration_rewrites_sims_embedded_in_nested_events() {
    let mut value = serde_json::json!({
        "kind": {
            "Birth": {
                "sim": {
                    "id": 2,
                    "household": 1,
                    "hunger": {"value": 0.4, "rate_per_tick": -0.00001, "updated_at": {"tick": 0}},
                    "actions": [],
                    "next_action_id": 1
                },
                "birth_tick": 0,
                "parents": [1]
            }
        }
    });

    crate::migration::migrate_legacy_sims(&mut value, 7).expect("nested Sim migrates");

    let sim = &value["kind"]["Birth"]["sim"];
    assert_eq!(sim["needs"]["hunger"]["value"], serde_json::json!(0.4));
    assert_eq!(sim["needs"]["social"]["value"], serde_json::json!(1.0));
    assert_eq!(
        sim["needs"]["energy"]["updated_at"]["tick"],
        serde_json::json!(7)
    );
    assert!(sim.get("hunger").is_none());
    assert!(sim.get("social_need").is_none());
}

#[test]
fn legacy_sim_without_social_need_keeps_the_historical_default() {
    let mut value = serde_json::json!({
        "id": 1,
        "household": 1,
        "hunger": {"value": 0.4, "rate_per_tick": -0.00001, "updated_at": {"tick": 0}},
        "actions": [],
        "next_action_id": 1
    });

    crate::migration::migrate_legacy_sims(&mut value, 7).expect("legacy Sim migrates");

    let social = &value["needs"]["social"];
    assert_eq!(social["value"], serde_json::json!(1.0));
    assert_eq!(
        social["rate_per_tick"].as_f64().unwrap() as f32,
        NeedKind::Social.profile().decay_per_tick
    );
    assert_eq!(social["updated_at"]["tick"], serde_json::json!(0));
    // New kinds are anchored at the current world tick, not at the epoch.
    assert_eq!(
        value["needs"]["energy"]["updated_at"]["tick"],
        serde_json::json!(7)
    );
}

#[test]
fn legacy_save_with_tampered_checksum_is_rejected() {
    let (world, context) = fixture();
    let legacy = legacy_v1_save_bytes(&world, &context);
    let mut value: serde_json::Value = serde_json::from_slice(&legacy).unwrap();
    value["payload"]["world"]["time"]["tick"] = serde_json::json!(999);

    assert!(matches!(
        decode(&serde_json::to_vec(&value).unwrap()),
        Err(SaveError::IntegrityFailure)
    ));
}

#[test]
fn legacy_save_with_dual_need_owner_is_rejected() {
    let (world, context) = fixture();
    let payload = snapshot(&world, &context, None, None);
    let mut value = serde_json::to_value(&payload).unwrap();
    demote_needs(&mut value);
    value["context"]["version"] = serde_json::json!(legacy_simulation_version());
    value["world"]["sims"][0]["needs"] = serde_json::json!({});

    assert!(matches!(
        decode(&wrap_legacy_payload(value, 1)),
        Err(SaveError::MigrationFailed(message))
            if message.contains("both needs and legacy fields")
    ));
}

#[test]
fn current_save_with_unknown_need_key_is_rejected() {
    let (world, context) = fixture();
    let encoded = encode(snapshot(&world, &context, None, None)).unwrap();
    let mut value: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
    value["payload"]["world"]["sims"][0]["needs"]["comfort"] =
        serde_json::json!({"value": 1.0, "rate_per_tick": 0.0, "updated_at": {"tick": 0}});

    assert!(matches!(
        decode(&serde_json::to_vec(&value).unwrap()),
        Err(SaveError::InvalidEncoding(_))
    ));
}

#[test]
fn legacy_compacted_v1_migrates_needs() {
    let (world, context) = fixture();
    let payload = snapshot(&world, &context, None, None);
    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .expect("compacts");
    let mut value = serde_json::to_value(&compacted).unwrap();
    demote_needs(&mut value);
    value["schema_version"] = serde_json::json!(1);
    value["simulation_version"] = serde_json::json!(legacy_simulation_version());

    let snapshot_bytes = serde_json::to_vec(&value).unwrap();
    let envelope = serde_json::to_vec(&(
        1_u16,
        legacy_simulation_version(),
        checksum(&snapshot_bytes),
        value,
    ))
    .unwrap();

    let decoded = decode_compacted(&envelope).expect("legacy compacted migrates");
    assert_eq!(decoded.sims[0].needs.hunger, compacted.sims[0].needs.hunger);
    assert_eq!(decoded.sims[0].needs.social, compacted.sims[0].needs.social);
    let reencoded = encode_compacted(&decoded).expect("migrated compacts");
    assert_eq!(decode_compacted(&reencoded).unwrap(), decoded);
}

#[test]
fn legacy_replay_fixture_v2_migrates_needs() {
    let (world, context) = fixture();
    let hunger = world.sims[0].needs.hunger;
    let fixture = ReplayFixture {
        schema_version: CURRENT_REPLAY_FIXTURE_VERSION,
        simulation_version: SIMULATION_VERSION.to_owned(),
        world,
        context: context.snapshot(),
        district: None,
        streaming: None,
        events: Vec::new(),
    };
    let mut value = serde_json::to_value(&fixture).unwrap();
    demote_needs(&mut value);
    value["schema_version"] = serde_json::json!(CURRENT_REPLAY_FIXTURE_VERSION - 1);
    value["simulation_version"] = serde_json::json!(legacy_simulation_version());
    value["context"]["version"] = serde_json::json!(legacy_simulation_version());

    let decoded = decode_replay_fixture(&serde_json::to_vec(&value).unwrap())
        .expect("legacy replay fixture migrates");
    assert_eq!(decoded.schema_version, CURRENT_REPLAY_FIXTURE_VERSION);
    assert_eq!(decoded.simulation_version, SIMULATION_VERSION);
    assert_eq!(decoded.world.sims[0].needs.hunger, hunger);
}
