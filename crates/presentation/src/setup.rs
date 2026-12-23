//! Setup-form vocabulary owned by presentation.
//!
//! The form is rendered read-only from `SetupProjection`; every edit is a
//! small `Copy` intent that the application validates and applies to its own
//! draft. Presentation never owns the draft or canonical state.

use replatform_simulation::{HouseholdId, LotId, TraitKind, Traits};

/// Bounded edit of the display-name draft.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SetupNameEdit {
    Push(char),
    Backspace,
    Clear,
}

/// One player edit of the setup draft.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SetupIntent {
    Name(SetupNameEdit),
    /// Coarse trait adjustment; the application clamps to the trait bound.
    Trait {
        kind: TraitKind,
        delta: i8,
    },
    /// `None` selects a new household, `Some(id)` joins an existing one.
    Household(Option<HouseholdId>),
    Home(LotId),
    Start,
    Cancel,
}

/// Read-only setup form state for one presentation frame.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SetupProjection {
    pub display_name: String,
    pub traits: Traits,
    pub household: Option<HouseholdId>,
    pub home_lot: Option<LotId>,
    pub free_lots: Vec<LotId>,
    pub existing_households: Vec<HouseholdId>,
    pub last_rejection: Option<SetupRejection>,
}

/// Typed display rejection of a setup edit or start request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SetupRejection {
    NoMembers,
    TooManyMembers {
        max: usize,
    },
    InvalidControlledMember,
    EmptyDisplayName,
    DisplayNameTooLong {
        max: usize,
    },
    DisplayNameControlCharacter,
    HomeLotRequired,
    HomeLotRequiresNewHousehold,
    UnknownHomeLot(LotId),
    UnsupportedHomeLot(LotId),
    OccupiedHomeLot(LotId),
    LotCapacityExceeded(LotId),
    UnknownHousehold(HouseholdId),
    HouseholdWithoutHome(HouseholdId),
    StartingMoneyRequiresNewHousehold,
    IdExhausted,
    CapacityExceeded,
    StaleTopology,
    HouseholdState,
    LifecycleState,
    EconomyState,
    WorkState,
    StreamingState,
    PopulationState,
    InvalidState,
    /// The session is not accepting setup edits.
    NotInSetup,
}
