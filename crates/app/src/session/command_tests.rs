//! Command-boundary regressions (TASK-120).
//!
//! Each intent is either applied with an observable delta or rejected with a
//! typed outcome while canonical state and the frame version stay equal.

use super::command::{apply_command, command_from_intent};
use super::*;
use replatform_presentation::{
    HouseholdControlRejection, IntentOutcome, PanelKind, SaveLoadRejection, TimeControl,
    TimeControlError, UiIntent,
};
use replatform_simulation::{ActionKind, SimId};
use replatform_world::{ObjectId, WorldObject, WorldObjectKind};

fn session() -> GameSession {
    build_alpha_session(crate::alpha_neighborhood::AlphaNeighborhoodManifest::default())
        .expect("alpha session")
}

fn controlled(session: &GameSession) -> SimId {
    session.controlled_sim().expect("controlled sim")
}

fn assert_rejected_without_mutation(
    session: &mut GameSession,
    command: PlayerCommand,
    expected: IntentOutcome,
) {
    let before = SemanticProjection::capture(session);
    let version = session.frame_version();
    assert_eq!(apply_command(session, command), expected);
    assert_eq!(SemanticProjection::capture(session), before);
    assert_eq!(session.frame_version(), version);
}

#[test]
fn intent_mapping_resolves_explicit_targets() {
    let session = session();
    let sim = controlled(&session);
    assert_eq!(
        command_from_intent(&session, UiIntent::Queue(ActionKind::Eat)),
        Ok(PlayerCommand::QueueAction {
            sim,
            kind: ActionKind::Eat
        })
    );
    assert_eq!(
        command_from_intent(&session, UiIntent::CancelFrontQueued),
        Ok(PlayerCommand::CancelFrontQueued { sim })
    );
    assert_eq!(
        command_from_intent(&session, UiIntent::Save),
        Ok(PlayerCommand::Save)
    );
    assert_eq!(
        command_from_intent(&session, UiIntent::OpenPanel(PanelKind::Needs)),
        Err(IntentOutcome::PresentationOnly)
    );
}

#[test]
fn rejected_commands_leave_state_and_frame_version_equal() {
    let mut session = session();
    session.state_mut().world.objects.push(WorldObject {
        id: ObjectId(99),
        kind: WorldObjectKind::Fridge,
    });
    assert_rejected_without_mutation(
        &mut session,
        PlayerCommand::QueueAction {
            sim: SimId(999),
            kind: ActionKind::Eat,
        },
        IntentOutcome::QueueRejected(replatform_presentation::PlayerQueueRejection::MissingSim),
    );
    assert_rejected_without_mutation(
        &mut session,
        PlayerCommand::SetFastForward(0),
        IntentOutcome::TimeControlRejected(TimeControlError::FastForwardOutOfBounds {
            requested: 0,
            max: 1_000,
        }),
    );
    assert_eq!(session.time_control(), TimeControl::X1);
    assert_rejected_without_mutation(
        &mut session,
        PlayerCommand::Save,
        IntentOutcome::SaveRejected(SaveLoadRejection::NotYetAvailable),
    );
    assert_rejected_without_mutation(
        &mut session,
        PlayerCommand::Load,
        IntentOutcome::LoadRejected(SaveLoadRejection::NotYetAvailable),
    );
}

#[test]
fn household_switch_is_strict_for_the_controlled_sim() {
    let mut session = session();
    let sim = controlled(&session);
    let expected = session
        .state()
        .world
        .sims
        .iter()
        .find(|candidate| candidate.id == sim)
        .map(|candidate| candidate.household)
        .expect("controlled sim exists");
    let other = session
        .state()
        .world
        .households
        .iter()
        .find(|household| household.id != expected)
        .map(|household| household.id)
        .expect("alpha fixture has several households");
    assert_rejected_without_mutation(
        &mut session,
        PlayerCommand::ControlHousehold(other),
        IntentOutcome::HouseholdRejected(HouseholdControlRejection::HouseholdMismatch {
            sim,
            expected,
            actual: other,
        }),
    );
    assert_eq!(
        apply_command(&mut session, PlayerCommand::ControlHousehold(expected)),
        IntentOutcome::HouseholdChanged(Some(expected))
    );
}

#[test]
fn unknown_household_without_controlled_sim_is_typed() {
    let mut session = session();
    session.select_sim(SimId(999));
    assert_eq!(session.controlled_sim(), None);
    assert_eq!(session.controlled_household(), None);
    assert_rejected_without_mutation(
        &mut session,
        PlayerCommand::ControlHousehold(HouseholdId(999)),
        IntentOutcome::HouseholdRejected(HouseholdControlRejection::UnknownHousehold(HouseholdId(
            999,
        ))),
    );
}

#[test]
fn accepted_commands_change_only_session_metadata() {
    let mut session = session();
    assert_eq!(
        apply_command(&mut session, PlayerCommand::SetFastForward(100)),
        IntentOutcome::TimeControlChanged(TimeControl::FastForward {
            ticks_per_step: 100
        })
    );
    assert_eq!(
        session.time_control(),
        TimeControl::FastForward {
            ticks_per_step: 100
        }
    );
    let household = session
        .controlled_household()
        .expect("controlled household");
    assert_eq!(
        apply_command(&mut session, PlayerCommand::ControlHousehold(household)),
        IntentOutcome::HouseholdChanged(Some(household))
    );
}

#[test]
fn presentation_only_intent_is_a_typed_noop() {
    let mut session = session();
    let before = SemanticProjection::capture(&session);
    let version = session.frame_version();
    assert_eq!(
        session.apply_intent(UiIntent::OpenPanel(PanelKind::Needs)),
        IntentOutcome::PresentationOnly
    );
    assert_eq!(SemanticProjection::capture(&session), before);
    assert_eq!(session.frame_version(), version);
}

#[test]
fn frame_exposes_overview_notifications_and_controlled_household() {
    let session = session();
    let frame = session.frame();
    assert_eq!(frame.controlled_household, session.controlled_household());
    assert_eq!(
        frame.overview.households.len(),
        session.state().world.households.len()
    );
    assert_eq!(
        frame.overview.lots.len(),
        session.state().district.lots.len()
    );
    assert!(frame.notifications.len() <= replatform_presentation::MAX_NOTIFICATIONS);
    assert_eq!(frame.sims.len(), session.state().world.sims.len());
}
