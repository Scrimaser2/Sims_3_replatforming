//! State composition owned by `GameSession`: canonical state, the
//! transient runtime that is not persisted, and the controlled scope.

use replatform_navigation::{MacroLinkReservations, ReservationTable};
use replatform_simulation::{HouseholdId, SimId, SimulationContext, WorldState};
use replatform_world::{DistrictLayout, StreamingState};

use crate::{DailyRuntime, InteractionCoordinator};

/// Canonical state the session owns. Every field has exactly one owner:
/// `GameSession`.
#[derive(Debug)]
pub struct SessionState {
    pub world: WorldState,
    pub context: SimulationContext,
    pub district: DistrictLayout,
    pub streaming: StreamingState,
}

/// Runtime-only owners that never enter a save payload.
#[derive(Default)]
pub struct TransientRuntime {
    pub reservations: ReservationTable,
    pub macro_reservations: MacroLinkReservations,
    pub interactions: InteractionCoordinator,
    /// Cross-tick autonomy memory and counters for the session daily loop.
    /// Durable session persistence belongs to TASK-143.
    pub daily: DailyRuntime,
    /// Bounded autonomous policy preset/budgets (runtime-only).
    pub policy: crate::session::policy::SessionPolicyConfig,
    /// Cumulative background society counters (runtime-only).
    pub background_counters: crate::background::BackgroundCounters,
}

/// Player-controlled scope. The household is derived from the controlled Sim
/// until TASK-119's later milestones allow switching it independently.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ControlledScope {
    pub sim: Option<SimId>,
    pub household: Option<HouseholdId>,
}

impl ControlledScope {
    /// Selects `sim_id` when it exists in `world`; a stale ID clears the
    /// scope instead of pointing at a missing Sim.
    pub fn select_sim(&mut self, world: &WorldState, sim_id: SimId) -> Option<SimId> {
        let selected = world
            .sims
            .iter()
            .find(|sim| sim.id == sim_id)
            .map(|sim| (sim.id, sim.household));
        match selected {
            Some((id, household)) => {
                self.sim = Some(id);
                self.household = Some(household);
                Some(id)
            }
            None => {
                self.sim = None;
                self.household = None;
                None
            }
        }
    }
}

/// Typed session-composition failures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionError {
    UnknownControlledSim(SimId),
    UnknownControlledHousehold(HouseholdId),
    HouseholdMismatch {
        sim: SimId,
        expected: HouseholdId,
        actual: HouseholdId,
    },
}
