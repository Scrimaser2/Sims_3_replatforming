//! Versioned M2 (autonomous week) manifest: every threshold and budget is
//! fixed before the run, and the same manifest is serialized into the report.
//!
//! The manifest is the acceptance contract for seven playable days. Shorter
//! manifests are allowed for negative controls, but the main gate requires
//! exactly seven days.

use replatform_autonomy::AutonomyManifest;
use replatform_simulation::{NeedKind, TICKS_PER_DAY};
use serde::{Deserialize, Serialize};

/// Per-need Low alarm thresholds fixed before the run.
///
/// These are observation thresholds, not decay profiles; they sit above the
/// runtime decision threshold so a service can be attributed to the cycle.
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

    pub(crate) fn values(self) -> [f32; 6] {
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

/// Schema version of the M2 manifest and report.
pub const M2_WEEK_SCHEMA_VERSION: u16 = 1;
/// Deterministic default seed of the M2 week.
pub const DEFAULT_M2_SEED: u64 = 42;
/// Seven playable days.
pub const M2_WEEK_DAYS: u64 = 7;
/// `7 * TICKS_PER_DAY`; the main acceptance run length.
pub const M2_WEEK_TICKS: u64 = M2_WEEK_DAYS * TICKS_PER_DAY;
/// One checkpoint every in-game hour (3 600 s × 20 ticks).
pub const DEFAULT_M2_CHECKPOINT_INTERVAL: u64 = 72_000;
/// First mid-week day used as the restore target (day 4 of 0-based 7).
pub const DEFAULT_M2_RESTORE_DAY: u64 = 4;

/// Typed manifest rejection; no invalid manifest can start a run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum M2ManifestError {
    UnsupportedSchema { found: u16, expected: u16 },
    WrongDayLength { found: u64, days: u64 },
    NonWholeDay { found: u64 },
    InvalidCheckpointInterval { found: u64, ticks: u64 },
    InvalidRestoreDay { found: u64, days: u64 },
    WrongNeedSet,
    ThresholdOutOfRange { field: &'static str },
    ZeroBound { field: &'static str },
    InvalidWorkWindow { start_hour: u64, end_hour: u64 },
    NonPositiveExpense { field: &'static str },
    Autonomy(replatform_autonomy::AutonomyManifestError),
}

/// Serializable daily mandatory charges. Calibration belongs to TASK-145;
/// defaults are fixed so a week is reproducible before retuning.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct M2ExpensePolicy {
    pub rent: u64,
    pub utilities: u64,
    pub basics: u64,
    /// Charge day 0 as well as later days. Default true: the starter
    /// household's first ledger entry is visible immediately.
    pub charge_day_zero: bool,
}

impl Default for M2ExpensePolicy {
    fn default() -> Self {
        Self {
            rent: 50,
            utilities: 20,
            basics: 30,
            charge_day_zero: true,
        }
    }
}

impl M2ExpensePolicy {
    pub fn total_per_day(self) -> u64 {
        self.rent
            .saturating_add(self.utilities)
            .saturating_add(self.basics)
    }

    pub fn to_household_policy(self) -> crate::household_economy::HouseholdExpensePolicy {
        crate::household_economy::HouseholdExpensePolicy {
            rent: replatform_simulation::Money(self.rent),
            utilities: replatform_simulation::Money(self.utilities),
            basics: replatform_simulation::Money(self.basics),
            charge_day_zero: self.charge_day_zero,
        }
    }
}

/// Completed before the run and shared by the run and its report.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct M2WeekManifest {
    pub schema_version: u16,
    pub seed: u64,
    /// Simulated ticks; the main gate requires seven whole days.
    pub ticks: u64,
    pub checkpoint_interval_ticks: u64,
    /// Target mid-week restore day (0 disables the restore in the manifest;
    /// the orchestrator may still pass an explicit checkpoint).
    pub restore_day: u64,
    /// Frozen M2 need set in canonical order.
    pub needs: Vec<NeedKind>,
    pub low_thresholds: NeedLowThresholds,
    /// A need above this value counts as recovered.
    pub comfortable_threshold: f32,
    /// Maximum ticks between first service and recovery.
    pub recovery_bound_ticks: u64,
    /// Allowed share of typed failed cycles among all cycles.
    pub max_typed_failure_ratio: f32,
    pub max_queue_peak: usize,
    pub max_provenance_events: usize,
    /// Need value considered critical for the unserved-critical bound.
    pub critical_threshold: f32,
    /// Maximum consecutive ticks a need may stay critical without service.
    pub max_critical_unserved_ticks: u64,
    /// Maximum hunger observed when an Eating action starts.
    pub max_eating_start_hunger: f32,
    /// Maximum energy observed when a Sleeping action starts.
    pub max_sleep_start_energy: f32,
    /// Minimum share of all sleeping ticks that must fall in the Night phase.
    pub min_sleep_night_share: f32,
    /// Work window in clock hours (inclusive start, exclusive end).
    pub work_window_start_hour: u64,
    pub work_window_end_hour: u64,
    pub starting_money: u64,
    pub disable_autonomous_career: bool,
    pub expense_policy: M2ExpensePolicy,
    pub autonomy: AutonomyManifest,
}

impl Default for M2WeekManifest {
    fn default() -> Self {
        Self {
            schema_version: M2_WEEK_SCHEMA_VERSION,
            seed: DEFAULT_M2_SEED,
            ticks: M2_WEEK_TICKS,
            checkpoint_interval_ticks: DEFAULT_M2_CHECKPOINT_INTERVAL,
            restore_day: DEFAULT_M2_RESTORE_DAY,
            needs: NeedKind::ALL.to_vec(),
            low_thresholds: NeedLowThresholds::default(),
            // Above the maximum effective Social threshold (0.75) and below
            // the smallest single-affordance restore from its Low (0.8).
            comfortable_threshold: 0.78,
            recovery_bound_ticks: 2_000,
            max_typed_failure_ratio: 0.05,
            max_queue_peak: replatform_autonomy::MAX_ACTION_QUEUE_LENGTH,
            // One week produces substantially more action provenance than a
            // day; the cap is a budget, not a silent drop target.
            max_provenance_events: 262_144,
            critical_threshold: 0.25,
            max_critical_unserved_ticks: 600,
            max_eating_start_hunger: 0.95,
            max_sleep_start_energy: 0.95,
            min_sleep_night_share: 0.3,
            work_window_start_hour: 9,
            work_window_end_hour: 17,
            starting_money: 1_000,
            disable_autonomous_career: false,
            expense_policy: M2ExpensePolicy::default(),
            autonomy: AutonomyManifest {
                // Pin the M1 preemption threshold (0.41) so the week exercises
                // interruption/recovery; the separate 0.25 unserved-critical
                // metric is observational and stricter.
                critical_need_threshold: 0.41,
                ..AutonomyManifest::default()
            },
        }
    }
}

impl M2WeekManifest {
    /// Full validation before any session is built.
    pub fn validate(&self) -> Result<(), M2ManifestError> {
        if self.schema_version != M2_WEEK_SCHEMA_VERSION {
            return Err(M2ManifestError::UnsupportedSchema {
                found: self.schema_version,
                expected: M2_WEEK_SCHEMA_VERSION,
            });
        }
        if self.ticks == 0 || self.ticks > M2_WEEK_TICKS {
            return Err(M2ManifestError::WrongDayLength {
                found: self.ticks,
                days: self.ticks / TICKS_PER_DAY,
            });
        }
        if !self.ticks.is_multiple_of(TICKS_PER_DAY) {
            return Err(M2ManifestError::NonWholeDay { found: self.ticks });
        }
        let days = self.ticks / TICKS_PER_DAY;
        if self.checkpoint_interval_ticks == 0
            || self.checkpoint_interval_ticks > self.ticks
            || !self.ticks.is_multiple_of(self.checkpoint_interval_ticks)
        {
            return Err(M2ManifestError::InvalidCheckpointInterval {
                found: self.checkpoint_interval_ticks,
                ticks: self.ticks,
            });
        }
        if self.restore_day != 0 && (self.restore_day >= days || self.restore_day + 1 > days) {
            return Err(M2ManifestError::InvalidRestoreDay {
                found: self.restore_day,
                days,
            });
        }
        if self.needs != NeedKind::ALL {
            return Err(M2ManifestError::WrongNeedSet);
        }
        let low = self.low_thresholds.values();
        if low
            .iter()
            .any(|value| !value.is_finite() || !(0.0..1.0).contains(value))
        {
            return Err(M2ManifestError::ThresholdOutOfRange {
                field: "low_thresholds",
            });
        }
        if !self.comfortable_threshold.is_finite()
            || !(0.0..=1.0).contains(&self.comfortable_threshold)
        {
            return Err(M2ManifestError::ThresholdOutOfRange {
                field: "comfortable_threshold",
            });
        }
        if low.iter().any(|value| *value >= self.comfortable_threshold) {
            return Err(M2ManifestError::ThresholdOutOfRange {
                field: "comfortable_threshold must exceed every low threshold",
            });
        }
        if !self.critical_threshold.is_finite()
            || !(0.0..self.comfortable_threshold).contains(&self.critical_threshold)
        {
            return Err(M2ManifestError::ThresholdOutOfRange {
                field: "critical_threshold",
            });
        }
        if !(0.0..=1.0).contains(&self.max_eating_start_hunger) {
            return Err(M2ManifestError::ThresholdOutOfRange {
                field: "max_eating_start_hunger",
            });
        }
        if !self.max_sleep_start_energy.is_finite()
            || !(0.0..=1.0).contains(&self.max_sleep_start_energy)
        {
            return Err(M2ManifestError::ThresholdOutOfRange {
                field: "max_sleep_start_energy",
            });
        }
        if !self.min_sleep_night_share.is_finite()
            || !(0.0..=1.0).contains(&self.min_sleep_night_share)
        {
            return Err(M2ManifestError::ThresholdOutOfRange {
                field: "min_sleep_night_share",
            });
        }
        if self.recovery_bound_ticks == 0 {
            return Err(M2ManifestError::ZeroBound {
                field: "recovery_bound_ticks",
            });
        }
        if self.max_critical_unserved_ticks == 0 {
            return Err(M2ManifestError::ZeroBound {
                field: "max_critical_unserved_ticks",
            });
        }
        if !self.max_typed_failure_ratio.is_finite()
            || !(0.0..=1.0).contains(&self.max_typed_failure_ratio)
        {
            return Err(M2ManifestError::ThresholdOutOfRange {
                field: "max_typed_failure_ratio",
            });
        }
        if self.max_queue_peak == 0 {
            return Err(M2ManifestError::ZeroBound {
                field: "max_queue_peak",
            });
        }
        if self.max_provenance_events == 0 {
            return Err(M2ManifestError::ZeroBound {
                field: "max_provenance_events",
            });
        }
        if self.work_window_start_hour >= self.work_window_end_hour
            || self.work_window_start_hour >= 24
            || self.work_window_end_hour > 24
        {
            return Err(M2ManifestError::InvalidWorkWindow {
                start_hour: self.work_window_start_hour,
                end_hour: self.work_window_end_hour,
            });
        }
        if self.expense_policy.rent == 0
            || self.expense_policy.utilities == 0
            || self.expense_policy.basics == 0
        {
            return Err(M2ManifestError::NonPositiveExpense {
                field: "expense_policy",
            });
        }
        self.autonomy.validate().map_err(M2ManifestError::Autonomy)
    }

    pub fn days(&self) -> u64 {
        self.ticks / TICKS_PER_DAY
    }

    pub fn restore_tick(&self) -> Option<u64> {
        if self.restore_day == 0 {
            None
        } else {
            Some(self.restore_day * TICKS_PER_DAY)
        }
    }
}

/// Two-day negative control: career disabled, no starting money and an
/// aggressive rent so the fixed debt limit is reached immediately.
pub fn control_manifest() -> M2WeekManifest {
    let mut manifest = M2WeekManifest {
        ticks: 2 * TICKS_PER_DAY,
        restore_day: 0,
        starting_money: 0,
        disable_autonomous_career: true,
        expense_policy: M2ExpensePolicy {
            rent: 1_000,
            utilities: 20,
            basics: 30,
            charge_day_zero: true,
        },
        ..M2WeekManifest::default()
    };
    manifest.seed = DEFAULT_M2_SEED;
    manifest
}
