//! Frame pacing for canonical fixed steps.
//!
//! Presentation owns the wall-clock accumulator because Bevy drives the
//! frame loop; the speed value itself comes from the session's
//! `TimeControl`, which stays the single authority over pause/speed. One
//! executed step is always one canonical fixed tick.

use std::time::Duration;

use bevy::prelude::Resource;
use replatform_simulation::TICKS_PER_SECOND;

use crate::session::TimeControl;

/// Maximum canonical ticks executed per rendered frame at the fixed speeds.
pub const MAX_FIXED_STEPS_PER_FRAME: u64 = 4;

/// Maximum real time one frame may turn into simulation time.
///
/// A longer stall is clamped to this duration before the speed multiplier,
/// mirroring the previous virtual-clock stall protection. Canonical ticks
/// never skip: excess whole steps are discarded and counted as debt.
pub const VIRTUAL_MAX_DELTA: Duration = Duration::from_millis(250);

/// Nanoseconds of real time per canonical tick (1 / 20 s).
pub const NANOS_PER_TICK: u128 = 1_000_000_000 / TICKS_PER_SECOND as u128;

/// Wall-clock accumulator and observable catch-up debt.
#[derive(Resource, Debug, Default)]
pub struct SimulationPacing {
    accumulated_nanos: u128,
    debt: u64,
    last_control: Option<TimeControl>,
}

impl SimulationPacing {
    /// Whole canonical steps requested by this frame.
    ///
    /// Pause requests nothing and does not accumulate. Fixed speeds convert
    /// elapsed real time with exact integer arithmetic. `FastForward`
    /// requests exactly its validated `ticks_per_step` and drops the
    /// accumulated remainder when entered, so leaving the mode cannot cause
    /// a burst.
    pub fn requested_steps(
        &mut self,
        control: TimeControl,
        real_delta: Duration,
        max_elapsed: Duration,
    ) -> u64 {
        let entered_fast_forward = self.last_control != Some(control) && control.is_fast_forward();
        self.last_control = Some(control);
        match control {
            TimeControl::Paused => 0,
            TimeControl::X1 | TimeControl::X2 | TimeControl::X4 => {
                let elapsed = real_delta.min(max_elapsed).as_nanos();
                self.accumulated_nanos = self
                    .accumulated_nanos
                    .saturating_add(elapsed.saturating_mul(u128::from(control.speed_multiplier())));
                let steps = self.accumulated_nanos / NANOS_PER_TICK;
                self.accumulated_nanos %= NANOS_PER_TICK;
                u64::try_from(steps).unwrap_or(u64::MAX)
            }
            TimeControl::FastForward { ticks_per_step } => {
                if entered_fast_forward {
                    self.accumulated_nanos = 0;
                }
                u64::from(ticks_per_step)
            }
        }
    }

    /// Applies the per-frame execution cap and records the discarded steps.
    ///
    /// Fast-forward is already bounded by its validated request, so its cap
    /// is the request itself; fixed speeds use `MAX_FIXED_STEPS_PER_FRAME`.
    pub fn clamp_to_frame_cap(&mut self, requested: u64, control: TimeControl) -> u64 {
        let cap = match control {
            TimeControl::FastForward { ticks_per_step } => u64::from(ticks_per_step),
            _ => MAX_FIXED_STEPS_PER_FRAME,
        };
        let executed = requested.min(cap);
        self.debt = self.debt.saturating_add(requested - executed);
        executed
    }

    /// Observable catch-up debt (whole steps discarded by the cap).
    pub const fn debt(&self) -> u64 {
        self.debt
    }

    /// Records steps that were requested but the driver refused.
    pub fn record_unexecuted(&mut self, steps: u64) {
        self.debt = self.debt.saturating_add(steps);
    }

    /// Sub-tick remainder kept for the next frame.
    pub const fn accumulated_nanos(&self) -> u128 {
        self.accumulated_nanos
    }
}
