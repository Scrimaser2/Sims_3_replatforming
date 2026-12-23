//! App-owned player command boundary.
//!
//! Presentation emits `UiIntent`; the session maps it to a normalized
//! `PlayerCommand` and applies that command atomically against canonical
//! state. Validation happens before the first mutation, so a rejected
//! command leaves the session unchanged (TASK-120).

use replatform_presentation::{
    HouseholdControlRejection, IntentOutcome, PlayerCancelRejection, PlayerQueueRejection,
    SaveLoadRejection, SetupIntent, TimeControl, UiIntent,
};
use replatform_simulation::{ActionKind, HouseholdId, SimId};

use super::{intent, setup_flow, time, GameSession, SessionError};

/// Normalized player command applied by `GameSession`.
///
/// Commands carry explicit targets instead of resolving "the controlled Sim"
/// at application time, so validation and tests can name exactly what changes.
/// Setup commands carry presentation's `Copy` setup vocabulary; the draft they
/// edit belongs to the session.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PlayerCommand {
    TogglePause,
    SetSpeed(u8),
    SetFastForward(u32),
    SelectSim(SimId),
    QueueAction { sim: SimId, kind: ActionKind },
    CancelFrontQueued { sim: SimId },
    ControlHousehold(HouseholdId),
    Save,
    Load,
    Setup(SetupIntent),
}

/// Maps a presentation intent to a command.
///
/// Intents that need the current session scope (queue/cancel target) resolve
/// it here; failures become typed outcomes before any command exists.
pub(crate) fn command_from_intent(
    session: &GameSession,
    intent: UiIntent,
) -> Result<PlayerCommand, IntentOutcome> {
    match intent {
        UiIntent::TogglePause => Ok(PlayerCommand::TogglePause),
        UiIntent::SetSpeed(speed) => Ok(PlayerCommand::SetSpeed(speed)),
        UiIntent::SetFastForward(ticks_per_step) => {
            Ok(PlayerCommand::SetFastForward(ticks_per_step))
        }
        UiIntent::Select(sim) => Ok(PlayerCommand::SelectSim(sim)),
        UiIntent::Queue(kind) => session
            .controlled_sim()
            .map(|sim| PlayerCommand::QueueAction { sim, kind })
            .ok_or(IntentOutcome::QueueRejected(
                PlayerQueueRejection::MissingSim,
            )),
        UiIntent::CancelFrontQueued => session
            .controlled_sim()
            .map(|sim| PlayerCommand::CancelFrontQueued { sim })
            .ok_or(IntentOutcome::CancelRejected(
                PlayerCancelRejection::MissingSim,
            )),
        UiIntent::SwitchHousehold(household) => Ok(PlayerCommand::ControlHousehold(household)),
        UiIntent::Save => Ok(PlayerCommand::Save),
        UiIntent::Load => Ok(PlayerCommand::Load),
        UiIntent::Setup(intent) => Ok(PlayerCommand::Setup(intent)),
        // Panel state belongs to presentation and is consumed before the
        // driver; reaching the session is a boundary violation, not a command.
        UiIntent::OpenPanel(_) => Err(IntentOutcome::PresentationOnly),
    }
}

/// Applies one validated command. Every rejection path is complete before
/// any canonical mutation.
pub(crate) fn apply_command(session: &mut GameSession, command: PlayerCommand) -> IntentOutcome {
    match command {
        PlayerCommand::TogglePause => {
            let control = if session.time_control().is_paused() {
                session.resume_control()
            } else {
                session.remember_resume_control();
                TimeControl::Paused
            };
            session.assign_control(control);
            IntentOutcome::TimeControlChanged(control)
        }
        PlayerCommand::SetSpeed(speed) => match time::speed_control(speed) {
            Ok(control) => {
                session.assign_speed(control);
                IntentOutcome::TimeControlChanged(session.time_control())
            }
            Err(error) => IntentOutcome::TimeControlRejected(error),
        },
        PlayerCommand::SetFastForward(ticks_per_step) => {
            let control = TimeControl::FastForward { ticks_per_step };
            match time::validate_control(control) {
                Ok(control) => {
                    session.assign_control(control);
                    IntentOutcome::TimeControlChanged(control)
                }
                Err(error) => IntentOutcome::TimeControlRejected(error),
            }
        }
        PlayerCommand::SelectSim(sim) => IntentOutcome::SelectionChanged(session.select_sim(sim)),
        PlayerCommand::QueueAction { sim, kind } => {
            match intent::queue_action(&mut session.state_mut().world, sim, kind) {
                Ok(outcome) => {
                    session.bump_frame_version();
                    IntentOutcome::QueueApplied(outcome)
                }
                Err(rejection) => IntentOutcome::QueueRejected(rejection),
            }
        }
        PlayerCommand::CancelFrontQueued { sim } => {
            match intent::cancel_front_queued(&mut session.state_mut().world, sim) {
                Ok(action_id) => {
                    session.bump_frame_version();
                    IntentOutcome::CancelApplied(action_id)
                }
                Err(rejection) => IntentOutcome::CancelRejected(rejection),
            }
        }
        PlayerCommand::ControlHousehold(household) => match session.control_household(household) {
            Ok(()) => IntentOutcome::HouseholdChanged(session.controlled_household()),
            Err(error) => IntentOutcome::HouseholdRejected(household_rejection(error)),
        },
        PlayerCommand::Save => IntentOutcome::SaveRejected(SaveLoadRejection::NotYetAvailable),
        PlayerCommand::Load => IntentOutcome::LoadRejected(SaveLoadRejection::NotYetAvailable),
        PlayerCommand::Setup(intent) => setup_flow::apply_setup_intent(session, intent),
    }
}

/// Maps the app-owned session error into the presentation-facing rejection.
fn household_rejection(error: SessionError) -> HouseholdControlRejection {
    match error {
        SessionError::UnknownControlledSim(sim) => HouseholdControlRejection::UnknownSim(sim),
        SessionError::UnknownControlledHousehold(household) => {
            HouseholdControlRejection::UnknownHousehold(household)
        }
        SessionError::HouseholdMismatch {
            sim,
            expected,
            actual,
        } => HouseholdControlRejection::HouseholdMismatch {
            sim,
            expected,
            actual,
        },
    }
}
