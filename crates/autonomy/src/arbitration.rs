//! Utility arbitration, daily routine weights, interruption and stuck policy.
//!
//! This module is the decision-scoring owner: it reads canonical simulation
//! state but never mutates it. Action lifecycle mutations stay in
//! `simulation::actions` and are executed by the app daily loop.

use crate::planning::{decision_reason_for_need, no_food_fallback, plan_for_need, plan_for_source};
use crate::{
    DailyDecision, DailyDecisionDiagnostic, DecisionReason, ExplainedDailyDecision,
    SocialInteractionIntent, MAX_ACTION_QUEUE_LENGTH,
};
use replatform_simulation::{
    affordances_for_need, affordances_for_object, current_life_stage, ActionId, ActionStatus,
    AffordanceId, DailyPhase, EmotionKind, GameTime, LifeStage, NeedKind, ObjectId,
    ObjectSlotTable, Sim, SimId, SimulationContext, SimulationTrace, SocialInteractionKind, Tick,
    Traits, WorkStatus, WorldObjectKind, WorldState,
};
use serde::{Deserialize, Serialize};

/// Version of the serialized autonomy manifest.
pub const AUTONOMY_MANIFEST_SCHEMA_VERSION: u16 = 1;
/// Upper bound of utility candidates considered per decision: one per need.
pub const MAX_UTILITY_CANDIDATES: usize = NeedKind::ALL.len();
/// Upper bound accepted for one configured weight.
pub const MAX_UTILITY_WEIGHT: f32 = 10.0;

/// Complete serializable autonomy configuration.
///
/// All thresholds, weights, cooldowns and retry limits that influence daily
/// decisions live here so the milestone manifest (TASK-125) can record exactly
/// what the runtime used. Values are provisional until TASK-145 calibrates
/// them.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AutonomyManifest {
    pub schema_version: u16,
    pub routine: RoutineWeights,
    pub stage: StageWeights,
    pub goal: GoalWeights,
    pub trait_influence: f32,
    pub work_window_weight: f32,
    pub path_cost_per_cell: f32,
    pub critical_need_threshold: f32,
    pub interrupt_cooldown_ticks: u64,
    pub max_interrupt_retries: u8,
    pub stuck_ticks: u64,
    pub max_stuck_retries: u8,
}

/// Per-phase, per-need routine multipliers.
///
/// Rows follow [`NeedKind::ALL`] order: Hunger, Social, Energy, Hygiene,
/// Bladder, Fun. The routine changes weights only; it never forces an action.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoutineWeights {
    pub night: [f32; NeedKind::ALL.len()],
    pub morning: [f32; NeedKind::ALL.len()],
    pub day: [f32; NeedKind::ALL.len()],
    pub evening: [f32; NeedKind::ALL.len()],
}

/// Life-stage multipliers.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StageWeights {
    pub newborn: f32,
    pub adult: f32,
    pub elder: f32,
}

/// Long-term goal priorities competing with immediate needs.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GoalWeights {
    pub survival: f32,
    pub work: f32,
    pub relationships: f32,
    pub family: f32,
}

/// Recalibrated after TASK-125 M1: the first matrix kept every natural
/// contested resolution identical across phases (identical day replay hash
/// with and without the change), so the routine never observably flipped
/// choice. Phase margins must exceed realistic urgency gaps; final
/// calibration belongs to TASK-145.
impl Default for RoutineWeights {
    fn default() -> Self {
        Self {
            // Phase intent with margins over realistic urgency gaps:
            // night = rest + basic maintenance (social/fun suppressed),
            // morning = hygiene/food/bladder wake-up, day/evening =
            // social daytime priority (TASK-125 M1 flip evidence).
            night: [0.6, 0.2, 1.8, 0.6, 1.0, 0.4],
            morning: [1.4, 0.8, 0.8, 1.5, 1.2, 0.5],
            day: [1.0, 1.6, 0.9, 0.8, 1.1, 1.0],
            evening: [1.1, 2.2, 0.6, 0.9, 1.0, 1.4],
        }
    }
}

impl Default for StageWeights {
    fn default() -> Self {
        Self {
            newborn: 0.9,
            adult: 1.0,
            elder: 1.15,
        }
    }
}

impl Default for GoalWeights {
    fn default() -> Self {
        Self {
            survival: 1.0,
            work: 1.2,
            relationships: 1.0,
            family: 1.0,
        }
    }
}

impl Default for AutonomyManifest {
    fn default() -> Self {
        Self {
            schema_version: AUTONOMY_MANIFEST_SCHEMA_VERSION,
            routine: RoutineWeights::default(),
            stage: StageWeights::default(),
            goal: GoalWeights::default(),
            trait_influence: 0.25,
            work_window_weight: 1.25,
            path_cost_per_cell: 0.01,
            critical_need_threshold: 0.10,
            interrupt_cooldown_ticks: 200,
            max_interrupt_retries: 2,
            stuck_ticks: 400,
            max_stuck_retries: 1,
        }
    }
}

/// Typed manifest rejection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutonomyManifestError {
    UnsupportedSchema { found: u16 },
    NonFiniteWeight { field: &'static str },
    WeightOutOfRange { field: &'static str },
    ThresholdOutOfRange { field: &'static str },
    ZeroBound { field: &'static str },
}

impl AutonomyManifest {
    /// Validates schema version and every numeric range.
    pub fn validate(&self) -> Result<(), AutonomyManifestError> {
        if self.schema_version != AUTONOMY_MANIFEST_SCHEMA_VERSION {
            return Err(AutonomyManifestError::UnsupportedSchema {
                found: self.schema_version,
            });
        }
        for (field, row) in [
            ("routine.night", &self.routine.night),
            ("routine.morning", &self.routine.morning),
            ("routine.day", &self.routine.day),
            ("routine.evening", &self.routine.evening),
        ] {
            for value in row {
                validate_weight(field, *value)?;
            }
        }
        for (field, value) in [
            ("stage.newborn", self.stage.newborn),
            ("stage.adult", self.stage.adult),
            ("stage.elder", self.stage.elder),
            ("goal.survival", self.goal.survival),
            ("goal.work", self.goal.work),
            ("goal.relationships", self.goal.relationships),
            ("goal.family", self.goal.family),
            ("work_window_weight", self.work_window_weight),
        ] {
            validate_weight(field, value)?;
        }
        if !self.trait_influence.is_finite() || !(0.0..=1.0).contains(&self.trait_influence) {
            return Err(AutonomyManifestError::ThresholdOutOfRange {
                field: "trait_influence",
            });
        }
        if !self.path_cost_per_cell.is_finite() || !(0.0..=1.0).contains(&self.path_cost_per_cell) {
            return Err(AutonomyManifestError::ThresholdOutOfRange {
                field: "path_cost_per_cell",
            });
        }
        if !self.critical_need_threshold.is_finite()
            || !(0.0..=1.0).contains(&self.critical_need_threshold)
        {
            return Err(AutonomyManifestError::ThresholdOutOfRange {
                field: "critical_need_threshold",
            });
        }
        if self.work_window_weight <= 0.0 {
            return Err(AutonomyManifestError::ZeroBound {
                field: "work_window_weight",
            });
        }
        if self.stuck_ticks == 0 {
            return Err(AutonomyManifestError::ZeroBound {
                field: "stuck_ticks",
            });
        }
        Ok(())
    }

    /// Routine multiplier for one phase and need.
    pub fn routine_weight(&self, phase: DailyPhase, need: NeedKind) -> f32 {
        self.routine.weight(phase, need)
    }
}

fn validate_weight(field: &'static str, value: f32) -> Result<(), AutonomyManifestError> {
    if !value.is_finite() {
        return Err(AutonomyManifestError::NonFiniteWeight { field });
    }
    if !(0.0..=MAX_UTILITY_WEIGHT).contains(&value) {
        return Err(AutonomyManifestError::WeightOutOfRange { field });
    }
    Ok(())
}

impl RoutineWeights {
    /// Multiplier for one phase and need.
    pub fn weight(&self, phase: DailyPhase, need: NeedKind) -> f32 {
        let row = match phase {
            DailyPhase::Night => &self.night,
            DailyPhase::Morning => &self.morning,
            DailyPhase::Day => &self.day,
            DailyPhase::Evening => &self.evening,
        };
        row[need.index()]
    }
}

impl StageWeights {
    /// Multiplier for one life stage.
    pub fn weight(&self, stage: LifeStage) -> f32 {
        match stage {
            LifeStage::Newborn => self.newborn,
            LifeStage::Adult => self.adult,
            LifeStage::Elder => self.elder,
        }
    }
}

/// Where an available need candidate would be served from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UtilitySource {
    Affordance {
        affordance: AffordanceId,
        object: ObjectId,
    },
    SocialIntent {
        target: SimId,
    },
    HungerGoap,
}

/// One scored need candidate with every factor retained for diagnostics.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NeedUtility {
    pub need: NeedKind,
    pub urgency: f32,
    pub routine_weight: f32,
    pub stage_weight: f32,
    pub trait_weight: f32,
    pub work_window_weight: f32,
    pub goal_weight: f32,
    pub availability: bool,
    pub path_cost: f32,
    pub score: f32,
    pub source: Option<UtilitySource>,
}

impl NeedUtility {
    /// Product of every multiplicative weight (without availability).
    pub fn combined_weight(&self) -> f32 {
        self.routine_weight
            * self.stage_weight
            * self.trait_weight
            * self.work_window_weight
            * self.goal_weight
    }
}

/// Bounded, deterministically ordered arbitration result.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UtilitySelection {
    /// At most [`MAX_UTILITY_CANDIDATES`] entries, score descending then
    /// `NeedKind` index ascending.
    pub candidates: Vec<NeedUtility>,
    pub selected: Option<NeedUtility>,
}

/// Why the interruption policy touched one action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InterruptReason {
    CriticalNeed(NeedKind),
    Stuck,
}

/// Cross-tick memory for one Sim's front action.
///
/// Owned by the app daily runtime and never persisted; durable session state
/// belongs to TASK-143. Progress is a decreased remaining duration, a changed
/// front action id or a changed queue length; a status change alone is not
/// progress, so interrupt/recover cycles stay bounded by `interrupt_attempts`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActionMemory {
    pub action: Option<ActionId>,
    pub remaining_ticks: u32,
    pub status: Option<ActionStatus>,
    pub queue_len: usize,
    pub last_progress_tick: Tick,
    pub interrupt_attempts: u8,
    pub last_interrupt_tick: Option<Tick>,
    pub last_interrupt_reason: Option<InterruptReason>,
}

impl Default for ActionMemory {
    fn default() -> Self {
        Self {
            action: None,
            remaining_ticks: 0,
            status: None,
            queue_len: 0,
            last_progress_tick: Tick(0),
            interrupt_attempts: 0,
            last_interrupt_tick: None,
            last_interrupt_reason: None,
        }
    }
}

impl ActionMemory {
    /// Records the current front action and detects progress.
    pub fn observe(&mut self, sim: &Sim, tick: Tick) {
        let Some(action) = sim.actions.front() else {
            *self = Self {
                last_progress_tick: tick,
                ..Self::default()
            };
            return;
        };
        let new_action = self.action != Some(action.id);
        if new_action {
            // Retries are per action, but the interruption cooldown spans
            // actions so a chain of new actions cannot be preempted every tick.
            self.interrupt_attempts = 0;
            self.last_interrupt_reason = None;
        }
        let remaining_decreased = action.remaining_ticks < self.remaining_ticks;
        let queue_changed = self.queue_len != sim.actions.len();
        if new_action || remaining_decreased || queue_changed {
            self.last_progress_tick = tick;
        }
        self.action = Some(action.id);
        self.remaining_ticks = action.remaining_ticks;
        self.status = Some(action.status);
        self.queue_len = sim.actions.len();
    }

    /// Ticks since the last observable progress.
    pub fn stuck_elapsed(&self, tick: Tick) -> u64 {
        tick.0.saturating_sub(self.last_progress_tick.0)
    }

    /// Whether a running front action exceeded the stuck bound.
    pub fn is_stuck(&self, tick: Tick, manifest: &AutonomyManifest) -> bool {
        self.action.is_some()
            && self.status == Some(ActionStatus::Running)
            && self.stuck_elapsed(tick) >= manifest.stuck_ticks
    }

    /// Whether the interruption cooldown for this Sim has elapsed.
    pub fn cooldown_elapsed(&self, tick: Tick, manifest: &AutonomyManifest) -> bool {
        self.last_interrupt_tick
            .is_none_or(|last| tick.0.saturating_sub(last.0) >= manifest.interrupt_cooldown_ticks)
    }

    /// Records one bounded interruption attempt.
    pub fn record_interrupt(&mut self, tick: Tick, reason: InterruptReason) {
        self.interrupt_attempts = self.interrupt_attempts.saturating_add(1);
        self.last_interrupt_tick = Some(tick);
        self.last_interrupt_reason = Some(reason);
    }
}

/// Emotion maxima feeding thresholds and diagnostics (M-A-02).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct EmotionComponents {
    pub anger: i16,
    pub fear: i16,
    pub joy: i16,
}

pub(crate) fn emotion_components(
    context: &SimulationContext,
    sim_id: SimId,
    tick: Tick,
) -> EmotionComponents {
    let mut components = EmotionComponents::default();
    for emotion in context.emotions.get(&sim_id).into_iter().flatten() {
        if emotion.expires_at.is_some_and(|expires| expires <= tick) {
            continue;
        }
        match emotion.kind {
            EmotionKind::Anger => components.anger = components.anger.max(emotion.intensity.max(0)),
            EmotionKind::Fear => components.fear = components.fear.max(emotion.intensity.max(0)),
            EmotionKind::Joy => components.joy = components.joy.max(emotion.intensity.max(0)),
            EmotionKind::Sadness | EmotionKind::Embarrassment => {}
        }
    }
    components
}

/// Net pressure: capped Anger+Fear maxima offset by the Joy maximum.
pub(crate) fn emotion_pressure(components: EmotionComponents) -> i16 {
    components
        .anger
        .saturating_add(components.fear)
        .min(100)
        .saturating_sub(components.joy)
        .clamp(-100, 100)
}

#[derive(Clone, Copy)]
pub(crate) struct DecisionThresholds {
    pub hunger_priority: f32,
    pub social_need: f32,
}

pub(crate) fn decision_thresholds(
    context: &SimulationContext,
    sim_id: SimId,
    tick: Tick,
) -> DecisionThresholds {
    let traits = context.traits.get(&sim_id).copied().unwrap_or_default();
    let sociability = f32::from(traits.sociability) / 100.0;
    let temper = f32::from(traits.temper) / 100.0;
    let components = emotion_components(context, sim_id, tick);
    let pressure = emotion_pressure(components);
    DecisionThresholds {
        hunger_priority: (crate::HUNGER_PLAN_THRESHOLD
            + f32::from(pressure) / 1_000.0
            + temper.max(0.0) * 0.05)
            .clamp(crate::HUNGER_PLAN_THRESHOLD, 0.55),
        social_need: (replatform_simulation::SOCIAL_NEED_INTENT_THRESHOLD
            + sociability * 0.1
            + f32::from(components.joy) / 2_000.0)
            .clamp(0.35, 0.75),
    }
}

/// Whether `sim_id` has a scheduled or running work window covering `tick`.
pub fn in_work_window(context: &SimulationContext, sim_id: SimId, tick: Tick) -> bool {
    context.work_schedules.values().any(|schedule| {
        schedule.sim_id == sim_id
            && matches!(schedule.status, WorkStatus::Scheduled | WorkStatus::Running)
            && schedule.start_tick <= tick
            && tick <= schedule.completion_tick
    })
}

fn is_maintenance_need(need: NeedKind) -> bool {
    matches!(
        need,
        NeedKind::Hunger | NeedKind::Energy | NeedKind::Hygiene | NeedKind::Bladder
    )
}

fn trait_weight(manifest: &AutonomyManifest, need: NeedKind, traits: Traits) -> f32 {
    let signal = match need {
        NeedKind::Social => f32::from(traits.sociability) / 100.0,
        NeedKind::Fun => (f32::from(traits.sociability) + f32::from(traits.assertiveness)) / 200.0,
        NeedKind::Bladder => f32::from(traits.temper) / 200.0,
        _ => 0.0,
    };
    (1.0 + manifest.trait_influence * signal).clamp(0.1, MAX_UTILITY_WEIGHT)
}

fn work_window_weight(manifest: &AutonomyManifest, need: NeedKind, in_window: bool) -> f32 {
    if !in_window {
        return 1.0;
    }
    if is_maintenance_need(need) {
        manifest.work_window_weight
    } else {
        1.0 / manifest.work_window_weight
    }
}

fn goal_weight(
    manifest: &AutonomyManifest,
    need: NeedKind,
    stage: LifeStage,
    in_window: bool,
) -> f32 {
    let mut weight = manifest.goal.survival;
    if need == NeedKind::Social {
        weight *= manifest.goal.relationships;
    }
    if in_window && is_maintenance_need(need) {
        weight *= manifest.goal.work;
    }
    if matches!(stage, LifeStage::Newborn | LifeStage::Elder)
        && matches!(need, NeedKind::Hunger | NeedKind::Energy | NeedKind::Social)
    {
        weight *= manifest.goal.family;
    }
    weight
}

/// Raw deficit in `0..=1`; per-kind thresholds still gate candidate inclusion.
pub(crate) fn urgency(sim: &Sim, need: NeedKind, time: GameTime) -> f32 {
    let value = sim.needs.value(need, time);
    match need.profile().direction {
        replatform_simulation::NeedDirection::HigherIsBetter => (1.0 - value).clamp(0.0, 1.0),
        replatform_simulation::NeedDirection::LowerIsBetter => value.clamp(0.0, 1.0),
    }
}

/// Whether any object offers a Hunger affordance (the legacy GOAP precondition).
pub fn has_food_object(world: &WorldState) -> bool {
    world.objects.iter().any(|object| {
        object.kind == WorldObjectKind::Fridge
            || affordances_for_object(object.kind)
                .any(|definition| definition.serves(NeedKind::Hunger))
    })
}

/// Most need-specific free affordance that serves `need`.
///
/// Fewest collateral effects first (a multi-effect definition must not mask
/// another need's own cycle), then catalog id order, then lowest object id.
pub(crate) fn best_affordance(
    world: &WorldState,
    slots: &ObjectSlotTable,
    need: NeedKind,
) -> Option<(AffordanceId, ObjectId)> {
    let mut definitions = affordances_for_need(need).collect::<Vec<_>>();
    definitions.sort_by_key(|definition| (definition.effects.len(), definition.id.0));
    for definition in definitions {
        let object = world
            .objects
            .iter()
            .filter(|object| object.kind == definition.object_kind)
            .filter(|object| slots.is_free(object))
            .min_by_key(|object| object.id);
        if let Some(object) = object {
            return Some((definition.id, object.id));
        }
    }
    None
}

/// Lot-local cell distance as a bounded path-cost proxy.
///
/// Real route cost is navigation-owned; this only needs to prefer the nearer
/// of two equally capable objects and is capped so a huge coordinate cannot
/// dominate the score.
fn path_cost(
    world: &WorldState,
    sim_id: SimId,
    object: ObjectId,
    manifest: &AutonomyManifest,
) -> f32 {
    let Some(object_cell) = world.layout.object_cells.get(&object) else {
        return 0.0;
    };
    let Some(sim_cell) = world.sim_positions.get(&sim_id) else {
        return 0.0;
    };
    let distance = object_cell.0.abs_diff(sim_cell.0).min(10_000);
    distance as f32 * manifest.path_cost_per_cell
}

fn candidate_source(
    world: &WorldState,
    slots: &ObjectSlotTable,
    context: &SimulationContext,
    sim: &Sim,
    need: NeedKind,
    threshold_urgent: bool,
    thresholds: DecisionThresholds,
) -> Option<UtilitySource> {
    match need {
        NeedKind::Hunger if threshold_urgent && has_food_object(world) => {
            Some(UtilitySource::HungerGoap)
        }
        NeedKind::Social if threshold_urgent => {
            social_intent_target(world, context, sim.id, thresholds.social_need)
                .map(|target| UtilitySource::SocialIntent { target })
                .or_else(|| {
                    best_affordance(world, slots, need).map(|(affordance, object)| {
                        UtilitySource::Affordance { affordance, object }
                    })
                })
        }
        _ => best_affordance(world, slots, need)
            .map(|(affordance, object)| UtilitySource::Affordance { affordance, object }),
    }
}

/// Deterministic utility arbitration over the six M1 needs.
pub fn arbitrate_needs(
    world: &WorldState,
    sim: &Sim,
    context: &SimulationContext,
    manifest: &AutonomyManifest,
) -> UtilitySelection {
    let slots = ObjectSlotTable::from_world(world);
    let phase = DailyPhase::at(world.time);
    let stage = current_life_stage(world, context, sim.id).unwrap_or(LifeStage::Adult);
    let traits = context.traits.get(&sim.id).copied().unwrap_or_default();
    let in_window = in_work_window(context, sim.id, world.time.tick);
    let thresholds = decision_thresholds(context, sim.id, world.time.tick);
    let mut candidates = Vec::with_capacity(MAX_UTILITY_CANDIDATES);
    for need in NeedKind::ALL {
        let profile_urgent = sim.needs.is_urgent(need, world.time);
        let threshold_urgent = match need {
            NeedKind::Hunger => {
                !sim.needs
                    .meets_threshold(NeedKind::Hunger, world.time, thresholds.hunger_priority)
            }
            NeedKind::Social => {
                !sim.needs
                    .meets_threshold(NeedKind::Social, world.time, thresholds.social_need)
            }
            _ => profile_urgent,
        };
        if !threshold_urgent && !profile_urgent {
            continue;
        }
        let source = candidate_source(
            world,
            &slots,
            context,
            sim,
            need,
            threshold_urgent,
            thresholds,
        );
        let availability = source.is_some();
        let path_cost = match source {
            Some(UtilitySource::Affordance { object, .. }) => {
                path_cost(world, sim.id, object, manifest)
            }
            _ => 0.0,
        };
        let routine_weight = manifest.routine_weight(phase, need);
        let stage_weight = manifest.stage.weight(stage);
        let trait_weight = trait_weight(manifest, need, traits);
        let work_window_weight = work_window_weight(manifest, need, in_window);
        let goal_weight = goal_weight(manifest, need, stage, in_window);
        let combined =
            routine_weight * stage_weight * trait_weight * work_window_weight * goal_weight;
        let urgency = urgency(sim, need, world.time);
        let availability_factor = if availability { 1.0 } else { 0.0 };
        let score = urgency * combined * availability_factor - path_cost;
        candidates.push(NeedUtility {
            need,
            urgency,
            routine_weight,
            stage_weight,
            trait_weight,
            work_window_weight,
            goal_weight,
            availability,
            path_cost,
            score,
            source,
        });
    }
    candidates.sort_by(|left, right| {
        right
            .score
            .total_cmp(&left.score)
            .then_with(|| left.need.index().cmp(&right.need.index()))
    });
    let selected = candidates
        .iter()
        .copied()
        .find(|candidate| candidate.availability);
    UtilitySelection {
        candidates,
        selected,
    }
}

/// Lowest need below the critical threshold, deterministic by value then kind.
pub fn critical_need(sim: &Sim, time: GameTime, manifest: &AutonomyManifest) -> Option<NeedKind> {
    NeedKind::ALL
        .into_iter()
        .filter(|need| {
            need.profile().direction.is_urgent(
                sim.needs.value(*need, time),
                manifest.critical_need_threshold,
            )
        })
        .min_by(|left, right| {
            sim.needs
                .value(*left, time)
                .total_cmp(&sim.needs.value(*right, time))
                .then_with(|| left.index().cmp(&right.index()))
        })
}

/// Whether `sim_id` is active enough to participate in social decisions.
pub fn is_socially_active(context: &SimulationContext, sim_id: SimId) -> bool {
    !matches!(
        context.activities.get(&sim_id).map(|state| state.level),
        Some(
            replatform_simulation::ActivityLevel::Background
                | replatform_simulation::ActivityLevel::Historical
        )
    )
}

/// Lowest-id co-located, idle, socially active target.
pub fn social_intent_target(
    world: &WorldState,
    context: &SimulationContext,
    actor_id: SimId,
    social_need_threshold: f32,
) -> Option<SimId> {
    let actor = world.sims.iter().find(|sim| sim.id == actor_id)?;
    if actor
        .needs
        .meets_threshold(NeedKind::Social, world.time, social_need_threshold)
        || !is_socially_active(context, actor_id)
    {
        return None;
    }
    let actor_lot = context.sim_lots.get(&actor_id)?;
    world
        .sims
        .iter()
        .filter(|candidate| candidate.id != actor_id)
        .filter(|candidate| is_socially_active(context, candidate.id))
        .filter(|candidate| context.sim_lots.get(&candidate.id) == Some(actor_lot))
        .filter(|candidate| world.sim_positions.contains_key(&candidate.id))
        .filter(|candidate| !world.movements.contains_key(&candidate.id))
        .filter(|candidate| {
            !candidate.actions.front().is_some_and(|action| {
                matches!(action.status, ActionStatus::Queued | ActionStatus::Running)
            })
        })
        .min_by_key(|candidate| candidate.id)
        .map(|candidate| candidate.id)
}

/// One runtime decision with its diagnostic.
pub(crate) fn decide(
    world: &WorldState,
    sim_id: SimId,
    context: &SimulationContext,
    manifest: &AutonomyManifest,
    mut memory: Option<&mut ActionMemory>,
) -> Option<ExplainedDailyDecision> {
    let sim = world.sims.iter().find(|sim| sim.id == sim_id)?;
    let phase = DailyPhase::at(world.time);
    let tick = world.time.tick;

    if let Some(memory) = memory.as_deref_mut() {
        memory.observe(sim, tick);
        if let Some(action) = sim.actions.front() {
            match action.status {
                ActionStatus::Interrupted => {
                    let (reason, decision) =
                        if memory.interrupt_attempts >= manifest.max_interrupt_retries {
                            (
                                DecisionReason::AbandonInterruptedAction,
                                DailyDecision::AbandonInterrupted {
                                    phase,
                                    action: action.id,
                                },
                            )
                        } else {
                            (
                                DecisionReason::RecoverInterruptedAction,
                                DailyDecision::RecoverInterrupted { phase },
                            )
                        };
                    return Some(explained(
                        world,
                        context,
                        sim_id,
                        reason,
                        decision,
                        Some(memory),
                        None,
                    ));
                }
                ActionStatus::Running
                    if memory.is_stuck(tick, manifest)
                        && !world.movements.contains_key(&sim_id) =>
                {
                    let (reason, decision) =
                        if memory.interrupt_attempts < manifest.max_stuck_retries {
                            memory.record_interrupt(tick, InterruptReason::Stuck);
                            (
                                DecisionReason::InterruptStuckAction,
                                DailyDecision::InterruptStuck {
                                    phase,
                                    action: action.id,
                                },
                            )
                        } else {
                            (
                                DecisionReason::AbandonStuckAction,
                                DailyDecision::AbandonStuck {
                                    phase,
                                    action: action.id,
                                },
                            )
                        };
                    return Some(explained(
                        world,
                        context,
                        sim_id,
                        reason,
                        decision,
                        Some(memory),
                        None,
                    ));
                }
                _ => {}
            }
        }
    } else if sim
        .actions
        .front()
        .is_some_and(|action| action.status == ActionStatus::Interrupted)
    {
        return Some(explained(
            world,
            context,
            sim_id,
            DecisionReason::RecoverInterruptedAction,
            DailyDecision::RecoverInterrupted { phase },
            None,
            None,
        ));
    }

    let current_action = sim.actions.front().is_some_and(|action| {
        matches!(action.status, ActionStatus::Queued | ActionStatus::Running)
    });
    if current_action || world.movements.contains_key(&sim_id) {
        if let Some(memory) = memory.as_deref_mut() {
            let running = sim
                .actions
                .front()
                .filter(|action| action.status == ActionStatus::Running);
            if let Some(action) = running {
                if memory.interrupt_attempts < manifest.max_interrupt_retries
                    && memory.cooldown_elapsed(tick, manifest)
                {
                    if let Some(need) = critical_need(sim, world.time, manifest) {
                        if !action.serves_need(need, &world.objects) {
                            if let Some(plan) = plan_for_need(world, sim, context, need, manifest) {
                                memory.record_interrupt(tick, InterruptReason::CriticalNeed(need));
                                return Some(explained(
                                    world,
                                    context,
                                    sim_id,
                                    DecisionReason::PreemptCriticalNeed,
                                    DailyDecision::Preempt {
                                        phase,
                                        need,
                                        action: action.id,
                                        plan,
                                    },
                                    Some(memory),
                                    None,
                                ));
                            }
                        }
                    }
                }
            }
        }
        let reason = if current_action {
            DecisionReason::ContinueAction
        } else {
            DecisionReason::ContinueMovement
        };
        return Some(explained(
            world,
            context,
            sim_id,
            reason,
            DailyDecision::ContinueCurrent { phase },
            memory.as_deref(),
            None,
        ));
    }

    if let (Some(home_lot), Some(current_lot)) = (
        context.household_homes.get(&sim.household).copied(),
        context.sim_lots.get(&sim_id).copied(),
    ) {
        if home_lot != current_lot {
            return Some(explained(
                world,
                context,
                sim_id,
                DecisionReason::ReturnHome,
                DailyDecision::ReturnHome {
                    phase,
                    household: sim.household,
                    from: current_lot,
                    target: home_lot,
                },
                memory.as_deref(),
                None,
            ));
        }
    }

    let selection = arbitrate_needs(world, sim, context, manifest);
    if let Some(selected) = selection.selected {
        match selected.source {
            Some(UtilitySource::SocialIntent { target }) => {
                return Some(explained(
                    world,
                    context,
                    sim_id,
                    DecisionReason::SocialNeed,
                    DailyDecision::Social {
                        phase,
                        intent: SocialInteractionIntent {
                            actor: sim_id,
                            target,
                            kind: SocialInteractionKind::Greet,
                        },
                    },
                    memory.as_deref(),
                    Some(&selected),
                ));
            }
            Some(source) => {
                if let Some(plan) = plan_for_source(selected.need, source, &selection) {
                    if sim.actions.len().saturating_add(plan.actions.len())
                        > MAX_ACTION_QUEUE_LENGTH
                    {
                        return Some(explained(
                            world,
                            context,
                            sim_id,
                            DecisionReason::ActionQueueFull,
                            DailyDecision::Idle { phase },
                            memory.as_deref(),
                            Some(&selected),
                        ));
                    }
                    return Some(explained(
                        world,
                        context,
                        sim_id,
                        decision_reason_for_need(selected.need),
                        DailyDecision::Action { phase, plan },
                        memory.as_deref(),
                        Some(&selected),
                    ));
                }
            }
            None => {}
        }
    }

    // A full queue blocks action admission but never a social intent, which
    // does not use the Sim's action queue.
    if sim.actions.len() >= MAX_ACTION_QUEUE_LENGTH {
        return Some(explained(
            world,
            context,
            sim_id,
            DecisionReason::ActionQueueFull,
            DailyDecision::Idle { phase },
            memory.as_deref(),
            None,
        ));
    }

    if let Some(plan) = no_food_fallback(&selection) {
        return Some(explained(
            world,
            context,
            sim_id,
            DecisionReason::NoFoodObject,
            DailyDecision::Action { phase, plan },
            memory.as_deref(),
            None,
        ));
    }

    Some(explained(
        world,
        context,
        sim_id,
        DecisionReason::NoEligibleAction,
        DailyDecision::Idle { phase },
        memory.as_deref(),
        None,
    ))
}

fn explained(
    world: &WorldState,
    context: &SimulationContext,
    sim_id: SimId,
    reason: DecisionReason,
    decision: DailyDecision,
    memory: Option<&ActionMemory>,
    utility: Option<&NeedUtility>,
) -> ExplainedDailyDecision {
    let sim = world.sims.iter().find(|sim| sim.id == sim_id);
    let to_milli = |value: f32| (value.clamp(0.0, 1.0) * 1_000.0).round() as u16;
    let traits = context.traits.get(&sim_id).copied().unwrap_or_default();
    let diagnostic_pressure =
        emotion_pressure(emotion_components(context, sim_id, world.time.tick));
    ExplainedDailyDecision {
        decision,
        diagnostic: DailyDecisionDiagnostic {
            sim_id,
            tick: world.time.tick,
            reason,
            hunger_milli: sim.map_or(0, |sim| {
                to_milli(sim.needs.value(NeedKind::Hunger, world.time))
            }),
            social_need_milli: sim.map_or(0, |sim| {
                to_milli(sim.needs.value(NeedKind::Social, world.time))
            }),
            sociability: traits.sociability,
            emotion_pressure: diagnostic_pressure,
            selected_need: utility.map(|utility| utility.need),
            utility_milli: utility.map_or(0, |utility| to_milli(utility.score.max(0.0))),
            phase_weight_milli: utility.map_or(0, |utility| to_milli(utility.routine_weight)),
            interrupt_attempts: memory.map_or(0, |memory| memory.interrupt_attempts),
            stuck_ticks: memory.map_or(0, |memory| memory.stuck_elapsed(world.time.tick)),
        },
    }
}

/// Emits a bounded reason/need pair for policy decisions.
pub fn trace_decision_reason(
    trace: &mut SimulationTrace,
    tick: Tick,
    sim_id: SimId,
    reason: DecisionReason,
    need: Option<NeedKind>,
) {
    trace.push(replatform_simulation::TraceEvent {
        tick,
        name: reason.trace_name(),
        value: sim_id.0,
    });
    if let Some(need) = need {
        trace.push(replatform_simulation::TraceEvent {
            tick,
            name: need_decision_trace_name(need),
            value: sim_id.0,
        });
    }
}

/// Stable trace event name carrying the need selected by a decision.
pub fn need_decision_trace_name(need: NeedKind) -> &'static str {
    match need {
        NeedKind::Hunger => "decision_need_hunger",
        NeedKind::Social => "decision_need_social",
        NeedKind::Energy => "decision_need_energy",
        NeedKind::Hygiene => "decision_need_hygiene",
        NeedKind::Bladder => "decision_need_bladder",
        NeedKind::Fun => "decision_need_fun",
    }
}
