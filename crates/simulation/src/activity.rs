use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub fn set_activity_level(
    world: &WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
    sim_id: SimId,
    level: ActivityLevel,
    reason: ActivityTransitionReason,
) -> bool {
    if !world.sims.iter().any(|sim| sim.id == sim_id) {
        return false;
    }
    let next_due_tick = level
        .period_ticks()
        .map(|period| Tick(world.time.tick.0.saturating_add(period)));
    if next_due_tick.is_some() {
        // Guard the net-new entry: stale entries for this Sim are removed
        // below, so they do not count toward capacity. The index total
        // after insertion still never exceeds SCHEDULED_WORK_CAPACITY.
        let stale_entries = context
            .due_activities
            .values()
            .filter(|sim_ids| sim_ids.contains(&sim_id))
            .count();
        let effective_len =
            scheduled_work_len(&context.due_activities).saturating_sub(stale_entries);
        if effective_len >= SCHEDULED_WORK_CAPACITY {
            return false;
        }
    }
    context.activities.remove(&sim_id);
    context.background_events.retain(|_, sim_ids| {
        sim_ids.remove(&sim_id);
        !sim_ids.is_empty()
    });
    context.due_activities.retain(|_, sim_ids| {
        sim_ids.remove(&sim_id);
        !sim_ids.is_empty()
    });
    if level != ActivityLevel::Historical {
        context.activities.insert(
            sim_id,
            ActivityState {
                level,
                next_due_tick,
            },
        );
    }
    if let Some(due_tick) = next_due_tick {
        context
            .due_activities
            .entry(due_tick)
            .or_default()
            .insert(sim_id);
    }
    trace.push(TraceEvent {
        tick: world.time.tick,
        name: "activity_level_changed",
        value: activity_level_code(level) * 10 + activity_reason_code(reason),
    });
    true
}

pub fn schedule_background_event(
    world: &WorldState,
    context: &mut SimulationContext,
    sim_id: SimId,
    due_tick: Tick,
) -> bool {
    if !world.sims.iter().any(|sim| sim.id == sim_id)
        || context
            .activities
            .get(&sim_id)
            .is_none_or(|state| state.level != ActivityLevel::Background)
    {
        return false;
    }
    let already_scheduled = context
        .background_events
        .get(&due_tick)
        .is_some_and(|sim_ids| sim_ids.contains(&sim_id));
    if !already_scheduled
        && scheduled_work_len(&context.background_events) >= SCHEDULED_WORK_CAPACITY
    {
        return false;
    }
    context
        .background_events
        .entry(due_tick)
        .or_default()
        .insert(sim_id);
    true
}

pub(crate) fn scheduled_work_len(schedule: &BTreeMap<Tick, BTreeSet<SimId>>) -> usize {
    schedule.values().map(BTreeSet::len).sum()
}

pub fn activity_is_due(context: &SimulationContext, sim_id: SimId, tick: Tick) -> bool {
    context
        .activities
        .get(&sim_id)
        .and_then(|state| state.next_due_tick)
        .is_some_and(|due| due <= tick)
}

pub fn advance_activity_system(
    world: &mut WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
) {
    expire_social_state(context, world.time.tick);
    let due_ticks = context
        .due_activities
        .range(..=world.time.tick)
        .map(|(tick, _)| *tick)
        .collect::<Vec<_>>();
    for due_tick in due_ticks {
        let Some(sim_ids) = context.due_activities.remove(&due_tick) else {
            continue;
        };
        for sim_id in sim_ids {
            trace.record_activity_entity_lookup(world.sims.len() as u64);
            if !world.sims.iter().any(|sim| sim.id == sim_id)
                || !activity_is_due(context, sim_id, world.time.tick)
            {
                continue;
            }
            if context
                .activities
                .get(&sim_id)
                .and_then(|state| state.next_due_tick)
                != Some(due_tick)
            {
                continue;
            }
            let Some(state) = context.activities.get_mut(&sim_id) else {
                continue;
            };
            trace.push(TraceEvent {
                tick: world.time.tick,
                name: "activity_tick",
                value: activity_level_code(state.level),
            });
            state.next_due_tick = state
                .level
                .period_ticks()
                .map(|period| Tick(world.time.tick.0.saturating_add(period)));
            if let Some(next_due_tick) = state.next_due_tick {
                context
                    .due_activities
                    .entry(next_due_tick)
                    .or_default()
                    .insert(sim_id);
            }
        }
    }
    let event_ticks = context
        .background_events
        .range(..=world.time.tick)
        .map(|(tick, _)| *tick)
        .collect::<Vec<_>>();
    for event_tick in event_ticks {
        let Some(sim_ids) = context.background_events.remove(&event_tick) else {
            continue;
        };
        for sim_id in sim_ids {
            if context
                .activities
                .get(&sim_id)
                .is_some_and(|state| state.level == ActivityLevel::Background)
            {
                trace.push(TraceEvent {
                    tick: world.time.tick,
                    name: "background_event_tick",
                    value: sim_id.0,
                });
            }
        }
    }
}

const fn activity_level_code(level: ActivityLevel) -> u64 {
    match level {
        ActivityLevel::Active => 1,
        ActivityLevel::NearBackground => 2,
        ActivityLevel::Background => 3,
        ActivityLevel::Historical => 4,
    }
}

const fn activity_reason_code(reason: ActivityTransitionReason) -> u64 {
    match reason {
        ActivityTransitionReason::Interest => 1,
        ActivityTransitionReason::Travel => 2,
        ActivityTransitionReason::Interaction => 3,
        ActivityTransitionReason::Event => 4,
        ActivityTransitionReason::Scenario => 5,
    }
}
