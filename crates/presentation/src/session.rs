//! Session boundary between the read-only presentation layer and the
//! application-owned runtime.
//!
//! Presentation defines the vocabulary (`TimeControl`, `UiIntent`,
//! `PresentationFrame`) and the `SessionDriver` trait; the application
//! implements the trait over its `GameSession`. Presentation never owns
//! canonical domain state and never steps the scheduler itself.

use std::fmt;

use bevy::prelude::Resource;
use replatform_simulation::{
    ActionKind, CareerError, CareerId, HouseholdId, ObjectId, PurchaseError, PurchaseOutcome,
    SimId, Tick,
};

use std::collections::BTreeMap;

use crate::{
    HouseholdFinancesProjection, OverviewProjection, PlayerCancelRejection, PlayerQueueOutcome,
    PlayerQueueRejection, PresentationSnapshot, SetupIntent, SetupProjection, SetupRejection,
    SimInspectionProjection, StoryEvent,
};

/// Speed/pause authority of a playable session.
///
/// One step is always exactly one fixed canonical tick; a control changes the
/// number of steps, never the step size. `FastForward` is a bounded
/// observation path, not a semantic jump: every step executes the full
/// scheduler phase order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TimeControl {
    Paused,
    X1,
    X2,
    X4,
    FastForward { ticks_per_step: u32 },
}

impl TimeControl {
    /// Integer real-time multiplier for the fixed speeds.
    pub const fn speed_multiplier(self) -> u32 {
        match self {
            Self::Paused => 0,
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
            Self::FastForward { .. } => 1,
        }
    }

    pub const fn is_paused(self) -> bool {
        matches!(self, Self::Paused)
    }

    pub const fn is_fast_forward(self) -> bool {
        matches!(self, Self::FastForward { .. })
    }
}

impl fmt::Display for TimeControl {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Paused => formatter.write_str("paused"),
            Self::X1 => formatter.write_str("1x"),
            Self::X2 => formatter.write_str("2x"),
            Self::X4 => formatter.write_str("4x"),
            Self::FastForward { ticks_per_step } => {
                write!(formatter, "fast-forward {ticks_per_step} ticks/step")
            }
        }
    }
}

/// Typed rejection of a time-control request; the active control is kept.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TimeControlError {
    UnsupportedSpeed(u8),
    FastForwardOutOfBounds { requested: u32, max: u32 },
}

/// Collapsible HUD section owned by presentation.
///
/// Panel state is UI-only: it is never persisted and never becomes session
/// state. `OpenPanel` intents are consumed before the session driver.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum PanelKind {
    Needs,
    ActionQueue,
    Household,
    Relationships,
    Finances,
    Notifications,
    CityOverview,
}

/// Player intent emitted by presentation and validated by the session.
///
/// The set is intentionally limited to the controls that already exist;
/// TASK-120 extends it additively.
#[derive(Clone, Copy, Debug, Eq, PartialEq, bevy::prelude::Component)]
pub enum UiIntent {
    TogglePause,
    SetSpeed(u8),
    /// Enter bounded fast-forward mode; validated against
    /// `MAX_TICKS_PER_ADVANCE` by the session.
    SetFastForward(u32),
    Select(SimId),
    Queue(ActionKind),
    CancelFrontQueued,
    /// Request control of a household.
    ///
    /// TASK-120 keeps the TASK-119 rule: switching is only accepted for the
    /// household that already owns the controlled Sim (or with no controlled
    /// Sim). Independent switching belongs to M3.
    SwitchHousehold(HouseholdId),
    /// Assign/change the controlled Sim's career through the catalog.
    AssignCareer(CareerId),
    /// Buy a catalog object for the controlled household.
    PurchaseObject(ObjectId),
    /// Save/load intents exist in the shell but are implemented by TASK-143.
    Save,
    Load,
    /// Edit or start the new-game setup form.
    Setup(SetupIntent),
    /// Toggle a HUD section; consumed by presentation, never forwarded.
    OpenPanel(PanelKind),
}

/// Typed result of one `UiIntent`; never carries mutable session state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum IntentOutcome {
    TimeControlChanged(TimeControl),
    TimeControlRejected(TimeControlError),
    SelectionChanged(Option<SimId>),
    QueueApplied(PlayerQueueOutcome),
    QueueRejected(PlayerQueueRejection),
    CancelApplied(u64),
    CancelRejected(PlayerCancelRejection),
    HouseholdChanged(Option<HouseholdId>),
    HouseholdRejected(HouseholdControlRejection),
    CareerAssigned {
        sim: SimId,
        career: CareerId,
        schedule_id: replatform_simulation::ScheduleId,
    },
    CareerRejected(CareerError),
    PurchaseApplied(PurchaseOutcome),
    PurchaseRejected(PurchaseError),
    SaveRejected(SaveLoadRejection),
    LoadRejected(SaveLoadRejection),
    /// One setup edit was accepted into the draft.
    SetupChanged,
    /// Setup completed and the session now has a playable household.
    SetupCompleted {
        household: HouseholdId,
        controlled: SimId,
    },
    /// Setup edit or start was rejected; canonical state is unchanged.
    SetupRejected(SetupRejection),
    /// The draft was discarded.
    SetupCancelled,
    /// Defensive no-op for an intent that belongs to presentation. The GUI
    /// consumes these before the driver; reaching the session changes nothing.
    PresentationOnly,
}

/// Typed rejection of a household-control command.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HouseholdControlRejection {
    UnknownHousehold(HouseholdId),
    /// The controlled Sim no longer exists in canonical state.
    UnknownSim(SimId),
    HouseholdMismatch {
        sim: SimId,
        expected: HouseholdId,
        actual: HouseholdId,
    },
}

/// Typed reason save/load intents cannot run in the current shell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SaveLoadRejection {
    /// Session save/load is owned by TASK-143.
    NotYetAvailable,
}

/// Result of a bounded, non-destructive advance.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AdvanceOutcome {
    pub ticks_advanced: u64,
    pub final_tick: Tick,
}

/// Typed rejection of an advance request; no tick is executed on error.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdvanceError {
    TicksOutOfBounds { requested: u64, max: u64 },
}

/// Why `advance_to_next_event` stopped.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NextEventReason {
    ActivityDue { tick: Tick },
    BackgroundEvent { tick: Tick },
    WorkDue { tick: Tick },
    ActionCompletion { sim: SimId },
    BudgetReached,
}

/// Result of advancing to the next scheduled event.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NextEventOutcome {
    pub advance: AdvanceOutcome,
    pub reason: NextEventReason,
}

/// Owned, read-only view of the session for one presentation frame.
#[derive(Clone, Debug, PartialEq)]
pub struct PresentationFrame {
    pub snapshot: PresentationSnapshot,
    pub sims: Vec<SimInspectionProjection>,
    /// Canonical lot/household list for the city overview.
    pub overview: OverviewProjection,
    /// Newest-first bounded story events, at most `MAX_NOTIFICATIONS`.
    pub notifications: Vec<StoryEvent>,
    pub time_control: TimeControl,
    pub controlled_sim: Option<SimId>,
    pub controlled_household: Option<HouseholdId>,
    /// Read-only budget projections for every household, derived from the
    /// canonical economy ledgers and the home-lot shop catalog.
    pub finances: BTreeMap<HouseholdId, HouseholdFinancesProjection>,
    pub story_summary: Option<String>,
    /// Present while the session waits for new-game setup input.
    pub setup: Option<SetupProjection>,
}

/// Read-only command/observation boundary implemented by the application.
///
/// `Send + Sync` is required because the driver is stored in a Bevy
/// resource. Implementations own canonical state; presentation only sends
/// intents and reads owned frames.
pub trait SessionDriver: Send + Sync {
    /// Monotonic version of the observable frame; presentation pulls
    /// `frame` only when it changes.
    fn frame_version(&self) -> u64;

    fn frame(&self) -> PresentationFrame;
    fn time_control(&self) -> TimeControl;

    fn set_time_control(&mut self, control: TimeControl) -> Result<TimeControl, TimeControlError>;

    fn advance_ticks(&mut self, ticks: u64) -> Result<AdvanceOutcome, AdvanceError>;

    fn advance_to_next_event(&mut self, max_ticks: u64) -> Result<NextEventOutcome, AdvanceError>;

    fn apply_intent(&mut self, intent: UiIntent) -> IntentOutcome;
}

/// Bevy resource holding the application-owned session driver.
#[derive(Resource)]
pub struct SessionDriverResource(pub Box<dyn SessionDriver>);

impl SessionDriverResource {
    pub fn new(driver: impl SessionDriver + 'static) -> Self {
        Self(Box::new(driver))
    }
}
