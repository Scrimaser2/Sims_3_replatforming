//! Per-day M2 observations: need time-weighted values, exhaustive activity
//! allocation, action transitions, work-window/sleep/eating starts and the
//! unserved-critical bound.
//!
//! The week-wide need cycles and failures stay in the M1 sampler (one owner
//! for that metric); this module intentionally owns the per-day table used by
//! the M2 receipt and naturalness audit.

use std::collections::{BTreeMap, BTreeSet};

use replatform_simulation::{
    Action, ActionKind, ActionStatus, DailyPhase, NeedKind, Sim, SimId, Tick, WorkStatus,
    WorldObject, WorldState, TICKS_PER_DAY,
};

use super::manifest::M2WeekManifest;
use super::report::WorkScheduleReport;
use crate::m1_day::{ActivityBucket, M1Phase};

/// Per-day need observation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DayNeedMetric {
    pub min: f32,
    pub time_weighted_average: f32,
    pub ticks_below_low: u64,
    pub ticks_below_critical: u64,
    pub samples: u64,
}

impl Default for DayNeedMetric {
    fn default() -> Self {
        Self {
            min: 1.0,
            time_weighted_average: 1.0,
            ticks_below_low: 0,
            ticks_below_critical: 0,
            samples: 0,
        }
    }
}

/// Per-day action lifecycle counts (typed transitions).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DayActionMetrics {
    pub started: u32,
    pub completed: u32,
    pub interrupted: u32,
    pub recovered: u32,
    pub preempted: u32,
    pub failed: u32,
}

impl DayActionMetrics {
    fn add(&mut self, other: &DayActionMetrics) {
        self.started += other.started;
        self.completed += other.completed;
        self.interrupted += other.interrupted;
        self.recovered += other.recovered;
        self.preempted += other.preempted;
        self.failed += other.failed;
    }
}

/// One day of the M2 week.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DayOverview {
    pub day: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub needs: BTreeMap<NeedKind, DayNeedMetric>,
    pub allocation: BTreeMap<ActivityBucket, u64>,
    pub actions: DayActionMetrics,
    pub work_blocks_completed_inside: u32,
    pub work_blocks_completed_outside: u32,
    pub work_blocks_scheduled_inside: u32,
    pub work_blocks_scheduled_outside: u32,
    pub sleeping_night_ticks: u64,
    pub sleeping_other_ticks: u64,
    pub eating_starts: u32,
    pub max_eating_start_hunger: f32,
    pub sleep_starts: u32,
    pub max_sleep_start_energy: f32,
    pub critical_unserved_ticks: u64,
    pub max_critical_unserved_ticks: u64,
}

impl DayOverview {
    fn finish_needs(&mut self, accumulators: &BTreeMap<(SimId, NeedKind), DayNeedAccumulator>) {
        let mut needs = BTreeMap::new();
        for need in NeedKind::ALL {
            let mut metric = DayNeedMetric::default();
            for ((_, kind), accumulator) in accumulators {
                if *kind != need {
                    continue;
                }
                metric.min = metric.min.min(accumulator.min);
                metric.time_weighted_average = if accumulator.samples == 0 {
                    1.0
                } else {
                    (accumulator.sum / accumulator.samples as f64) as f32
                };
                metric.ticks_below_low = accumulator.ticks_below_low;
                metric.ticks_below_critical = accumulator.ticks_below_critical;
                metric.samples = accumulator.samples;
            }
            needs.insert(need, metric);
        }
        self.needs = needs;
    }
}

#[derive(Clone, Debug)]
struct DayNeedAccumulator {
    min: f32,
    sum: f64,
    samples: u64,
    ticks_below_low: u64,
    ticks_below_critical: u64,
}

impl Default for DayNeedAccumulator {
    fn default() -> Self {
        Self {
            min: 1.0,
            sum: 0.0,
            samples: 0,
            ticks_below_low: 0,
            ticks_below_critical: 0,
        }
    }
}

#[derive(Clone, Debug)]
struct SimObservation {
    front: Option<Action>,
    values: [f32; 6],
    queue_len: usize,
    no_progress_ticks: u64,
}

/// Aggregated per-day observations for the whole week.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WeekOverview {
    pub days: Vec<DayOverview>,
    pub allocation: BTreeMap<ActivityBucket, u64>,
    pub actions: DayActionMetrics,
    pub sleeping_night_ticks: u64,
    pub sleeping_other_ticks: u64,
    pub eating_starts: u32,
    pub max_eating_start_hunger: f32,
    pub sleep_starts: u32,
    pub max_sleep_start_energy: f32,
    pub critical_unserved_ticks: u64,
    pub max_critical_unserved_ticks: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum StartKind {
    None,
    Eating,
    Sleeping,
}

struct WeekSampler {
    manifest: M2WeekManifest,
    start_tick: u64,
    days: Vec<DayOverview>,
    current_day: usize,
    needs: BTreeMap<(SimId, NeedKind), DayNeedAccumulator>,
    allocation: BTreeMap<ActivityBucket, u64>,
    actions: DayActionMetrics,
    sleeping_night_ticks: u64,
    sleeping_other_ticks: u64,
    eating_starts: u32,
    max_eating_start_hunger: f32,
    sleep_starts: u32,
    max_sleep_start_energy: f32,
    critical_unserved_ticks: u64,
    max_critical_unserved_ticks: u64,
    critical_streaks: BTreeMap<(SimId, NeedKind), u64>,
    previous: BTreeMap<SimId, SimObservation>,
}

impl WeekSampler {
    fn new(manifest: M2WeekManifest, start_tick: u64) -> Self {
        Self {
            manifest,
            start_tick,
            days: Vec::new(),
            current_day: usize::MAX,
            needs: BTreeMap::new(),
            allocation: BTreeMap::new(),
            actions: DayActionMetrics::default(),
            sleeping_night_ticks: 0,
            sleeping_other_ticks: 0,
            eating_starts: 0,
            max_eating_start_hunger: 0.0,
            sleep_starts: 0,
            max_sleep_start_energy: 0.0,
            critical_unserved_ticks: 0,
            max_critical_unserved_ticks: 0,
            critical_streaks: BTreeMap::new(),
            previous: BTreeMap::new(),
        }
    }

    fn observe(&mut self, world: &WorldState) {
        let tick = world.time.tick.0;
        let relative = tick.saturating_sub(self.start_tick);
        // The loop's final tick is the first tick after the half-open window;
        // attribute it to the last simulated day so the table has exactly days().
        let day = if relative >= self.manifest.ticks {
            (self.manifest.ticks / TICKS_PER_DAY).saturating_sub(1)
        } else {
            relative / TICKS_PER_DAY
        };
        if self.current_day != day as usize {
            if let Some(view) = self.days.last_mut() {
                view.finish_needs(&self.needs);
            }
            self.needs.clear();
            self.current_day = day as usize;
            self.days.push(DayOverview {
                day,
                start_tick: day * TICKS_PER_DAY,
                end_tick: relative,
                ..DayOverview::default()
            });
        }
        let view = self
            .days
            .last_mut()
            .expect("day is created before observation");
        view.end_tick = relative;
        let phase = M1Phase::from(DailyPhase::at(replatform_simulation::GameTime::new(Tick(
            tick,
        ))));

        let needs = &mut self.needs;
        let allocation = &mut self.allocation;
        let actions = &mut self.actions;
        let critical_streaks = &mut self.critical_streaks;
        let previous = &self.previous;
        let sleeping_night = &mut self.sleeping_night_ticks;
        let sleeping_other = &mut self.sleeping_other_ticks;
        let eating_starts = &mut self.eating_starts;
        let max_eating = &mut self.max_eating_start_hunger;
        let sleep_starts = &mut self.sleep_starts;
        let max_sleep = &mut self.max_sleep_start_energy;
        let critical_ticks = &mut self.critical_unserved_ticks;
        let max_critical = &mut self.max_critical_unserved_ticks;

        let mut current = BTreeMap::new();
        for sim in &world.sims {
            let front = sim.actions.front().cloned();
            let in_movement = world.movements.contains_key(&sim.id);
            let mut values = [0.0_f32; 6];
            for need in NeedKind::ALL {
                values[need.index()] = sim.needs.value(need, world.time);
            }
            let bucket = classify(world, sim, in_movement);
            *view.allocation.entry(bucket).or_default() += 1;
            *allocation.entry(bucket).or_default() += 1;
            if bucket == ActivityBucket::Sleeping {
                if phase == M1Phase::Night {
                    view.sleeping_night_ticks += 1;
                    *sleeping_night += 1;
                } else {
                    view.sleeping_other_ticks += 1;
                    *sleeping_other += 1;
                }
            }

            for need in NeedKind::ALL {
                let value = values[need.index()];
                let accumulator = needs.entry((sim.id, need)).or_default();
                accumulator.min = accumulator.min.min(value);
                accumulator.sum += f64::from(value);
                accumulator.samples = accumulator.samples.saturating_add(1);
                if value < self.manifest.low_thresholds.get(need) {
                    accumulator.ticks_below_low = accumulator.ticks_below_low.saturating_add(1);
                }
                if value < self.manifest.critical_threshold {
                    accumulator.ticks_below_critical =
                        accumulator.ticks_below_critical.saturating_add(1);
                }
            }

            for need in NeedKind::ALL {
                let serving = front.as_ref().is_some_and(|action| {
                    matches!(action.status, ActionStatus::Queued | ActionStatus::Running)
                        && action.serves_need(need, &world.objects)
                });
                let streak = critical_streaks.entry((sim.id, need)).or_insert(0);
                if values[need.index()] < self.manifest.critical_threshold && !serving {
                    *streak = streak.saturating_add(1);
                    view.critical_unserved_ticks = view.critical_unserved_ticks.saturating_add(1);
                    *critical_ticks = critical_ticks.saturating_add(1);
                    view.max_critical_unserved_ticks =
                        view.max_critical_unserved_ticks.max(*streak);
                    *max_critical = (*max_critical).max(*streak);
                } else {
                    *streak = 0;
                }
            }

            let (no_progress, start_kind) = observe_actions(
                previous,
                sim.id,
                &front,
                sim.actions.len(),
                &values,
                &world.objects,
                bucket,
                view,
                actions,
            );
            match start_kind {
                StartKind::Eating => {
                    *eating_starts += 1;
                    view.eating_starts += 1;
                    let hunger = values[NeedKind::Hunger.index()];
                    view.max_eating_start_hunger = view.max_eating_start_hunger.max(hunger);
                    *max_eating = (*max_eating).max(hunger);
                }
                StartKind::Sleeping => {
                    *sleep_starts += 1;
                    view.sleep_starts += 1;
                    let energy = values[NeedKind::Energy.index()];
                    view.max_sleep_start_energy = view.max_sleep_start_energy.max(energy);
                    *max_sleep = (*max_sleep).max(energy);
                }
                StartKind::None => {}
            }
            current.insert(
                sim.id,
                SimObservation {
                    front,
                    values,
                    queue_len: sim.actions.len(),
                    no_progress_ticks: no_progress,
                },
            );
        }
        self.previous = current;
    }
}

#[allow(clippy::too_many_arguments)]
fn observe_actions(
    previous: &BTreeMap<SimId, SimObservation>,
    _sim_id: SimId,
    current_front: &Option<Action>,
    current_queue_len: usize,
    values: &[f32; 6],
    objects: &[WorldObject],
    bucket: ActivityBucket,
    view: &mut DayOverview,
    actions: &mut DayActionMetrics,
) -> (u64, StartKind) {
    let Some(prior) = previous.get(&_sim_id) else {
        if let Some(action) = current_front {
            let _ = action;
            if matches!(bucket, ActivityBucket::Eating | ActivityBucket::Sleeping) {
                view.actions.started += 1;
                actions.started += 1;
                return (
                    0,
                    match bucket {
                        ActivityBucket::Eating => StartKind::Eating,
                        ActivityBucket::Sleeping => StartKind::Sleeping,
                        ActivityBucket::Working | ActivityBucket::Moving | ActivityBucket::Idle => {
                            StartKind::None
                        }
                        ActivityBucket::Hygiene
                        | ActivityBucket::Toilet
                        | ActivityBucket::Leisure
                        | ActivityBucket::Social
                        | ActivityBucket::Interrupted
                        | ActivityBucket::Other => StartKind::None,
                    },
                );
            }
            view.actions.started += 1;
            actions.started += 1;
            return (0, StartKind::None);
        }
        return (0, StartKind::None);
    };
    let prior_front = prior.front.as_ref();
    let mut counts = DayActionMetrics::default();
    let mut start_kind = StartKind::None;
    match (prior_front, current_front.as_ref()) {
        (Some(before), Some(after)) if before.id == after.id => {
            if before.status == ActionStatus::Running && after.status == ActionStatus::Interrupted {
                counts.interrupted += 1;
            } else if before.status == ActionStatus::Interrupted
                && after.status == ActionStatus::Running
            {
                counts.recovered += 1;
            } else if before.status != ActionStatus::Failed && after.status == ActionStatus::Failed
            {
                counts.failed += 1;
            }
        }
        _ => {
            if let Some(before) = prior_front {
                let restored: BTreeSet<NeedKind> = NeedKind::ALL
                    .into_iter()
                    .filter(|need| values[need.index()] > prior.values[need.index()])
                    .collect();
                if restored
                    .iter()
                    .any(|need| before.serves_need(*need, objects))
                    || matches!(before.kind, ActionKind::SelectFood | ActionKind::PrepareEat)
                {
                    counts.completed += 1;
                } else if before.status == ActionStatus::Running {
                    counts.preempted += 1;
                } else if before.status != ActionStatus::Failed {
                    counts.failed += 1;
                }
            }
            if let Some(action) = current_front {
                let _ = action;
                counts.started += 1;
                start_kind = match bucket {
                    ActivityBucket::Eating => StartKind::Eating,
                    ActivityBucket::Sleeping => StartKind::Sleeping,
                    _ => StartKind::None,
                };
            }
        }
    }
    view.actions.add(&counts);
    actions.add(&counts);
    let mut no_progress = prior.no_progress_ticks;
    let progressing = match (prior_front, current_front.as_ref()) {
        (Some(before), Some(after)) => {
            before.id != after.id
                || after.remaining_ticks < before.remaining_ticks
                || after.status != before.status
                || prior.queue_len != current_queue_len
        }
        _ => true,
    };
    if progressing {
        no_progress = 0;
    } else {
        no_progress = no_progress.saturating_add(1);
    }
    (no_progress, start_kind)
}

fn classify(world: &WorldState, sim: &Sim, in_movement: bool) -> ActivityBucket {
    if let Some(action) = sim.actions.front() {
        if action.status == ActionStatus::Interrupted {
            return ActivityBucket::Interrupted;
        }
        let order = [
            (ActivityBucket::Sleeping, NeedKind::Energy),
            (ActivityBucket::Eating, NeedKind::Hunger),
            (ActivityBucket::Toilet, NeedKind::Bladder),
            (ActivityBucket::Hygiene, NeedKind::Hygiene),
            (ActivityBucket::Social, NeedKind::Social),
            (ActivityBucket::Leisure, NeedKind::Fun),
        ];
        for (bucket, need) in order {
            if action.serves_need(need, &world.objects) {
                return bucket;
            }
        }
        return ActivityBucket::Other;
    }
    if in_movement {
        ActivityBucket::Moving
    } else {
        ActivityBucket::Idle
    }
}

/// Attach completed/scheduled work blocks to their harness day. Work is a
/// schedule completion, not an action, so the per-day table needs this
/// explicit evidence instead of always-zero "Working action tick" counters.
pub fn annotate_work_days(overview: &mut WeekOverview, work: &WorkScheduleReport, start_tick: u64) {
    for schedule in &work.schedules {
        let relative = schedule.start_tick.saturating_sub(start_tick);
        let day = (relative / TICKS_PER_DAY) as usize;
        let Some(view) = overview.days.get_mut(day) else {
            continue;
        };
        match schedule.status {
            WorkStatus::Completed => {
                if schedule.inside_window {
                    view.work_blocks_completed_inside += 1;
                } else {
                    view.work_blocks_completed_outside += 1;
                }
            }
            WorkStatus::Scheduled | WorkStatus::Running => {
                if schedule.inside_window {
                    view.work_blocks_scheduled_inside += 1;
                } else {
                    view.work_blocks_scheduled_outside += 1;
                }
            }
            _ => {}
        }
    }
}

/// Per-day observations for a full or control week.
pub struct WeekObserver {
    sampler: WeekSampler,
}

impl WeekObserver {
    pub fn new(manifest: &M2WeekManifest, start_tick: u64) -> Self {
        Self {
            sampler: WeekSampler::new(manifest.clone(), start_tick),
        }
    }

    pub fn observe(&mut self, world: &WorldState) {
        self.sampler.observe(world);
    }

    pub fn finish(self) -> WeekOverview {
        let mut sampler = self.sampler;
        if let Some(view) = sampler.days.last_mut() {
            view.finish_needs(&sampler.needs);
        }
        WeekOverview {
            days: sampler.days,
            allocation: sampler.allocation,
            actions: sampler.actions,
            sleeping_night_ticks: sampler.sleeping_night_ticks,
            sleeping_other_ticks: sampler.sleeping_other_ticks,
            eating_starts: sampler.eating_starts,
            max_eating_start_hunger: sampler.max_eating_start_hunger,
            sleep_starts: sampler.sleep_starts,
            max_sleep_start_energy: sampler.max_sleep_start_energy,
            critical_unserved_ticks: sampler.critical_unserved_ticks,
            max_critical_unserved_ticks: sampler.max_critical_unserved_ticks,
        }
    }
}
