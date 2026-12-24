//! TASK-121 new-game setup integration evidence.
//!
//! Covers canonical creation through the session, save/restore continuation,
//! corrupt-save typing and no-mutation on rejected setup.

use replatform_app::session::{GameSession, SemanticProjection};
use replatform_app::setup::{build_new_game_session, StarterNeighborhoodManifest};
use replatform_persistence::{decode, encode, restore, snapshot, SaveError};
use replatform_presentation::{
    IntentOutcome, SetupIntent, SetupNameEdit, SetupRejection, UiIntent,
};
use replatform_simulation::TraitKind;

fn create_session() -> GameSession {
    let mut session =
        build_new_game_session(StarterNeighborhoodManifest::default()).expect("new game");
    for intent in [
        SetupIntent::Name(SetupNameEdit::Push('A')),
        SetupIntent::Name(SetupNameEdit::Push('d')),
        SetupIntent::Name(SetupNameEdit::Push('a')),
        SetupIntent::Trait {
            kind: TraitKind::Sociability,
            delta: 30,
        },
    ] {
        session.apply_intent(UiIntent::Setup(intent));
    }
    assert!(matches!(
        session.apply_intent(UiIntent::Setup(SetupIntent::Start)),
        IntentOutcome::SetupCompleted { .. }
    ));
    session
}

#[test]
fn created_world_survives_save_restore_and_continues_equally() {
    let mut session = create_session();
    let state = session.state();
    let bytes = encode(snapshot(
        &state.world,
        &state.context,
        Some(state.district.clone()),
        Some(state.streaming.clone()),
    ))
    .expect("encode");
    let restored = restore(decode(&bytes).expect("decode")).expect("restore");
    assert_eq!(restored.world, state.world);
    assert_eq!(restored.context.snapshot(), state.context.snapshot());
    assert_eq!(restored.district, Some(state.district.clone()));

    // Controlled Sim/household are session metadata, not save payload yet
    // (TASK-143): the continuation reselects the same identity explicitly.
    let controlled = session.controlled_sim().expect("controlled Sim");
    let household = session
        .controlled_household()
        .expect("controlled household");
    // Rebuild a full session with the same daily/autonomy systems as the
    // original and install the restored canonical state. A bare
    // GameSession::new scheduler lacks the daily step that now advances
    // work/expenses, which would diverge from the uninterrupted run (TASK-126).
    let mut restored_session = create_session();
    {
        let target = restored_session.state_mut();
        target.world = restored.world;
        target.context = restored.context;
        target.district = restored.district.expect("district");
        target.streaming = restored.streaming.expect("streaming");
    }
    restored_session.select_sim(controlled);
    assert_eq!(restored_session.controlled_sim(), Some(controlled));
    assert_eq!(restored_session.controlled_household(), Some(household));

    for _ in 0..64 {
        session.advance_ticks(1).expect("advance");
        restored_session.advance_ticks(1).expect("restored advance");
    }
    assert_eq!(
        SemanticProjection::capture(&session),
        SemanticProjection::capture(&restored_session)
    );
}

#[test]
fn corrupt_saves_are_typed() {
    let session = create_session();
    let state = session.state();
    let bytes = encode(snapshot(
        &state.world,
        &state.context,
        Some(state.district.clone()),
        Some(state.streaming.clone()),
    ))
    .expect("encode");

    assert!(matches!(
        decode(&bytes[..bytes.len() / 2]),
        Err(SaveError::InvalidEncoding(_))
    ));
}

#[test]
fn rejected_setup_and_frame_reads_do_not_mutate_the_session() {
    let mut session =
        build_new_game_session(StarterNeighborhoodManifest::default()).expect("new game");
    let before = SemanticProjection::capture(&session);
    let version = session.frame_version();

    assert_eq!(
        session.apply_intent(UiIntent::Setup(SetupIntent::Start)),
        IntentOutcome::SetupRejected(SetupRejection::EmptyDisplayName)
    );
    assert_eq!(SemanticProjection::capture(&session), before);
    assert_eq!(session.frame_version(), version);

    session
        .state_mut()
        .context
        .population
        .policy
        .max_active_sims = Some(0);
    session.apply_intent(UiIntent::Setup(SetupIntent::Name(SetupNameEdit::Push('A'))));
    assert_eq!(
        session.apply_intent(UiIntent::Setup(SetupIntent::Start)),
        IntentOutcome::SetupRejected(SetupRejection::CapacityExceeded)
    );
    assert_eq!(session.state().world.sims.len(), 0);
    assert_eq!(session.state().context.identities.len(), 0);

    for _ in 0..3 {
        let frame = session.frame();
        assert!(frame.setup.is_some());
    }
    assert_eq!(session.state().world.sims.len(), 0);
}
