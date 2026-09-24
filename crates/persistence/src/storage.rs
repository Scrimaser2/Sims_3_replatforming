use super::{decode, encode, restore, RestoredState, SaveError, SavePayload};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const CURRENT_FILE: &str = "current.save";
const PREVIOUS_FILE: &str = "previous.save";
const TEMP_FILE: &str = ".save.tmp";

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RecoverySource {
    Current,
    Previous,
}

// The hidden legacy variant is retained for source compatibility until the
// next breaking release; `support_profile` never returns it as a guarantee.
#[allow(clippy::manual_non_exhaustive)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectorySyncSupport {
    UnixImplementationPath,
    /// Legacy source-compatibility variant. It is never returned by
    /// `DurableSaveStore::support_profile` and is not a filesystem guarantee.
    #[doc(hidden)]
    VerifiedUnixLocal,
    UnverifiedPlatform,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WriterCoordinationPolicy {
    SerializedCallerOnly,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StorageSupportProfile {
    pub directory_sync: DirectorySyncSupport,
    pub writer_coordination: WriterCoordinationPolicy,
}

#[doc(hidden)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StorageFailurePoint {
    WriteTemporary,
    SyncTemporary,
    RotateCurrent,
    PublishCurrent,
    SyncDirectory,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CandidateFailure {
    Missing,
    Io(String),
    Save(SaveError),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StorageError {
    InvalidRoot(String),
    InvalidSlot(String),
    ConcurrentWriterUnsupported {
        slot: String,
    },
    Io {
        operation: &'static str,
        message: String,
    },
    Encode(SaveError),
    NoValidGeneration {
        current: CandidateFailure,
        previous: CandidateFailure,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecoveryMetadata {
    pub source: RecoverySource,
    pub current_failure: Option<CandidateFailure>,
}

#[derive(Debug)]
pub struct LoadedSave {
    pub state: RestoredState,
    pub recovery: RecoveryMetadata,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GenerationStatus {
    Missing,
    Valid,
    Invalid(CandidateFailure),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GenerationInspection {
    pub current: GenerationStatus,
    pub previous: GenerationStatus,
    pub temp_present: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepairReport {
    pub removed_temp: bool,
}

#[derive(Clone, Debug)]
pub struct DurableSaveStore {
    root: PathBuf,
    failure: Option<StorageFailurePoint>,
}

impl DurableSaveStore {
    pub fn new(root: impl AsRef<Path>) -> Result<Self, StorageError> {
        let root = root.as_ref().to_path_buf();
        if root.as_os_str().is_empty() {
            return Err(StorageError::InvalidRoot(
                "storage root must not be empty".to_owned(),
            ));
        }
        fs::create_dir_all(&root).map_err(|error| io_error("create storage root", error))?;
        Ok(Self {
            root,
            failure: None,
        })
    }

    #[cfg(test)]
    pub(crate) fn with_failure(
        root: impl AsRef<Path>,
        failure: StorageFailurePoint,
    ) -> Result<Self, StorageError> {
        let mut store = Self::new(root)?;
        store.failure = Some(failure);
        Ok(store)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Reports the support boundary without claiming guarantees for
    /// unverified platforms or overlapping writers.
    pub fn support_profile(&self) -> StorageSupportProfile {
        StorageSupportProfile {
            directory_sync: if cfg!(unix) {
                DirectorySyncSupport::UnixImplementationPath
            } else {
                DirectorySyncSupport::UnverifiedPlatform
            },
            writer_coordination: WriterCoordinationPolicy::SerializedCallerOnly,
        }
    }

    /// Commits one generation.
    ///
    /// Callers must serialize writes for a given slot. Same-slot concurrent or
    /// multi-process writes are unsupported by this MVP adapter. A pre-existing
    /// temporary generation must be repaired explicitly before retrying.
    pub fn save(&self, slot: &str, payload: SavePayload) -> Result<(), StorageError> {
        validate_slot(slot)?;
        let directory = self.slot_directory(slot);
        fs::create_dir_all(&directory).map_err(|error| io_error("create slot directory", error))?;
        if directory.join(TEMP_FILE).exists() {
            return Err(concurrent_writer_error(slot));
        }
        let bytes = encode(payload).map_err(StorageError::Encode)?;
        let temp = directory.join(TEMP_FILE);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|error| {
                if error.kind() == io::ErrorKind::AlreadyExists {
                    concurrent_writer_error(slot)
                } else {
                    io_error("create temporary save", error)
                }
            })?;
        self.maybe_fail(StorageFailurePoint::WriteTemporary, "write temporary save")?;
        self.maybe_crash(StorageFailurePoint::WriteTemporary);
        file.write_all(&bytes)
            .map_err(|error| io_error("write temporary save", error))?;
        self.maybe_fail(StorageFailurePoint::SyncTemporary, "sync temporary save")?;
        self.maybe_crash(StorageFailurePoint::SyncTemporary);
        file.sync_all()
            .map_err(|error| io_error("sync temporary save", error))?;
        drop(file);

        let current = directory.join(CURRENT_FILE);
        let previous = directory.join(PREVIOUS_FILE);
        if matches!(
            self.inspect_generation(&directory, CURRENT_FILE),
            GenerationStatus::Valid
        ) {
            self.maybe_fail(StorageFailurePoint::RotateCurrent, "rotate current save")?;
            self.maybe_crash(StorageFailurePoint::RotateCurrent);
            if previous.exists() {
                fs::remove_file(&previous)
                    .map_err(|error| io_error("remove previous save", error))?;
            }
            fs::rename(&current, &previous)
                .map_err(|error| io_error("rotate current save", error))?;
        }
        self.maybe_fail(StorageFailurePoint::PublishCurrent, "publish current save")?;
        self.maybe_crash(StorageFailurePoint::PublishCurrent);
        fs::rename(&temp, &current).map_err(|error| io_error("publish current save", error))?;
        self.sync_directory(&directory)?;
        Ok(())
    }

    pub fn load(&self, slot: &str) -> Result<LoadedSave, StorageError> {
        validate_slot(slot)?;
        let directory = self.slot_directory(slot);
        let (current_state, current_failure) = self.read_generation(&directory, CURRENT_FILE);
        if let Some(state) = current_state {
            return Ok(LoadedSave {
                state,
                recovery: RecoveryMetadata {
                    source: RecoverySource::Current,
                    current_failure: None,
                },
            });
        }
        let (previous_state, previous_failure) = self.read_generation(&directory, PREVIOUS_FILE);
        if let Some(state) = previous_state {
            return Ok(LoadedSave {
                state,
                recovery: RecoveryMetadata {
                    source: RecoverySource::Previous,
                    current_failure: Some(current_failure),
                },
            });
        }
        Err(StorageError::NoValidGeneration {
            current: current_failure,
            previous: previous_failure,
        })
    }

    pub fn inspect(&self, slot: &str) -> Result<GenerationInspection, StorageError> {
        validate_slot(slot)?;
        let directory = self.slot_directory(slot);
        Ok(GenerationInspection {
            current: self.inspect_generation(&directory, CURRENT_FILE),
            previous: self.inspect_generation(&directory, PREVIOUS_FILE),
            temp_present: directory.join(TEMP_FILE).exists(),
        })
    }

    pub fn repair(&self, slot: &str) -> Result<RepairReport, StorageError> {
        validate_slot(slot)?;
        let temp = self.slot_directory(slot).join(TEMP_FILE);
        match fs::remove_file(temp) {
            Ok(()) => Ok(RepairReport { removed_temp: true }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(RepairReport {
                removed_temp: false,
            }),
            Err(error) => Err(io_error("remove temporary save", error)),
        }
    }

    fn slot_directory(&self, slot: &str) -> PathBuf {
        self.root.join(slot)
    }

    fn read_generation(
        &self,
        directory: &Path,
        filename: &str,
    ) -> (Option<RestoredState>, CandidateFailure) {
        let bytes = match fs::read(directory.join(filename)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return (None, CandidateFailure::Missing)
            }
            Err(error) => return (None, CandidateFailure::Io(error.to_string())),
        };
        match decode(&bytes).and_then(restore) {
            Ok(state) => (Some(state), CandidateFailure::Missing),
            Err(error) => (None, CandidateFailure::Save(error)),
        }
    }

    fn inspect_generation(&self, directory: &Path, filename: &str) -> GenerationStatus {
        let bytes = match fs::read(directory.join(filename)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return GenerationStatus::Missing
            }
            Err(error) => {
                return GenerationStatus::Invalid(CandidateFailure::Io(error.to_string()))
            }
        };
        match decode(&bytes).and_then(restore) {
            Ok(_) => GenerationStatus::Valid,
            Err(error) => GenerationStatus::Invalid(CandidateFailure::Save(error)),
        }
    }

    fn maybe_fail(
        &self,
        point: StorageFailurePoint,
        operation: &'static str,
    ) -> Result<(), StorageError> {
        if self.failure == Some(point) {
            return Err(StorageError::Io {
                operation,
                message: "injected storage failure".to_owned(),
            });
        }
        Ok(())
    }

    fn maybe_crash(&self, point: StorageFailurePoint) {
        #[cfg(feature = "durable-storage-crash-harness")]
        if is_crash_harness_process()
            && std::env::var("REPLATFORM_STORAGE_CRASH_POINT")
                .ok()
                .as_deref()
                == Some(storage_failure_point_name(point))
        {
            std::process::abort();
        }
        #[cfg(not(feature = "durable-storage-crash-harness"))]
        let _ = point;
    }

    fn sync_directory(&self, directory: &Path) -> Result<(), StorageError> {
        self.maybe_fail(StorageFailurePoint::SyncDirectory, "sync storage directory")?;
        self.maybe_crash(StorageFailurePoint::SyncDirectory);
        #[cfg(unix)]
        {
            File::open(directory)
                .map_err(|error| io_error("open storage directory for sync", error))?
                .sync_all()
                .map_err(|error| io_error("sync storage directory", error))?;
        }
        #[cfg(not(unix))]
        let _ = directory;
        Ok(())
    }
}

#[cfg(feature = "durable-storage-crash-harness")]
fn is_crash_harness_process() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.file_stem().map(|name| name.to_owned()))
        .and_then(|name| name.to_str().map(str::to_owned))
        .as_deref()
        == Some("replatform-durable-storage-crash")
}

#[cfg(feature = "durable-storage-crash-harness")]
fn storage_failure_point_name(point: StorageFailurePoint) -> &'static str {
    match point {
        StorageFailurePoint::WriteTemporary => "write-temporary",
        StorageFailurePoint::SyncTemporary => "sync-temporary",
        StorageFailurePoint::RotateCurrent => "rotate-current",
        StorageFailurePoint::PublishCurrent => "publish-current",
        StorageFailurePoint::SyncDirectory => "sync-directory",
    }
}

fn validate_slot(slot: &str) -> Result<(), StorageError> {
    if slot.is_empty()
        || !slot
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(StorageError::InvalidSlot(slot.to_owned()));
    }
    Ok(())
}

fn io_error(operation: &'static str, error: io::Error) -> StorageError {
    StorageError::Io {
        operation,
        message: error.to_string(),
    }
}

fn concurrent_writer_error(slot: &str) -> StorageError {
    StorageError::ConcurrentWriterUnsupported {
        slot: slot.to_owned(),
    }
}
