//! Player-intent application inside the session.
//!
//! `UiIntent` is mapped to an app-owned [`PlayerCommand`] before anything is
//! mutated; rejected intents never touch canonical state. The action queue
//! stays in `Sim.actions`; the session stores no copy.

use replatform_presentation::{
    IntentOutcome, PlayerCancelRejection, PlayerQueueOutcome, PlayerQueueRejection, TimeControl,
    TimeControlError, UiIntent,
};
use replatform_simulation::{Action, ActionId, ActionKind, ActionStatus, SimId, WorldState};

use super::{
    command::{apply_command, command_from_intent},
    time, GameSession,
};

pub(crate) fn apply_intent(session: &mut GameSession, intent: UiIntent) -> IntentOutcome {
    match command_from_intent(session, intent) {
        Ok(command) => apply_command(session, command),
        Err(outcome) => outcome,
    }
}

/// Applies a validated control directly; used by the pause toggle where the
/// remembered speed is already valid.
pub(crate) fn set_time_control(
    session: &mut GameSession,
    control: TimeControl,
) -> Result<TimeControl, TimeControlError> {
    let control = time::validate_control(control)?;
    session.assign_control(control);
    Ok(control)
}

/// Queues a player Eat/Sleep action for `sim_id` (TASK-091 contract).
///
/// Revalidates the required world object at command time. The action jumps
/// ahead of queued autonomy actions but never preempts a Running front
/// action (then it appends). Canonical queue cap and ID allocation mirror
/// `enqueue_actions` (bounded, checked, never wraps). Every rejection is
/// returned before any mutation.
pub fn queue_action(
    world: &mut WorldState,
    sim_id: SimId,
    kind: ActionKind,
) -> Result<PlayerQueueOutcome, PlayerQueueRejection> {
    match kind {
        ActionKind::Eat => {
            let has_food = world
                .objects
                .iter()
                .any(|object| object.kind == replatform_world::WorldObjectKind::Fridge);
            if !has_food {
                return Err(PlayerQueueRejection::MissingFoodObject);
            }
        }
        ActionKind::Sleep => {
            let has_bed = world
                .objects
                .iter()
                .any(|object| object.kind == replatform_world::WorldObjectKind::Bed);
            if !has_bed {
                return Err(PlayerQueueRejection::MissingBedObject);
            }
        }
        _ => return Err(PlayerQueueRejection::UnsupportedKind),
    }
    let sim = world
        .sims
        .iter_mut()
        .find(|candidate| candidate.id == sim_id)
        .ok_or(PlayerQueueRejection::MissingSim)?;
    if sim.actions.len() >= replatform_simulation::MAX_SIM_ACTION_QUEUE_LENGTH
        || sim.next_action_id == u64::MAX
    {
        return Err(PlayerQueueRejection::QueueFull);
    }
    let action_id = sim.next_action_id;
    sim.next_action_id += 1;
    let action = Action::new(ActionId(action_id), kind, 200);
    let front_running = sim
        .actions
        .front()
        .is_some_and(|front| front.status == ActionStatus::Running);
    let outcome = if front_running {
        sim.actions.push_back(action);
        PlayerQueueOutcome::QueuedBehindRunning(action_id)
    } else {
        sim.actions.push_front(action);
        PlayerQueueOutcome::QueuedFront(action_id)
    };
    Ok(outcome)
}

/// Cancels the first Queued (never Running) action of `sim_id`.
pub fn cancel_front_queued(
    world: &mut WorldState,
    sim_id: SimId,
) -> Result<u64, PlayerCancelRejection> {
    let sim = world
        .sims
        .iter_mut()
        .find(|candidate| candidate.id == sim_id)
        .ok_or(PlayerCancelRejection::MissingSim)?;
    let Some(position) = sim
        .actions
        .iter()
        .position(|action| action.status == ActionStatus::Queued)
    else {
        return Err(PlayerCancelRejection::NoQueuedAction);
    };
    let removed = sim
        .actions
        .remove(position)
        .expect("queued position just located");
    Ok(removed.id.0)
}
