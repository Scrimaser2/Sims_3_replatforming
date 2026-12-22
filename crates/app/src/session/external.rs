//! External scheduler seam owned by the session.

use replatform_navigation::advance_reserved_movement;
use replatform_simulation::{SimulationContext, SimulationPhase, SimulationTrace, WorldState};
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
/// Movement advances an active interaction first and then any reserved
/// movement. Streaming activity-level policy belongs to TASK-128 and
/// `FastForwardCleanup` is unreachable because the playable path never
/// performs a semantic jump.
#[derive(Default)]
pub struct PlayableExternal;

impl PlayableExternal {
    fn run(&mut self, step: SessionStep<'_>) {
        if step.phase != SimulationPhase::Movement {
            return;
        }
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
