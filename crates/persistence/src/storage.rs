use super::{decode, encode, restore, RestoredState, SaveError, SavePayload};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const CURRENT_FILE: &str = "current.save";
const PREVIOUS_FILE: &str = "previous.save";
const TEMP_FILE: &str = ".save.tmp";

/// Upper bound for one persisted generation read by the storage adapter.
///
/// The limit is enforced twice: against file metadata before any allocation,
/// and again while reading, so a file that grows after the metadata check is
/// cut off at `MAX_SAVE_FILE_BYTES + 1` bytes. A full world snapshot is far
/// smaller than this bound; it exists so that a corrupt, endless or
/// deliberately huge file cannot exhaust memory.
pub const MAX_SAVE_FILE_BYTES: u64 = 64 * 1024 * 1024;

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
    SyncCreatedSlotDirectory,
    SyncRepairDirectory,
}

/// Why a generation path was rejected by the bounded input policy before its
/// bytes were parsed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InputRejection {
    /// The path is a symbolic link. Generation reads never follow links.
    Symlink,
    /// The path exists but is not a regular file: directory, FIFO, device or
    /// socket.
    NotRegularFile,
    /// The input is larger than [`MAX_SAVE_FILE_BYTES`].
    ///
    /// `size` is the length from metadata, or the byte count observed by the
    /// bounded read when the file grew after metadata inspection.
    TooLarge { size: u64, limit: u64 },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CandidateFailure {
    Missing,
    Io(String),
    /// The path was rejected by the bounded input policy; nothing was parsed.
    InputRejected(InputRejection),
    Save(SaveError),
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum StorageError {
    InvalidRoot(String),
    InvalidSlot(String),
    ConcurrentWriterUnsupported {
        slot: String,
    },
    /// The existing `current` generation is present but cannot be trusted
    /// (`Invalid` or unreadable). The save was rejected without renaming or
    /// removing `current` or `previous`.
    CurrentGenerationRejected {
        current: CandidateFailure,
    },
    /// The new generation is published, but syncing its directory entry failed.
    /// The caller knows the generation is live but its durability is unconfirmed.
    PublishedDurabilityUnconfirmed {
        operation: &'static str,
        message: String,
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
    ///
    /// Commit policy:
    /// - `Missing` current: publish the new generation.
    /// - `Valid` current: rotate it to `previous`, then publish.
    /// - `Invalid`/unreadable current: reject with
    ///   [`StorageError::CurrentGenerationRejected`]; neither `current` nor
    ///   `previous` is renamed or removed and only this call's temp is discarded.
    ///
    /// The commit point is the successful rename of the temporary file over
    /// `current`. A directory-sync failure after that point is reported as
    /// [`StorageError::PublishedDurabilityUnconfirmed`]: the generation is
    /// published but its durability is not confirmed.
    pub fn save(&self, slot: &str, payload: SavePayload) -> Result<(), StorageError> {
        validate_slot(slot)?;
        let directory = self.slot_directory(slot);
        fs::create_dir_all(&directory).map_err(|error| io_error("create slot directory", error))?;
        // Persist the slot directory entry before writing anything inside it.
        // This is a no-op cost when the directory already existed, and keeps a
        // crash from losing the directory while a later generation sync would
        // only cover its contents.
        self.sync_directory_entry(
            &self.root,
            StorageFailurePoint::SyncCreatedSlotDirectory,
            "sync created slot directory",
        )?;
        if directory.join(TEMP_FILE).exists() {
            return Err(concurrent_writer_error(slot));
        }
        let bytes = encode(payload).map_err(StorageError::Encode)?;
        let temp = directory.join(TEMP_FILE);
        self.write_temporary(slot, &temp, &bytes)?;

        let current = directory.join(CURRENT_FILE);
        let previous = directory.join(PREVIOUS_FILE);
        match self.inspect_generation(&directory, CURRENT_FILE) {
            GenerationStatus::Missing => {}
            GenerationStatus::Valid => {
                self.maybe_fail(StorageFailurePoint::RotateCurrent, "rotate current save")
                    .map_err(|error| discard_temporary(&temp, error))?;
                self.maybe_crash(StorageFailurePoint::RotateCurrent);
                // Direct rename replaces `previous` atomically on the supported
                // path. A failed rotation must leave both generations intact,
                // so `previous` is never removed before this rename succeeds.
                fs::rename(&current, &previous).map_err(|error| {
                    discard_temporary(&temp, io_error("rotate current save", error))
                })?;
            }
            GenerationStatus::Invalid(current) => {
                return Err(discard_temporary(
                    &temp,
                    StorageError::CurrentGenerationRejected { current },
                ));
            }
        }

        self.maybe_fail(StorageFailurePoint::PublishCurrent, "publish current save")
            .map_err(|error| discard_temporary(&temp, error))?;
        self.maybe_crash(StorageFailurePoint::PublishCurrent);
        fs::rename(&temp, &current)
            .map_err(|error| discard_temporary(&temp, io_error("publish current save", error)))?;

        self.sync_directory(&directory)
    }

    /// Creates, writes and syncs this call's temporary generation.
    ///
    /// A pre-existing temp is never removed: `create_new` failing with
    /// `AlreadyExists` reports a concurrent writer instead. Once the temp is
    /// ours, every later failure discards it before returning.
    fn write_temporary(&self, slot: &str, temp: &Path, bytes: &[u8]) -> Result<(), StorageError> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(temp)
            .map_err(|error| {
                if error.kind() == io::ErrorKind::AlreadyExists {
                    concurrent_writer_error(slot)
                } else {
                    io_error("create temporary save", error)
                }
            })?;
        let result: Result<(), StorageError> = (|| {
            self.maybe_fail(StorageFailurePoint::WriteTemporary, "write temporary save")?;
            self.maybe_crash(StorageFailurePoint::WriteTemporary);
            file.write_all(bytes)
                .map_err(|error| io_error("write temporary save", error))?;
            self.maybe_fail(StorageFailurePoint::SyncTemporary, "sync temporary save")?;
            self.maybe_crash(StorageFailurePoint::SyncTemporary);
            file.sync_all()
                .map_err(|error| io_error("sync temporary save", error))?;
            Ok(())
        })();
        drop(file);
        result.map_err(|error| discard_temporary(temp, error))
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
        let directory = self.slot_directory(slot);
        let temp = directory.join(TEMP_FILE);
        let removed_temp = match fs::remove_file(&temp) {
            Ok(()) => true,
            Err(error) if error.kind() == io::ErrorKind::NotFound => false,
            Err(error) => return Err(io_error("remove temporary save", error)),
        };
        // The removal is only durable once the slot directory is synced. A
        // retry after a failed sync finds no temp but still performs the sync,
        // so the caller can make the earlier removal durable without a save.
        if directory.is_dir() {
            self.sync_directory_entry(
                &directory,
                StorageFailurePoint::SyncRepairDirectory,
                "sync repaired slot directory",
            )?;
        }
        Ok(RepairReport { removed_temp })
    }

    fn slot_directory(&self, slot: &str) -> PathBuf {
        self.root.join(slot)
    }

    fn read_generation(
        &self,
        directory: &Path,
        filename: &str,
    ) -> (Option<RestoredState>, CandidateFailure) {
        let bytes = match read_generation_bytes(directory, filename) {
            Ok(bytes) => bytes,
            Err(failure) => return (None, failure),
        };
        match decode(&bytes).and_then(restore) {
            Ok(state) => (Some(state), CandidateFailure::Missing),
            Err(error) => (None, CandidateFailure::Save(error)),
        }
    }

    fn inspect_generation(&self, directory: &Path, filename: &str) -> GenerationStatus {
        let bytes = match read_generation_bytes(directory, filename) {
            Ok(bytes) => bytes,
            Err(CandidateFailure::Missing) => return GenerationStatus::Missing,
            Err(failure) => return GenerationStatus::Invalid(failure),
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

    /// Syncs the slot directory after publication.
    ///
    /// Every failure here happens past the commit point, so it is reported as
    /// `PublishedDurabilityUnconfirmed` rather than as a plain IO error.
    fn sync_directory(&self, directory: &Path) -> Result<(), StorageError> {
        if self.failure == Some(StorageFailurePoint::SyncDirectory) {
            return Err(StorageError::PublishedDurabilityUnconfirmed {
                operation: "sync storage directory",
                message: "injected storage failure".to_owned(),
            });
        }
        self.maybe_crash(StorageFailurePoint::SyncDirectory);
        #[cfg(unix)]
        {
            File::open(directory)
                .map_err(|error| durability_unconfirmed("open storage directory for sync", error))?
                .sync_all()
                .map_err(|error| durability_unconfirmed("sync storage directory", error))?;
        }
        #[cfg(not(unix))]
        let _ = directory;
        Ok(())
    }

    /// Makes a directory entry change (create or remove) durable.
    ///
    /// On Unix this fsyncs `directory` itself. Other platforms have no
    /// portable directory fsync, so the durability boundary there is
    /// unverified, matching [`DurableSaveStore::support_profile`]. Failures are
    /// reported as [`StorageError::Io`] because callers only use this for
    /// pre-publication metadata changes.
    fn sync_directory_entry(
        &self,
        directory: &Path,
        failure_point: StorageFailurePoint,
        operation: &'static str,
    ) -> Result<(), StorageError> {
        #[cfg(unix)]
        {
            self.maybe_fail(failure_point, operation)?;
            self.maybe_crash(failure_point);
            File::open(directory)
                .map_err(|error| io_error(operation, error))?
                .sync_all()
                .map_err(|error| io_error(operation, error))?;
        }
        #[cfg(not(unix))]
        let _ = (directory, failure_point, operation);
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
        StorageFailurePoint::SyncCreatedSlotDirectory => "sync-created-slot-directory",
        StorageFailurePoint::SyncRepairDirectory => "sync-repair-directory",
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

/// Reads one generation through the bounded input policy.
///
/// The path is inspected with `symlink_metadata` before opening, so symlinks
/// and special files are rejected without being followed, and the declared size
/// is checked before any allocation. The opened handle is inspected again
/// because the path could change between inspection and open. The read itself
/// is bounded by [`MAX_SAVE_FILE_BYTES`], so a file that grows after the
/// metadata check cannot exhaust memory.
///
/// Residual boundary: `std` has no portable `O_NOFOLLOW`/`O_NONBLOCK`, so a
/// concurrent replacement of a regular file by a FIFO between inspection and
/// open could still block. Slot directories are trusted local state; the
/// deterministic cases (a FIFO, device, directory or symlink already on disk)
/// are rejected before opening.
fn read_generation_bytes(directory: &Path, filename: &str) -> Result<Vec<u8>, CandidateFailure> {
    let path = directory.join(filename);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(CandidateFailure::Missing)
        }
        Err(error) => return Err(CandidateFailure::Io(error.to_string())),
    };
    let file_type = metadata.file_type();
    if file_type.is_symlink() {
        return Err(CandidateFailure::InputRejected(InputRejection::Symlink));
    }
    if !file_type.is_file() {
        return Err(CandidateFailure::InputRejected(
            InputRejection::NotRegularFile,
        ));
    }
    if metadata.len() > MAX_SAVE_FILE_BYTES {
        return Err(CandidateFailure::InputRejected(InputRejection::TooLarge {
            size: metadata.len(),
            limit: MAX_SAVE_FILE_BYTES,
        }));
    }

    let file = match File::open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(CandidateFailure::Missing)
        }
        Err(error) => return Err(CandidateFailure::Io(error.to_string())),
    };
    let opened = file
        .metadata()
        .map_err(|error| CandidateFailure::Io(error.to_string()))?;
    if !opened.is_file() {
        return Err(CandidateFailure::InputRejected(
            InputRejection::NotRegularFile,
        ));
    }
    if opened.len() > MAX_SAVE_FILE_BYTES {
        return Err(CandidateFailure::InputRejected(InputRejection::TooLarge {
            size: opened.len(),
            limit: MAX_SAVE_FILE_BYTES,
        }));
    }

    let mut bytes = Vec::with_capacity(opened.len() as usize);
    file.take(MAX_SAVE_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| CandidateFailure::Io(error.to_string()))?;
    let read = bytes.len() as u64;
    if read > MAX_SAVE_FILE_BYTES {
        return Err(CandidateFailure::InputRejected(InputRejection::TooLarge {
            size: read,
            limit: MAX_SAVE_FILE_BYTES,
        }));
    }
    Ok(bytes)
}

fn io_error(operation: &'static str, error: io::Error) -> StorageError {
    StorageError::Io {
        operation,
        message: error.to_string(),
    }
}

fn durability_unconfirmed(operation: &'static str, error: io::Error) -> StorageError {
    StorageError::PublishedDurabilityUnconfirmed {
        operation,
        message: error.to_string(),
    }
}

/// Removes the temporary file owned by a failed call while preserving the
/// original failure. A cleanup failure is not silent because a leftover temp
/// would block every later save until an explicit repair.
fn discard_temporary(temp: &Path, cause: StorageError) -> StorageError {
    match fs::remove_file(temp) {
        Ok(()) => cause,
        Err(error) if error.kind() == io::ErrorKind::NotFound => cause,
        Err(error) => StorageError::Io {
            operation: "remove temporary save",
            message: format!("{error}; original failure: {cause:?}"),
        },
    }
}

fn concurrent_writer_error(slot: &str) -> StorageError {
    StorageError::ConcurrentWriterUnsupported {
        slot: slot.to_owned(),
    }
}
