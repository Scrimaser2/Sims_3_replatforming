//! Per-Sim identity metadata owned by the simulation context.
//!
//! Identity is UI/persistence metadata, not a simulation mechanic: it lives in
//! `SimulationContext` next to `traits` and `emotions` instead of inside `Sim`.
//! The map is optional, so legacy saves decode with no identities at all.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use crate::{SimulationContext, WorldState};

/// Maximum number of unicode scalar values in an authored display name.
pub const MAX_DISPLAY_NAME_CHARS: usize = 48;

/// Authored identity of one Sim.
///
/// An absent map entry or an empty `display_name` means "unnamed", which is
/// exactly what legacy artifacts contain.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct SimIdentity {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub display_name: String,
}

/// Typed rejection of a player-authored display name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DisplayNameError {
    Empty,
    TooLong { max: usize },
    ControlCharacter,
}

/// Validates a player-authored display name.
///
/// Callers store the trimmed value: surrounding whitespace is not part of the
/// name. Empty-after-trim and control characters are rejected.
pub fn validate_display_name(name: &str) -> Result<(), DisplayNameError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(DisplayNameError::Empty);
    }
    if trimmed.chars().count() > MAX_DISPLAY_NAME_CHARS {
        return Err(DisplayNameError::TooLong {
            max: MAX_DISPLAY_NAME_CHARS,
        });
    }
    if trimmed.chars().any(char::is_control) {
        return Err(DisplayNameError::ControlCharacter);
    }
    Ok(())
}

/// Validates one persisted display name.
///
/// Persisted state predates naming, so the empty string stays valid; a
/// non-empty name obeys the authored bound and contains no control characters.
pub fn validate_persisted_display_name(name: &str) -> Result<(), &'static str> {
    if name.chars().count() > MAX_DISPLAY_NAME_CHARS {
        return Err("display name exceeds its bound");
    }
    if name.chars().any(char::is_control) {
        return Err("display name contains a control character");
    }
    Ok(())
}

/// Validates identity ownership and values for the active population.
///
/// Every entry must reference an active Sim: `retire_sim` removes identity on
/// death, so a dangling entry is invalid state rather than historical data.
pub fn validate_identity_state(
    world: &WorldState,
    context: &SimulationContext,
) -> Result<(), &'static str> {
    let sim_ids = world.sims.iter().map(|sim| sim.id).collect::<BTreeSet<_>>();
    for (sim_id, identity) in &context.identities {
        if !sim_ids.contains(sim_id) {
            return Err("identity references an unknown Sim");
        }
        validate_persisted_display_name(&identity.display_name)?;
    }
    Ok(())
}
