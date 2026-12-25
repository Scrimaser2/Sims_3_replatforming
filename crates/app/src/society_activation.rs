//! TASK-128: society activation and activity-level equivalence harness.
//!
//! The harness runs the main `GameSession` with background households and the
//! M3 policy preset, then compares a continuous-focus branch against a
//! focus-switching branch. Equivalence is reported per architecture class:
//!
//! - E1 exact: population/lifecycle/genealogy/household/work ledgers, activity
//!   schedules/due queues, canonical identities and semantic event outcomes.
//! - E2 tolerant: motives evaluated analytically at the final tick, non-family
//!   relationships within a documented bound, economy ledger/conservation and
//!   `rng_draws` within a documented bound.
//! - E3 excluded: in-flight actions/movements/coordinator transients, group
//!   sessions, in-flight policy requests, the ring trace/replay hash and
//!   wall-clock counters. These are listed in every report, never compared.
//!
//! A negative control deliberately breaks the switch path (direct relationship
//! mutation or a dropped background event) and must be detected.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use replatform_simulation::{
    validate_economy_state, validate_genealogy_state, validate_households, validate_identity_state,
    validate_lifecycle_state, validate_population_with_known_lots, validate_work_state,
    ActivityLevel, GameTime, NeedKind, RelationshipKey, SimId, Tick, TICKS_PER_DAY,
};
use replatform_world::LotId;

use crate::{
    background::BackgroundCounters,
    daily::DailyRuntimeCounters,
    session::{PlayerCommand, SemanticProjection, SocietyPolicyPreset},
    society::{build_society_session, SocietySetup},
};

pub const SOCIETY_ACTIVATION_SCHEMA_VERSION: u16 = 1;
/// Default acceptance matrix: 30 full days.
pub const DEFAULT_SOCIETY_TICKS: u64 = 30 * TICKS_PER_DAY;
/// Default focus-switch interval (6 hours).
pub const DEFAULT_FOCUS_SWITCH_TICKS: u64 = TICKS_PER_DAY / 4;
/// Default checkpoint interval (one in-game hour).
pub const DEFAULT_CHECKPOINT_INTERVAL_TICKS: u64 = 72_000;

/// Typed negative-control fault applied at focus switches.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum SocietyFault {
    /// No fault; the positive switched branch.
    #[default]
    None,
    /// Directly mutates a relationship, bypassing the canonical social owner.
    DirectRelationshipMutation,
    /// Drops one due background event, simulating a lost background tick.
    DropBackgroundEvent,
}

/// Documented E2 tolerance bounds fixed before the run.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EquivalenceBounds {
    /// Maximum number of non-family relationship pairs allowed to differ.
    pub max_relationship_divergent_pairs: usize,
    /// Maximum allowed absolute relationship dimension delta.
    pub max_relationship_dimension_delta: i16,
    /// Maximum allowed `rng_draws` delta.
    pub max_rng_draw_delta: u64,
    /// Maximum allowed analytic motive value delta at the final tick.
    pub max_motive_value_delta: f32,
    /// Require the economy transaction/account/debt ledger to be exact.
    pub require_exact_economy_ledger: bool,
}

impl Default for EquivalenceBounds {
    fn default() -> Self {
        Self {
            max_relationship_divergent_pairs: 0,
            max_relationship_dimension_delta: 0,
            max_rng_draw_delta: 0,
            max_motive_value_delta: 1e-5,
            require_exact_economy_ledger: true,
        }
    }
}

/// Versioned society-activation manifest. All thresholds and bounds are fixed
/// before the run; the same manifest is serialized into the report.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocietyActivationManifest {
    pub schema_version: u16,
    pub seed: u64,
    pub ticks: u64,
    pub background_households: u8,
    pub split_headroom: u8,
    pub preset: SocietyPolicyPreset,
    pub starting_money: u64,
    pub max_active_sims: usize,
    pub max_households: usize,
    pub focus_switch_ticks: u64,
    pub checkpoint_interval_ticks: u64,
    pub negative_control: SocietyFault,
    pub equivalence: EquivalenceBounds,
    pub autonomy: replatform_autonomy::AutonomyManifest,
}

impl Default for SocietyActivationManifest {
    fn default() -> Self {
        Self {
            schema_version: SOCIETY_ACTIVATION_SCHEMA_VERSION,
            seed: 42,
            ticks: DEFAULT_SOCIETY_TICKS,
            background_households: 5,
            split_headroom: 1,
            preset: SocietyPolicyPreset::M3,
            starting_money: 1_000,
            max_active_sims: 28,
            max_households: 7,
            focus_switch_ticks: DEFAULT_FOCUS_SWITCH_TICKS,
            checkpoint_interval_ticks: DEFAULT_CHECKPOINT_INTERVAL_TICKS,
            negative_control: SocietyFault::DirectRelationshipMutation,
            equivalence: EquivalenceBounds::default(),
            autonomy: Default::default(),
        }
    }
}

impl SocietyActivationManifest {
    pub fn validate(&self) -> Result<(), SocietyActivationError> {
        if self.schema_version != SOCIETY_ACTIVATION_SCHEMA_VERSION {
            return Err(SocietyActivationError::Manifest(format!(
                "unsupported schema {} (expected {SOCIETY_ACTIVATION_SCHEMA_VERSION})",
                self.schema_version
            )));
        }
        if self.ticks == 0 {
            return Err(SocietyActivationError::Manifest(
                "ticks must be positive".into(),
            ));
        }
        let residential_lots = 1_usize
            .checked_add(usize::from(self.background_households))
            .and_then(|value| value.checked_add(usize::from(self.split_headroom)))
            .ok_or_else(|| SocietyActivationError::Manifest("background counts overflow".into()))?;
        if residential_lots > 8 {
            return Err(SocietyActivationError::Manifest(format!(
                "requires {residential_lots} residential lots but the starter shell caps at 8"
            )));
        }
        let initial_sims = 1 + 2 * usize::from(self.background_households);
        let initial_households = 1 + usize::from(self.background_households);
        if self.max_active_sims < initial_sims || self.max_households < initial_households {
            return Err(SocietyActivationError::Manifest(format!(
                "pre-registered bounds below the initial society (sims={initial_sims}, households={initial_households})"
            )));
        }
        if self.max_households > residential_lots {
            return Err(SocietyActivationError::Manifest(
                "max_households cannot exceed residential lots".into(),
            ));
        }
        if self.max_active_sims > residential_lots * 4 {
            return Err(SocietyActivationError::Manifest(
                "max_active_sims cannot exceed starter lot capacity".into(),
            ));
        }
        if self.focus_switch_ticks == 0 {
            return Err(SocietyActivationError::Manifest(
                "focus_switch_ticks must be positive for an equivalence matrix".into(),
            ));
        }
        if self.focus_switch_ticks >= self.ticks {
            return Err(SocietyActivationError::Manifest(
                "focus_switch_ticks must be shorter than the run".into(),
            ));
        }
        if self.checkpoint_interval_ticks == 0 || self.checkpoint_interval_ticks > self.ticks {
            return Err(SocietyActivationError::Manifest(
                "checkpoint_interval_ticks must be in (0, ticks]".into(),
            ));
        }
        if self.equivalence.max_relationship_dimension_delta < 0 {
            return Err(SocietyActivationError::Manifest(
                "relationship dimension delta cannot be negative".into(),
            ));
        }
        if self.equivalence.max_motive_value_delta.is_finite()
            && (self.equivalence.max_motive_value_delta < 0.0
                || self.equivalence.max_motive_value_delta > 1.0)
        {
            return Err(SocietyActivationError::Manifest(
                "motive delta must be within [0, 1]".into(),
            ));
        }
        if self.preset != SocietyPolicyPreset::M3 {
            return Err(SocietyActivationError::Manifest(
                "society activation requires the M3 preset (relationship/household policy, birth off)".into(),
            ));
        }
        Ok(())
    }
}

/// Typed harness failure.
#[derive(Debug)]
pub enum SocietyActivationError {
    Manifest(String),
    Setup(String),
    Advance(String),
    InvalidState(String),
    NegativeControlNotApplied,
}

impl std::fmt::Display for SocietyActivationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Manifest(value) | Self::Advance(value) | Self::InvalidState(value) => {
                f.write_str(value)
            }
            Self::Setup(value) => write!(f, "setup: {value}"),
            Self::NegativeControlNotApplied => f.write_str("negative control could not be applied"),
        }
    }
}

impl std::error::Error for SocietyActivationError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum BranchLabel {
    Baseline,
    Switched,
    Repeat,
    NegativeControl,
}

/// One branch run: final canonical projection, counters and invariant receipt.
#[derive(Clone, Debug)]
pub struct BranchResult {
    pub label: BranchLabel,
    pub ticks: u64,
    pub focus_switches: usize,
    pub projection: SemanticProjection,
    pub background: BackgroundCounters,
    pub daily: DailyRuntimeCounters,
    pub fault_applied: bool,
    pub invariant_checkpoints: usize,
    pub invariant_violations: usize,
    pub last_invariant_failure: Option<String>,
    pub transients_clean: bool,
    pub reservation_orphans: usize,
    pub movement_orphans: usize,
    pub group_member_orphans: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum EquivalenceClass {
    E1,
    E2,
    E3Excluded,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct DivergenceEntry {
    pub class: EquivalenceClass,
    pub path: String,
    pub expected: String,
    pub actual: String,
    pub reason: String,
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct DivergenceReport {
    pub e1_exact: bool,
    pub e2_within_bounds: bool,
    pub entries: Vec<DivergenceEntry>,
    pub excluded_e3: Vec<&'static str>,
}

impl DivergenceReport {
    pub fn detected(&self) -> bool {
        !self.e1_exact || !self.e2_within_bounds
    }

    fn e1(&mut self, path: &str, expected: String, actual: String, reason: &str) {
        self.e1_exact = false;
        self.entries.push(DivergenceEntry {
            class: EquivalenceClass::E1,
            path: path.to_owned(),
            expected,
            actual,
            reason: reason.to_owned(),
        });
    }

    fn e2(&mut self, path: &str, expected: String, actual: String, reason: &str) {
        self.e2_within_bounds = false;
        self.entries.push(DivergenceEntry {
            class: EquivalenceClass::E2,
            path: path.to_owned(),
            expected,
            actual,
            reason: reason.to_owned(),
        });
    }
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct RuntimeParity {
    pub background_equal: bool,
    pub daily_counters_equal: bool,
    pub entries: Vec<DivergenceEntry>,
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct InvariantReceipt {
    pub checkpoints: usize,
    pub violations: usize,
    pub last_failure: Option<String>,
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct PopulationReceipt {
    pub sims: usize,
    pub households: usize,
    pub max_active_sims: usize,
    pub max_households: usize,
    pub within_bounds: bool,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct SocietyActivationGate {
    pub positive_equivalent: bool,
    pub negative_control_detected: bool,
    pub equal_seed_repeat: bool,
    pub runtime_parity_ok: bool,
    pub invariants_ok: bool,
    pub population_bounds_ok: bool,
    pub background_activity_observed: bool,
    pub passed: bool,
}

#[derive(Clone, Debug)]
pub struct SocietyActivationReport {
    pub schema_version: u16,
    pub manifest: SocietyActivationManifest,
    pub baseline: BranchResult,
    pub switched: BranchResult,
    pub repeat: BranchResult,
    pub negative_control: Option<BranchResult>,
    pub positive_divergence: DivergenceReport,
    pub negative_divergence: Option<DivergenceReport>,
    pub runtime_parity: RuntimeParity,
    pub invariants: InvariantReceipt,
    pub population: PopulationReceipt,
    pub gate: SocietyActivationGate,
    pub elapsed: Duration,
}

/// Runs the full matrix: baseline, focus-switched, equal-seed repeat and the
/// configured negative control. The positive branch must be equivalent and the
/// negative branch must be detected.
pub fn run_society_activation(
    manifest: &SocietyActivationManifest,
) -> Result<SocietyActivationReport, SocietyActivationError> {
    manifest.validate()?;
    let started = Instant::now();
    let baseline = run_branch(manifest, BranchLabel::Baseline, SocietyFault::None)?;
    let switched = run_branch(manifest, BranchLabel::Switched, SocietyFault::None)?;
    let repeat = run_branch(manifest, BranchLabel::Repeat, SocietyFault::None)?;
    let negative = if manifest.negative_control == SocietyFault::None {
        None
    } else {
        Some(run_branch(
            manifest,
            BranchLabel::NegativeControl,
            manifest.negative_control,
        )?)
    };

    let positive_divergence = compare_branches(&baseline, &switched, &manifest.equivalence);
    let negative_divergence = negative
        .as_ref()
        .map(|control| compare_branches(&baseline, control, &manifest.equivalence));
    let negative_control_detected = negative
        .as_ref()
        .zip(negative_divergence.as_ref())
        .is_some_and(|(control, divergence)| control.fault_applied && divergence.detected());
    // `Repeat` must reproduce the focus-switched branch, not the no-switch
    // baseline: comparing them to the baseline would make the equal-seed
    // check tautological (TASK-128).
    let equal_seed_repeat = repeat.projection == switched.projection
        && repeat.background == switched.background
        && repeat.daily == switched.daily
        && repeat.focus_switches == switched.focus_switches;
    let runtime_parity = check_runtime_parity(&baseline, &switched, &repeat);
    let invariants = InvariantReceipt {
        checkpoints: baseline
            .invariant_checkpoints
            .max(switched.invariant_checkpoints)
            .max(repeat.invariant_checkpoints)
            .max(
                negative
                    .as_ref()
                    .map_or(0, |item| item.invariant_checkpoints),
            ),
        violations: baseline
            .invariant_violations
            .max(switched.invariant_violations)
            .max(repeat.invariant_violations)
            .max(
                negative
                    .as_ref()
                    .map_or(0, |item| item.invariant_violations),
            ),
        last_failure: baseline
            .last_invariant_failure
            .clone()
            .or_else(|| switched.last_invariant_failure.clone())
            .or_else(|| repeat.last_invariant_failure.clone())
            .or_else(|| {
                negative
                    .as_ref()
                    .and_then(|item| item.last_invariant_failure.clone())
            }),
    };
    let population = PopulationReceipt {
        sims: switched.projection.world.sims.len(),
        households: switched.projection.world.households.len(),
        max_active_sims: manifest.max_active_sims,
        max_households: manifest.max_households,
        within_bounds: switched.projection.world.sims.len() <= manifest.max_active_sims
            && switched.projection.world.households.len() <= manifest.max_households,
    };
    let background_activity_observed = baseline.background.social_interactions > 0
        && baseline.background.topology_transitions > 0
        && switched.background.social_interactions > 0
        && switched.background.topology_transitions > 0;
    let gate = SocietyActivationGate {
        positive_equivalent: !positive_divergence.detected(),
        negative_control_detected,
        equal_seed_repeat,
        runtime_parity_ok: runtime_parity.entries.is_empty(),
        invariants_ok: invariants.violations == 0,
        population_bounds_ok: population.within_bounds,
        background_activity_observed,
        passed: false,
    };
    let mut report = SocietyActivationReport {
        schema_version: SOCIETY_ACTIVATION_SCHEMA_VERSION,
        manifest: manifest.clone(),
        baseline,
        switched,
        repeat,
        negative_control: negative,
        positive_divergence,
        negative_divergence,
        runtime_parity,
        invariants,
        population,
        gate,
        elapsed: started.elapsed(),
    };
    report.gate.passed = report.gate.positive_equivalent
        && report.gate.negative_control_detected
        && report.gate.equal_seed_repeat
        && report.gate.runtime_parity_ok
        && report.gate.invariants_ok
        && report.gate.population_bounds_ok
        && report.gate.background_activity_observed;
    Ok(report)
}

fn run_branch(
    manifest: &SocietyActivationManifest,
    label: BranchLabel,
    fault: SocietyFault,
) -> Result<BranchResult, SocietyActivationError> {
    let residential_lots = 1_usize
        .checked_add(usize::from(manifest.background_households))
        .and_then(|value| value.checked_add(usize::from(manifest.split_headroom)))
        .ok_or_else(|| SocietyActivationError::Manifest("counts overflow".into()))?
        as u8;
    let setup = SocietySetup {
        seed: manifest.seed,
        background_households: manifest.background_households,
        preset: manifest.preset,
        autonomy: manifest.autonomy.clone(),
        starting_money: replatform_simulation::Money(manifest.starting_money),
        residential_lots,
    };
    let mut session = build_society_session(&setup)
        .map_err(|error| SocietyActivationError::Setup(format!("{error:?}")))?;
    {
        let context = &mut session.state_mut().context;
        context.population.policy.max_active_sims = Some(manifest.max_active_sims);
        context.population.policy.max_households = Some(manifest.max_households);
    }
    let focus_ids = session
        .state()
        .world
        .sims
        .iter()
        .map(|sim| sim.id)
        .collect::<Vec<_>>();
    // Baseline stays controlled by the founder (no focus switches). Switched
    // and Repeat apply the same focus sequence, starting on a background member
    // so the equivalence compares a real focus-switch run against the fixed
    // focus baseline; comparing two identical runs would be tautological.
    let switches_enabled = label != BranchLabel::Baseline;
    let mut focus_index = if switches_enabled { 1 } else { 0 };
    let mut switches = 0_usize;
    let mut fault_applied = false;
    let mut checkpoints = 0_usize;
    let mut violations = 0_usize;
    let mut last_failure = None;
    let max_ticks = manifest.ticks;

    for tick in 1..=max_ticks {
        if switches_enabled && tick % manifest.focus_switch_ticks == 0 {
            let target = focus_ids[focus_index % focus_ids.len()];
            focus_index += 1;
            let _ = session.apply_command(PlayerCommand::SelectSim(target));
            if session.controlled_sim() == Some(target) {
                switches += 1;
            } else if tick == manifest.focus_switch_ticks {
                return Err(SocietyActivationError::InvalidState(format!(
                    "focus switch to Sim {target:?} was rejected"
                )));
            }
            if fault != SocietyFault::None {
                let applied = apply_fault(&mut session, fault, Tick(tick));
                if applied {
                    fault_applied = true;
                }
            }
        }
        session
            .advance_ticks(1)
            .map_err(|error| SocietyActivationError::Advance(format!("{error:?}")))?;
        if tick % manifest.checkpoint_interval_ticks == 0 || tick == max_ticks {
            checkpoints += 1;
            if let Some(failure) = check_session_invariants(
                &session,
                manifest.max_active_sims,
                manifest.max_households,
            ) {
                violations += 1;
                last_failure.get_or_insert(failure);
            }
        }
    }

    let projection = SemanticProjection::capture(&session);
    let background = session.transients().background_counters;
    let daily = session.transients().daily.counters().clone();
    let orphan = count_orphans(&session);
    let transients_clean = orphan.reservation_orphans == 0
        && orphan.movement_orphans == 0
        && orphan.group_member_orphans == 0;
    Ok(BranchResult {
        label,
        ticks: max_ticks,
        focus_switches: switches,
        projection,
        background,
        daily,
        fault_applied,
        invariant_checkpoints: checkpoints,
        invariant_violations: violations,
        last_invariant_failure: last_failure,
        transients_clean,
        reservation_orphans: orphan.reservation_orphans,
        movement_orphans: orphan.movement_orphans,
        group_member_orphans: orphan.group_member_orphans,
    })
}

#[derive(Default)]
struct OrphanCount {
    reservation_orphans: usize,
    movement_orphans: usize,
    group_member_orphans: usize,
}

fn count_orphans(session: &crate::session::GameSession) -> OrphanCount {
    use replatform_simulation::{ActionKind, ActionStatus};
    let world = &session.state().world;
    let mut count = OrphanCount::default();
    for reservation in session.transients().reservations.reservations() {
        let known = world.sims.iter().any(|sim| sim.id == reservation.sim_id);
        let moving = world.movements.contains_key(&reservation.sim_id);
        if !known || !moving {
            count.reservation_orphans += 1;
        }
    }
    for sim_id in world.movements.keys() {
        if !world.sims.iter().any(|sim| sim.id == *sim_id) {
            count.movement_orphans += 1;
        }
    }
    for group in session.state().context.group_sessions.sessions.values() {
        for sim_id in &group.participants {
            let matches = world
                .sims
                .iter()
                .find(|sim| sim.id == *sim_id)
                .is_some_and(|sim| {
                    sim.actions.front().is_some_and(|action| {
                        action.status == ActionStatus::Running
                            && action.kind == ActionKind::Interact(group.affordance)
                            && action.target == Some(group.object)
                    })
                });
            if !matches {
                count.group_member_orphans += 1;
            }
        }
    }
    count
}

fn check_session_invariants(
    session: &crate::session::GameSession,
    max_active_sims: usize,
    max_households: usize,
) -> Option<String> {
    let state = session.state();
    let known: BTreeSet<LotId> = state.district.lots.keys().copied().collect();
    let checks: [(&str, bool); 11] = [
        (
            "households",
            validate_households(&state.world, &state.context.household_homes, Some(&known)).is_ok(),
        ),
        (
            "genealogy",
            validate_genealogy_state(&state.world, &state.context).is_ok(),
        ),
        (
            "work",
            validate_work_state(&state.world, &state.context).is_ok(),
        ),
        (
            "economy",
            validate_economy_state(&state.world, &state.context).is_ok(),
        ),
        (
            "population",
            validate_population_with_known_lots(&state.world, &state.context, Some(&known)).is_ok(),
        ),
        (
            "lifecycle",
            validate_lifecycle_state(&state.world, &state.context).is_ok(),
        ),
        (
            "identity",
            validate_identity_state(&state.world, &state.context).is_ok(),
        ),
        (
            "population_bounds",
            state.world.sims.len() <= max_active_sims
                && state.world.households.len() <= max_households,
        ),
        (
            "no_movement_orphans",
            !state
                .world
                .movements
                .keys()
                .any(|id| !state.world.sims.iter().any(|sim| sim.id == *id)),
        ),
        (
            "no_reservation_orphans",
            session
                .transients()
                .reservations
                .reservations()
                .iter()
                .all(|reservation| {
                    state
                        .world
                        .sims
                        .iter()
                        .any(|sim| sim.id == reservation.sim_id)
                        && state.world.movements.contains_key(&reservation.sim_id)
                }),
        ),
        (
            "no_group_member_orphans",
            state.context.group_sessions.sessions.values().all(|group| {
                group.participants.iter().all(|sim_id| {
                    state.world.sims.iter().any(|sim| sim.id == *sim_id)
                        && sim_actions_running_on_group(state, *sim_id, group)
                })
            }),
        ),
    ];
    for (name, ok) in checks {
        if !ok {
            return Some(name.to_owned());
        }
    }
    None
}

fn sim_actions_running_on_group(
    state: &crate::session::SessionState,
    sim_id: SimId,
    group: &replatform_simulation::GroupAffordanceSession,
) -> bool {
    state.world.sims.iter().any(|sim| {
        sim.id == sim_id
            && sim.actions.front().is_some_and(|action| {
                action.status == replatform_simulation::ActionStatus::Running
                    && action.kind == replatform_simulation::ActionKind::Interact(group.affordance)
                    && action.target == Some(group.object)
            })
    })
}

fn check_runtime_parity(
    baseline: &BranchResult,
    switched: &BranchResult,
    repeat: &BranchResult,
) -> RuntimeParity {
    let mut parity = RuntimeParity {
        background_equal: baseline.background == switched.background
            && baseline.background == repeat.background,
        daily_counters_equal: baseline.daily == switched.daily && baseline.daily == repeat.daily,
        ..RuntimeParity::default()
    };
    if !parity.background_equal {
        parity.entries.push(DivergenceEntry {
            class: EquivalenceClass::E1,
            path: "runtime.background_counters".into(),
            expected: format!("{:?}", baseline.background),
            actual: format!("{:?} / {:?}", switched.background, repeat.background),
            reason: "focus switch changed background schedule/counters".into(),
        });
    }
    if !parity.daily_counters_equal {
        parity.entries.push(DivergenceEntry {
            class: EquivalenceClass::E1,
            path: "runtime.daily_counters".into(),
            expected: format!("{:?}", baseline.daily),
            actual: format!("{:?} / {:?}", switched.daily, repeat.daily),
            reason: "focus switch changed daily decisions/actions".into(),
        });
    }
    parity
}

fn compare_branches(
    baseline: &BranchResult,
    other: &BranchResult,
    bounds: &EquivalenceBounds,
) -> DivergenceReport {
    let mut report = DivergenceReport {
        e1_exact: true,
        e2_within_bounds: true,
        excluded_e3: vec![
            "world.movements (in-flight movement transient)",
            "world.sims[].actions (in-flight action queues)",
            "context.group_sessions (in-flight group activity)",
            "context.autonomous_policy_requests (in-flight policy requests)",
            "semantic_projection.transient_boundary (reservations/interactions)",
            "semantic_projection.replay_hash / ring trace (E3 trace contents)",
            "wall-clock/elapsed counters",
        ],
        ..DivergenceReport::default()
    };
    if baseline.projection.tick != other.projection.tick {
        report.e1(
            "tick",
            baseline.projection.tick.0.to_string(),
            other.projection.tick.0.to_string(),
            "branches diverged in time",
        );
    }
    let before = &baseline.projection.context;
    let after = &other.projection.context;
    let world_before = &baseline.projection.world;
    let world_after = &other.projection.world;

    // E1: canonical ledgers, schedules and semantic event outcomes.
    compare_e1(
        &mut report,
        "lifecycle.records",
        &before.lifecycle.records,
        &after.lifecycle.records,
    );
    compare_e1(
        &mut report,
        "lifecycle.events",
        &before.lifecycle.events,
        &after.lifecycle.events,
    );
    compare_e1(
        &mut report,
        "genealogy.edges",
        &before.genealogy.edges,
        &after.genealogy.edges,
    );
    compare_e1(
        &mut report,
        "household_homes",
        &before.household_homes,
        &after.household_homes,
    );
    compare_e1(
        &mut report,
        "population.policy",
        &before.population.policy,
        &after.population.policy,
    );
    compare_e1(
        &mut report,
        "population.ids",
        &(
            before.population.next_event_id,
            before.population.next_sim_id,
        ),
        &(after.population.next_event_id, after.population.next_sim_id),
    );
    compare_e1(
        &mut report,
        "population.pending",
        &before.population.pending,
        &after.population.pending,
    );
    compare_e1(
        &mut report,
        "population.applied",
        &before.population.applied,
        &after.population.applied,
    );
    compare_e1(
        &mut report,
        "population.failed",
        &before.population.failed,
        &after.population.failed,
    );
    compare_e1(
        &mut report,
        "population.cancelled",
        &before.population.cancelled,
        &after.population.cancelled,
    );
    compare_e1(
        &mut report,
        "population.retry_attempts",
        &before.population.retry_attempts,
        &after.population.retry_attempts,
    );
    compare_e1(
        &mut report,
        "activities",
        &before.activities,
        &after.activities,
    );
    compare_e1(
        &mut report,
        "due_activities",
        &before.due_activities,
        &after.due_activities,
    );
    compare_e1(
        &mut report,
        "background_events",
        &before.background_events,
        &after.background_events,
    );
    compare_e1(&mut report, "sim_lots", &before.sim_lots, &after.sim_lots);
    compare_e1(
        &mut report,
        "sim_positions",
        &world_before.sim_positions,
        &world_after.sim_positions,
    );
    compare_e1(
        &mut report,
        "world.households",
        &world_before.households,
        &world_after.households,
    );
    compare_e1(
        &mut report,
        "world.objects",
        &world_before.objects,
        &world_after.objects,
    );
    compare_e1(
        &mut report,
        "world.layout",
        &world_before.layout,
        &world_after.layout,
    );
    compare_e1(&mut report, "traits", &before.traits, &after.traits);
    compare_e1(
        &mut report,
        "identities",
        &before.identities,
        &after.identities,
    );
    compare_e1(
        &mut report,
        "social_decay_last",
        &before.social_decay_last,
        &after.social_decay_last,
    );
    compare_e1(&mut report, "emotions", &before.emotions, &after.emotions);
    compare_e1(
        &mut report,
        "applied_interactions",
        &before.applied_interactions,
        &after.applied_interactions,
    );
    compare_e1(
        &mut report,
        "work.assignments",
        &before.work_assignments,
        &after.work_assignments,
    );
    compare_e1(
        &mut report,
        "work.schedules",
        &before.work_schedules,
        &after.work_schedules,
    );
    compare_e1(&mut report, "work.due", &before.due_work, &after.due_work);
    compare_e1(
        &mut report,
        "work.applied_transitions",
        &before.applied_work_transitions,
        &after.applied_work_transitions,
    );
    compare_e1(
        &mut report,
        "work.effects",
        &before.work_effects,
        &after.work_effects,
    );
    compare_e1(
        &mut report,
        "policy.autonomous_config",
        &before.autonomous_policy,
        &after.autonomous_policy,
    );
    compare_e1(
        &mut report,
        "policy.career_config",
        &before.autonomous_career,
        &after.autonomous_career,
    );
    compare_e1(
        &mut report,
        "policy.birth_config",
        &before.autonomous_birth,
        &after.autonomous_birth,
    );
    compare_e1(
        &mut report,
        "policy.mortality_config",
        &before.autonomous_mortality,
        &after.autonomous_mortality,
    );
    compare_e1(
        &mut report,
        "policy.birth_last",
        &before.autonomous_birth_last,
        &after.autonomous_birth_last,
    );
    compare_e1(
        &mut report,
        "estate.decisions",
        &before.estate_decisions,
        &after.estate_decisions,
    );
    compare_e1(
        &mut report,
        "sims.ids_households_action_ids",
        &world_before
            .sims
            .iter()
            .map(|sim| (sim.id, sim.household, sim.next_action_id))
            .collect::<Vec<_>>(),
        &world_after
            .sims
            .iter()
            .map(|sim| (sim.id, sim.household, sim.next_action_id))
            .collect::<Vec<_>>(),
    );

    // E2: motives analytically at the final tick, relationships within the
    // documented bound, rng draws, and the economy ledger.
    let mut motive_divergences = 0_usize;
    let mut max_motive_delta = 0_f32;
    for (before_sim, after_sim) in world_before.sims.iter().zip(world_after.sims.iter()) {
        for kind in NeedKind::ALL {
            let before_value = before_sim
                .needs
                .value(kind, GameTime::new(baseline.projection.tick));
            let after_value = after_sim
                .needs
                .value(kind, GameTime::new(other.projection.tick));
            let delta = (before_value - after_value).abs();
            if delta > bounds.max_motive_value_delta {
                motive_divergences += 1;
                max_motive_delta = max_motive_delta.max(delta);
            }
        }
    }
    if motive_divergences > 0 {
        report.e2(
            "needs.values_at_final_tick",
            format!("<= {} divergences", bounds.max_motive_value_delta),
            format!("{motive_divergences} divergences, max delta {max_motive_delta}"),
            "motives are E2 analytic values on the same tick",
        );
    }

    let relationship_keys: BTreeSet<RelationshipKey> = before
        .relationships
        .keys()
        .chain(after.relationships.keys())
        .copied()
        .collect();
    let mut divergent_pairs = 0_usize;
    let mut max_delta = 0_i16;
    for key in relationship_keys {
        let before_state = before.relationships.get(&key);
        let after_state = after.relationships.get(&key);
        if before_state == after_state {
            continue;
        }
        divergent_pairs += 1;
        match (before_state, after_state) {
            (Some(before_state), Some(after_state)) => {
                for (before_value, after_value) in [
                    (before_state.affinity, after_state.affinity),
                    (before_state.trust, after_state.trust),
                    (before_state.respect, after_state.respect),
                    (before_state.tension, after_state.tension),
                ] {
                    max_delta = max_delta.max((after_value - before_value).abs());
                }
            }
            _ => max_delta = i16::MAX,
        }
    }
    if divergent_pairs > bounds.max_relationship_divergent_pairs
        || max_delta > bounds.max_relationship_dimension_delta
    {
        report.e2(
            "relationships.non_family",
            format!(
                "<= {} pairs / delta {}",
                bounds.max_relationship_divergent_pairs, bounds.max_relationship_dimension_delta
            ),
            format!("{divergent_pairs} pairs / max delta {max_delta}"),
            "M3 has no births, so all tracked relationships are non-family",
        );
    }

    let rng_delta = before.rng_draws.abs_diff(after.rng_draws);
    if rng_delta > bounds.max_rng_draw_delta {
        report.e2(
            "rng_draws",
            format!("<= {}", bounds.max_rng_draw_delta),
            rng_delta.to_string(),
            "per-event social streams must not make RNG consumption focus-dependent",
        );
    }

    let economy_equal = before.economy == after.economy;
    if !economy_equal && bounds.require_exact_economy_ledger {
        report.e2(
            "economy.ledger",
            "exact transaction/account/debt ledger".into(),
            "ledger differs".into(),
            "economy conservation/order is canonical; focus switching must not reorder transactions",
        );
    } else if !economy_equal {
        // Conservative: any ledger difference is reported; callers can loosen
        // only with an explicit bound that this manifest does not define yet.
        report.e2(
            "economy.ledger",
            "exact ledger".into(),
            "ledger differs".into(),
            "economy ledger divergence",
        );
    }

    // Runtime counters are canonical event counts, not wall-clock timers.
    if baseline.background != other.background {
        report.e1(
            "runtime.background_counters",
            format!("{:?}", baseline.background),
            format!("{:?}", other.background),
            "focus switch changed the background schedule/outcomes",
        );
    }
    if baseline.daily != other.daily {
        report.e1(
            "runtime.daily_counters",
            format!("{:?}", baseline.daily),
            format!("{:?}", other.daily),
            "focus switch changed daily decisions/actions",
        );
    }
    report
}

fn compare_e1<T: PartialEq + std::fmt::Debug>(
    report: &mut DivergenceReport,
    path: &str,
    before: &T,
    after: &T,
) {
    if before != after {
        report.e1(
            path,
            format!("{before:?}"),
            format!("{after:?}"),
            "canonical ledger/schedule differs",
        );
    }
}

/// Applies a deliberate negative-control fault at a focus switch. This path is
/// never used by the positive branches and exists to prove the comparator is
/// not a tautology.
fn apply_fault(session: &mut crate::session::GameSession, fault: SocietyFault, tick: Tick) -> bool {
    let state = session.state_mut();
    match fault {
        SocietyFault::None => false,
        SocietyFault::DirectRelationshipMutation => {
            let Some((first, second)) = co_located_background_pair(state) else {
                return false;
            };
            let Some(key) = RelationshipKey::new(first, second) else {
                return false;
            };
            let relationship = state.context.relationships.entry(key).or_default();
            relationship.affinity = relationship.affinity.saturating_add(1);
            relationship.last_interaction = Some(tick);
            true
        }
        SocietyFault::DropBackgroundEvent => {
            // Drop the earliest scheduled background event (due or pending) so
            // the branch loses a canonical background tick. Using the earliest
            // pending entry keeps the fault deterministic even if the current
            // tick has already been reaped by the observer pass.
            let Some((&event_tick, ids)) = state.context.background_events.iter().next() else {
                return false;
            };
            let Some(sim_id) = ids.iter().next().copied() else {
                return false;
            };
            if let Some(ids) = state.context.background_events.get_mut(&event_tick) {
                ids.remove(&sim_id);
                if ids.is_empty() {
                    state.context.background_events.remove(&event_tick);
                }
            }
            true
        }
    }
}

fn co_located_background_pair(state: &crate::session::SessionState) -> Option<(SimId, SimId)> {
    let mut by_lot: BTreeMap<replatform_simulation::LotId, Vec<SimId>> = BTreeMap::new();
    for sim in &state.world.sims {
        let is_background = state
            .context
            .activities
            .get(&sim.id)
            .is_some_and(|activity| activity.level == ActivityLevel::Background);
        if !is_background {
            continue;
        }
        if let Some(lot) = state.context.sim_lots.get(&sim.id) {
            by_lot.entry(*lot).or_default().push(sim.id);
        }
    }
    for ids in by_lot.values_mut() {
        ids.sort_unstable();
        if ids.len() >= 2 {
            return Some((ids[0], ids[1]));
        }
    }
    None
}

/// Short acceptance manifest used by the test matrix (30 days is the default
/// and the documented full matrix; the test uses a bounded prefix to keep the
/// debug suite runtime feasible while exercising every branch/fault).
pub fn short_test_manifest(ticks: u64) -> SocietyActivationManifest {
    // Smaller bounded fixture for the debug suite: 3 background households,
    // 6 residential lots, pre-registered bounds 24 sims / 6 households.
    SocietyActivationManifest {
        ticks,
        background_households: 3,
        split_headroom: 2,
        max_active_sims: 24,
        max_households: 6,
        focus_switch_ticks: (ticks / 10).max(1),
        checkpoint_interval_ticks: (ticks / 20).max(1),
        ..Default::default()
    }
}
