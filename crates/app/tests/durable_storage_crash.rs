use replatform_persistence::{DurableSaveStore, RecoverySource};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TEMP_ROOT: AtomicU64 = AtomicU64::new(0);

fn temp_root() -> PathBuf {
    let sequence = NEXT_TEMP_ROOT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "replatform-durable-storage-crash-{}-{sequence}",
        std::process::id()
    ))
}

#[test]
fn crash_harness_preserves_a_valid_generation_after_restart() {
    let root = temp_root();
    let root_arg = root.to_str().expect("temporary root should be utf-8");
    let binary = env!("CARGO_BIN_EXE_replatform-durable-storage-crash");

    let store = DurableSaveStore::new(&root).expect("store should initialize");
    for (point, expected_source, expected_temp) in [
        ("write-temporary", RecoverySource::Current, true),
        ("sync-temporary", RecoverySource::Current, true),
        ("rotate-current", RecoverySource::Current, true),
        ("publish-current", RecoverySource::Previous, true),
        ("sync-directory", RecoverySource::Current, false),
    ] {
        let baseline = Command::new(binary)
            .args(["baseline", root_arg, "slot"])
            .status()
            .expect("baseline harness should start");
        assert!(baseline.success(), "baseline harness should commit");

        let crashed = Command::new(binary)
            .args(["commit", root_arg, "slot"])
            .env("REPLATFORM_STORAGE_CRASH_POINT", point)
            .status()
            .expect("crash harness should start");
        assert!(!crashed.success(), "harness should abort at {point}");

        let loaded = store
            .load("slot")
            .expect("restart should recover a valid generation");
        assert_eq!(
            loaded.recovery.source, expected_source,
            "failure point {point}"
        );
        assert_eq!(
            store.inspect("slot").unwrap().temp_present,
            expected_temp,
            "failure point {point}"
        );
        store
            .repair("slot")
            .expect("restart cleanup should succeed");
    }

    fs::remove_dir_all(root).expect("test root should be removable");
}
