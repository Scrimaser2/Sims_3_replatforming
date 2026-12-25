//! New-game setup draft and command application.
//!
//! The draft belongs to `GameSession`: presentation renders it and sends
//! bounded `Copy` intents, while validation and the all-or-nothing commit stay
//! here. A rejected start never mutates canonical state.

use replatform_presentation::{
    CareerOption, IntentOutcome, SetupIntent, SetupNameEdit, SetupProjection, SetupRejection,
};
use replatform_simulation::{
    career_catalog, CareerId, HouseholdId, LotId, TraitKind, Traits, MAX_DISPLAY_NAME_CHARS,
};

use crate::setup::{
    free_residential_lots, HouseholdChoice, NewGameRequest, SetupError, SimDraft,
    STARTER_HOUSEHOLD_FUNDS,
};

use super::{ControlledScope, GameSession, SessionState};
use replatform_presentation::TimeControl;

/// Editable values of the setup form.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SetupDraft {
    pub display_name: String,
    pub traits: Traits,
    pub household: Option<HouseholdId>,
    pub home_lot: Option<LotId>,
    pub career: Option<CareerId>,
}

/// Setup draft plus the last typed rejection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SetupFlow {
    pub draft: SetupDraft,
    pub last_error: Option<SetupError>,
}

impl SetupFlow {
    /// Starts a draft with canonical defaults for `state`.
    pub(crate) fn new(state: &SessionState) -> Self {
        Self {
            draft: SetupDraft {
                display_name: String::new(),
                traits: Traits::default(),
                household: None,
                home_lot: free_residential_lots(state).first().copied(),
                career: None,
            },
            last_error: None,
        }
    }

    /// Builds the read-only form projection for one frame.
    pub(crate) fn projection(&self, state: &SessionState) -> SetupProjection {
        SetupProjection {
            display_name: self.draft.display_name.clone(),
            traits: self.draft.traits,
            household: self.draft.household,
            home_lot: self.draft.home_lot,
            career: self.draft.career,
            career_options: career_catalog()
                .iter()
                .map(|definition| CareerOption {
                    id: definition.id,
                    name: definition.name,
                })
                .collect(),
            free_lots: free_residential_lots(state),
            existing_households: state
                .world
                .households
                .iter()
                .map(|household| household.id)
                .collect(),
            last_rejection: self.last_error.as_ref().map(setup_rejection),
        }
    }
}

impl GameSession {
    /// Enters setup mode and pauses time until a character exists.
    pub(crate) fn begin_setup(&mut self, flow: SetupFlow) {
        self.setup = Some(flow);
        self.time_control = TimeControl::Paused;
        self.resume_control = TimeControl::X1;
        self.bump_frame_version();
    }

    /// Commits a fully validated setup candidate.
    pub(crate) fn commit_setup(
        &mut self,
        mut state: SessionState,
        household: HouseholdId,
        controlled: replatform_simulation::SimId,
    ) {
        // The world's active house layout is what navigation resolves
        // in-building routes against. Keep it equal to the controlled
        // household's building; multi-household layout switching belongs to
        // a later milestone.
        if let Some(lot) = state.context.sim_lots.get(&controlled).copied() {
            if let Some(building) = state
                .district
                .lots
                .get(&lot)
                .and_then(|lot| lot.building_id)
                .and_then(|building| state.district.buildings.get(&building))
            {
                state.world.layout = building.layout.clone();
            }
        }
        self.state = state;
        self.controlled = ControlledScope {
            sim: Some(controlled),
            household: Some(household),
        };
        self.setup = None;
        self.time_control = TimeControl::X1;
        self.resume_control = TimeControl::X1;
        self.bump_frame_version();
    }
}

/// Applies one setup intent. Edits update only the draft; `Start` commits a
/// validated new game and `Cancel` discards the draft.
pub(crate) fn apply_setup_intent(session: &mut GameSession, intent: SetupIntent) -> IntentOutcome {
    if session.setup.is_none() {
        return IntentOutcome::SetupRejected(SetupRejection::NotInSetup);
    }
    match intent {
        SetupIntent::Name(edit) => {
            if let Some(flow) = session.setup.as_mut() {
                apply_name_edit(&mut flow.draft.display_name, edit);
                flow.last_error = None;
            }
            IntentOutcome::SetupChanged
        }
        SetupIntent::Trait { kind, delta } => {
            if let Some(flow) = session.setup.as_mut() {
                flow.draft.traits = adjust_trait(flow.draft.traits, kind, delta);
                flow.last_error = None;
            }
            IntentOutcome::SetupChanged
        }
        SetupIntent::Household(household) => {
            if let Some(household) = household {
                if !session
                    .state
                    .world
                    .households
                    .iter()
                    .any(|candidate| candidate.id == household)
                {
                    return reject_setup(session, SetupError::UnknownHousehold(household));
                }
            }
            if let Some(flow) = session.setup.as_mut() {
                flow.draft.household = household;
                flow.last_error = None;
            }
            IntentOutcome::SetupChanged
        }
        SetupIntent::Home(lot) => {
            if !free_residential_lots(&session.state).contains(&lot) {
                let error = if session.state.district.lots.contains_key(&lot) {
                    SetupError::OccupiedHomeLot(lot)
                } else {
                    SetupError::UnknownHomeLot(lot)
                };
                return reject_setup(session, error);
            }
            if let Some(flow) = session.setup.as_mut() {
                flow.draft.home_lot = Some(lot);
                flow.last_error = None;
            }
            IntentOutcome::SetupChanged
        }
        SetupIntent::Career(career) => {
            if let Some(flow) = session.setup.as_mut() {
                flow.draft.career = Some(career);
                flow.last_error = None;
            }
            IntentOutcome::SetupChanged
        }
        SetupIntent::Start => {
            let Some(flow) = session.setup.as_ref() else {
                return IntentOutcome::SetupRejected(SetupRejection::NotInSetup);
            };
            let request = NewGameRequest {
                household: flow
                    .draft
                    .household
                    .map(HouseholdChoice::Existing)
                    .unwrap_or(HouseholdChoice::New),
                home_lot: if flow.draft.household.is_none() {
                    flow.draft.home_lot
                } else {
                    None
                },
                members: vec![SimDraft {
                    display_name: flow.draft.display_name.clone(),
                    traits: flow.draft.traits,
                    career: flow.draft.career,
                }],
                starting_money: STARTER_HOUSEHOLD_FUNDS,
                controlled: Some(0),
                background_households: 0,
            };
            match crate::setup::apply_new_game(session, request) {
                Ok(outcome) => IntentOutcome::SetupCompleted {
                    household: outcome.household,
                    controlled: outcome.controlled,
                },
                Err(error) => reject_setup(session, error),
            }
        }
        SetupIntent::Cancel => {
            let fresh = SetupFlow::new(session.state());
            session.setup = Some(fresh);
            IntentOutcome::SetupCancelled
        }
    }
}

fn reject_setup(session: &mut GameSession, error: SetupError) -> IntentOutcome {
    let rejection = setup_rejection(&error);
    if let Some(flow) = session.setup.as_mut() {
        flow.last_error = Some(error);
    }
    IntentOutcome::SetupRejected(rejection)
}

fn apply_name_edit(name: &mut String, edit: SetupNameEdit) {
    match edit {
        SetupNameEdit::Push(character) => {
            if !character.is_control() && name.chars().count() < MAX_DISPLAY_NAME_CHARS {
                name.push(character);
            }
        }
        SetupNameEdit::Backspace => {
            name.pop();
        }
        SetupNameEdit::Clear => name.clear(),
    }
}

fn adjust_trait(traits: Traits, kind: TraitKind, delta: i8) -> Traits {
    let value = traits.value(kind).saturating_add(delta);
    match kind {
        TraitKind::Empathy => Traits::new(
            value,
            traits.assertiveness,
            traits.sociability,
            traits.honesty,
            traits.temper,
        ),
        TraitKind::Assertiveness => Traits::new(
            traits.empathy,
            value,
            traits.sociability,
            traits.honesty,
            traits.temper,
        ),
        TraitKind::Sociability => Traits::new(
            traits.empathy,
            traits.assertiveness,
            value,
            traits.honesty,
            traits.temper,
        ),
        TraitKind::Honesty => Traits::new(
            traits.empathy,
            traits.assertiveness,
            traits.sociability,
            value,
            traits.temper,
        ),
        TraitKind::Temper => Traits::new(
            traits.empathy,
            traits.assertiveness,
            traits.sociability,
            traits.honesty,
            value,
        ),
    }
}

/// Maps an app-owned setup failure into presentation's display vocabulary.
pub(crate) fn setup_rejection(error: &SetupError) -> SetupRejection {
    match error {
        SetupError::NoMembers => SetupRejection::NoMembers,
        SetupError::TooManyMembers { max, .. } => SetupRejection::TooManyMembers { max: *max },
        SetupError::InvalidControlledMember(_) => SetupRejection::InvalidControlledMember,
        SetupError::EmptyDisplayName { .. } => SetupRejection::EmptyDisplayName,
        SetupError::DisplayNameTooLong { max, .. } => {
            SetupRejection::DisplayNameTooLong { max: *max }
        }
        SetupError::DisplayNameControlCharacter { .. } => {
            SetupRejection::DisplayNameControlCharacter
        }
        SetupError::HomeLotRequired => SetupRejection::HomeLotRequired,
        SetupError::HomeLotRequiresNewHousehold => SetupRejection::HomeLotRequiresNewHousehold,
        SetupError::UnknownHomeLot(lot) => SetupRejection::UnknownHomeLot(*lot),
        SetupError::UnsupportedHomeLot(lot) => SetupRejection::UnsupportedHomeLot(*lot),
        SetupError::OccupiedHomeLot(lot) => SetupRejection::OccupiedHomeLot(*lot),
        SetupError::LotCapacityExceeded { lot, .. } => SetupRejection::LotCapacityExceeded(*lot),
        SetupError::UnknownHousehold(household) => SetupRejection::UnknownHousehold(*household),
        SetupError::HouseholdWithoutHome(household) => {
            SetupRejection::HouseholdWithoutHome(*household)
        }
        SetupError::StartingMoneyRequiresNewHousehold => {
            SetupRejection::StartingMoneyRequiresNewHousehold
        }
        SetupError::IdExhausted => SetupRejection::IdExhausted,
        SetupError::CapacityExceeded => SetupRejection::CapacityExceeded,
        SetupError::StaleTopology => SetupRejection::StaleTopology,
        SetupError::FounderNotAdult(_) => SetupRejection::InvalidState,
        SetupError::Household(_) => SetupRejection::HouseholdState,
        SetupError::Lifecycle(_) => SetupRejection::LifecycleState,
        SetupError::Economy(_) => SetupRejection::EconomyState,
        SetupError::Work(_) => SetupRejection::WorkState,
        SetupError::Career(_) => SetupRejection::InvalidState,
        SetupError::Streaming(_) => SetupRejection::StreamingState,
        SetupError::Population(_) => SetupRejection::PopulationState,
        SetupError::InvalidState(_) => SetupRejection::InvalidState,
    }
}
