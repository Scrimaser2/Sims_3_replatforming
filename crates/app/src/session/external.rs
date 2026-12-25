//! External scheduler seam owned by the session.

use crate::background::advance_background_society;
use crate::daily::advance_daily_step_with_runtime;
use crate::relationship_policy::advance_autonomous_relationship_policy;
use replatform_navigation::advance_reserved_movement;
use replatform_simulation::{
    advance_activity_system, SimulationContext, SimulationPhase, SimulationTrace, WorldState,
};
use replatform_world::{DistrictLayout, StreamingState};

use super::TransientRuntime;

/// Disjoint bundle handed to the external system for one scheduler phase.
///
/// The session splits its own fields before calling
/// `Scheduler::step_with_external`, so the callback receives mutable
/// references to runtime owners without creating a self-referential
/// structure.
pub struct SessionStep<'a> {
    pub phase: SimulationPhase,
    pub world: &'a mut WorldState,
    pub context: &'a mut SimulationContext,
    pub trace: &'a mut SimulationTrace,
    pub district: &'a mut DistrictLayout,
    pub streaming: &'a mut StreamingState,
    pub transients: &'a mut TransientRuntime,
}

/// External phase hook. `Send + Sync` keeps the owning `GameSession` usable as
/// a Bevy resource.
pub type SessionExternalSystem = dyn FnMut(SessionStep<'_>) + Send + Sync;

/// Boxed playable adapter for session assembly.
pub fn playable_external() -> Box<SessionExternalSystem> {
    let mut adapter = PlayableExternal;
    Box::new(move |step| adapter.run(step))
}

/// Minimal playable adapter.
///
/// `Autonomy` runs the app-owned daily loop with its transient runtime memory
/// (TASK-125 session integration). `Movement` advances an active interaction
/// first and then any reserved movement. Streaming activity-level policy
/// belongs to TASK-128 and `FastForwardCleanup` is unreachable because the
/// playable path never performs a semantic jump.
#[derive(Default)]
pub struct PlayableExternal;

impl PlayableExternal {
    fn run(&mut self, step: SessionStep<'_>) {
        match step.phase {
            SimulationPhase::Autonomy => {
                let SessionStep {
                    world,
                    context,
                    trace,
                    district,
                    streaming,
                    transients,
                    ..
                } = step;
                // Relationship policy runs before the daily loop and owns the
                // live coordinator/reservations. The M2 preset leaves it off,
                // so the default runtime path is unchanged.
                if transients.policy.relationship_enabled() {
                    let config = transients.policy.relationship.clone();
                    let _ = advance_autonomous_relationship_policy(
                        world,
                        context,
                        &mut transients.interactions,
                        &mut transients.reservations,
                        trace,
                        &config,
                    );
                }
                let _ = advance_daily_step_with_runtime(
                    world,
                    context,
                    Some(district),
                    Some(streaming),
                    &mut transients.reservations,
                    &mut transients.interactions,
                    trace,
                    &mut transients.daily,
                );
            }
            SimulationPhase::Background => {
                let SessionStep {
                    world,
                    context,
                    district,
                    trace,
                    transients,
                    ..
                } = step;
                if transients.policy.enabled {
                    let report = advance_background_society(world, context, district, trace);
                    transients.background_counters.accumulate(&report);
                    // Reap/observe first, then advance activity due queues and
                    // re-arm: an event is announced exactly once.
                    advance_activity_system(world, context, trace);
                }
            }
            SimulationPhase::Movement => self.run_movement(step),
            _ => {}
        }
    }

    fn run_movement(&mut self, step: SessionStep<'_>) {
        let SessionStep {
            world,
            context,
            trace,
            transients,
            ..
        } = step;
        if transients.interactions.is_active() {
            let _ = transients.interactions.advance(
                world,
                context,
                &mut transients.reservations,
                trace,
            );
            return;
        }
        let movement_ids = world.movements.keys().copied().collect::<Vec<_>>();
        for sim_id in movement_ids {
            let _ = advance_reserved_movement(world, &mut transients.reservations, sim_id, trace);
        }
    }
}
