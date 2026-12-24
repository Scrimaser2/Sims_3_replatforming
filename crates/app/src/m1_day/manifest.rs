//! Versioned M1 manifest: every threshold and budget is fixed before the run.
//!
//! The manifest is the acceptance contract of one playable day. It is
//! serializable so a receipt can quote exactly what was measured against.

use replatform_autonomy::{AutonomyManifest, AutonomyManifestError};
use replatform_simulation::{NeedKind, TICKS_PER_DAY};
use serde::{Deserialize, Serialize};

/// Schema version of the M1 manifest and report.
pub const M1_DAY_SCHEMA_VERSION: u16 = 1;
/// Deterministic default seed of the M1 run.
pub const DEFAULT_M1_SEED: u64 = 42;
/// One checkpoint every in-game hour (3 600 s × 20 ticks).
pub const DEFAULT_M1_CHECKPOINT_INTERVAL: u64 = 72_000;
/// Upper bound on continuation-style runs used by negative controls.
pub const MAX_M1_TICKS: u64 = TICKS_PER_DAY;

/// Typed manifest rejection; no invalid manifest can start a run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum M1ManifestError {
    UnsupportedSchema { found: u16, expected: u16 },
    WrongDayLength { found: u64, expected: u64 },
    InvalidCheckpointInterval { found: u64, day: u64 },
    WrongNeedSet,
    ThresholdOutOfRange { field: &'static str },
    ZeroBound { field: &'static str },
    Autonomy(AutonomyManifestError),
}

/// Per-need Low alarm thresholds fixed before the run.
///
/// These are milestone observation thresholds, not decay profiles: they sit
/// above the runtime decision threshold (which traits and emotions can
/// raise) so a service can be attributed to the cycle that caused it.
/// TASK-145 may recalibrate them together with decay rates.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NeedLowThresholds {
    pub hunger: f32,
    pub social: f32,
    pub energy: f32,
    pub hygiene: f32,
    pub bladder: f32,
    pub fun: f32,
}

impl NeedLowThresholds {
    pub const fn get(self, need: NeedKind) -> f32 {
        match need {
            NeedKind::Hunger => self.hunger,
            NeedKind::Social => self.social,
            NeedKind::Energy => self.energy,
            NeedKind::Hygiene => self.hygiene,
            NeedKind::Bladder => self.bladder,
            NeedKind::Fun => self.fun,
        }
    }

    fn values(self) -> [f32; 6] {
        [
            self.hunger,
            self.social,
            self.energy,
            self.hygiene,
            self.bladder,
            self.fun,
        ]
    }
}

impl Default for NeedLowThresholds {
    fn default() -> Self {
        Self {
            hunger: 0.45,
            social: 0.75,
            energy: 0.45,
            hygiene: 0.45,
            bladder: 0.45,
            fun: 0.45,
        }
    }
}

/// Completed before the run and shared by the run and its report.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct M1DayManifest {
    pub schema_version: u16,
    pub seed: u64,
    /// Simulated ticks; acceptance runs use exactly one day.
    pub ticks: u64,
    pub checkpoint_interval_ticks: u64,
    /// Frozen M1 need set in canonical order.
    pub needs: Vec<NeedKind>,
    /// Per-need Low alarm threshold.
    pub low_thresholds: NeedLowThresholds,
    /// A need above this value counts as recovered.
    pub comfortable_threshold: f32,
    /// Maximum ticks between first service and recovery.
    pub recovery_bound_ticks: u64,
    /// Allowed share of typed failed cycles among all cycles.
    pub max_typed_failure_ratio: f32,
    pub max_queue_peak: usize,
    pub max_provenance_events: usize,
    pub autonomy: AutonomyManifest,
}

impl Default for M1DayManifest {
    fn default() -> Self {
        Self {
            schema_version: M1_DAY_SCHEMA_VERSION,
            seed: DEFAULT_M1_SEED,
            ticks: TICKS_PER_DAY,
            checkpoint_interval_ticks: DEFAULT_M1_CHECKPOINT_INTERVAL,
            needs: NeedKind::ALL.to_vec(),
            low_thresholds: NeedLowThresholds::default(),
            // Above the maximum effective Social threshold (0.75) and below
            // the smallest single-affordance restore from its Low
            // (0.4 + 0.4 = 0.8), so every served need can cross it.
            comfortable_threshold: 0.78,
            recovery_bound_ticks: 2_000,
            max_typed_failure_ratio: 0.05,
            max_queue_peak: replatform_autonomy::MAX_ACTION_QUEUE_LENGTH,
            max_provenance_events: 4_096,
            // M1 exercises the interruption policy explicitly: at the
            // TASK-124 default (0.10) fast M1 affordances rarely let another
            // need reach critical while an action runs. TASK-145 may retune.
            autonomy: AutonomyManifest {
                critical_need_threshold: 0.41,
                ..AutonomyManifest::default()
            },
        }
    }
}

impl M1DayManifest {
    /// Full validation before any session is built.
    pub fn validate(&self) -> Result<(), M1ManifestError> {
        if self.schema_version != M1_DAY_SCHEMA_VERSION {
            return Err(M1ManifestError::UnsupportedSchema {
                found: self.schema_version,
                expected: M1_DAY_SCHEMA_VERSION,
            });
        }
        if self.ticks == 0 || self.ticks > MAX_M1_TICKS {
            return Err(M1ManifestError::WrongDayLength {
                found: self.ticks,
                expected: TICKS_PER_DAY,
            });
        }
        if self.checkpoint_interval_ticks == 0
            || self.checkpoint_interval_ticks > self.ticks
            || !self.ticks.is_multiple_of(self.checkpoint_interval_ticks)
        {
            return Err(M1ManifestError::InvalidCheckpointInterval {
                found: self.checkpoint_interval_ticks,
                day: self.ticks,
            });
        }
        if self.needs != NeedKind::ALL {
            return Err(M1ManifestError::WrongNeedSet);
        }
        if !self.comfortable_threshold.is_finite()
            || !(0.0..=1.0).contains(&self.comfortable_threshold)
        {
            return Err(M1ManifestError::ThresholdOutOfRange {
                field: "comfortable_threshold",
            });
        }
        if self
            .low_thresholds
            .values()
            .into_iter()
            .any(|value| !value.is_finite() || !(0.0..1.0).contains(&value))
        {
            return Err(M1ManifestError::ThresholdOutOfRange {
                field: "low_thresholds",
            });
        }
        if self
            .low_thresholds
            .values()
            .into_iter()
            .any(|value| value >= self.comfortable_threshold)
        {
            return Err(M1ManifestError::ThresholdOutOfRange {
                field: "comfortable_threshold must exceed every low threshold",
            });
        }
        if !self.max_typed_failure_ratio.is_finite()
            || !(0.0..=1.0).contains(&self.max_typed_failure_ratio)
        {
            return Err(M1ManifestError::ThresholdOutOfRange {
                field: "max_typed_failure_ratio",
            });
        }
        if self.recovery_bound_ticks == 0 {
            return Err(M1ManifestError::ZeroBound {
                field: "recovery_bound_ticks",
            });
        }
        if self.max_queue_peak == 0 {
            return Err(M1ManifestError::ZeroBound {
                field: "max_queue_peak",
            });
        }
        if self.max_provenance_events == 0 {
            return Err(M1ManifestError::ZeroBound {
                field: "max_provenance_events",
            });
        }
        self.autonomy.validate().map_err(M1ManifestError::Autonomy)
    }
}
