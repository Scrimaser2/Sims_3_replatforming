use super::{
    prune_social_state, EconomicEventKey, GameTime, HouseholdId, Sim, SimId, SimulationContext,
    Tick, TraceEvent, WorkStatus, WorkTransition, WorkTransitionKey, WorldState, TICKS_PER_DAY,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub mod serde_lifecycle_events {
    use super::*;

    pub fn serialize<S>(
        events: &BTreeMap<LifecycleEventKey, Tick>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        events.iter().collect::<Vec<_>>().serialize(serializer)
    }

    pub fn deserialize<'de, D>(
        deserializer: D,
    ) -> Result<BTreeMap<LifecycleEventKey, Tick>, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let entries = Vec::<(LifecycleEventKey, Tick)>::deserialize(deserializer)?;
        let mut events = BTreeMap::new();
        for (key, tick) in entries {
            if events.insert(key, tick).is_some() {
                return Err(serde::de::Error::custom("duplicate lifecycle event key"));
            }
        }
        Ok(events)
    }
}

pub const LIFECYCLE_RECORD_CAPACITY: usize = 8_192;
pub const LIFECYCLE_EVENT_CAPACITY: usize = 16_384;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum LifeStage {
    #[default]
    Newborn,
    Adult,
    Elder,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum DeathCause {
    Natural,
    Scenario,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LifeStagePolicy {
    pub newborn_ticks: u64,
    pub elder_ticks: u64,
}

impl Default for LifeStagePolicy {
    fn default() -> Self {
        Self {
            newborn_ticks: TICKS_PER_DAY * 7,
            elder_ticks: TICKS_PER_DAY * 365 * 70,
        }
    }
}

impl LifeStagePolicy {
    pub const fn stage_at(self, birth_tick: Tick, now: Tick) -> LifeStage {
        let age = now.0.saturating_sub(birth_tick.0);
        if age < self.newborn_ticks {
            LifeStage::Newborn
        } else if age < self.elder_ticks {
            LifeStage::Adult
        } else {
            LifeStage::Elder
        }
    }
}

/// Returns the canonical current stage for a live Sim.
///
/// Policy consumers use this read-only boundary for their own eligibility
/// rules; lifecycle does not impose a universal stage gate.
pub fn current_life_stage(
    world: &WorldState,
    context: &SimulationContext,
    sim_id: SimId,
) -> Option<LifeStage> {
    let record = context.lifecycle.records.get(&sim_id)?;
    if record.death_tick.is_some() || !world.sims.iter().any(|sim| sim.id == sim_id) {
        return None;
    }
    Some(
        context
            .lifecycle
            .policy
            .stage_at(record.birth_tick, world.time.tick),
    )
}

/// Returns policy eligibility while preserving legacy worlds without lifecycle
/// records. An explicit record is authoritative; absent metadata keeps the
/// pre-lifecycle active Sim contract in force.
pub fn is_live_policy_eligible(
    world: &WorldState,
    context: &SimulationContext,
    sim_id: SimId,
) -> bool {
    if !world.sims.iter().any(|sim| sim.id == sim_id) {
        return false;
    }
    let Some(record) = context.lifecycle.records.get(&sim_id) else {
        return true;
    };
    record.death_tick.is_none()
        && matches!(
            context
                .lifecycle
                .policy
                .stage_at(record.birth_tick, world.time.tick),
            LifeStage::Adult | LifeStage::Elder
        )
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SimLifecycle {
    pub birth_tick: Tick,
    pub stage: LifeStage,
    pub death_tick: Option<Tick>,
    pub death_cause: Option<DeathCause>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub enum LifecycleEventKey {
    Birth(SimId),
    Death(SimId),
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct LifecycleState {
    #[serde(default)]
    pub policy: LifeStagePolicy,
    #[serde(default)]
    pub records: BTreeMap<SimId, SimLifecycle>,
    #[serde(default)]
    #[serde(with = "serde_lifecycle_events")]
    pub events: BTreeMap<LifecycleEventKey, Tick>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LifecycleError {
    DuplicateSim(SimId),
    UnknownSim(SimId),
    UnknownHousehold(HouseholdId),
    ConflictingEvent(LifecycleEventKey),
    CapacityExceeded,
    InvalidBirthTick,
    InvalidDeathTick,
    AlreadyDead(SimId),
    ActiveWorkReference(SimId),
    PendingWorkIncome(SimId),
    EconomyReferenceRequiresPolicy(HouseholdId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LifecycleApplyResult {
    Applied,
    AlreadyApplied,
}

pub fn register_birth(
    world: &mut WorldState,
    context: &mut SimulationContext,
    sim: Sim,
    birth_tick: Tick,
) -> Result<LifecycleApplyResult, LifecycleError> {
    if birth_tick > world.time.tick {
        return Err(LifecycleError::InvalidBirthTick);
    }
    let key = LifecycleEventKey::Birth(sim.id);
    if let Some(existing_tick) = context.lifecycle.events.get(&key) {
        if *existing_tick == birth_tick
            && context
                .lifecycle
                .records
                .get(&sim.id)
                .is_some_and(|record| record.birth_tick == birth_tick)
        {
            return Ok(LifecycleApplyResult::AlreadyApplied);
        }
        return Err(LifecycleError::ConflictingEvent(key));
    }
    if world.sims.iter().any(|candidate| candidate.id == sim.id)
        || context.lifecycle.records.contains_key(&sim.id)
    {
        return Err(LifecycleError::DuplicateSim(sim.id));
    }
    if !world
        .households
        .iter()
        .any(|household| household.id == sim.household)
    {
        return Err(LifecycleError::UnknownHousehold(sim.household));
    }
    if context.lifecycle.records.len() >= LIFECYCLE_RECORD_CAPACITY
        || context.lifecycle.events.len() >= LIFECYCLE_EVENT_CAPACITY
    {
        return Err(LifecycleError::CapacityExceeded);
    }
    let stage = context
        .lifecycle
        .policy
        .stage_at(birth_tick, world.time.tick);
    let sim_id = sim.id;
    world.sims.push(sim);
    context.lifecycle.records.insert(
        sim_id,
        SimLifecycle {
            birth_tick,
            stage,
            death_tick: None,
            death_cause: None,
        },
    );
    context.lifecycle.events.insert(key, birth_tick);
    Ok(LifecycleApplyResult::Applied)
}

pub fn advance_lifecycle(
    world: &WorldState,
    context: &mut SimulationContext,
    trace: &mut super::SimulationTrace,
) -> usize {
    let mut changed = 0;
    for sim in &world.sims {
        let Some(record) = context.lifecycle.records.get_mut(&sim.id) else {
            continue;
        };
        if record.death_tick.is_some() {
            continue;
        }
        let next_stage = context
            .lifecycle
            .policy
            .stage_at(record.birth_tick, world.time.tick);
        if record.stage != next_stage {
            record.stage = next_stage;
            changed += 1;
            trace.push(TraceEvent {
                tick: world.time.tick,
                name: "lifecycle_stage_changed",
                value: sim.id.0,
            });
        }
    }
    changed
}

/// Why a Sim's work schedules still block retirement, if they do.
///
/// This is the single classification shared by `retire_sim` and estate
/// planning so both paths reclaim terminal work identically: only
/// `Scheduled`/`Running` schedules are active work, and a `Completed`
/// schedule whose income has not been applied yet is pending income that
/// must be settled before death. Every other terminal schedule (settled
/// `Completed`, `Missed`, `Interrupted`, `Unavailable`) does not block.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RetirementWorkBlock {
    Active,
    PendingIncome,
}

pub(crate) fn retirement_work_block(
    context: &SimulationContext,
    sim_id: SimId,
) -> Option<RetirementWorkBlock> {
    let mut pending_income = false;
    for schedule in context
        .work_schedules
        .values()
        .filter(|schedule| schedule.sim_id == sim_id)
    {
        match schedule.status {
            WorkStatus::Scheduled | WorkStatus::Running => {
                return Some(RetirementWorkBlock::Active);
            }
            WorkStatus::Completed => {
                let key = EconomicEventKey::WorkCompletion(WorkTransitionKey {
                    schedule_id: schedule.id,
                    transition: WorkTransition::WorkCompleted,
                });
                if !context.economy.applied_events.contains_key(&key) {
                    pending_income = true;
                }
            }
            WorkStatus::Missed | WorkStatus::Interrupted | WorkStatus::Unavailable => {}
        }
    }
    pending_income.then_some(RetirementWorkBlock::PendingIncome)
}

pub fn retire_sim(
    world: &mut WorldState,
    context: &mut SimulationContext,
    sim_id: SimId,
    cause: DeathCause,
    death_tick: Tick,
    trace: &mut super::SimulationTrace,
) -> Result<LifecycleApplyResult, LifecycleError> {
    let key = LifecycleEventKey::Death(sim_id);
    let Some(record) = context.lifecycle.records.get(&sim_id) else {
        return Err(LifecycleError::UnknownSim(sim_id));
    };
    if let Some(existing_tick) = record.death_tick {
        if existing_tick == death_tick && record.death_cause == Some(cause) {
            return Ok(LifecycleApplyResult::AlreadyApplied);
        }
        return Err(LifecycleError::ConflictingEvent(key));
    }
    if death_tick < record.birth_tick || death_tick > world.time.tick {
        return Err(LifecycleError::InvalidDeathTick);
    }
    if context.lifecycle.events.len() >= LIFECYCLE_EVENT_CAPACITY {
        return Err(LifecycleError::CapacityExceeded);
    }
    match retirement_work_block(context, sim_id) {
        Some(RetirementWorkBlock::Active) => {
            return Err(LifecycleError::ActiveWorkReference(sim_id));
        }
        Some(RetirementWorkBlock::PendingIncome) => {
            return Err(LifecycleError::PendingWorkIncome(sim_id));
        }
        None => {}
    }
    let birth_tick = record.birth_tick;
    let household = world
        .sims
        .iter()
        .find(|sim| sim.id == sim_id)
        .ok_or(LifecycleError::UnknownSim(sim_id))?
        .household;
    let household_member_count = world
        .sims
        .iter()
        .filter(|sim| sim.household == household)
        .count();
    if household_member_count == 1
        && (context.economy.accounts.contains_key(&household)
            || context
                .economy
                .ownership
                .values()
                .any(|owner| *owner == household))
    {
        return Err(LifecycleError::EconomyReferenceRequiresPolicy(household));
    }
    // Reclaim: terminal schedules stay as historical records (settled income
    // transactions reference them) but must not remain due for dead Sims.
    let terminal_schedule_ids = context
        .work_schedules
        .values()
        .filter(|schedule| schedule.sim_id == sim_id)
        .map(|schedule| schedule.id)
        .collect::<Vec<_>>();
    let frozen_stage = context.lifecycle.policy.stage_at(birth_tick, death_tick);
    let Some(record) = context.lifecycle.records.get_mut(&sim_id) else {
        return Err(LifecycleError::UnknownSim(sim_id));
    };
    record.stage = frozen_stage;
    record.death_tick = Some(death_tick);
    record.death_cause = Some(cause);
    context.lifecycle.events.insert(key, death_tick);
    world.sims.retain(|sim| sim.id != sim_id);
    world.sim_positions.remove(&sim_id);
    world.movements.remove(&sim_id);
    context.activities.remove(&sim_id);
    context.sim_lots.remove(&sim_id);
    context.traits.remove(&sim_id);
    context.identities.remove(&sim_id);
    context.emotions.remove(&sim_id);
    context.work_assignments.remove(&sim_id);
    // Death releases every group slot and pending effect membership.
    context.group_sessions.remove_sim(sim_id);
    if !terminal_schedule_ids.is_empty() {
        context.due_work.retain(|_, ids| {
            for schedule_id in &terminal_schedule_ids {
                ids.remove(schedule_id);
            }
            !ids.is_empty()
        });
    }
    context.due_activities.retain(|_, ids| {
        ids.remove(&sim_id);
        !ids.is_empty()
    });
    context.background_events.retain(|_, ids| {
        ids.remove(&sim_id);
        !ids.is_empty()
    });
    let active_ids = world.sims.iter().map(|sim| sim.id).collect::<BTreeSet<_>>();
    prune_social_state(context, &active_ids);
    trace.push(TraceEvent {
        tick: death_tick,
        name: "sim_retired",
        value: sim_id.0,
    });
    Ok(LifecycleApplyResult::Applied)
}

pub fn validate_lifecycle_state(
    world: &WorldState,
    context: &SimulationContext,
) -> Result<(), &'static str> {
    let active_ids = world.sims.iter().map(|sim| sim.id).collect::<BTreeSet<_>>();
    if context.lifecycle.records.len() > LIFECYCLE_RECORD_CAPACITY
        || context.lifecycle.events.len() > LIFECYCLE_EVENT_CAPACITY
        || context.lifecycle.policy.newborn_ticks >= context.lifecycle.policy.elder_ticks
    {
        return Err("lifecycle state exceeds capacity or has invalid policy");
    }
    for (sim_id, record) in &context.lifecycle.records {
        if record.birth_tick > world.time.tick {
            return Err("lifecycle birth tick is in the future");
        }
        if record
            .death_tick
            .is_some_and(|tick| tick < record.birth_tick)
        {
            return Err("lifecycle death precedes birth");
        }
        if record.death_tick.is_some_and(|tick| tick > world.time.tick) {
            return Err("lifecycle death tick is in the future");
        }
        if record.death_tick.is_none() != record.death_cause.is_none() {
            return Err("lifecycle death cause disagrees with death tick");
        }
        let stage_reference_tick = record.death_tick.unwrap_or(world.time.tick);
        let expected_stage = context
            .lifecycle
            .policy
            .stage_at(record.birth_tick, stage_reference_tick);
        // Live records may lag one step: the scheduler increments world time
        // after all phases (including Diagnostics), so between steps the
        // stored stage is as of the previous tick. Dead records are frozen
        // at death_tick by retire_sim and must match exactly.
        let lagging_stage =
            if record.death_tick.is_none() && world.time.tick.0 > record.birth_tick.0 {
                Some(
                    context
                        .lifecycle
                        .policy
                        .stage_at(record.birth_tick, Tick(stage_reference_tick.0 - 1)),
                )
            } else {
                None
            };
        if record.stage != expected_stage && Some(record.stage) != lagging_stage {
            return Err("lifecycle stage disagrees with policy");
        }
        if record.death_tick.is_none() && !active_ids.contains(sim_id) {
            return Err("live lifecycle record has no active Sim");
        }
        if record.death_tick.is_some() && active_ids.contains(sim_id) {
            return Err("dead lifecycle record still has an active Sim");
        }
    }
    for (key, tick) in &context.lifecycle.events {
        let sim_id = match key {
            LifecycleEventKey::Birth(sim_id) | LifecycleEventKey::Death(sim_id) => sim_id,
        };
        let Some(record) = context.lifecycle.records.get(sim_id) else {
            return Err("lifecycle event references unknown Sim");
        };
        match key {
            LifecycleEventKey::Birth(_) if *tick != record.birth_tick => {
                return Err("lifecycle birth event disagrees with record");
            }
            LifecycleEventKey::Death(_) if record.death_tick != Some(*tick) => {
                return Err("lifecycle death event disagrees with record");
            }
            _ => {}
        }
    }
    Ok(())
}

pub fn lifecycle_game_time(tick: Tick) -> GameTime {
    GameTime::new(tick)
}
