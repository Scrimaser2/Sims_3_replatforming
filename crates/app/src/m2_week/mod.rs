//! TASK-127 M2: autonomous-week acceptance harness.
//!
//! The milestone measures one managed Sim across seven playable days through
//! the shared `GameSession`: need cycles/runtime health, budget conservation,
//! a clean mid-week canonical save/restore continuation, equal-seed repeat,
//! naturalness and negative controls. It is acceptance-only; fixes belong to
//! the owning slices.

mod manifest;
mod overview;
mod report;
mod run;

pub use manifest::{
    control_manifest, M2ExpensePolicy, M2ManifestError, M2WeekManifest, NeedLowThresholds,
    DEFAULT_M2_CHECKPOINT_INTERVAL, DEFAULT_M2_RESTORE_DAY, DEFAULT_M2_SEED, M2_WEEK_DAYS,
    M2_WEEK_SCHEMA_VERSION, M2_WEEK_TICKS,
};
pub use overview::{DayActionMetrics, DayNeedMetric, DayOverview, WeekObserver, WeekOverview};
pub use report::{
    build_naturalness, BudgetNegativeReceipt, BudgetReport, DayBudget, M2AcceptanceReport,
    M2Checkpoint, M2ControlRun, M2GateFailure, M2GuiReceipt, M2WeekRun, NaturalnessFailure,
    NaturalnessReport, RestoreApplication, SaveRestoreReceipt, M2_WEEK_REPORT_SCHEMA_VERSION,
};
pub use run::{
    budget_negative_check, build_m2_session, run_m2_acceptance, run_m2_week,
    run_m2_week_with_restore, M2Error,
};
