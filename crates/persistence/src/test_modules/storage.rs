use super::*;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TEMP_ROOT: AtomicU64 = AtomicU64::new(0);

fn temp_root() -> PathBuf {
    let sequence = NEXT_TEMP_ROOT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "replatform-persistence-storage-{}-{sequence}",
        std::process::id()
    ))
}

#[test]
fn durable_store_reports_explicit_platform_and_writer_support_profile() {
    let root = temp_root();
    let store = DurableSaveStore::new(&root).expect("store should initialize");
    let profile = store.support_profile();

    assert_eq!(
        profile.writer_coordination,
        WriterCoordinationPolicy::SerializedCallerOnly
    );
    assert_eq!(
        profile.directory_sync,
        if cfg!(unix) {
            DirectorySyncSupport::UnixImplementationPath
        } else {
            DirectorySyncSupport::UnverifiedPlatform
        }
    );

    fs::remove_dir_all(root).expect("test root should be removable");
}

#[test]
fn durable_store_keeps_incompatible_simulation_version_distinct_from_invalid_payload() {
    let root = temp_root();
    let store = DurableSaveStore::new(&root).expect("store should initialize");
    let (world, context) = fixture();
    store
        .save("typed_errors", snapshot(&world, &context, None, None))
        .expect("valid save should commit");

    let current_path = root.join("typed_errors").join("current.save");
    let valid_bytes = fs::read(&current_path).expect("current save should be readable");
    let mut incompatible: SaveEnvelope = serde_json::from_slice(&valid_bytes).unwrap();
    incompatible.simulation_version = "incompatible".to_owned();
    fs::write(
        &current_path,
        serde_json::to_vec(&incompatible).expect("incompatible envelope should serialize"),
    )
    .expect("incompatible envelope should be written");

    assert!(matches!(
        store.load("typed_errors"),
        Err(StorageError::NoValidGeneration {
            current: CandidateFailure::Save(SaveError::IncompatibleSimulationVersion),
            previous: CandidateFailure::Missing,
        })
    ));

    let mut invalid: SaveEnvelope = serde_json::from_slice(&valid_bytes).unwrap();
    invalid.payload.context.version = "incompatible".to_owned();
    invalid.checksum = checksum(&serde_json::to_vec(&invalid.payload).unwrap());
    fs::write(
        &current_path,
        serde_json::to_vec(&invalid).expect("invalid payload envelope should serialize"),
    )
    .expect("invalid payload envelope should be written");

    assert!(matches!(
        store.load("typed_errors"),
        Err(StorageError::NoValidGeneration {
            current: CandidateFailure::Save(SaveError::InvalidPayload(message)),
            previous: CandidateFailure::Missing,
        }) if message.contains("context version")
    ));

    fs::remove_dir_all(root).expect("test root should be removable");
}

#[test]
fn durable_store_roundtrip_rotates_current_and_previous_generations() {
    let root = temp_root();
    let store = DurableSaveStore::new(&root).expect("store should initialize");
    let (world, context) = fixture();
    let first = snapshot(&world, &context, None, None);
    store
        .save("slot_1", first.clone())
        .expect("first save should commit");

    let mut second = first.clone();
    second.world.time.tick = Tick(7);
    store
        .save("slot_1", second.clone())
        .expect("second save should commit");

    let inspection = store.inspect("slot_1").expect("inspection should succeed");
    assert_eq!(inspection.current, GenerationStatus::Valid);
    assert_eq!(inspection.previous, GenerationStatus::Valid);
    assert!(!inspection.temp_present);

    let loaded = store
        .load("slot_1")
        .expect("current generation should load");
    assert_eq!(loaded.recovery.source, RecoverySource::Current);
    assert_eq!(loaded.state.world, second.world);
    assert_eq!(loaded.state.context.snapshot(), second.context);

    fs::remove_dir_all(root).expect("test root should be removable");
}

#[test]
fn durable_store_recovers_previous_generation_when_current_is_corrupt() {
    let root = temp_root();
    let store = DurableSaveStore::new(&root).expect("store should initialize");
    let (world, context) = fixture();
    let first = snapshot(&world, &context, None, None);
    store
        .save("slot", first.clone())
        .expect("first save should commit");
    let mut second = first.clone();
    second.world.time.tick = Tick(9);
    store
        .save("slot", second)
        .expect("second save should commit");

    fs::write(root.join("slot").join("current.save"), b"truncated")
        .expect("current should corrupt");
    let loaded = store
        .load("slot")
        .expect("previous generation should recover");
    assert_eq!(loaded.recovery.source, RecoverySource::Previous);
    assert_eq!(loaded.state.world, first.world);
    assert!(matches!(
        loaded.recovery.current_failure,
        Some(CandidateFailure::Save(SaveError::InvalidEncoding(_)))
    ));

    fs::remove_dir_all(root).expect("test root should be removable");
}

#[test]
fn durable_store_reports_missing_and_invalid_generations_without_mutation() {
    let root = temp_root();
    let store = DurableSaveStore::new(&root).expect("store should initialize");
    assert!(matches!(
        store.load("missing"),
        Err(StorageError::NoValidGeneration {
            current: CandidateFailure::Missing,
            previous: CandidateFailure::Missing,
        })
    ));

    let slot = root.join("broken");
    fs::create_dir_all(&slot).expect("slot directory should exist");
    fs::write(slot.join("current.save"), b"broken").expect("broken current should be written");
    assert!(matches!(
        store.load("broken"),
        Err(StorageError::NoValidGeneration {
            current: CandidateFailure::Save(SaveError::InvalidEncoding(_)),
            previous: CandidateFailure::Missing,
        })
    ));

    fs::remove_dir_all(root).expect("test root should be removable");
}

#[test]
fn durable_store_validates_slots_and_repairs_stale_temp_without_touching_generations() {
    let root = temp_root();
    let store = DurableSaveStore::new(&root).expect("store should initialize");
    let (world, context) = fixture();
    store
        .save("valid_slot", snapshot(&world, &context, None, None))
        .expect("save should commit");
    assert!(matches!(
        store.save("../escape", snapshot(&world, &context, None, None)),
        Err(StorageError::InvalidSlot(_))
    ));

    let slot = root.join("valid_slot");
    fs::write(slot.join(".save.tmp"), b"stale").expect("stale temp should be written");
    assert!(store.inspect("valid_slot").unwrap().temp_present);
    let mut retry = snapshot(&world, &context, None, None);
    retry.world.time.tick = Tick(11);
    assert!(matches!(
        store.save("valid_slot", retry.clone()),
        Err(StorageError::ConcurrentWriterUnsupported { slot }) if slot == "valid_slot"
    ));
    assert!(store.repair("valid_slot").unwrap().removed_temp);
    assert!(!store.inspect("valid_slot").unwrap().temp_present);
    store
        .save("valid_slot", retry)
        .expect("save should retry after explicit repair");
    assert_eq!(
        store.load("valid_slot").unwrap().recovery.source,
        RecoverySource::Current
    );

    fs::remove_dir_all(root).expect("test root should be removable");
}

#[test]
fn durable_store_preserves_rng_continuation_through_storage_roundtrip() {
    let root = temp_root();
    let store = DurableSaveStore::new(&root).expect("store should initialize");
    let (world, mut context) = fixture();
    let _ = context.next_u64();
    let expected_next = context.next_u64();
    let mut saved_context = SimulationContext::new(SimulationSeed(42));
    let _ = saved_context.next_u64();
    store
        .save("rng", snapshot(&world, &saved_context, None, None))
        .expect("save should commit");

    let mut loaded = store.load("rng").expect("save should load");
    assert_eq!(loaded.state.context.next_u64(), expected_next);
    fs::remove_dir_all(root).expect("test root should be removable");
}

#[test]
fn failed_publish_preserves_valid_previous_when_current_is_corrupt() {
    let root = temp_root();
    let store = DurableSaveStore::new(&root).expect("store should initialize");
    let (world, context) = fixture();
    let first = snapshot(&world, &context, None, None);
    store
        .save("slot", first.clone())
        .expect("first save should commit");

    let mut second = first.clone();
    second.world.time.tick = Tick(4);
    store
        .save("slot", second)
        .expect("second save should commit");
    fs::write(root.join("slot").join("current.save"), b"corrupt").expect("current should corrupt");

    let failing = DurableSaveStore::with_failure(&root, StorageFailurePoint::PublishCurrent)
        .expect("failing store should initialize");
    let mut third = first.clone();
    third.world.time.tick = Tick(8);
    let error = failing
        .save("slot", third)
        .expect_err("publish failure should be returned");
    assert!(matches!(
        error,
        StorageError::Io {
            operation: "publish current save",
            ..
        }
    ));

    let loaded = store
        .load("slot")
        .expect("valid previous should remain recoverable");
    assert_eq!(loaded.recovery.source, RecoverySource::Previous);
    assert_eq!(loaded.state.world, first.world);

    fs::remove_dir_all(root).expect("test root should be removable");
}

#[test]
fn injected_commit_failures_preserve_a_valid_generation() {
    let points = [
        (
            StorageFailurePoint::WriteTemporary,
            "write temporary save",
            RecoverySource::Current,
        ),
        (
            StorageFailurePoint::SyncTemporary,
            "sync temporary save",
            RecoverySource::Current,
        ),
        (
            StorageFailurePoint::RotateCurrent,
            "rotate current save",
            RecoverySource::Current,
        ),
        (
            StorageFailurePoint::PublishCurrent,
            "publish current save",
            RecoverySource::Previous,
        ),
        (
            StorageFailurePoint::SyncDirectory,
            "sync storage directory",
            RecoverySource::Current,
        ),
    ];

    for (failure_point, operation, expected_source) in points {
        let root = temp_root();
        let store = DurableSaveStore::new(&root).expect("store should initialize");
        let (world, context) = fixture();
        let first = snapshot(&world, &context, None, None);
        store
            .save("slot", first.clone())
            .expect("baseline save should commit");

        let failing = DurableSaveStore::with_failure(&root, failure_point)
            .expect("failing store should initialize");
        let mut second = first.clone();
        second.world.time.tick = Tick(2);
        let error = failing
            .save("slot", second.clone())
            .expect_err("injected failure should be returned");
        assert!(matches!(
            error,
            StorageError::Io {
                operation: actual,
                message
            } if actual == operation && message == "injected storage failure"
        ));

        let loaded = store
            .load("slot")
            .expect("a valid generation should remain");
        assert_eq!(loaded.recovery.source, expected_source);
        if failure_point == StorageFailurePoint::SyncDirectory {
            assert_eq!(loaded.state.world, second.world);
        } else if expected_source == RecoverySource::Current {
            assert_eq!(loaded.state.world, first.world);
        } else {
            assert_eq!(loaded.state.world, first.world);
            assert!(store.inspect("slot").unwrap().temp_present);
        }

        fs::remove_dir_all(root).expect("test root should be removable");
    }
}
