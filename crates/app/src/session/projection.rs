//! Bounded semantic projection used to compare session runs.

use std::collections::BTreeMap;

use replatform_simulation::{SimulationContextSnapshot, Tick, WorldState};
use replatform_world::{RegionId, RegionResidency};

use super::GameSession;

/// Boundary state of runtime-only owners. On a comparison boundary these
/// must be empty/inactive; lease counts and in-run transients are excluded
/// as E3 with that reason.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TransientBoundary {
    pub reservation_entries: usize,
    pub macro_reservations_empty: bool,
    pub interaction_active: bool,
}

/// Versioned comparison projection for playable-session runs.
///
/// Full acceptance-protocol projection with provenance counters belongs to
/// TASK-144/M1; `schema_version` prevents silently mixing the two.
#[derive(Clone, Debug, PartialEq)]
pub struct SemanticProjection {
    pub schema_version: &'static str,
    pub tick: Tick,
    pub world: WorldState,
    pub context: SimulationContextSnapshot,
    pub replay_hash: u64,
    pub streaming_residency: BTreeMap<RegionId, RegionResidency>,
    pub transient_boundary: TransientBoundary,
}

impl SemanticProjection {
    pub const SCHEMA_VERSION: &'static str = "semantic-projection-v1";

    /// Captures the projection of a session without mutating it.
    pub fn capture(session: &GameSession) -> Self {
        let state = session.state();
        Self {
            schema_version: Self::SCHEMA_VERSION,
            tick: state.world.time.tick,
            world: state.world.clone(),
            context: state.context.snapshot(),
            replay_hash: session.trace().replay_hash(),
            streaming_residency: state
                .streaming
                .regions
                .iter()
                .map(|(region, lease)| (*region, lease.status))
                .collect(),
            transient_boundary: TransientBoundary {
                reservation_entries: session.transients().reservations.reservations().len(),
                macro_reservations_empty: session.transients().macro_reservations.is_empty(),
                interaction_active: session.transients().interactions.is_active(),
            },
        }
    }
}
