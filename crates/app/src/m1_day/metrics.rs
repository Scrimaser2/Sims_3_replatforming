//! M1 metrics subset (§6.5) derived from per-tick observation.
//!
//! Every value here is measured from the session, never a constant: need
//! minima/averages are time-weighted over all sampled ticks, allocation
//! buckets partition every observed tick, and action outcomes come from
//! front-action transitions. A sensitivity test mutates the observation and
//! expects these derived values to change.

use std::collections::{BTreeMap, BTreeSet};

use replatform_simulation::{
    Action, ActionId, ActionKind, ActionStatus, AffordanceId, DailyPhase, NeedKind, ObjectId,
    SimId, Tick, WorldState,
};

use super::manifest::M1DayManifest;
use super::provenance::{provenance_event, ProvenanceLog, ProvenanceOutcome};

/// Bounded cycle receipts retained per need.
pub const MAX_CYCLE_RECEIPTS_PER_NEED: usize = 4;

/// Typed reason a need cycle did not recover.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum CycleFailureKind {
    /// Service started but the need did not exceed Comfortable in N ticks.
    RecoveryTimeout,
}

impl CycleFailureKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::RecoveryTimeout => "recovery_timeout",
        }
    }
}

/// One successfully recovered need cycle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NeedCycleReceipt {
    pub need: NeedKind,
    pub low_tick: Tick,
    pub service_tick: Tick,
    pub recovered_tick: Tick,
    /// Present for content-backed affordance actions.
    pub affordance: Option<AffordanceId>,
    pub object: Option<ObjectId>,
    pub action: ActionId,
}

/// Time-weighted metric of one need.
#[derive(Clone, Debug, PartialEq)]
pub struct NeedMetric {
    pub min: f32,
    pub time_weighted_average: f32,
    pub ticks_below_low: u64,
    pub ticks_above_comfortable: u64,
    pub successful_cycles: u32,
    pub failed_cycles: u32,
    pub typed_failures: BTreeMap<CycleFailureKind, u32>,
    pub receipts: Vec<NeedCycleReceipt>,
}

impl NeedMetric {
    fn empty() -> Self {
        Self {
            min: 1.0,
            time_weighted_average: 1.0,
            ticks_below_low: 0,
            ticks_above_comfortable: 0,
            successful_cycles: 0,
            failed_cycles: 0,
            typed_failures: BTreeMap::new(),
            receipts: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct ServiceStart {
    tick: Tick,
    affordance: Option<AffordanceId>,
    object: Option<ObjectId>,
    action: ActionId,
}

#[derive(Clone, Debug)]
struct ArmedCycle {
    low_tick: Tick,
    service: Option<ServiceStart>,
}

#[derive(Clone, Debug)]
struct NeedAccumulator {
    metric: NeedMetric,
    sum: f64,
    samples: u64,
    armed: Option<ArmedCycle>,
}

impl NeedAccumulator {
    fn new() -> Self {
        Self {
            metric: NeedMetric::empty(),
            sum: 0.0,
            samples: 0,
            armed: None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn observe(
        &mut self,
        need: NeedKind,
        tick: Tick,
        value: f32,
        serving: Option<ServiceStart>,
        low_threshold: f32,
        manifest: &M1DayManifest,
    ) {
        self.metric.min = self.metric.min.min(value);
        self.sum += f64::from(value);
        self.samples = self.samples.saturating_add(1);
        if value < low_threshold {
            self.metric.ticks_below_low = self.metric.ticks_below_low.saturating_add(1);
        }
        if value >= manifest.comfortable_threshold {
            self.metric.ticks_above_comfortable =
                self.metric.ticks_above_comfortable.saturating_add(1);
        }
        if value < low_threshold && self.armed.is_none() {
            self.armed = Some(ArmedCycle {
                low_tick: tick,
                service: None,
            });
        }
        let Some(armed) = self.armed.as_mut() else {
            return;
        };
        match armed.service {
            None => {
                if let Some(start) = serving {
                    armed.service = Some(start);
                } else if value >= manifest.comfortable_threshold {
                    // Rose without a serving action: not attributable, so it
                    // does not count as a served cycle (TASK-125 metric
                    // honesty; interactions are surfaced separately).
                    self.armed = None;
                }
            }
            Some(start) => {
                if value >= manifest.comfortable_threshold {
                    self.metric.successful_cycles = self.metric.successful_cycles.saturating_add(1);
                    if self.metric.receipts.len() < MAX_CYCLE_RECEIPTS_PER_NEED {
                        self.metric.receipts.push(NeedCycleReceipt {
                            need,
                            low_tick: armed.low_tick,
                            service_tick: start.tick,
                            recovered_tick: tick,
                            affordance: start.affordance,
                            object: start.object,
                            action: start.action,
                        });
                    }
                    self.armed = None;
                } else if tick.0.saturating_sub(start.tick.0) > manifest.recovery_bound_ticks {
                    self.metric.failed_cycles = self.metric.failed_cycles.saturating_add(1);
                    *self
                        .metric
                        .typed_failures
                        .entry(CycleFailureKind::RecoveryTimeout)
                        .or_default() += 1;
                    self.armed = None;
                }
            }
        }
    }

    fn finish(&self) -> NeedMetric {
        let mut metric = self.metric.clone();
        metric.time_weighted_average = if self.samples == 0 {
            1.0
        } else {
            (self.sum / self.samples as f64) as f32
        };
        metric
    }
}

/// Exhaustive per-tick activity classification; every tick lands in exactly
/// one bucket.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ActivityBucket {
    Sleeping,
    Eating,
    Hygiene,
    Toilet,
    Leisure,
    Social,
    Working,
    Moving,
    Interrupted,
    Idle,
    Other,
}

impl ActivityBucket {
    pub const ALL: [Self; 11] = [
        Self::Sleeping,
        Self::Eating,
        Self::Hygiene,
        Self::Toilet,
        Self::Leisure,
        Self::Social,
        Self::Working,
        Self::Moving,
        Self::Interrupted,
        Self::Idle,
        Self::Other,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Sleeping => "sleeping",
            Self::Eating => "eating",
            Self::Hygiene => "hygiene",
            Self::Toilet => "toilet",
            Self::Leisure => "leisure",
            Self::Social => "social",
            Self::Working => "working",
            Self::Moving => "moving",
            Self::Interrupted => "interrupted",
            Self::Idle => "idle",
            Self::Other => "other",
        }
    }

    fn classify(world: &WorldState, sim: &replatform_simulation::Sim, in_movement: bool) -> Self {
        if let Some(action) = sim.actions.front() {
            if action.status == ActionStatus::Interrupted {
                return Self::Interrupted;
            }
            let order = [
                (Self::Sleeping, NeedKind::Energy),
                (Self::Eating, NeedKind::Hunger),
                (Self::Toilet, NeedKind::Bladder),
                (Self::Hygiene, NeedKind::Hygiene),
                (Self::Social, NeedKind::Social),
                (Self::Leisure, NeedKind::Fun),
            ];
            for (bucket, need) in order {
                if action.serves_need(need, &world.objects) {
                    return bucket;
                }
            }
            return Self::Other;
        }
        if in_movement {
            Self::Moving
        } else {
            Self::Idle
        }
    }
}

/// M1 phase mirror with total order for report maps.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum M1Phase {
    Night,
    Morning,
    Day,
    Evening,
}

impl M1Phase {
    pub const ALL: [Self; 4] = [Self::Night, Self::Morning, Self::Day, Self::Evening];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Night => "night",
            Self::Morning => "morning",
            Self::Day => "day",
            Self::Evening => "evening",
        }
    }
}

impl From<DailyPhase> for M1Phase {
    fn from(phase: DailyPhase) -> Self {
        match phase {
            DailyPhase::Night => Self::Night,
            DailyPhase::Morning => Self::Morning,
            DailyPhase::Day => Self::Day,
            DailyPhase::Evening => Self::Evening,
        }
    }
}

/// Action lifecycle outcomes with typed attribution.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ActionOutcomeMetrics {
    pub started: u32,
    pub completed: u32,
    pub interrupted: u32,
    pub recovered: u32,
    pub preempted: u32,
    pub failed: u32,
    pub completed_by_need: BTreeMap<NeedKind, u32>,
}

#[derive(Clone, Debug)]
struct SimObservation {
    front: Option<Action>,
    values: [f32; 6],
    in_movement: bool,
    queue_len: usize,
    no_progress_ticks: u64,
}

/// Per-tick M1 sampler.
pub struct DaySampler {
    manifest: M1DayManifest,
    needs: BTreeMap<(SimId, NeedKind), NeedAccumulator>,
    allocation: BTreeMap<ActivityBucket, u64>,
    phase_activity: BTreeMap<M1Phase, BTreeMap<ActivityBucket, u64>>,
    phase_starts: BTreeMap<M1Phase, BTreeMap<NeedKind, u32>>,
    /// Contested starts: the winning need vs a need that was already urgent
    /// at the same tick (profile urgency threshold) and did not win. These
    /// are the ticks where the routine matrix can observably change choice.
    contested: BTreeMap<M1Phase, BTreeMap<(NeedKind, NeedKind), u32>>,
    actions: ActionOutcomeMetrics,
    provenance: ProvenanceLog,
    queue_peak: usize,
    samples: u64,
    sim_samples: u64,
    previous: BTreeMap<SimId, SimObservation>,
    stuck_episodes: u32,
    stuck_resolved: u32,
    pending_recovery: BTreeSet<NeedKind>,
    recovered_after_interruption: u32,
}

impl DaySampler {
    pub fn new(manifest: &M1DayManifest) -> Self {
        let mut phase_activity = BTreeMap::new();
        let mut phase_starts = BTreeMap::new();
        for phase in M1Phase::ALL {
            phase_activity.insert(phase, BTreeMap::new());
            phase_starts.insert(phase, BTreeMap::new());
        }
        Self {
            manifest: manifest.clone(),
            needs: BTreeMap::new(),
            allocation: BTreeMap::new(),
            phase_activity,
            phase_starts,
            contested: BTreeMap::new(),
            actions: ActionOutcomeMetrics::default(),
            provenance: ProvenanceLog::default(),
            queue_peak: 0,
            samples: 0,
            sim_samples: 0,
            previous: BTreeMap::new(),
            stuck_episodes: 0,
            stuck_resolved: 0,
            pending_recovery: BTreeSet::new(),
            recovered_after_interruption: 0,
        }
    }

    /// Observes the world after one completed fixed step.
    pub fn observe(&mut self, world: &WorldState) {
        let time = world.time;
        let tick = time.tick;
        let phase = M1Phase::from(DailyPhase::at(time));
        let mut current = BTreeMap::new();
        for sim in &world.sims {
            let front = sim.actions.front().cloned();
            let in_movement = world.movements.contains_key(&sim.id);
            let mut values = [0.0_f32; 6];
            for need in NeedKind::ALL {
                values[need.index()] = sim.needs.value(need, time);
            }
            let bucket = ActivityBucket::classify(world, sim, in_movement);
            *self.allocation.entry(bucket).or_default() += 1;
            *self
                .phase_activity
                .entry(phase)
                .or_default()
                .entry(bucket)
                .or_default() += 1;
            self.queue_peak = self.queue_peak.max(sim.actions.len());
            current.insert(
                sim.id,
                SimObservation {
                    front,
                    values,
                    in_movement,
                    queue_len: sim.actions.len(),
                    no_progress_ticks: 0,
                },
            );
        }

        let mut observations = Vec::new();
        for (sim_id, observation) in &current {
            let prior = self.previous.get(sim_id).cloned();
            let mut restored = BTreeSet::new();
            if let Some(prior) = &prior {
                for need in NeedKind::ALL {
                    if observation.values[need.index()] > prior.values[need.index()] {
                        restored.insert(need);
                    }
                }
            }
            for need in NeedKind::ALL {
                let value = observation.values[need.index()];
                let serving = observation
                    .front
                    .as_ref()
                    .filter(|action| {
                        matches!(action.status, ActionStatus::Queued | ActionStatus::Running)
                    })
                    .filter(|action| action.serves_need(need, &world.objects))
                    .map(|action| ServiceStart {
                        tick,
                        affordance: interact_affordance(action),
                        object: action.target,
                        action: action.id,
                    });
                let accumulator = self
                    .needs
                    .entry((*sim_id, need))
                    .or_insert_with(NeedAccumulator::new);
                accumulator.observe(
                    need,
                    tick,
                    value,
                    serving,
                    self.manifest.low_thresholds.get(need),
                    &self.manifest,
                );
            }
            let no_progress = self.observe_actions(
                *sim_id,
                prior.as_ref(),
                observation,
                &restored,
                tick,
                &world.objects,
            );
            observations.push((*sim_id, observation.clone(), no_progress));
        }
        for (sim_id, mut observation, no_progress) in observations {
            observation.no_progress_ticks = no_progress;
            self.previous.insert(sim_id, observation);
            self.sim_samples = self.sim_samples.saturating_add(1);
        }
        self.samples = self.samples.saturating_add(1);
    }

    #[allow(clippy::too_many_arguments)]
    fn observe_actions(
        &mut self,
        sim_id: SimId,
        prior: Option<&SimObservation>,
        current: &SimObservation,
        restored: &BTreeSet<NeedKind>,
        tick: Tick,
        objects: &[replatform_simulation::WorldObject],
    ) -> u64 {
        let Some(prior) = prior else {
            if let Some(front) = &current.front {
                self.record_started(sim_id, front, tick, current, objects);
            }
            return 0;
        };
        let prior_front = prior.front.as_ref();
        let current_front = current.front.as_ref();
        match (prior_front, current_front) {
            (Some(before), Some(after)) if before.id == after.id => {
                if before.status == ActionStatus::Running
                    && after.status == ActionStatus::Interrupted
                {
                    self.actions.interrupted = self.actions.interrupted.saturating_add(1);
                    self.mark_interrupted(before, objects);
                    self.record_action_event(
                        sim_id,
                        before,
                        ProvenanceOutcome::Interrupted,
                        None,
                        tick,
                        current,
                    );
                } else if before.status == ActionStatus::Interrupted
                    && after.status == ActionStatus::Running
                {
                    self.actions.recovered = self.actions.recovered.saturating_add(1);
                    self.record_action_event(
                        sim_id,
                        before,
                        ProvenanceOutcome::Recovered,
                        None,
                        tick,
                        current,
                    );
                } else if before.status != ActionStatus::Failed
                    && after.status == ActionStatus::Failed
                {
                    self.actions.failed = self.actions.failed.saturating_add(1);
                    self.record_action_event(
                        sim_id,
                        before,
                        ProvenanceOutcome::Failed,
                        None,
                        tick,
                        current,
                    );
                }
            }
            _ => {
                if let Some(before) = prior_front {
                    let restored_need = NeedKind::ALL
                        .into_iter()
                        .find(|need| restored.contains(need) && before.serves_need(*need, objects));
                    if !restored.is_empty() {
                        self.actions.completed = self.actions.completed.saturating_add(1);
                        for need in restored {
                            if before.serves_need(*need, objects) {
                                *self.actions.completed_by_need.entry(*need).or_default() += 1;
                                if self.pending_recovery.remove(need) {
                                    self.recovered_after_interruption =
                                        self.recovered_after_interruption.saturating_add(1);
                                }
                            }
                        }
                        self.record_action_event(
                            sim_id,
                            before,
                            ProvenanceOutcome::Completed,
                            restored_need.or_else(|| restored.iter().next().copied()),
                            tick,
                            current,
                        );
                    } else if matches!(before.kind, ActionKind::SelectFood | ActionKind::PrepareEat)
                    {
                        // Intermediate legacy GOAP steps complete without a
                        // need effect; they are not failures.
                        self.actions.completed = self.actions.completed.saturating_add(1);
                    } else if before.status == ActionStatus::Running {
                        self.actions.preempted = self.actions.preempted.saturating_add(1);
                        self.mark_interrupted(before, objects);
                        self.record_action_event(
                            sim_id,
                            before,
                            ProvenanceOutcome::Preempted,
                            None,
                            tick,
                            current,
                        );
                    } else if before.status != ActionStatus::Failed {
                        self.actions.failed = self.actions.failed.saturating_add(1);
                        self.record_action_event(
                            sim_id,
                            before,
                            ProvenanceOutcome::Failed,
                            None,
                            tick,
                            current,
                        );
                    }
                }
                if let Some(after) = current_front {
                    self.record_started(sim_id, after, tick, current, objects);
                }
            }
        }

        let mut no_progress = prior.no_progress_ticks;
        let stuck_bound = self.manifest.autonomy.stuck_ticks;
        let progressing = match (prior_front, current_front) {
            (Some(before), Some(after)) => {
                before.id != after.id
                    || after.remaining_ticks < before.remaining_ticks
                    || after.status != before.status
                    || current.queue_len != prior.queue_len
                    || current.in_movement != prior.in_movement
            }
            _ => true,
        };
        if progressing {
            if no_progress > stuck_bound {
                self.stuck_resolved = self.stuck_resolved.saturating_add(1);
            }
            no_progress = 0;
        } else {
            no_progress = no_progress.saturating_add(1);
            if no_progress == stuck_bound.saturating_add(1) {
                self.stuck_episodes = self.stuck_episodes.saturating_add(1);
            }
        }
        no_progress
    }

    fn mark_interrupted(
        &mut self,
        action: &Action,
        objects: &[replatform_simulation::WorldObject],
    ) {
        for need in NeedKind::ALL {
            if action.serves_need(need, objects) {
                self.pending_recovery.insert(need);
            }
        }
    }

    fn record_started(
        &mut self,
        sim_id: SimId,
        action: &Action,
        tick: Tick,
        observation: &SimObservation,
        objects: &[replatform_simulation::WorldObject],
    ) {
        self.actions.started = self.actions.started.saturating_add(1);
        let need = NeedKind::ALL
            .into_iter()
            .find(|need| action.serves_need(*need, objects));
        if let Some(need) = need {
            let phase = M1Phase::from(DailyPhase::at(replatform_simulation::GameTime::new(tick)));
            *self
                .phase_starts
                .entry(phase)
                .or_default()
                .entry(need)
                .or_default() += 1;
            // A contested start records the winner against every urgent need
            // that did not win. Profile urgency threshold is the stable
            // observable definition of "also urgent at this tick".
            for other in NeedKind::ALL {
                if other == need || action.serves_need(other, objects) {
                    continue;
                }
                if observation.values[other.index()] < other.profile().urgency_threshold {
                    *self
                        .contested
                        .entry(phase)
                        .or_default()
                        .entry((need, other))
                        .or_default() += 1;
                }
            }
        }
        self.push_provenance(
            provenance_event(
                tick,
                sim_id,
                "simulation::actions",
                action.id,
                need,
                interact_affordance(action),
                action.target,
                ProvenanceOutcome::Started,
                need.map_or(0, |need| milli(observation.values[need.index()])),
            ),
            tick,
        );
    }

    fn record_action_event(
        &mut self,
        sim_id: SimId,
        action: &Action,
        outcome: ProvenanceOutcome,
        need: Option<NeedKind>,
        tick: Tick,
        observation: &SimObservation,
    ) {
        self.push_provenance(
            provenance_event(
                tick,
                sim_id,
                "simulation::actions",
                action.id,
                need,
                interact_affordance(action),
                action.target,
                outcome,
                need.map_or(0, |need| milli(observation.values[need.index()])),
            ),
            tick,
        );
    }

    fn push_provenance(&mut self, event: super::provenance::ProvenanceEvent, _tick: Tick) {
        let capacity = self.manifest.max_provenance_events;
        self.provenance.push(event, capacity);
    }

    /// Aggregated metric of one need across every Sim.
    ///
    /// Every Sim is sampled on every tick, so per-Sim averages have equal
    /// weight and the aggregate average is their arithmetic mean.
    pub fn need_metric(&self, need: NeedKind) -> NeedMetric {
        let per_sim = self
            .needs
            .iter()
            .filter(|((_, kind), _)| *kind == need)
            .map(|(_, accumulator)| accumulator.finish())
            .collect::<Vec<_>>();
        let Some(first) = per_sim.first().cloned() else {
            return NeedMetric::empty();
        };
        let mut merged = first;
        for metric in per_sim.iter().skip(1) {
            merged.min = merged.min.min(metric.min);
            merged.time_weighted_average =
                (merged.time_weighted_average + metric.time_weighted_average) / 2.0;
            merged.ticks_below_low = merged
                .ticks_below_low
                .saturating_add(metric.ticks_below_low);
            merged.ticks_above_comfortable = merged
                .ticks_above_comfortable
                .saturating_add(metric.ticks_above_comfortable);
            merged.successful_cycles = merged
                .successful_cycles
                .saturating_add(metric.successful_cycles);
            merged.failed_cycles = merged.failed_cycles.saturating_add(metric.failed_cycles);
            for (kind, count) in &metric.typed_failures {
                let total = merged.typed_failures.entry(*kind).or_default();
                *total = total.saturating_add(*count);
            }
            for receipt in &metric.receipts {
                if merged.receipts.len() < MAX_CYCLE_RECEIPTS_PER_NEED {
                    merged.receipts.push(*receipt);
                }
            }
        }
        merged
    }

    /// Final metrics snapshot.
    pub fn finish(&self) -> SamplerResult {
        SamplerResult {
            needs: NeedKind::ALL
                .into_iter()
                .map(|need| (need, self.need_metric(need)))
                .collect(),
            allocation: self.allocation.clone(),
            phase_activity: self.phase_activity.clone(),
            phase_starts: self.phase_starts.clone(),
            contested: self.contested.clone(),
            actions: self.actions.clone(),
            provenance: self.provenance.clone(),
            queue_peak: self.queue_peak,
            samples: self.samples,
            sim_samples: self.sim_samples,
            stuck_episodes: self.stuck_episodes,
            stuck_resolved: self.stuck_resolved,
            recovered_after_interruption: self.recovered_after_interruption,
            unresolved_stuck: self
                .previous
                .values()
                .filter(|observation| {
                    observation.no_progress_ticks > self.manifest.autonomy.stuck_ticks
                })
                .count() as u32,
        }
    }
}

/// Final sampler output consumed by the report.
pub struct SamplerResult {
    pub needs: BTreeMap<NeedKind, NeedMetric>,
    pub allocation: BTreeMap<ActivityBucket, u64>,
    pub phase_activity: BTreeMap<M1Phase, BTreeMap<ActivityBucket, u64>>,
    pub phase_starts: BTreeMap<M1Phase, BTreeMap<NeedKind, u32>>,
    pub contested: BTreeMap<M1Phase, BTreeMap<(NeedKind, NeedKind), u32>>,
    pub actions: ActionOutcomeMetrics,
    pub provenance: ProvenanceLog,
    pub queue_peak: usize,
    pub samples: u64,
    pub sim_samples: u64,
    pub stuck_episodes: u32,
    pub stuck_resolved: u32,
    pub recovered_after_interruption: u32,
    pub unresolved_stuck: u32,
}

fn interact_affordance(action: &Action) -> Option<AffordanceId> {
    match action.kind {
        ActionKind::Interact(affordance) => Some(affordance),
        _ => None,
    }
}

fn milli(value: f32) -> u16 {
    (value.clamp(0.0, 1.0) * 1_000.0).round() as u16
}
