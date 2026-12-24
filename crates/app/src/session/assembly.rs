//! Session assembly: the single playable `GameSession` constructor shared by
//! the GUI binary and the headless playable-session path.

use replatform_simulation::{
    advance_action_queues, advance_needs_system, trace_tick, Scheduler, SimulationPhase,
};

use crate::alpha_neighborhood::{
    build_alpha_neighborhood, AlphaNeighborhoodError, AlphaNeighborhoodManifest,
};

use super::{external::playable_external, state::SessionState, GameSession};

/// Builds the playable alpha session.
///
/// Scheduler composition preserves the current GUI set (`Time`, `Actions`)
/// plus the session-owned external seam. Later M1 tasks extend the playable
/// system set; TASK-119 does not claim autonomy/movement phases it does not
/// register.
pub fn build_alpha_session(
    manifest: AlphaNeighborhoodManifest,
) -> Result<GameSession, AlphaNeighborhoodError> {
    let fixture = build_alpha_neighborhood(manifest)?;
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Time, trace_tick)
        .with_phase_system(SimulationPhase::Motives, advance_needs_system)
        .with_phase_system(SimulationPhase::Actions, advance_action_queues);
    let mut session = GameSession::new(
        SessionState {
            world: fixture.world,
            context: fixture.context,
            district: fixture.district,
            streaming: fixture.streaming,
        },
        scheduler,
        playable_external(),
    );
    if let Some(sim_id) = session.state().world.sims.first().map(|sim| sim.id) {
        session.select_sim(sim_id);
    }
    // In-building routes use the world's active house layout. The alpha
    // fixture has one building per household; the first household's layout
    // is the session's active house (multi-household switching is later).
    if let Some(lot) = session.state().world.sims.first().and_then(|sim| {
        session
            .state()
            .context
            .household_homes
            .get(&sim.household)
            .copied()
    }) {
        if let Some(building) = session
            .state()
            .district
            .lots
            .get(&lot)
            .and_then(|lot| lot.building_id)
            .and_then(|building| session.state().district.buildings.get(&building))
        {
            session.state_mut().world.layout = building.layout.clone();
        }
    }
    Ok(session)
}
