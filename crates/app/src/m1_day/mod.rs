//! TASK-125 M1 milestone: one playable game day.
//!
//! The milestone only measures and proves: it wires the TASK-119..124 slices
//! into the shared `GameSession`, fixes a versioned manifest before the run,
//! and derives every acceptance flag from observed provenance rather than
//! from the final state alone.

mod audit;
mod manifest;
mod metrics;
mod provenance;
mod report;
mod run;

pub use audit::{
    audit_setup, ForbiddenSetupFact, SetupAuditFact, SetupAuditReport, SetupFactClass,
    SETUP_AUDIT_SCHEMA_VERSION,
};
pub use manifest::{
    M1DayManifest, M1ManifestError, NeedLowThresholds, DEFAULT_M1_CHECKPOINT_INTERVAL,
    DEFAULT_M1_SEED, M1_DAY_SCHEMA_VERSION, MAX_M1_TICKS,
};
pub use metrics::{
    ActionOutcomeMetrics, ActivityBucket, CycleFailureKind, DaySampler, M1Phase, NeedCycleReceipt,
    NeedMetric, MAX_CYCLE_RECEIPTS_PER_NEED,
};
pub use provenance::{ProvenanceEvent, ProvenanceLog, ProvenanceOutcome};
pub use report::{
    GuiDisposition, GuiEvidence, GuiReceipt, HeadlessDisposition, InvariantCounters, M1DayReport,
    M1GateFailure, OrphanCounters, StuckCounters,
};
pub use run::{
    build_m1_session, phase_label, run_m1_day, run_m1_day_with_controls, M1DayControls, M1DayError,
};
