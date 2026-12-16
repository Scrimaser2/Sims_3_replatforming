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
fn rejected_save_preserves_valid_previous_when_current_is_corrupt() {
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
    let slot = root.join("slot");
    let current_path = slot.join("current.save");
    let previous_path = slot.join("previous.save");
    let previous_before = fs::read(&previous_path).expect("previous should be readable");
    fs::write(&current_path, b"corrupt").expect("current should corrupt");
    let corrupt_bytes = fs::read(&current_path).expect("corrupt current should be readable");

    let mut third = first.clone();
    third.world.time.tick = Tick(8);
    let error = store
        .save("slot", third)
        .expect_err("corrupt current should reject the save");
    assert!(matches!(
        error,
        StorageError::CurrentGenerationRejected {
            current: CandidateFailure::Save(SaveError::InvalidEncoding(_)),
        }
    ));

    assert_eq!(
        fs::read(&current_path).expect("current should remain"),
        corrupt_bytes
    );
    assert_eq!(
        fs::read(&previous_path).expect("previous should remain"),
        previous_before
    );
    assert!(!store.inspect("slot").unwrap().temp_present);

    let loaded = store
        .load("slot")
        .expect("valid previous should remain recoverable");
    assert_eq!(loaded.recovery.source, RecoverySource::Previous);
    assert_eq!(loaded.state.world, first.world);

    fs::remove_dir_all(root).expect("test root should be removable");
}

fn expected_io_operation(point: StorageFailurePoint) -> &'static str {
    match point {
        StorageFailurePoint::WriteTemporary => "write temporary save",
        StorageFailurePoint::SyncTemporary => "sync temporary save",
        StorageFailurePoint::RotateCurrent => "rotate current save",
        StorageFailurePoint::PublishCurrent => "publish current save",
        StorageFailurePoint::SyncDirectory => "sync storage directory",
        StorageFailurePoint::SyncCreatedSlotDirectory => "sync created slot directory",
        StorageFailurePoint::SyncRepairDirectory => "sync repaired slot directory",
    }
}

#[test]
fn injected_commit_failures_preserve_a_valid_generation() {
    for failure_point in [
        StorageFailurePoint::WriteTemporary,
        StorageFailurePoint::SyncTemporary,
        StorageFailurePoint::RotateCurrent,
        StorageFailurePoint::PublishCurrent,
        StorageFailurePoint::SyncDirectory,
    ] {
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
        if failure_point == StorageFailurePoint::SyncDirectory {
            assert!(matches!(
                error,
                StorageError::PublishedDurabilityUnconfirmed {
                    operation: "sync storage directory",
                    message,
                } if message == "injected storage failure"
            ));
        } else {
            assert!(matches!(
                error,
                StorageError::Io {
                    operation: actual,
                    message
                } if actual == expected_io_operation(failure_point)
                    && message == "injected storage failure"
            ));
        }

        let inspection = store.inspect("slot").expect("inspection should succeed");
        assert!(
            !inspection.temp_present,
            "failure point {failure_point:?} must not leave a hidden temp"
        );
        let loaded = store
            .load("slot")
            .expect("a valid generation should remain");
        match failure_point {
            StorageFailurePoint::PublishCurrent => {
                assert_eq!(loaded.recovery.source, RecoverySource::Previous);
                assert_eq!(loaded.state.world, first.world);
                assert_eq!(inspection.current, GenerationStatus::Missing);
                assert_eq!(inspection.previous, GenerationStatus::Valid);
            }
            StorageFailurePoint::SyncDirectory => {
                assert_eq!(loaded.recovery.source, RecoverySource::Current);
                assert_eq!(loaded.state.world, second.world);
                assert_eq!(inspection.current, GenerationStatus::Valid);
                assert_eq!(inspection.previous, GenerationStatus::Valid);
            }
            _ => {
                assert_eq!(loaded.recovery.source, RecoverySource::Current);
                assert_eq!(loaded.state.world, first.world);
                assert_eq!(inspection.current, GenerationStatus::Valid);
            }
        }

        // No manual repair is needed: the failed call left no blocking temp.
        assert!(!store.repair("slot").unwrap().removed_temp);
        store
            .save("slot", second.clone())
            .expect("retry should commit without repair");
        assert_eq!(
            store.load("slot").unwrap().recovery.source,
            RecoverySource::Current
        );

        fs::remove_dir_all(root).expect("test root should be removable");
    }
}

#[test]
fn rejected_save_preserves_unsupported_current_and_previous_generations() {
    let root = temp_root();
    let store = DurableSaveStore::new(&root).expect("store should initialize");
    let (world, context) = fixture();
    let first = snapshot(&world, &context, None, None);
    store
        .save("slot", first.clone())
        .expect("first save should commit");
    let mut second = first.clone();
    second.world.time.tick = Tick(5);
    store
        .save("slot", second)
        .expect("second save should commit");

    let slot = root.join("slot");
    let current_path = slot.join("current.save");
    let previous_path = slot.join("previous.save");
    let valid_current = fs::read(&current_path).expect("current should be readable");
    let previous_before = fs::read(&previous_path).expect("previous should be readable");
    let mut unsupported: SaveEnvelope =
        serde_json::from_slice(&valid_current).expect("current should decode as an envelope");
    unsupported.simulation_version = "unsupported".to_owned();
    fs::write(
        &current_path,
        serde_json::to_vec(&unsupported).expect("unsupported envelope should serialize"),
    )
    .expect("unsupported envelope should be written");
    let unsupported_bytes =
        fs::read(&current_path).expect("unsupported current should be readable");

    let mut third = first.clone();
    third.world.time.tick = Tick(9);
    let error = store
        .save("slot", third.clone())
        .expect_err("unsupported current should reject the save");
    assert!(matches!(
        error,
        StorageError::CurrentGenerationRejected {
            current: CandidateFailure::Save(SaveError::IncompatibleSimulationVersion),
        }
    ));

    assert_eq!(
        fs::read(&current_path).expect("current should remain"),
        unsupported_bytes
    );
    assert_eq!(
        fs::read(&previous_path).expect("previous should remain"),
        previous_before
    );
    assert!(!store.inspect("slot").unwrap().temp_present);
    let loaded = store.load("slot").expect("previous should remain loadable");
    assert_eq!(loaded.recovery.source, RecoverySource::Previous);
    assert_eq!(loaded.state.world, first.world);

    // Negative control: a valid current still rotates and publishes.
    fs::write(&current_path, &valid_current).expect("valid current should be restored");
    store
        .save("slot", third.clone())
        .expect("valid rotation should still commit");
    let inspection = store.inspect("slot").expect("inspection should succeed");
    assert_eq!(inspection.current, GenerationStatus::Valid);
    assert_eq!(inspection.previous, GenerationStatus::Valid);
    assert!(!inspection.temp_present);
    assert_eq!(store.load("slot").unwrap().state.world, third.world);

    fs::remove_dir_all(root).expect("test root should be removable");
}

#[test]
fn rejected_save_preserves_unreadable_current_generation() {
    let root = temp_root();
    let store = DurableSaveStore::new(&root).expect("store should initialize");
    let (world, context) = fixture();
    let first = snapshot(&world, &context, None, None);
    store
        .save("slot", first.clone())
        .expect("first save should commit");
    let mut second = first.clone();
    second.world.time.tick = Tick(3);
    store
        .save("slot", second)
        .expect("second save should commit");

    let slot = root.join("slot");
    let current_path = slot.join("current.save");
    let previous_path = slot.join("previous.save");
    let previous_before = fs::read(&previous_path).expect("previous should be readable");
    // A directory at the current path is a special file, rejected before any
    // read without depending on process permissions.
    fs::remove_file(&current_path).expect("current should be removable");
    fs::create_dir(&current_path).expect("current directory should be created");

    let mut third = first.clone();
    third.world.time.tick = Tick(6);
    let error = store
        .save("slot", third)
        .expect_err("unreadable current should reject the save");
    assert!(matches!(
        error,
        StorageError::CurrentGenerationRejected {
            current: CandidateFailure::InputRejected(InputRejection::NotRegularFile),
        }
    ));

    assert!(current_path.is_dir());
    assert_eq!(
        fs::read(&previous_path).expect("previous should remain"),
        previous_before
    );
    assert!(!store.inspect("slot").unwrap().temp_present);
    let loaded = store.load("slot").expect("previous should remain loadable");
    assert_eq!(loaded.recovery.source, RecoverySource::Previous);
    assert_eq!(loaded.state.world, first.world);

    fs::remove_dir_all(root).expect("test root should be removable");
}

#[test]
fn rotation_failure_preserves_both_generations_and_recovery_depth() {
    let root = temp_root();
    let store = DurableSaveStore::new(&root).expect("store should initialize");
    let (world, context) = fixture();
    let first = snapshot(&world, &context, None, None);
    store
        .save("slot", first.clone())
        .expect("first save should commit");
    let mut second = first.clone();
    second.world.time.tick = Tick(3);
    store
        .save("slot", second.clone())
        .expect("second save should commit");

    let slot = root.join("slot");
    let current_before = fs::read(slot.join("current.save")).expect("current should be readable");
    let previous_before =
        fs::read(slot.join("previous.save")).expect("previous should be readable");

    let failing = DurableSaveStore::with_failure(&root, StorageFailurePoint::RotateCurrent)
        .expect("failing store should initialize");
    let mut third = first.clone();
    third.world.time.tick = Tick(6);
    let error = failing
        .save("slot", third.clone())
        .expect_err("rotation failure should be returned");
    assert!(matches!(
        error,
        StorageError::Io {
            operation: "rotate current save",
            ..
        }
    ));

    let inspection = store.inspect("slot").expect("inspection should succeed");
    assert_eq!(inspection.current, GenerationStatus::Valid);
    assert_eq!(inspection.previous, GenerationStatus::Valid);
    assert!(!inspection.temp_present);
    assert_eq!(
        fs::read(slot.join("current.save")).expect("current should remain"),
        current_before
    );
    assert_eq!(
        fs::read(slot.join("previous.save")).expect("previous should remain"),
        previous_before
    );
    assert_eq!(store.load("slot").unwrap().state.world, second.world);

    // Recovery depth is still two generations, so a retry rotates and keeps
    // the older generation as `previous`.
    store
        .save("slot", third.clone())
        .expect("retry should commit");
    let inspection = store.inspect("slot").expect("inspection should succeed");
    assert_eq!(inspection.current, GenerationStatus::Valid);
    assert_eq!(inspection.previous, GenerationStatus::Valid);
    assert_eq!(store.load("slot").unwrap().state.world, third.world);

    fs::remove_dir_all(root).expect("test root should be removable");
}

#[test]
fn bounded_generation_reader_rejects_oversized_file_before_reading() {
    let root = temp_root();
    let store = DurableSaveStore::new(&root).expect("store should initialize");
    let slot = root.join("oversized");
    fs::create_dir_all(&slot).expect("slot directory should exist");
    let current = slot.join("current.save");
    let file = fs::File::create(&current).expect("oversized current should be created");
    file.set_len(MAX_SAVE_FILE_BYTES + 1)
        .expect("oversized current should be extended");
    drop(file);

    let expected = CandidateFailure::InputRejected(InputRejection::TooLarge {
        size: MAX_SAVE_FILE_BYTES + 1,
        limit: MAX_SAVE_FILE_BYTES,
    });
    assert!(matches!(
        store.load("oversized"),
        Err(StorageError::NoValidGeneration {
            current,
            previous: CandidateFailure::Missing,
        }) if current == expected
    ));
    assert_eq!(
        store
            .inspect("oversized")
            .expect("inspection should succeed")
            .current,
        GenerationStatus::Invalid(expected)
    );

    // A save must reject the oversized current instead of replacing it.
    let (world, context) = fixture();
    assert!(matches!(
        store.save("oversized", snapshot(&world, &context, None, None)),
        Err(StorageError::CurrentGenerationRejected {
            current: CandidateFailure::InputRejected(InputRejection::TooLarge { .. }),
        })
    ));
    assert_eq!(
        fs::metadata(&current).expect("current should remain").len(),
        MAX_SAVE_FILE_BYTES + 1
    );
    assert!(
        !store
            .inspect("oversized")
            .expect("inspection should succeed")
            .temp_present
    );

    // Negative control: an in-limit generation still roundtrips.
    fs::remove_file(&current).expect("oversized current should be removable");
    store
        .save("oversized", snapshot(&world, &context, None, None))
        .expect("in-limit save should commit");
    assert_eq!(
        store
            .load("oversized")
            .expect("in-limit save should load")
            .state
            .world,
        world
    );

    fs::remove_dir_all(root).expect("test root should be removable");
}

#[cfg(unix)]
#[test]
fn bounded_generation_reader_rejects_symlink_without_following_it() {
    use std::os::unix::fs::symlink;

    let root = temp_root();
    let store = DurableSaveStore::new(&root).expect("store should initialize");
    let (world, context) = fixture();
    store
        .save("valid", snapshot(&world, &context, None, None))
        .expect("valid save should commit");
    let valid_current = root.join("valid").join("current.save");
    let slot = root.join("linked");
    fs::create_dir_all(&slot).expect("slot directory should exist");
    symlink(&valid_current, slot.join("current.save")).expect("symlink should be created");

    assert!(matches!(
        store.load("linked"),
        Err(StorageError::NoValidGeneration {
            current: CandidateFailure::InputRejected(InputRejection::Symlink),
            previous: CandidateFailure::Missing,
        })
    ));

    // Negative control: the same target copied as a regular file is accepted.
    fs::remove_file(slot.join("current.save")).expect("symlink should be removable");
    fs::copy(&valid_current, slot.join("current.save")).expect("regular copy should be created");
    assert_eq!(
        store
            .load("linked")
            .expect("regular copy should load")
            .state
            .world,
        world
    );

    fs::remove_dir_all(root).expect("test root should be removable");
}

#[cfg(unix)]
#[test]
fn bounded_generation_reader_rejects_fifo_without_opening_it() {
    use std::process::Command;

    let root = temp_root();
    let store = DurableSaveStore::new(&root).expect("store should initialize");
    let slot = root.join("fifo");
    fs::create_dir_all(&slot).expect("slot directory should exist");
    let current = slot.join("current.save");
    let status = Command::new("mkfifo")
        .arg(&current)
        .status()
        .expect("mkfifo should run");
    assert!(status.success(), "mkfifo should create the FIFO");

    assert!(matches!(
        store.load("fifo"),
        Err(StorageError::NoValidGeneration {
            current: CandidateFailure::InputRejected(InputRejection::NotRegularFile),
            previous: CandidateFailure::Missing,
        })
    ));
    assert_eq!(
        store
            .inspect("fifo")
            .expect("inspection should succeed")
            .current,
        GenerationStatus::Invalid(CandidateFailure::InputRejected(
            InputRejection::NotRegularFile
        ))
    );

    // Negative control: replacing the FIFO with a regular save roundtrips.
    fs::remove_file(&current).expect("FIFO should be removable");
    let (world, context) = fixture();
    store
        .save("fifo", snapshot(&world, &context, None, None))
        .expect("save after FIFO removal should commit");
    assert_eq!(
        store.load("fifo").expect("save should load").state.world,
        world
    );

    fs::remove_dir_all(root).expect("test root should be removable");
}

#[test]
fn malformed_generation_is_typed_and_does_not_hide_previous_generation() {
    let root = temp_root();
    let store = DurableSaveStore::new(&root).expect("store should initialize");
    let (world, context) = fixture();
    let first = snapshot(&world, &context, None, None);
    store
        .save("slot", first.clone())
        .expect("first save should commit");
    let mut second = first.clone();
    second.world.time.tick = Tick(13);
    store
        .save("slot", second)
        .expect("second save should commit");

    let current_path = root.join("slot").join("current.save");
    let valid_current = fs::read(&current_path).expect("current should be readable");
    // Binary garbage is neither UTF-8 JSON nor a valid envelope.
    fs::write(&current_path, [0xff, 0x00, 0xfe]).expect("current should be corrupted");

    let loaded = store
        .load("slot")
        .expect("valid previous should recover malformed current");
    assert_eq!(loaded.recovery.source, RecoverySource::Previous);
    assert_eq!(loaded.state.world, first.world);
    assert!(matches!(
        loaded.recovery.current_failure,
        Some(CandidateFailure::Save(SaveError::InvalidEncoding(_)))
    ));

    // Negative control: restoring a valid current returns to Current recovery.
    fs::write(&current_path, valid_current).expect("valid current should be restored");
    let loaded = store.load("slot").expect("valid current should load");
    assert_eq!(loaded.recovery.source, RecoverySource::Current);
    assert_eq!(loaded.state.world.time.tick, Tick(13));

    fs::remove_dir_all(root).expect("test root should be removable");
}

#[test]
fn slot_directory_creation_sync_failure_is_reported_before_any_write() {
    let root = temp_root();
    let failing =
        DurableSaveStore::with_failure(&root, StorageFailurePoint::SyncCreatedSlotDirectory)
            .expect("failing store should initialize");
    let (world, context) = fixture();
    let error = failing
        .save("slot", snapshot(&world, &context, None, None))
        .expect_err("injected directory sync failure should surface");
    assert!(matches!(
        error,
        StorageError::Io {
            operation: "sync created slot directory",
            ..
        }
    ));
    let slot = root.join("slot");
    assert!(slot.is_dir(), "the slot directory itself was created");
    assert!(!slot.join(".save.tmp").exists());
    assert!(!slot.join("current.save").exists());

    // Negative control: the same save commits without the injection.
    let store = DurableSaveStore::new(&root).expect("store should initialize");
    store
        .save("slot", snapshot(&world, &context, None, None))
        .expect("save should commit");
    assert_eq!(
        store
            .load("slot")
            .expect("save should load")
            .recovery
            .source,
        RecoverySource::Current
    );

    fs::remove_dir_all(root).expect("test root should be removable");
}

#[test]
fn repair_sync_failure_is_reported_after_temp_removal_and_retry_resyncs() {
    let root = temp_root();
    let store = DurableSaveStore::new(&root).expect("store should initialize");
    let slot = root.join("slot");
    fs::create_dir_all(&slot).expect("slot directory should exist");
    fs::write(slot.join(".save.tmp"), b"stale").expect("stale temp should be written");

    let failing = DurableSaveStore::with_failure(&root, StorageFailurePoint::SyncRepairDirectory)
        .expect("failing store should initialize");
    let error = failing
        .repair("slot")
        .expect_err("injected repair sync failure should surface");
    assert!(matches!(
        error,
        StorageError::Io {
            operation: "sync repaired slot directory",
            ..
        }
    ));
    assert!(
        !slot.join(".save.tmp").exists(),
        "the temp is removed before the sync"
    );

    // Negative control: a retry on a healthy store re-syncs and finds no temp.
    assert!(
        !store
            .repair("slot")
            .expect("retry should sync")
            .removed_temp
    );

    fs::remove_dir_all(root).expect("test root should be removable");
}
