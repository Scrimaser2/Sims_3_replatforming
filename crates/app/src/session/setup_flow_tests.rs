use super::*;
use crate::setup::{build_new_game_session, StarterNeighborhoodManifest};
use replatform_presentation::{
    IntentOutcome, SetupIntent, SetupNameEdit, SetupRejection, TimeControl, UiIntent,
};
use replatform_simulation::{HouseholdId, LotId, SimId, TraitKind, MAX_DISPLAY_NAME_CHARS};

fn setup_session() -> GameSession {
    build_new_game_session(StarterNeighborhoodManifest::default()).expect("new game session")
}

#[test]
fn setup_starts_paused_with_a_draft_over_an_empty_world() {
    let session = setup_session();
    assert_eq!(session.time_control(), TimeControl::Paused);
    assert!(session.state().world.sims.is_empty());
    let setup = session.frame().setup.expect("setup projection");
    assert!(setup.free_lots.len() >= 2);
    assert_eq!(setup.home_lot, setup.free_lots.first().copied());
    assert!(setup.existing_households.is_empty());
    assert_eq!(setup.display_name, "");
}

#[test]
fn edits_change_only_the_draft() {
    let mut session = setup_session();
    let before = SemanticProjection::capture(&session);
    let version = session.frame_version();

    assert_eq!(
        session.apply_intent(UiIntent::Setup(SetupIntent::Name(SetupNameEdit::Push('A')))),
        IntentOutcome::SetupChanged
    );
    assert_eq!(
        session.apply_intent(UiIntent::Setup(SetupIntent::Name(SetupNameEdit::Push('b')))),
        IntentOutcome::SetupChanged
    );
    assert_eq!(
        session.apply_intent(UiIntent::Setup(SetupIntent::Trait {
            kind: TraitKind::Empathy,
            delta: 25,
        })),
        IntentOutcome::SetupChanged
    );
    let second_lot = session.frame().setup.unwrap().free_lots[1];
    assert_eq!(
        session.apply_intent(UiIntent::Setup(SetupIntent::Home(second_lot))),
        IntentOutcome::SetupChanged
    );

    assert_eq!(SemanticProjection::capture(&session), before);
    assert_eq!(session.frame_version(), version);
    let setup = session.frame().setup.unwrap();
    assert_eq!(setup.display_name, "Ab");
    assert_eq!(setup.traits.empathy, 25);
    assert_eq!(setup.home_lot, Some(second_lot));
}

#[test]
fn name_edits_are_bounded() {
    let mut session = setup_session();
    for _ in 0..MAX_DISPLAY_NAME_CHARS + 5 {
        session.apply_intent(UiIntent::Setup(SetupIntent::Name(SetupNameEdit::Push('x'))));
    }
    assert_eq!(
        session.frame().setup.unwrap().display_name.chars().count(),
        MAX_DISPLAY_NAME_CHARS
    );
    session.apply_intent(UiIntent::Setup(SetupIntent::Name(SetupNameEdit::Backspace)));
    assert_eq!(
        session.frame().setup.unwrap().display_name.chars().count(),
        MAX_DISPLAY_NAME_CHARS - 1
    );
    session.apply_intent(UiIntent::Setup(SetupIntent::Name(SetupNameEdit::Clear)));
    assert_eq!(session.frame().setup.unwrap().display_name, "");
}

#[test]
fn invalid_selection_is_rejected_without_changing_the_draft() {
    let mut session = setup_session();
    let home = session.frame().setup.unwrap().home_lot;
    assert_eq!(
        session.apply_intent(UiIntent::Setup(SetupIntent::Home(LotId(99)))),
        IntentOutcome::SetupRejected(SetupRejection::UnknownHomeLot(LotId(99)))
    );
    assert_eq!(
        session.apply_intent(UiIntent::Setup(SetupIntent::Household(Some(HouseholdId(
            99
        ))))),
        IntentOutcome::SetupRejected(SetupRejection::UnknownHousehold(HouseholdId(99)))
    );
    assert_eq!(session.frame().setup.unwrap().home_lot, home);
}

#[test]
fn start_commits_a_validated_game_and_selects_its_household() {
    let mut session = setup_session();
    session.apply_intent(UiIntent::Setup(SetupIntent::Name(SetupNameEdit::Push('A'))));
    let outcome = session.apply_intent(UiIntent::Setup(SetupIntent::Start));

    assert_eq!(
        outcome,
        IntentOutcome::SetupCompleted {
            household: HouseholdId(1),
            controlled: SimId(1),
        }
    );
    assert!(session.frame().setup.is_none());
    assert_eq!(session.time_control(), TimeControl::X1);
    assert_eq!(session.state().world.sims.len(), 1);
    assert_eq!(session.controlled_sim(), Some(SimId(1)));
    assert_eq!(session.controlled_household(), Some(HouseholdId(1)));
    assert_eq!(
        session.state().context.identities[&SimId(1)].display_name,
        "A"
    );
}

#[test]
fn rejected_start_keeps_world_draft_and_frame_version() {
    let mut session = setup_session();
    let before = SemanticProjection::capture(&session);
    let version = session.frame_version();

    assert_eq!(
        session.apply_intent(UiIntent::Setup(SetupIntent::Start)),
        IntentOutcome::SetupRejected(SetupRejection::EmptyDisplayName)
    );
    assert_eq!(SemanticProjection::capture(&session), before);
    assert_eq!(session.frame_version(), version);
    let setup = session.frame().setup.expect("setup stays open");
    assert_eq!(setup.last_rejection, Some(SetupRejection::EmptyDisplayName));
}

#[test]
fn cancel_resets_the_draft_without_mutating_the_world() {
    let mut session = setup_session();
    let before = SemanticProjection::capture(&session);
    session.apply_intent(UiIntent::Setup(SetupIntent::Name(SetupNameEdit::Push('A'))));
    assert_eq!(
        session.apply_intent(UiIntent::Setup(SetupIntent::Cancel)),
        IntentOutcome::SetupCancelled
    );
    assert_eq!(SemanticProjection::capture(&session), before);
    let setup = session.frame().setup.expect("setup stays open");
    assert_eq!(setup.display_name, "");
    assert_eq!(setup.last_rejection, None);
}

#[test]
fn setup_intents_after_completion_are_rejected() {
    let mut session = setup_session();
    session.apply_intent(UiIntent::Setup(SetupIntent::Name(SetupNameEdit::Push('A'))));
    session.apply_intent(UiIntent::Setup(SetupIntent::Start));
    assert_eq!(
        session.apply_intent(UiIntent::Setup(SetupIntent::Start)),
        IntentOutcome::SetupRejected(SetupRejection::NotInSetup)
    );
}
