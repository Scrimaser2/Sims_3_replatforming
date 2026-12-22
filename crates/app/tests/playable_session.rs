//! TASK-119 playable-session integration evidence.
//!
//! Covers the shared GUI/headless constructor, equal-seed step splitting,
//! non-destructive fast-forward equivalence on a populated fixture, and the
//! negative matrix rows a/d/g/h.

use replatform_app::session::{
    build_alpha_session, GameSession, SemanticProjection, SessionExternalSystem, SessionState,
    MAX_TICKS_PER_ADVANCE,
};
use replatform_app::{build_alpha_neighborhood, AlphaNeighborhoodManifest};
use replatform_presentation::{TimeControl, UiIntent};
use replatform_simulation::{
    advance_action_queues, trace_tick, Action, ActionId, ActionKind, ActionStatus, MovementState,
    ScheduleId, Scheduler, SimId, SimulationPhase, Tick,
};

fn manifest() -> AlphaNeighborhoodManifest {
    AlphaNeighborhoodManifest::default()
}

fn projection(session: &GameSession) -> SemanticProjection {
    SemanticProjection::capture(session)
}

/// Alpha fixture with populated canonical state and a caller-provided
/// external system.
///
/// The fixture has a running action, a queued action, an in-flight movement,
/// scheduled activity/background/work entries and streaming residency. The
/// external system is explicit so equivalence tests can isolate the advance
/// path from the playable adapter.
fn populated_session(external: Box<SessionExternalSystem>) -> GameSession {
    let fixture = build_alpha_neighborhood(manifest()).expect("alpha fixture");
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Time, trace_tick)
        .with_phase_system(SimulationPhase::Actions, advance_action_queues);
    let mut state = SessionState {
        world: fixture.world,
        context: fixture.context,
        district: fixture.district,
        streaming: fixture.streaming,
    };
    let first = state.world.sims[0].id;
    let second = state.world.sims[1].id;
    state
        .world
        .objects
        .push(replatform_simulation::WorldObject {
            id: replatform_simulation::ObjectId(900),
            kind: replatform_world::WorldObjectKind::Fridge,
        });
    state
        .world
        .objects
        .push(replatform_simulation::WorldObject {
            id: replatform_simulation::ObjectId(901),
            kind: replatform_world::WorldObjectKind::Bed,
        });
    let mut running = Action::new(ActionId(900), ActionKind::Eat, 40);
    running.status = ActionStatus::Running;
    state.world.sims[0].actions.push_front(running);
    state.world.sims[0]
        .actions
        .push_back(Action::new(ActionId(901), ActionKind::Sleep, 7));
    state.world.movements.insert(
        second,
        MovementState {
            route: vec![replatform_world::CellId(1), replatform_world::CellId(2)],
            next_step: 0,
        },
    );
    let current = state.world.time.tick;
    state.context.due_activities.clear();
    state.context.background_events.clear();
    state.context.due_work.clear();
    state
        .context
        .due_activities
        .entry(Tick(current.0 + 5))
        .or_default()
        .insert(first);
    state
        .context
        .background_events
        .entry(Tick(current.0 + 7))
        .or_default()
        .insert(first);
    state
        .context
        .due_work
        .entry(Tick(current.0 + 9))
        .or_default()
        .insert(ScheduleId(1));
    let mut session = GameSession::new(state, scheduler, external);
    session.select_sim(first);
    session
}

fn no_external() -> Box<SessionExternalSystem> {
    Box::new(|_| {})
}

#[test]
fn gui_and_headless_share_one_session_constructor() {
    // `build_alpha_session` is the exact constructor used by the GUI binary
    // (`replatform`) and by `replatform-headless --playable-session`. Running
    // it headlessly proves the shared path is deterministic and usable
    // without a window.
    let mut first = build_alpha_session(manifest()).expect("session");
    let mut second = build_alpha_session(manifest()).expect("session");
    assert_eq!(projection(&first), projection(&second));
    first.advance_ticks(100).expect("advance");
    second.advance_ticks(100).expect("advance");
    assert_eq!(projection(&first), projection(&second));
    assert_eq!(first.frame().snapshot.tick, Tick(100));
}

#[test]
fn equal_seed_step_splitting_yields_equal_projection() {
    let mut one = populated_session(no_external());
    let mut two = populated_session(no_external());
    let mut four = populated_session(no_external());
    for _ in 0..100 {
        one.advance_ticks(1).expect("1-step");
    }
    for _ in 0..50 {
        two.advance_ticks(2).expect("2-step");
    }
    for _ in 0..25 {
        four.advance_ticks(4).expect("4-step");
    }
    assert_eq!(projection(&one), projection(&two));
    assert_eq!(projection(&one), projection(&four));
    assert_eq!(one.state().world.time.tick, Tick(100));
}

#[test]
fn fast_forward_equivalence_on_populated_fixture() {
    let horizon = 64;
    let mut fixed = populated_session(no_external());
    for _ in 0..horizon {
        fixed.advance_ticks(1).expect("fixed step");
    }

    let mut batched = populated_session(no_external());
    for _ in 0..horizon / 4 {
        batched.advance_ticks(4).expect("batched");
    }

    let mut next_event = populated_session(no_external());
    let mut total = 0;
    for _ in 0..8 {
        total += next_event
            .advance_to_next_event(MAX_TICKS_PER_ADVANCE)
            .expect("next event")
            .advance
            .ticks_advanced;
    }
    let mut fixed_equivalent = populated_session(no_external());
    fixed_equivalent
        .advance_ticks(total)
        .expect("equivalent run");

    assert_eq!(fixed.state().world.time.tick, Tick(horizon));
    assert_eq!(projection(&fixed), projection(&batched));
    assert_eq!(projection(&next_event), projection(&fixed_equivalent));
    // District is part of the session state and must not drift either.
    assert_eq!(fixed.state().district, batched.state().district);
    assert_eq!(fixed.state().district, next_event.state().district);
}

#[test]
fn negative_a_rejected_intents_leave_state_equal() {
    let mut session = build_alpha_session(manifest()).expect("session");
    let before = projection(&session);
    assert!(matches!(
        session.apply_intent(UiIntent::Queue(ActionKind::Eat)),
        replatform_presentation::IntentOutcome::QueueRejected(_)
    ));
    assert!(matches!(
        session.apply_intent(UiIntent::CancelFrontQueued),
        replatform_presentation::IntentOutcome::CancelRejected(_)
    ));
    assert!(matches!(
        session.apply_intent(UiIntent::SetSpeed(3)),
        replatform_presentation::IntentOutcome::TimeControlRejected(_)
    ));
    assert_eq!(
        session.set_time_control(TimeControl::FastForward { ticks_per_step: 0 }),
        Err(
            replatform_presentation::TimeControlError::FastForwardOutOfBounds {
                requested: 0,
                max: 1_000
            }
        )
    );
    assert_eq!(projection(&session), before);
}

#[test]
fn negative_d_interrupted_movement_is_cleaned_up() {
    // The playable adapter advances reserved movement; an unreservable route
    // is interrupted through the canonical navigation path, which releases
    // reservations and removes the movement.
    let mut session = build_alpha_session(manifest()).expect("session");
    let second = session.state().world.sims[1].id;
    session.state_mut().world.movements.insert(
        second,
        MovementState {
            route: vec![replatform_world::CellId(1), replatform_world::CellId(2)],
            next_step: 0,
        },
    );
    assert!(!session.state().world.movements.is_empty());
    session.advance_ticks(1).expect("advance");
    assert!(session.state().world.movements.is_empty());
    assert!(session.transients().reservations.reservations().is_empty());
}

#[test]
fn negative_g_frame_and_rejected_intents_do_not_mutate_canonical_state() {
    let mut session = populated_session(no_external());
    let before = projection(&session);
    for _ in 0..5 {
        let frame = session.frame();
        assert_eq!(frame.controlled_sim, session.controlled_sim());
    }
    session.apply_intent(UiIntent::Select(SimId(u64::MAX)));
    session.apply_intent(UiIntent::Queue(ActionKind::UseObject));
    assert_eq!(projection(&session), before);
}

#[test]
fn negative_h_four_x_splitting_does_not_drop_ticks() {
    let mut session = populated_session(no_external());
    let mut advanced = 0;
    for _ in 0..40 {
        advanced += session.advance_ticks(4).expect("4-step").ticks_advanced;
    }
    assert_eq!(advanced, 160);
    assert_eq!(session.state().world.time.tick, Tick(160));
}
