//! New-game setup: starter shell, validated request and all-or-nothing apply.
//!
//! Domain transitions stay with their owners in `replatform-simulation`; this
//! module only orchestrates them and never inserts population directly.

mod apply;
mod request;
mod starter;

pub use apply::build_new_game_session;
pub(crate) use apply::{apply_new_game, free_residential_lots};
pub use request::{
    HouseholdChoice, NewGameRequest, SetupError, SetupOutcome, SimDraft, MAX_SETUP_MEMBERS,
    STARTER_HOUSEHOLD_FUNDS,
};
pub use starter::{
    build_starter_world, install_starter_home_objects, StarterNeighborhoodManifest, StarterWorld,
    StarterWorldError, DEFAULT_STARTER_RESIDENTIAL_LOTS, MAX_STARTER_RESIDENTIAL_LOTS,
    MIN_STARTER_RESIDENTIAL_LOTS, STARTER_HOME_OBJECT_BASE_ID, STARTER_NEIGHBORHOOD_SCHEMA_VERSION,
};

#[cfg(test)]
mod tests;
