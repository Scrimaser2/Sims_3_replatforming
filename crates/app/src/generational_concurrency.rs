use replatform_persistence::{
    snapshot, DurableSaveStore, GenerationStatus, StorageError, StorageSupportProfile,
};
use replatform_simulation::{demo_world, GameTime, SimulationContext, SimulationSeed, Tick};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Barrier};
use std::thread;

pub const GENERATIONAL_CONCURRENCY_SCHEMA_VERSION: &str = "generational-concurrency-v1";

static NEXT_ROOT_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OverlapOutcome {
    TypedUnsupported,
    BothCommitted,
    UnexpectedFailure,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProcessOutcome {
    TypedUnsupported,
    BothCommitted,
    UnexpectedFailure,
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GenerationalConcurrencyReport {
    pub schema_version: &'static str,
    pub source_task: &'static str,
    pub fixture_id: &'static str,
    pub writer_policy: StorageSupportProfile,
    pub sequential_duplicate_commits: bool,
    pub sequential_conflicting_commit: bool,
    pub stale_temp_rejected: bool,
    pub explicit_repair_succeeded: bool,
    pub overlap_outcome: OverlapOutcome,
    pub overlap_current_generation_valid: bool,
    pub overlap_previous_generation_valid: bool,
    pub overlap_temp_present: bool,
    pub process_outcome: ProcessOutcome,
    pub process_current_generation_valid: bool,
    pub process_previous_generation_valid: bool,
    pub process_temp_present: bool,
    pub current_generation_valid: bool,
    pub previous_generation_valid: bool,
    pub temp_present: bool,
    pub environment: &'static str,
}

#[derive(Debug)]
pub enum GenerationalConcurrencyError {
    Storage(StorageError),
    Io(String),
    WorkerPanicked,
}

impl From<StorageError> for GenerationalConcurrencyError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Runs bounded writer/recovery characterization on a disposable local root.
pub fn run_generational_concurrency_evidence(
    seed: u64,
) -> Result<GenerationalConcurrencyReport, GenerationalConcurrencyError> {
    let root = disposable_root(seed);
    fs::create_dir(&root).map_err(|error| GenerationalConcurrencyError::Io(error.to_string()))?;
    let result = run_in_root(&root, seed);
    let cleanup = fs::remove_dir_all(&root)
        .map_err(|error| GenerationalConcurrencyError::Io(error.to_string()));
    match (result, cleanup) {
        (Ok(report), Ok(())) => Ok(report),
        (Err(error), _) => Err(error),
        (Ok(_), Err(error)) => Err(error),
    }
}

fn run_in_root(
    root: &Path,
    seed: u64,
) -> Result<GenerationalConcurrencyReport, GenerationalConcurrencyError> {
    let store = DurableSaveStore::new(root)?;
    let primary = payload(seed, 1);
    let conflicting = payload(seed, 2);
    let slot = "generational";

    store.save(slot, primary.clone())?;
    let duplicate = store.save(slot, primary.clone()).is_ok();
    let conflict = store.save(slot, conflicting.clone()).is_ok();

    let stale_directory = root.join(slot);
    fs::write(stale_directory.join(".save.tmp"), b"stale")
        .map_err(|error| GenerationalConcurrencyError::Io(error.to_string()))?;
    let stale_temp_rejected = matches!(
        store.save(slot, primary.clone()),
        Err(StorageError::ConcurrentWriterUnsupported { .. })
    );
    let explicit_repair_succeeded = store.repair(slot)?.removed_temp;
    store.save(slot, primary)?;

    let overlap_store = store.clone();
    let overlap_primary = payload(seed, 3);
    let overlap_conflicting = payload(seed, 4);
    let barrier = Arc::new(Barrier::new(2));
    let first_barrier = Arc::clone(&barrier);
    let first = thread::spawn(move || {
        first_barrier.wait();
        overlap_store.save("overlap", overlap_primary)
    });
    let second_barrier = Arc::clone(&barrier);
    let second_store = store.clone();
    let second = thread::spawn(move || {
        second_barrier.wait();
        second_store.save("overlap", overlap_conflicting)
    });
    let first_result = first
        .join()
        .map_err(|_| GenerationalConcurrencyError::WorkerPanicked)?;
    let second_result = second
        .join()
        .map_err(|_| GenerationalConcurrencyError::WorkerPanicked)?;
    let overlap_outcome = classify_overlap(&first_result, &second_result);
    let sequential_inspection = store.inspect(slot)?;
    let overlap_inspection = store.inspect("overlap")?;
    let process_evidence = run_process_overlap(root, seed)?;

    Ok(GenerationalConcurrencyReport {
        schema_version: GENERATIONAL_CONCURRENCY_SCHEMA_VERSION,
        source_task: "TASK-050",
        fixture_id: "replatform-app-generational-concurrency-v1",
        writer_policy: store.support_profile(),
        sequential_duplicate_commits: duplicate,
        sequential_conflicting_commit: conflict,
        stale_temp_rejected,
        explicit_repair_succeeded,
        overlap_outcome,
        current_generation_valid: matches!(sequential_inspection.current, GenerationStatus::Valid),
        previous_generation_valid: matches!(
            sequential_inspection.previous,
            GenerationStatus::Valid
        ),
        temp_present: sequential_inspection.temp_present,
        overlap_current_generation_valid: matches!(
            overlap_inspection.current,
            GenerationStatus::Valid
        ),
        overlap_previous_generation_valid: matches!(
            overlap_inspection.previous,
            GenerationStatus::Valid
        ),
        overlap_temp_present: overlap_inspection.temp_present,
        process_outcome: process_evidence.outcome,
        process_current_generation_valid: process_evidence.current_generation_valid,
        process_previous_generation_valid: process_evidence.previous_generation_valid,
        process_temp_present: process_evidence.temp_present,
        environment: if cfg!(unix) {
            "unix-local-filesystem"
        } else {
            "non-unix-filesystem-unverified"
        },
    })
}

#[derive(Clone, Copy, Debug)]
struct ProcessEvidence {
    outcome: ProcessOutcome,
    current_generation_valid: bool,
    previous_generation_valid: bool,
    temp_present: bool,
}

/// Worker entrypoint used by the headless binary's disposable subprocess probe.
pub fn run_generational_concurrency_worker(
    root: &Path,
    seed: u64,
    tick: u64,
) -> Result<(), StorageError> {
    let store = DurableSaveStore::new(root)?;
    store.save("overlap", payload(seed, tick))
}

fn run_process_overlap(
    root: &Path,
    seed: u64,
) -> Result<ProcessEvidence, GenerationalConcurrencyError> {
    let executable = std::env::current_exe()
        .map_err(|error| GenerationalConcurrencyError::Io(error.to_string()))?;
    if !executable
        .file_stem()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.ends_with("headless"))
    {
        return Ok(ProcessEvidence {
            outcome: ProcessOutcome::Unavailable,
            current_generation_valid: false,
            previous_generation_valid: false,
            temp_present: false,
        });
    }

    let process_root = root.join("process-overlap");
    fs::create_dir(&process_root)
        .map_err(|error| GenerationalConcurrencyError::Io(error.to_string()))?;
    let spawn = |tick: u64| {
        Command::new(&executable)
            .arg("--generational-concurrency-worker")
            .env("REPLATFORM_CONCURRENCY_ROOT", &process_root)
            .env("REPLATFORM_CONCURRENCY_SEED", seed.to_string())
            .env("REPLATFORM_CONCURRENCY_TICK", tick.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| GenerationalConcurrencyError::Io(error.to_string()))
    };
    let mut first = spawn(5)?;
    let mut second = spawn(6)?;
    let first_status = first
        .wait()
        .map_err(|error| GenerationalConcurrencyError::Io(error.to_string()))?;
    let second_status = second
        .wait()
        .map_err(|error| GenerationalConcurrencyError::Io(error.to_string()))?;
    let first_code = first_status.code();
    let second_code = second_status.code();
    let outcome = if first_code == Some(17) || second_code == Some(17) {
        ProcessOutcome::TypedUnsupported
    } else if first_code == Some(0) && second_code == Some(0) {
        ProcessOutcome::BothCommitted
    } else {
        ProcessOutcome::UnexpectedFailure
    };
    let inspection = DurableSaveStore::new(&process_root)?.inspect("overlap")?;
    Ok(ProcessEvidence {
        outcome,
        current_generation_valid: matches!(inspection.current, GenerationStatus::Valid),
        previous_generation_valid: matches!(inspection.previous, GenerationStatus::Valid),
        temp_present: inspection.temp_present,
    })
}

fn payload(seed: u64, tick: u64) -> replatform_persistence::SavePayload {
    let mut world = demo_world();
    world.time = GameTime::new(Tick(tick));
    let context = SimulationContext::new(SimulationSeed(seed));
    snapshot(&world, &context, None, None)
}

fn classify_overlap(
    first: &Result<(), StorageError>,
    second: &Result<(), StorageError>,
) -> OverlapOutcome {
    if matches!(first, Err(StorageError::ConcurrentWriterUnsupported { .. }))
        || matches!(
            second,
            Err(StorageError::ConcurrentWriterUnsupported { .. })
        )
    {
        OverlapOutcome::TypedUnsupported
    } else if first.is_ok() && second.is_ok() {
        OverlapOutcome::BothCommitted
    } else {
        OverlapOutcome::UnexpectedFailure
    }
}

fn disposable_root(seed: u64) -> PathBuf {
    // Deterministic per-process root: the sequence replaces a wall-clock
    // suffix so repeated evidence runs are reproducible.
    let sequence = NEXT_ROOT_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "replatform-generational-concurrency-{}-{}-{}",
        std::process::id(),
        seed,
        sequence
    ))
}
