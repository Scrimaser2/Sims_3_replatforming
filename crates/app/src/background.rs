//! Background society pass: canonical social contacts and topology-only
//! movement for Background Sims.
//!
//! Social contacts go through the simulation canonical owner
//! (`simulation::social::advance_background_social`) with per-event RNG
//! streams. Movement is topology-only: it changes a Sim's lot/position using
//! `DistrictLayout` cell/lot data without a reservation, movement state or
//! residency lease, so no transient cleanup is required. Both observers run
//! for the tick and the due events are reaped exactly once afterwards.

use replatform_simulation::{
    advance_background_social, reap_due_background_events, ActivityLevel, SimId, SimulationContext,
    SimulationTrace, WorldState,
};
use replatform_world::DistrictLayout;

/// Upper bound on topology-only transitions in one tick (batching bound).
const MAX_BACKGROUND_MOVEMENTS_PER_TICK: usize = 8;

/// Aggregated counters for one background society pass.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BackgroundSocietyReport {
    pub due_events: usize,
    pub social_interactions: usize,
    pub social_skipped: usize,
    pub social_conflicts: usize,
    pub movement_candidates: usize,
    pub topology_transitions: usize,
    pub movement_skipped: usize,
}

/// Cumulative, trace-independent background counters for the session report.
/// The retained trace is a ring buffer, so acceptance must not rely on late
/// events remaining in it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BackgroundCounters {
    pub due_events: u64,
    pub social_interactions: u64,
    pub social_skipped: u64,
    pub social_conflicts: u64,
    pub topology_transitions: u64,
    pub movement_skipped: u64,
}

impl BackgroundCounters {
    pub fn accumulate(&mut self, report: &BackgroundSocietyReport) {
        self.due_events += report.due_events as u64;
        self.social_interactions += report.social_interactions as u64;
        self.social_skipped += report.social_skipped as u64;
        self.social_conflicts += report.social_conflicts as u64;
        self.topology_transitions += report.topology_transitions as u64;
        self.movement_skipped += report.movement_skipped as u64;
    }
}

/// Runs the social and topology-only movement observers for the current tick,
/// then reaps the due background events exactly once.
pub fn advance_background_society(
    world: &mut WorldState,
    context: &mut SimulationContext,
    district: &DistrictLayout,
    trace: &mut SimulationTrace,
) -> BackgroundSocietyReport {
    let social = advance_background_social(world, context, trace);
    let movement = advance_background_movement(world, context, district, trace);
    reap_due_background_events(context, world.time.tick);
    BackgroundSocietyReport {
        due_events: social.due_events,
        social_interactions: social.interactions,
        social_skipped: social.skipped,
        social_conflicts: social.conflicts,
        movement_candidates: movement.candidates,
        topology_transitions: movement.transitions,
        movement_skipped: movement.skipped,
    }
}

/// Topology-only background movement: pick a deterministic destination lot in
/// the same region and rewrite the Sim's lot/position. No reservation,
/// movement state or residency lease is created, so there is nothing to
/// release; a Sim with an in-flight movement is skipped rather than torn down.
fn advance_background_movement(
    world: &mut WorldState,
    context: &mut SimulationContext,
    district: &DistrictLayout,
    trace: &mut SimulationTrace,
) -> BackgroundMovementReport {
    let now = world.time.tick;
    let mut candidates: Vec<SimId> = context
        .background_events
        .range(..=now)
        .flat_map(|(_, sim_ids)| sim_ids.iter().copied())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .filter(|sim_id| {
            context
                .activities
                .get(sim_id)
                .is_some_and(|state| state.level == ActivityLevel::Background)
                && !world.movements.contains_key(sim_id)
        })
        .collect();
    candidates.sort_unstable();
    let candidate_count = candidates.len();
    let mut report = BackgroundMovementReport {
        candidates: candidate_count,
        ..Default::default()
    };
    for sim_id in candidates
        .into_iter()
        .take(MAX_BACKGROUND_MOVEMENTS_PER_TICK)
    {
        let Some(current_lot) = context.sim_lots.get(&sim_id).copied() else {
            report.skipped += 1;
            continue;
        };
        let Some(current_region) = district.lots.get(&current_lot).map(|lot| lot.region_id) else {
            report.skipped += 1;
            continue;
        };
        let Some(destination) = district
            .lots
            .values()
            .filter(|lot| lot.region_id == current_region && lot.id != current_lot)
            .filter(|lot| lot.building_id.is_some())
            .filter(|lot| district.lot_cells.contains_key(&lot.id))
            .min_by_key(|lot| lot.id)
            .map(|lot| lot.id)
        else {
            report.skipped += 1;
            continue;
        };
        let Some(cell) = district
            .lot_cells
            .get(&destination)
            .and_then(|cells| cells.first())
        else {
            report.skipped += 1;
            continue;
        };
        // Topology-only: update membership/location and the cached position.
        // Household membership, homes and leases are intentionally untouched.
        context.sim_lots.insert(sim_id, destination);
        world.sim_positions.insert(sim_id, *cell);
        world.movements.remove(&sim_id);
        trace.push(replatform_simulation::TraceEvent {
            tick: now,
            name: "background_topology_move",
            value: u64::from(destination.0),
        });
        report.transitions += 1;
    }
    if report.transitions < candidate_count {
        report.skipped += candidate_count - report.transitions;
    }
    report
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BackgroundMovementReport {
    pub candidates: usize,
    pub transitions: usize,
    pub skipped: usize,
}
