use super::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::{BTreeMap, BTreeSet};

pub mod serde_work_effects {
    use super::*;

    pub fn serialize<S>(
        effects: &BTreeMap<WorkTransitionKey, WorkEffect>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        effects.iter().collect::<Vec<_>>().serialize(serializer)
    }

    pub fn deserialize<'de, D>(
        deserializer: D,
    ) -> Result<BTreeMap<WorkTransitionKey, WorkEffect>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let entries = Vec::<(WorkTransitionKey, WorkEffect)>::deserialize(deserializer)?;
        let mut effects = BTreeMap::new();
        for (key, effect) in entries {
            if effects.insert(key, effect).is_some() {
                return Err(serde::de::Error::custom("duplicate work effect key"));
            }
        }
        Ok(effects)
    }
}

pub const WORK_SCHEDULE_CAPACITY: usize = 4_096;
pub const WORK_TRANSITION_CAPACITY: usize = WORK_SCHEDULE_CAPACITY * 5;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct CareerId(pub u64);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct ScheduleId(pub u64);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct WorkUnitId(pub u64);

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct WorkDefinition {
    pub career_id: CareerId,
    pub work_unit_id: WorkUnitId,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct WorkSchedule {
    pub id: ScheduleId,
    pub sim_id: SimId,
    pub career_id: CareerId,
    pub work_unit_id: WorkUnitId,
    pub start_tick: Tick,
    pub completion_tick: Tick,
    pub status: WorkStatus,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum WorkStatus {
    #[default]
    Scheduled,
    Running,
    Completed,
    Missed,
    Interrupted,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub enum WorkTransition {
    WorkStarted,
    WorkCompleted,
    WorkMissed,
    WorkInterrupted,
    WorkUnavailable,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum WorkEffect {
    Started { schedule_id: ScheduleId, at: Tick },
    Completed { schedule_id: ScheduleId, at: Tick },
    Missed { schedule_id: ScheduleId, at: Tick },
    Interrupted { schedule_id: ScheduleId, at: Tick },
    Unavailable { schedule_id: ScheduleId, at: Tick },
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct WorkTransitionKey {
    pub schedule_id: ScheduleId,
    pub transition: WorkTransition,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkScheduleError {
    DuplicateCareer,
    DuplicateSchedule,
    UnknownWorkDefinition,
    WorkDefinitionMismatch,
    UnknownSim,
    InvalidWindow,
    TerminalStatus,
    CapacityExceeded,
}

/// Atomically assigns a career and schedules its first work window.
pub fn assign_career_and_schedule(
    world: &WorldState,
    context: &mut SimulationContext,
    sim_id: SimId,
    definition: WorkDefinition,
    start_tick: Tick,
    completion_tick: Tick,
) -> Result<ScheduleId, WorkScheduleError> {
    if !world.sims.iter().any(|sim| sim.id == sim_id) {
        return Err(WorkScheduleError::UnknownSim);
    }
    if context.work_assignments.contains_key(&sim_id) {
        return Err(WorkScheduleError::DuplicateCareer);
    }
    let Some(registered) = context.work_definitions.get(&definition.work_unit_id) else {
        return Err(WorkScheduleError::UnknownWorkDefinition);
    };
    if registered != &definition {
        return Err(WorkScheduleError::WorkDefinitionMismatch);
    }
    if completion_tick < start_tick {
        return Err(WorkScheduleError::InvalidWindow);
    }
    if context.work_schedules.len() >= WORK_SCHEDULE_CAPACITY {
        return Err(WorkScheduleError::CapacityExceeded);
    }

    let schedule_id = next_schedule_id(context)?;
    let schedule = WorkSchedule::new(
        schedule_id,
        sim_id,
        definition.career_id,
        definition.work_unit_id,
        start_tick,
        completion_tick,
    );
    context
        .work_assignments
        .insert(sim_id, definition.career_id);
    context.work_schedules.insert(schedule_id, schedule);
    context
        .due_work
        .entry(start_tick)
        .or_default()
        .insert(schedule_id);
    Ok(schedule_id)
}

fn next_schedule_id(context: &SimulationContext) -> Result<ScheduleId, WorkScheduleError> {
    let mut candidate = context
        .work_schedules
        .keys()
        .next_back()
        .map_or(1, |schedule_id| schedule_id.0.saturating_add(1));
    while context.work_schedules.contains_key(&ScheduleId(candidate)) {
        if candidate == u64::MAX {
            return Err(WorkScheduleError::CapacityExceeded);
        }
        candidate = candidate.saturating_add(1);
    }
    Ok(ScheduleId(candidate))
}

impl WorkSchedule {
    pub const fn new(
        id: ScheduleId,
        sim_id: SimId,
        career_id: CareerId,
        work_unit_id: WorkUnitId,
        start_tick: Tick,
        completion_tick: Tick,
    ) -> Self {
        Self {
            id,
            sim_id,
            career_id,
            work_unit_id,
            start_tick,
            completion_tick,
            status: WorkStatus::Scheduled,
        }
    }
}

pub fn assign_career(
    world: &WorldState,
    context: &mut SimulationContext,
    sim_id: SimId,
    career_id: CareerId,
) -> Result<(), WorkScheduleError> {
    if !world.sims.iter().any(|sim| sim.id == sim_id) {
        return Err(WorkScheduleError::UnknownSim);
    }
    if context.work_assignments.contains_key(&sim_id) {
        return Err(WorkScheduleError::DuplicateCareer);
    }
    context.work_assignments.insert(sim_id, career_id);
    Ok(())
}

pub fn register_work_definition(
    context: &mut SimulationContext,
    definition: WorkDefinition,
) -> Result<(), WorkScheduleError> {
    if context
        .work_definitions
        .contains_key(&definition.work_unit_id)
    {
        return Err(WorkScheduleError::DuplicateSchedule);
    }
    context
        .work_definitions
        .insert(definition.work_unit_id, definition);
    Ok(())
}

pub fn schedule_work(
    world: &WorldState,
    context: &mut SimulationContext,
    schedule: WorkSchedule,
) -> Result<(), WorkScheduleError> {
    if !world.sims.iter().any(|sim| sim.id == schedule.sim_id) {
        return Err(WorkScheduleError::UnknownSim);
    }
    if schedule.completion_tick < schedule.start_tick {
        return Err(WorkScheduleError::InvalidWindow);
    }
    // Terminal schedules are historical records produced by transitions;
    // only Scheduled/Running may enter the due index through this API.
    if is_terminal(schedule.status) {
        return Err(WorkScheduleError::TerminalStatus);
    }
    if context.work_schedules.contains_key(&schedule.id) {
        return Err(WorkScheduleError::DuplicateSchedule);
    }
    if context.work_schedules.len() >= WORK_SCHEDULE_CAPACITY {
        return Err(WorkScheduleError::CapacityExceeded);
    }
    context.work_schedules.insert(schedule.id, schedule);
    context
        .due_work
        .entry(schedule.start_tick)
        .or_default()
        .insert(schedule.id);
    Ok(())
}

pub fn interrupt_work(
    context: &mut SimulationContext,
    schedule_id: ScheduleId,
    trace: &mut SimulationTrace,
    tick: Tick,
) -> bool {
    let Some(schedule) = context.work_schedules.get(&schedule_id) else {
        return false;
    };
    if !matches!(schedule.status, WorkStatus::Scheduled | WorkStatus::Running) {
        return false;
    }
    transition_terminal(
        context,
        schedule_id,
        WorkStatus::Interrupted,
        WorkTransition::WorkInterrupted,
        tick,
        trace,
    );
    true
}

pub fn miss_work(
    context: &mut SimulationContext,
    schedule_id: ScheduleId,
    trace: &mut SimulationTrace,
    tick: Tick,
) -> bool {
    let Some(schedule) = context.work_schedules.get(&schedule_id) else {
        return false;
    };
    if schedule.status != WorkStatus::Scheduled {
        return false;
    }
    transition_terminal(
        context,
        schedule_id,
        WorkStatus::Missed,
        WorkTransition::WorkMissed,
        tick,
        trace,
    );
    true
}

pub fn advance_work_system(
    world: &mut WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
) {
    let due_ticks = context
        .due_work
        .range(..=world.time.tick)
        .map(|(tick, _)| *tick)
        .collect::<Vec<_>>();
    for due_tick in due_ticks {
        let Some(schedule_ids) = context.due_work.remove(&due_tick) else {
            continue;
        };
        let mut schedule_ids = schedule_ids.into_iter().collect::<Vec<_>>();
        schedule_ids.sort_by_key(|schedule_id| {
            context
                .work_schedules
                .get(schedule_id)
                .map(|schedule| (schedule.sim_id, schedule.id, schedule.work_unit_id))
                .unwrap_or((SimId(u64::MAX), *schedule_id, WorkUnitId(u64::MAX)))
        });
        for schedule_id in schedule_ids {
            process_schedule(world, context, schedule_id, trace);
            if context
                .work_schedules
                .get(&schedule_id)
                .is_some_and(|schedule| schedule.status == WorkStatus::Completed)
            {
                crate::settle_work_income(world, context, schedule_id);
            }
        }
    }
}

fn process_schedule(
    world: &WorldState,
    context: &mut SimulationContext,
    schedule_id: ScheduleId,
    trace: &mut SimulationTrace,
) {
    let Some(schedule) = context.work_schedules.get(&schedule_id).copied() else {
        return;
    };
    if !matches!(schedule.status, WorkStatus::Scheduled | WorkStatus::Running) {
        return;
    }
    if schedule.status == WorkStatus::Scheduled && schedule.completion_tick < world.time.tick {
        transition_terminal(
            context,
            schedule_id,
            WorkStatus::Missed,
            WorkTransition::WorkMissed,
            world.time.tick,
            trace,
        );
        return;
    }
    let sim_exists = world.sims.iter().any(|sim| sim.id == schedule.sim_id);
    let career_matches = context
        .work_assignments
        .get(&schedule.sim_id)
        .is_some_and(|career_id| *career_id == schedule.career_id);
    let definition_available = context
        .work_definitions
        .get(&schedule.work_unit_id)
        .is_some_and(|definition| {
            definition.career_id == schedule.career_id
                && definition.work_unit_id == schedule.work_unit_id
        });
    if !sim_exists || !career_matches || !definition_available {
        transition_terminal(
            context,
            schedule_id,
            WorkStatus::Unavailable,
            WorkTransition::WorkUnavailable,
            world.time.tick,
            trace,
        );
        return;
    }
    if schedule.status == WorkStatus::Scheduled {
        transition(
            context,
            schedule_id,
            WorkStatus::Running,
            WorkTransition::WorkStarted,
            world.time.tick,
            trace,
        );
    }
    if schedule.completion_tick <= world.time.tick {
        transition_terminal(
            context,
            schedule_id,
            WorkStatus::Completed,
            WorkTransition::WorkCompleted,
            world.time.tick,
            trace,
        );
    } else {
        context
            .due_work
            .entry(schedule.completion_tick)
            .or_default()
            .insert(schedule_id);
    }
}

fn transition(
    context: &mut SimulationContext,
    schedule_id: ScheduleId,
    status: WorkStatus,
    event: WorkTransition,
    tick: Tick,
    trace: &mut SimulationTrace,
) {
    let Some(schedule) = context.work_schedules.get_mut(&schedule_id) else {
        return;
    };
    schedule.status = status;
    if is_terminal(status) {
        remove_from_due_work(context, schedule_id);
    }
    record_transition(context, schedule_id, event, tick, trace);
}

fn transition_terminal(
    context: &mut SimulationContext,
    schedule_id: ScheduleId,
    status: WorkStatus,
    event: WorkTransition,
    tick: Tick,
    trace: &mut SimulationTrace,
) {
    transition(context, schedule_id, status, event, tick, trace);
}

fn record_transition(
    context: &mut SimulationContext,
    schedule_id: ScheduleId,
    transition: WorkTransition,
    tick: Tick,
    trace: &mut SimulationTrace,
) {
    let key = WorkTransitionKey {
        schedule_id,
        transition,
    };
    if context.applied_work_transitions.insert(key) {
        context
            .work_effects
            .insert(key, work_effect(schedule_id, transition, tick));
        trace.push(TraceEvent {
            tick,
            name: work_transition_name(transition),
            value: schedule_id.0,
        });
    }
}

fn work_effect(schedule_id: ScheduleId, transition: WorkTransition, at: Tick) -> WorkEffect {
    match transition {
        WorkTransition::WorkStarted => WorkEffect::Started { schedule_id, at },
        WorkTransition::WorkCompleted => WorkEffect::Completed { schedule_id, at },
        WorkTransition::WorkMissed => WorkEffect::Missed { schedule_id, at },
        WorkTransition::WorkInterrupted => WorkEffect::Interrupted { schedule_id, at },
        WorkTransition::WorkUnavailable => WorkEffect::Unavailable { schedule_id, at },
    }
}

pub fn work_effect_matches(key: WorkTransitionKey, effect: WorkEffect) -> bool {
    match (key.transition, effect) {
        (WorkTransition::WorkStarted, WorkEffect::Started { schedule_id, .. })
        | (WorkTransition::WorkCompleted, WorkEffect::Completed { schedule_id, .. })
        | (WorkTransition::WorkMissed, WorkEffect::Missed { schedule_id, .. })
        | (WorkTransition::WorkInterrupted, WorkEffect::Interrupted { schedule_id, .. })
        | (WorkTransition::WorkUnavailable, WorkEffect::Unavailable { schedule_id, .. }) => {
            schedule_id == key.schedule_id
        }
        _ => false,
    }
}

fn is_terminal(status: WorkStatus) -> bool {
    matches!(
        status,
        WorkStatus::Completed
            | WorkStatus::Missed
            | WorkStatus::Interrupted
            | WorkStatus::Unavailable
    )
}

fn remove_from_due_work(context: &mut SimulationContext, schedule_id: ScheduleId) {
    context.due_work.retain(|_, schedule_ids| {
        schedule_ids.remove(&schedule_id);
        !schedule_ids.is_empty()
    });
}

const fn work_transition_name(transition: WorkTransition) -> &'static str {
    match transition {
        WorkTransition::WorkStarted => "work_started",
        WorkTransition::WorkCompleted => "work_completed",
        WorkTransition::WorkMissed => "work_missed",
        WorkTransition::WorkInterrupted => "work_interrupted",
        WorkTransition::WorkUnavailable => "work_unavailable",
    }
}

pub fn work_state_len(context: &SimulationContext) -> usize {
    context.work_schedules.len()
}

pub fn validate_work_state(
    world: &WorldState,
    context: &SimulationContext,
) -> Result<(), &'static str> {
    let sim_ids = world.sims.iter().map(|sim| sim.id).collect::<BTreeSet<_>>();
    let is_deceased = |sim_id: &SimId| {
        context
            .lifecycle
            .records
            .get(sim_id)
            .is_some_and(|record| record.death_tick.is_some())
    };
    if context
        .work_assignments
        .keys()
        .any(|sim_id| !sim_ids.contains(sim_id) || is_deceased(sim_id))
    {
        return Err("work state references an unknown Sim");
    }
    // Terminal schedules are retained as history after a Sim dies
    // (retire_sim). Scheduled/Running schedules require a live active Sim.
    for schedule in context.work_schedules.values() {
        let deceased = is_deceased(&schedule.sim_id);
        if deceased && !is_terminal(schedule.status) {
            return Err("work schedule for a deceased Sim remains active");
        }
        if !deceased && !sim_ids.contains(&schedule.sim_id) {
            return Err("work state references an unknown Sim");
        }
    }
    if context
        .work_definitions
        .iter()
        .any(|(work_unit_id, definition)| *work_unit_id != definition.work_unit_id)
        || context
            .work_schedules
            .iter()
            .any(|(schedule_id, schedule)| *schedule_id != schedule.id)
    {
        return Err("work state map key does not match embedded identity");
    }
    if context
        .work_schedules
        .values()
        .map(|schedule| schedule.id)
        .collect::<BTreeSet<_>>()
        .len()
        != context.work_schedules.len()
    {
        return Err("work state contains duplicate schedule identity");
    }
    if context.work_schedules.values().any(|schedule| {
        schedule.completion_tick < schedule.start_tick
            || !matches!(schedule.status, WorkStatus::Scheduled | WorkStatus::Running)
                && context
                    .due_work
                    .values()
                    .any(|ids| ids.contains(&schedule.id))
    }) {
        return Err("work schedule has an invalid window or terminal due entry");
    }
    if context.work_schedules.len() > WORK_SCHEDULE_CAPACITY
        || context.due_work.values().map(BTreeSet::len).sum::<usize>() > WORK_SCHEDULE_CAPACITY
        || context.applied_work_transitions.len() > WORK_TRANSITION_CAPACITY
    {
        return Err("work schedule state exceeds its bound");
    }
    if context
        .due_work
        .values()
        .flatten()
        .any(|schedule_id| !context.work_schedules.contains_key(schedule_id))
    {
        return Err("due work references an unknown schedule");
    }
    if context
        .applied_work_transitions
        .iter()
        .any(|key| !context.work_schedules.contains_key(&key.schedule_id))
        || context
            .work_effects
            .keys()
            .any(|key| !context.applied_work_transitions.contains(key))
        || context
            .work_effects
            .iter()
            .any(|(key, effect)| !work_effect_matches(*key, *effect))
    {
        return Err("work effect state references an unknown or unapplied transition");
    }
    // Status must match the applied transitions reachable in
    // process_schedule/interrupt_work/miss_work. Started may precede
    // Interrupted/Unavailable (reachable from Running) or be absent
    // (reachable from Scheduled); Completed always follows Started and
    // Missed never has it.
    let has_transition = |schedule_id: ScheduleId, transition: WorkTransition| {
        context
            .applied_work_transitions
            .contains(&WorkTransitionKey {
                schedule_id,
                transition,
            })
    };
    for schedule in context.work_schedules.values() {
        let started = has_transition(schedule.id, WorkTransition::WorkStarted);
        let completed = has_transition(schedule.id, WorkTransition::WorkCompleted);
        let missed = has_transition(schedule.id, WorkTransition::WorkMissed);
        let interrupted = has_transition(schedule.id, WorkTransition::WorkInterrupted);
        let unavailable = has_transition(schedule.id, WorkTransition::WorkUnavailable);
        let terminal_count = [completed, missed, interrupted, unavailable]
            .into_iter()
            .filter(|present| *present)
            .count();
        let coherent = match schedule.status {
            WorkStatus::Scheduled => !started && terminal_count == 0,
            WorkStatus::Running => started && terminal_count == 0,
            WorkStatus::Completed => started && completed && terminal_count == 1,
            WorkStatus::Missed => !started && missed && terminal_count == 1,
            WorkStatus::Interrupted => interrupted && terminal_count == 1,
            WorkStatus::Unavailable => unavailable && terminal_count == 1,
        };
        if !coherent {
            return Err("work schedule status disagrees with applied transitions");
        }
    }
    Ok(())
}
