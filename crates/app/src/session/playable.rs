//! Headless playable-session entry used by
//! `replatform-headless --playable-session`.
//!
//! It calls the same `build_alpha_session` as the GUI binary; the run is
//! headless evidence for the shared code path, never GUI acceptance.

use replatform_presentation::AdvanceError;
use replatform_simulation::{HouseholdId, SimId, Tick, TICKS_PER_DAY};

use crate::alpha_neighborhood::{AlphaNeighborhoodError, AlphaNeighborhoodManifest};

use super::assembly::build_alpha_session;
use super::time::MAX_TICKS_PER_ADVANCE;

/// Bounded one-day run summary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlayableSessionReport {
    pub ticks: u64,
    pub final_tick: Tick,
    pub replay_hash: u64,
    pub controlled_sim: Option<SimId>,
    pub controlled_household: Option<HouseholdId>,
}

/// Typed failure of the headless session path.
#[derive(Debug)]
pub enum PlayableSessionError {
    Fixture(AlphaNeighborhoodError),
    Advance(AdvanceError),
}

/// Runs one game day through the non-destructive fixed-step path in bounded
/// chunks of `MAX_TICKS_PER_ADVANCE`.
pub fn run_playable_session_day() -> Result<PlayableSessionReport, PlayableSessionError> {
    let mut session = build_alpha_session(AlphaNeighborhoodManifest::default())
        .map_err(PlayableSessionError::Fixture)?;
    let mut remaining = TICKS_PER_DAY;
    let mut ticks = 0;
    while remaining > 0 {
        let chunk = remaining.min(MAX_TICKS_PER_ADVANCE);
        let advance = session
            .advance_ticks(chunk)
            .map_err(PlayableSessionError::Advance)?;
        ticks += advance.ticks_advanced;
        remaining -= chunk;
    }
    let frame = session.frame();
    Ok(PlayableSessionReport {
        ticks,
        final_tick: frame.snapshot.tick,
        replay_hash: frame.snapshot.replay_hash,
        controlled_sim: session.controlled_sim(),
        controlled_household: session.controlled_household(),
    })
}
