use super::*;
use crate::alpha_neighborhood::AlphaNeighborhoodManifest;
use replatform_presentation::{
    AdvanceError, IntentOutcome, NextEventReason, PlayerCancelRejection, PlayerQueueOutcome,
    PlayerQueueRejection, TimeControl, TimeControlError, UiIntent,
};
use replatform_simulation::{
    Action, ActionId, ActionKind, ActionStatus, CellId, MovementState, SimId, Tick,
};

fn session() -> GameSession {
    build_alpha_session(AlphaNeighborhoodManifest::default()).expect("alpha session")
}

/// Session over the alpha fixture with a caller-provided external system, so
/// tests can isolate `advance_ticks` semantics from the playable adapter.
fn session_with_external(external: Box<SessionExternalSystem>) -> GameSession {
    let fixture =
        crate::alpha_neighborhood::build_alpha_neighborhood(AlphaNeighborhoodManifest::default())
            .expect("alpha fixture");
    let scheduler = replatform_simulation::Scheduler::default()
        .with_phase_system(
            replatform_simulation::SimulationPhase::Time,
            replatform_simulation::trace_tick,
        )
        .with_phase_system(
            replatform_simulation::SimulationPhase::Actions,
            replatform_simulation::advance_action_queues,
        );
    let mut session = GameSession::new(
        SessionState {
            world: fixture.world,
            context: fixture.context,
            district: fixture.district,
            streaming: fixture.streaming,
        },
        scheduler,
        external,
    );
    let first = session.state().world.sims[0].id;
    session.select_sim(first);
    session
}

/// Removes pre-existing scheduled work so next-event tests control the fixture.
fn clear_due_queues(session: &mut GameSession) {
    let context = &mut session.state_mut().context;
    context.due_activities.clear();
    context.background_events.clear();
    context.due_work.clear();
}

#[test]
fn game_session_is_send_and_sync_for_bevy_resources() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<GameSession>();
}

#[test]
fn fast_forward_validation_is_typed_and_preserves_control() {
    let mut session = session();
    assert_eq!(session.time_control(), TimeControl::X1);
    assert_eq!(
        session.set_time_control(TimeControl::FastForward { ticks_per_step: 0 }),
        Err(TimeControlError::FastForwardOutOfBounds {
            requested: 0,
            max: 1_000
        })
    );
    assert_eq!(
        session.set_time_control(TimeControl::FastForward {
            ticks_per_step: 1_001
        }),
        Err(TimeControlError::FastForwardOutOfBounds {
            requested: 1_001,
            max: 1_000
        })
    );
    assert_eq!(session.time_control(), TimeControl::X1);
    assert_eq!(
        session.set_time_control(TimeControl::FastForward {
            ticks_per_step: 1_000
        }),
        Ok(TimeControl::FastForward {
            ticks_per_step: 1_000
        })
    );
    assert_eq!(
        session.time_control(),
        TimeControl::FastForward {
            ticks_per_step: 1_000
        }
    );
}

#[test]
fn pause_toggle_restores_previous_speed_and_remembers_speed_set_while_paused() {
    let mut session = session();
    session.set_time_control(TimeControl::X4).expect("4x");
    assert_eq!(
        session.apply_intent(UiIntent::TogglePause),
        IntentOutcome::TimeControlChanged(TimeControl::Paused)
    );
    assert_eq!(
        session.apply_intent(UiIntent::TogglePause),
        IntentOutcome::TimeControlChanged(TimeControl::X4)
    );

    session.apply_intent(UiIntent::TogglePause);
    assert_eq!(session.time_control(), TimeControl::Paused);
    assert_eq!(
        session.apply_intent(UiIntent::SetSpeed(2)),
        IntentOutcome::TimeControlChanged(TimeControl::Paused)
    );
    assert_eq!(session.time_control(), TimeControl::Paused);
    session.apply_intent(UiIntent::TogglePause);
    assert_eq!(session.time_control(), TimeControl::X2);

    assert_eq!(
        session.apply_intent(UiIntent::SetSpeed(3)),
        IntentOutcome::TimeControlRejected(TimeControlError::UnsupportedSpeed(3))
    );
    assert_eq!(session.time_control(), TimeControl::X2);
}

#[test]
fn advance_ticks_is_bounded_and_zero_is_a_noop() {
    let mut session = session();
    let before = SemanticProjection::capture(&session);
    let outcome = session.advance_ticks(0).expect("zero advance");
    assert_eq!(outcome.ticks_advanced, 0);
    assert_eq!(outcome.final_tick, before.tick);
    assert_eq!(SemanticProjection::capture(&session), before);

    assert_eq!(
        session.advance_ticks(MAX_TICKS_PER_ADVANCE + 1),
        Err(AdvanceError::TicksOutOfBounds {
            requested: 1_001,
            max: 1_000
        })
    );
    assert_eq!(session.state().world.time.tick, before.tick);
}

#[test]
fn advance_ticks_keeps_in_flight_action_and_movement() {
    let mut session = session_with_external(Box::new(|_| {}));
    let sim_id = session.state().world.sims[0].id;
    {
        let world = &mut session.state_mut().world;
        let mut action = Action::new(ActionId(1), ActionKind::Sleep, 100);
        action.status = ActionStatus::Running;
        let sim = world
            .sims
            .iter_mut()
            .find(|sim| sim.id == sim_id)
            .expect("sim");
        sim.actions.push_front(action);
        world.movements.insert(
            sim_id,
            MovementState {
                route: vec![CellId(1), CellId(2)],
                next_step: 0,
            },
        );
    }
    session.advance_ticks(3).expect("bounded advance");
    let sim = session
        .state()
        .world
        .sims
        .iter()
        .find(|sim| sim.id == sim_id)
        .expect("sim");
    let action = sim.actions.front().expect("action kept");
    assert_eq!(action.status, ActionStatus::Running);
    assert_eq!(action.remaining_ticks, 97);
    assert!(session.state().world.movements.contains_key(&sim_id));
}

#[test]
fn rejected_intents_leave_canonical_state_equal() {
    let mut session = session();
    let before = SemanticProjection::capture(&session);
    assert!(matches!(
        session.apply_intent(UiIntent::Queue(ActionKind::Eat)),
        IntentOutcome::QueueRejected(PlayerQueueRejection::MissingFoodObject)
    ));
    assert!(matches!(
        session.apply_intent(UiIntent::CancelFrontQueued),
        IntentOutcome::CancelRejected(PlayerCancelRejection::NoQueuedAction)
    ));
    assert!(matches!(
        session.apply_intent(UiIntent::SetSpeed(9)),
        IntentOutcome::TimeControlRejected(TimeControlError::UnsupportedSpeed(9))
    ));
    assert_eq!(SemanticProjection::capture(&session), before);
}

#[test]
fn stale_selection_clears_scope_without_mutating_world() {
    let mut session = session();
    let before = session.state().world.clone();
    assert_eq!(
        session.apply_intent(UiIntent::Select(SimId(u64::MAX))),
        IntentOutcome::SelectionChanged(None)
    );
    assert_eq!(session.controlled_sim(), None);
    assert_eq!(session.controlled_household(), None);
    assert_eq!(session.state().world, before);
}

#[test]
fn player_queue_front_priority_revalidation_and_cancel() {
    let mut world = session().state().world.clone();
    // No fridge yet: Eat must be rejected without mutation.
    world.objects.clear();
    let before = world.sims[0].actions.len();
    assert_eq!(
        queue_action(&mut world, SimId(1), ActionKind::Eat),
        Err(PlayerQueueRejection::MissingFoodObject)
    );
    assert_eq!(world.sims[0].actions.len(), before);

    world.objects.push(replatform_simulation::WorldObject {
        id: replatform_simulation::ObjectId(9),
        kind: replatform_world::WorldObjectKind::Fridge,
    });
    // Existing queued autonomy action: player action jumps to front.
    world.sims[0]
        .actions
        .push_back(Action::new(ActionId(50), ActionKind::Sleep, 10));
    let outcome = queue_action(&mut world, SimId(1), ActionKind::Eat).expect("queued");
    assert!(matches!(outcome, PlayerQueueOutcome::QueuedFront(_)));
    assert_eq!(world.sims[0].actions.front().unwrap().kind, ActionKind::Eat);

    // Cancel removes the front queued player action.
    let cancelled = cancel_front_queued(&mut world, SimId(1)).expect("cancelled");
    assert_eq!(world.sims[0].actions.front().unwrap().id.0, 50);
    assert!(cancelled != 50);

    // Running front: player action appends behind it.
    world.sims[0].actions.front_mut().unwrap().status = ActionStatus::Running;
    let outcome = queue_action(&mut world, SimId(1), ActionKind::Eat).expect("queued");
    assert!(matches!(
        outcome,
        PlayerQueueOutcome::QueuedBehindRunning(_)
    ));
    // Cancel skips the running front and removes the queued one behind it.
    let cancelled = cancel_front_queued(&mut world, SimId(1)).expect("cancelled");
    assert_eq!(world.sims[0].actions.len(), 1);
    assert!(cancelled != 50);
    // No queued actions left.
    assert_eq!(
        cancel_front_queued(&mut world, SimId(1)),
        Err(PlayerCancelRejection::NoQueuedAction)
    );
    // Unknown Sim is typed in both commands.
    assert_eq!(
        queue_action(&mut world, SimId(999), ActionKind::Eat),
        Err(PlayerQueueRejection::MissingSim)
    );
    assert_eq!(
        cancel_front_queued(&mut world, SimId(999)),
        Err(PlayerCancelRejection::MissingSim)
    );

    // Sleep without a Bed is rejected; unsupported kinds are rejected
    // before allocation (next_action_id untouched in both cases).
    let next_before = world.sims[0].next_action_id;
    assert_eq!(
        queue_action(&mut world, SimId(1), ActionKind::Sleep),
        Err(PlayerQueueRejection::MissingBedObject)
    );
    assert_eq!(
        queue_action(&mut world, SimId(1), ActionKind::UseObject),
        Err(PlayerQueueRejection::UnsupportedKind)
    );
    assert_eq!(world.sims[0].next_action_id, next_before);

    // Full queue: canonical cap rejects without allocation.
    let sim = &mut world.sims[0];
    while sim.actions.len() < replatform_simulation::MAX_SIM_ACTION_QUEUE_LENGTH {
        sim.actions.push_back(Action::new(
            ActionId(10_000 + sim.actions.len() as u64),
            ActionKind::Sleep,
            5,
        ));
    }
    let next_before = world.sims[0].next_action_id;
    assert_eq!(
        queue_action(&mut world, SimId(1), ActionKind::Eat),
        Err(PlayerQueueRejection::QueueFull)
    );
    assert_eq!(world.sims[0].next_action_id, next_before);
}

#[test]
fn queue_intent_mutates_only_through_the_session() {
    let mut session = session();
    let sim_id = session.state().world.sims[0].id;
    session
        .state_mut()
        .world
        .objects
        .push(replatform_simulation::WorldObject {
            id: replatform_simulation::ObjectId(1),
            kind: replatform_world::WorldObjectKind::Fridge,
        });
    let outcome = session.apply_intent(UiIntent::Queue(ActionKind::Eat));
    assert!(matches!(
        outcome,
        IntentOutcome::QueueApplied(PlayerQueueOutcome::QueuedFront(_))
    ));
    let sim = session
        .state()
        .world
        .sims
        .iter()
        .find(|sim| sim.id == sim_id)
        .expect("sim");
    assert_eq!(sim.actions.len(), 1);
    assert_eq!(sim.actions[0].kind, ActionKind::Eat);

    assert!(matches!(
        session.apply_intent(UiIntent::CancelFrontQueued),
        IntentOutcome::CancelApplied(_)
    ));
    let sim = session
        .state()
        .world
        .sims
        .iter()
        .find(|sim| sim.id == sim_id)
        .expect("sim");
    assert!(sim.actions.is_empty());
}

#[test]
fn advance_to_next_event_stops_at_due_activity() {
    let mut session = session();
    clear_due_queues(&mut session);
    let now = session.state().world.time.tick;
    let due = Tick(now.0 + 3);
    session
        .state_mut()
        .context
        .due_activities
        .entry(due)
        .or_default()
        .insert(SimId(1));
    let outcome = session.advance_to_next_event(100).expect("next event");
    assert_eq!(outcome.reason, NextEventReason::ActivityDue { tick: due });
    assert_eq!(outcome.advance.ticks_advanced, 3);
    assert_eq!(session.state().world.time.tick, due);
}

#[test]
fn advance_to_next_event_stops_at_action_completion() {
    let mut session = session();
    clear_due_queues(&mut session);
    let sim_id = session.state().world.sims[0].id;
    let mut action = Action::new(ActionId(1), ActionKind::Sleep, 2);
    action.status = ActionStatus::Running;
    session.state_mut().world.sims[0].actions.push_front(action);
    let outcome = session.advance_to_next_event(100).expect("next event");
    assert_eq!(
        outcome.reason,
        NextEventReason::ActionCompletion { sim: sim_id }
    );
    assert_eq!(outcome.advance.ticks_advanced, 2);
}

#[test]
fn advance_to_next_event_prefers_earlier_source() {
    let mut session = session();
    clear_due_queues(&mut session);
    let now = session.state().world.time.tick;
    session
        .state_mut()
        .context
        .due_activities
        .entry(Tick(now.0 + 5))
        .or_default()
        .insert(SimId(1));
    session
        .state_mut()
        .context
        .background_events
        .entry(Tick(now.0 + 2))
        .or_default()
        .insert(SimId(1));
    let outcome = session.advance_to_next_event(100).expect("next event");
    assert_eq!(
        outcome.reason,
        NextEventReason::BackgroundEvent {
            tick: Tick(now.0 + 2)
        }
    );
    assert_eq!(outcome.advance.ticks_advanced, 2);
}

#[test]
fn advance_to_next_event_reports_budget_when_no_event_or_beyond_budget() {
    let mut session = session();
    clear_due_queues(&mut session);
    let outcome = session.advance_to_next_event(7).expect("budget");
    assert_eq!(outcome.reason, NextEventReason::BudgetReached);
    assert_eq!(outcome.advance.ticks_advanced, 7);

    let now = session.state().world.time.tick;
    session
        .state_mut()
        .context
        .due_activities
        .entry(Tick(now.0 + 10))
        .or_default()
        .insert(SimId(1));
    let outcome = session.advance_to_next_event(4).expect("budget");
    assert_eq!(outcome.reason, NextEventReason::BudgetReached);
    assert_eq!(outcome.advance.ticks_advanced, 4);
}

#[test]
fn frame_projection_is_read_only_and_changes_only_with_the_session() {
    let mut session = session();
    let before = SemanticProjection::capture(&session);
    for _ in 0..3 {
        let frame = session.frame();
        assert_eq!(frame.controlled_sim, session.controlled_sim());
    }
    assert_eq!(SemanticProjection::capture(&session), before);
    session.advance_ticks(1).expect("advance");
    assert_ne!(SemanticProjection::capture(&session), before);
}

#[test]
fn controlled_household_is_derived_from_sim_and_mismatch_is_typed() {
    let mut session = session();
    let household = session.controlled_household().expect("household");
    assert_eq!(session.control_household(household), Ok(()));
    assert_eq!(
        session.control_household(replatform_simulation::HouseholdId(u64::MAX)),
        Err(SessionError::HouseholdMismatch {
            sim: session.controlled_sim().expect("sim"),
            expected: household,
            actual: replatform_simulation::HouseholdId(u64::MAX),
        })
    );
}
