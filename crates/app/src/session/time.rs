//! Bounded time-control validation.
//!
//! One advance call is always one or more complete fixed steps; the control
//! changes how many steps are requested, never the step size.

use replatform_presentation::{TimeControl, TimeControlError};

/// Upper bound for one advance call, one `FastForward.ticks_per_step`, and
/// one `advance_to_next_event` budget.
///
/// It is a safety bound, not a performance budget: 1/1728 of a game day per
/// call and 250× the normal per-frame step cap. TASK-145 may change the
/// constant with before/after evidence without changing acceptance.
pub const MAX_TICKS_PER_ADVANCE: u64 = 1_000;

/// Validates a control before it becomes active.
pub fn validate_control(control: TimeControl) -> Result<TimeControl, TimeControlError> {
    match control {
        TimeControl::FastForward { ticks_per_step }
            if ticks_per_step == 0 || u64::from(ticks_per_step) > MAX_TICKS_PER_ADVANCE =>
        {
            Err(TimeControlError::FastForwardOutOfBounds {
                requested: ticks_per_step,
                max: MAX_TICKS_PER_ADVANCE as u32,
            })
        }
        other => Ok(other),
    }
}

/// Maps a raw speed value to a supported fixed speed.
pub fn speed_control(speed: u8) -> Result<TimeControl, TimeControlError> {
    match speed {
        1 => Ok(TimeControl::X1),
        2 => Ok(TimeControl::X2),
        4 => Ok(TimeControl::X4),
        other => Err(TimeControlError::UnsupportedSpeed(other)),
    }
}
