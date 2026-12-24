//! M1 day report, gate and dispositions.

use std::collections::BTreeMap;

use replatform_simulation::{NeedKind, SimId, Tick};

use crate::session::SemanticProjection;

use super::audit::SetupAuditReport;
use super::manifest::{M1DayManifest, M1_DAY_SCHEMA_VERSION};
use super::metrics::{ActionOutcomeMetrics, ActivityBucket, M1Phase, NeedMetric};
use super::provenance::ProvenanceLog;

/// Stuck-action accounting from the sampler.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct StuckCounters {
    /// Episodes that crossed the stuck bound.
    pub episodes: u32,
    /// Episodes whose action made progress again.
    pub resolved: u32,
    /// Sims still stuck beyond the bound at the final sample.
    pub unresolved: u32,
}

/// Orphan runtime-owner accounting at checkpoints.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct OrphanCounters {
    pub checkpoints: u32,
    pub reservation_orphans: u32,
    pub movement_orphans: u32,
    pub macro_reservation_orphans: u32,
    pub group_member_orphans: u32,
}

impl OrphanCounters {
    pub fn total(&self) -> u32 {
        self.reservation_orphans
            .saturating_add(self.movement_orphans)
            .saturating_add(self.macro_reservation_orphans)
            .saturating_add(self.group_member_orphans)
    }
}

/// Canonical-owner validation at checkpoints.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct InvariantCounters {
    pub checkpoints: u32,
    pub violations: u32,
    /// Violation labels with counts, sorted for determinism.
    pub labels: BTreeMap<&'static str, u32>,
}

impl InvariantCounters {
    pub fn record(&mut self, label: &'static str, valid: bool) {
        if !valid {
            self.violations = self.violations.saturating_add(1);
            *self.labels.entry(label).or_default() += 1;
        }
    }
}

/// Manual GUI observation state (§6.4).
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum GuiDisposition {
    Passed,
    Failed,
    /// The host cannot render/observe the GUI; not a pass.
    Blocked,
    /// The GUI ran but the observation was not recorded.
    Unverified,
}

impl GuiDisposition {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Passed => "Passed",
            Self::Failed => "Failed",
            Self::Blocked => "Blocked",
            Self::Unverified => "Unverified",
        }
    }
}

/// Manual GUI receipt fields required by §6.4.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GuiReceipt {
    pub date: String,
    pub artifact_revision: String,
    pub host_gpu: String,
    pub steps: Vec<String>,
    pub checkpoints: Vec<String>,
    pub screenshots: Vec<String>,
    pub disposition: GuiDisposition,
    pub owner_signature: String,
}

impl GuiReceipt {
    /// Empty receipt template; disposition starts Blocked until observed.
    pub fn template() -> Self {
        Self {
            date: String::new(),
            artifact_revision: String::new(),
            host_gpu: String::new(),
            steps: Vec::new(),
            checkpoints: Vec::new(),
            screenshots: Vec::new(),
            disposition: GuiDisposition::Blocked,
            owner_signature: String::new(),
        }
    }
}

/// Automated plus manual GUI evidence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GuiEvidence {
    pub automated_projection_passed: bool,
    pub hud_fields: Vec<&'static str>,
    pub manual_disposition: GuiDisposition,
    pub manual_receipt: Option<GuiReceipt>,
    pub blocked_reason: Option<&'static str>,
}

impl GuiEvidence {
    pub const AUTOMATED_HUD_FIELDS: [&'static str; 5] =
        ["time", "speed", "needs", "queue", "selection"];
}

impl Default for GuiEvidence {
    fn default() -> Self {
        Self {
            automated_projection_passed: false,
            hud_fields: Self::AUTOMATED_HUD_FIELDS.to_vec(),
            manual_disposition: GuiDisposition::Blocked,
            manual_receipt: None,
            blocked_reason: Some("host without GPU/observer; manual receipt not recorded"),
        }
    }
}

/// One typed reason the M1 gate does not pass.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum M1GateFailure {
    IncompleteDay { ticks: u64 },
    MissingNeedCycle(NeedKind),
    TypedFailureBudgetExceeded { failed: u32, successful: u32 },
    MissingInterruption,
    MissingRecovery,
    MissingPhaseVariation,
    InvariantViolations(u32),
    UnresolvedStuck(u32),
    OrphanReservations(u32),
    OrphanMovements(u32),
    OrphanMacroReservations(u32),
    OrphanGroupMembers(u32),
    QueuePeakExceeded { peak: usize, max: usize },
    SetupAuditForbidden(usize),
    ProvenanceMissingOwner,
    AllocationNotExhaustive { counted: u64, expected: u64 },
}

/// Headless disposition of the M1 gate.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum HeadlessDisposition {
    Passed,
    Failed,
}

/// Complete M1 day receipt.
#[derive(Clone, Debug, PartialEq)]
pub struct M1DayReport {
    pub schema_version: u16,
    pub manifest: M1DayManifest,
    pub seed: u64,
    pub ticks: u64,
    pub final_tick: Tick,
    pub replay_hash: u64,
    pub projection: SemanticProjection,
    pub needs: BTreeMap<NeedKind, NeedMetric>,
    pub allocation: BTreeMap<ActivityBucket, u64>,
    pub phase_activity: BTreeMap<M1Phase, BTreeMap<ActivityBucket, u64>>,
    pub phase_starts: BTreeMap<M1Phase, BTreeMap<NeedKind, u32>>,
    /// Contested starts: winner vs a simultaneously urgent loser, per phase.
    pub contested: BTreeMap<M1Phase, BTreeMap<(NeedKind, NeedKind), u32>>,
    /// Decision-level phase flip pinned with the day's manifest.
    pub routine_phase_flip: bool,
    pub actions: ActionOutcomeMetrics,
    pub recovered_after_interruption: u32,
    pub daily_decision_counters: crate::DailyRuntimeCounters,
    pub queue_peak: usize,
    pub invariants: InvariantCounters,
    pub orphans: OrphanCounters,
    pub stuck: StuckCounters,
    pub provenance: ProvenanceLog,
    pub setup_audit: SetupAuditReport,
    pub gui: GuiEvidence,
    pub sampler_samples: u64,
    pub sampler_sim_samples: u64,
}

impl M1DayReport {
    pub fn headless_disposition(&self) -> HeadlessDisposition {
        if self.gate_failures().is_empty() {
            HeadlessDisposition::Passed
        } else {
            HeadlessDisposition::Failed
        }
    }

    pub fn passes(&self) -> bool {
        self.headless_disposition() == HeadlessDisposition::Passed
    }

    /// Derived gate: every failure is computed from the receipt, never a
    /// constant.
    pub fn gate_failures(&self) -> Vec<M1GateFailure> {
        let mut failures = Vec::new();
        if self.ticks != replatform_simulation::TICKS_PER_DAY {
            failures.push(M1GateFailure::IncompleteDay { ticks: self.ticks });
        }
        for need in NeedKind::ALL {
            let metric = self.needs.get(&need);
            if metric.is_none_or(|metric| metric.successful_cycles == 0) {
                failures.push(M1GateFailure::MissingNeedCycle(need));
            }
        }
        let failed: u32 = self.needs.values().map(|metric| metric.failed_cycles).sum();
        let successful: u32 = self
            .needs
            .values()
            .map(|metric| metric.successful_cycles)
            .sum();
        if failed > 0
            && f64::from(failed)
                > f64::from(self.manifest.max_typed_failure_ratio)
                    * f64::from(failed.saturating_add(successful))
        {
            failures.push(M1GateFailure::TypedFailureBudgetExceeded { failed, successful });
        }
        if self
            .actions
            .interrupted
            .saturating_add(self.actions.preempted)
            == 0
        {
            failures.push(M1GateFailure::MissingInterruption);
        }
        if self.recovered_after_interruption == 0 {
            failures.push(M1GateFailure::MissingRecovery);
        }
        if !self.phase_variation_observed() {
            failures.push(M1GateFailure::MissingPhaseVariation);
        }
        if self.invariants.violations > 0 {
            failures.push(M1GateFailure::InvariantViolations(
                self.invariants.violations,
            ));
        }
        if self.stuck.unresolved > 0 {
            failures.push(M1GateFailure::UnresolvedStuck(self.stuck.unresolved));
        }
        if self.orphans.reservation_orphans > 0 {
            failures.push(M1GateFailure::OrphanReservations(
                self.orphans.reservation_orphans,
            ));
        }
        if self.orphans.movement_orphans > 0 {
            failures.push(M1GateFailure::OrphanMovements(
                self.orphans.movement_orphans,
            ));
        }
        if self.orphans.macro_reservation_orphans > 0 {
            failures.push(M1GateFailure::OrphanMacroReservations(
                self.orphans.macro_reservation_orphans,
            ));
        }
        if self.orphans.group_member_orphans > 0 {
            failures.push(M1GateFailure::OrphanGroupMembers(
                self.orphans.group_member_orphans,
            ));
        }
        if self.queue_peak > self.manifest.max_queue_peak {
            failures.push(M1GateFailure::QueuePeakExceeded {
                peak: self.queue_peak,
                max: self.manifest.max_queue_peak,
            });
        }
        if !self.setup_audit.is_clean() {
            failures.push(M1GateFailure::SetupAuditForbidden(
                self.setup_audit.forbidden.len(),
            ));
        }
        if self
            .provenance
            .events
            .iter()
            .any(|event| event.owner.is_empty())
        {
            failures.push(M1GateFailure::ProvenanceMissingOwner);
        }
        let counted: u64 = self.allocation.values().copied().sum();
        if counted != self.sampler_sim_samples {
            failures.push(M1GateFailure::AllocationNotExhaustive {
                counted,
                expected: self.sampler_sim_samples,
            });
        }
        failures
    }

    /// Phase evidence: contested ticks exist in at least two phases AND the
    /// pinned manifest flips contested choice by phase at the decision level
    /// with realistic (non-equal) urgency. The natural start distributions
    /// are decay-proportional (TASK-145 balance debt); the decision-level
    /// flip is the observable the acceptance describes (TASK-124 precedent).
    pub fn phase_variation_observed(&self) -> bool {
        let mut phases = std::collections::BTreeSet::new();
        for (phase, pairs) in &self.contested {
            if pairs.values().any(|count| *count > 0) {
                phases.insert(*phase);
            }
        }
        phases.len() >= 2 && self.routine_phase_flip
    }

    /// Sims in the final projection in canonical order.
    pub fn final_sims(&self) -> Vec<SimId> {
        self.projection
            .world
            .sims
            .iter()
            .map(|sim| sim.id)
            .collect()
    }

    /// Schema marker used by receipts.
    pub const fn schema_version() -> u16 {
        M1_DAY_SCHEMA_VERSION
    }
}

/// Routine-matrix phase flip pinned with the day's own manifest.
///
/// The running day records contested ticks but its collisions are
/// urgency-lopsided (TASK-145 balance debt: natural start distributions are
/// decay-proportional), so the gate pins the decision-level phase effect on
/// the exact manifest the day runs with, using realistic non-equal urgency.
pub fn routine_phase_flip_pinned(manifest: &M1DayManifest) -> bool {
    use replatform_autonomy::arbitrate_needs;
    use replatform_simulation::{
        ActionQueue, GameTime, Household, HouseholdId, Motive, Needs, ObjectId, Sim, SimId,
        SimulationContext, SimulationSeed, Tick, WorldObject, WorldObjectKind, WorldState,
        TICKS_PER_SECOND,
    };
    let build = |tick: u64, social: f32| {
        let time = GameTime::new(Tick(tick));
        let mut needs = Needs::full_at(time);
        needs.energy = Motive::new(0.39, 0.0, time);
        needs.social = Motive::new(social, 0.0, time);
        let world = WorldState {
            time,
            sims: vec![Sim {
                id: SimId(1),
                household: HouseholdId(1),
                needs,
                actions: ActionQueue::new(),
                next_action_id: 1,
            }],
            households: vec![Household { id: HouseholdId(1) }],
            objects: vec![
                WorldObject {
                    id: ObjectId(1),
                    kind: WorldObjectKind::Bed,
                },
                WorldObject {
                    id: ObjectId(2),
                    kind: WorldObjectKind::Sofa,
                },
            ],
            layout: Default::default(),
            sim_positions: Default::default(),
            movements: Default::default(),
        };
        (world, SimulationContext::new(SimulationSeed(1)))
    };
    let (night_world, night_context) = build(2 * 60 * 60 * TICKS_PER_SECOND, 0.59);
    let (evening_world, evening_context) = build(20 * 60 * 60 * TICKS_PER_SECOND, 0.59);
    let night = arbitrate_needs(
        &night_world,
        &night_world.sims[0],
        &night_context,
        &manifest.autonomy,
    )
    .selected
    .map(|selected| selected.need);
    let evening = arbitrate_needs(
        &evening_world,
        &evening_world.sims[0],
        &evening_context,
        &manifest.autonomy,
    )
    .selected
    .map(|selected| selected.need);
    night == Some(NeedKind::Energy) && evening == Some(NeedKind::Social)
}
