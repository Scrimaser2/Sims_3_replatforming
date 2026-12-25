//! Request, outcome and typed rejection types for new-game setup.
//!
//! The request is validated completely before any owner mutates state. Owner
//! failures are preserved as typed causes instead of collapsed into strings.

use replatform_simulation::{
    EconomicError, HouseholdId, HouseholdTransitionError, LifecycleError, Money,
    PopulationInvariantError, SimId, Traits, WorkScheduleError,
};
use replatform_world::{LotId, StreamFailure};

/// Maximum number of Sims one setup transaction can create.
pub const MAX_SETUP_MEMBERS: usize = 4;

/// Default funds opened for a newly created household.
pub const STARTER_HOUSEHOLD_FUNDS: Money = Money(1_000);

/// Whether setup creates a household or joins an existing one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HouseholdChoice {
    New,
    Existing(HouseholdId),
}

/// Authored data for one Sim created by setup.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SimDraft {
    pub display_name: String,
    pub traits: Traits,
    /// Optional career assignment through the work owner. There is no career
    /// catalog or UI in this slice.
    pub career: Option<replatform_simulation::CareerId>,
}

/// Fully validated-by-application input for one new game.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewGameRequest {
    pub household: HouseholdChoice,
    /// Required for a new household; must be absent when joining one.
    pub home_lot: Option<LotId>,
    pub members: Vec<SimDraft>,
    /// Only a new household receives starting funds.
    pub starting_money: Money,
    /// Index into `members`; defaults to the first member.
    pub controlled: Option<usize>,
    /// Additional autonomous households (2 adult Sims each) created by setup.
    /// Society/milestone harnesses set this; the default GUI path is zero.
    pub background_households: u8,
}

impl NewGameRequest {
    /// Returns the selected controlled member index.
    pub fn controlled_index(&self) -> usize {
        self.controlled.unwrap_or(0)
    }
}

/// Applied setup result exposed to the session and GUI.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SetupOutcome {
    pub household: HouseholdId,
    pub controlled: SimId,
    pub members: Vec<SimId>,
    /// Sims of the extra autonomous background households (not controlled).
    pub background_members: Vec<SimId>,
}

/// Typed rejection of a setup request or of an owner transition it triggers.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SetupError {
    NoMembers,
    TooManyMembers {
        requested: usize,
        max: usize,
    },
    InvalidControlledMember(usize),
    EmptyDisplayName {
        member: usize,
    },
    DisplayNameTooLong {
        member: usize,
        max: usize,
    },
    DisplayNameControlCharacter {
        member: usize,
    },
    HomeLotRequired,
    HomeLotRequiresNewHousehold,
    UnknownHomeLot(LotId),
    UnsupportedHomeLot(LotId),
    OccupiedHomeLot(LotId),
    LotCapacityExceeded {
        lot: LotId,
        requested: usize,
        available: usize,
    },
    UnknownHousehold(HouseholdId),
    HouseholdWithoutHome(HouseholdId),
    StartingMoneyRequiresNewHousehold,
    IdExhausted,
    CapacityExceeded,
    StaleTopology,
    /// The founder did not resolve to an Adult under the current policy.
    FounderNotAdult(SimId),
    Household(HouseholdTransitionError),
    Lifecycle(LifecycleError),
    Economy(EconomicError),
    Work(WorkScheduleError),
    Career(replatform_simulation::CareerError),
    Streaming(StreamFailure),
    Population(PopulationInvariantError),
    InvalidState(&'static str),
}
