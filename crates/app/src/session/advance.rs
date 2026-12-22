//! Non-destructive advancement of the session.
//!
//! Both entry points execute complete fixed steps through
//! `Scheduler::step_with_external`; there is no semantic-jump branch.

use replatform_presentation::{AdvanceError, AdvanceOutcome, NextEventOutcome, NextEventReason};
use replatform_simulation::{ActionStatus, Tick};

use super::{
    time::MAX_TICKS_PER_ADVANCE, GameSession, SessionExternalSystem, SessionState, SessionStep,
};

pub(crate) fn advance_ticks(
    session: &mut GameSession,
    ticks: u64,
) -> Result<AdvanceOutcome, AdvanceError> {
    if ticks > MAX_TICKS_PER_ADVANCE {
        return Err(AdvanceError::TicksOutOfBounds {
            requested: ticks,
            max: MAX_TICKS_PER_ADVANCE,
        });
    }
    if ticks == 0 {
        return Ok(AdvanceOutcome {
            ticks_advanced: 0,
            final_tick: session.state().world.time.tick,
        });
    }
    let GameSession {
        state,
        trace,
        scheduler,
        transients,
        external,
        frame_version,
        ..
    } = session;
    let SessionState {
        world,
        context,
        district,
        streaming,
    } = state;
    for _ in 0..ticks {
        let external: &mut SessionExternalSystem = external;
        scheduler.step_with_external(
            world,
            context,
            trace,
            &mut |phase, world, context, trace| {
                external(SessionStep {
                    phase,
                    world,
                    context,
                    trace,
                    district,
                    streaming,
                    transients,
                });
            },
        );
    }
    *frame_version = frame_version.wrapping_add(1);
    Ok(AdvanceOutcome {
        ticks_advanced: ticks,
        final_tick: world.time.tick,
    })
}

pub(crate) fn advance_to_next_event(
    session: &mut GameSession,
    max_ticks: u64,
) -> Result<NextEventOutcome, AdvanceError> {
    if max_ticks > MAX_TICKS_PER_ADVANCE {
        return Err(AdvanceError::TicksOutOfBounds {
            requested: max_ticks,
            max: MAX_TICKS_PER_ADVANCE,
        });
    }
    let current = session.state().world.time.tick;
    if max_ticks == 0 {
        return Ok(NextEventOutcome {
            advance: AdvanceOutcome {
                ticks_advanced: 0,
                final_tick: current,
            },
            reason: NextEventReason::BudgetReached,
        });
    }
    let (ticks, reason) = match next_scheduled_event(session, current) {
        Some((tick, reason)) => {
            let delta = tick.0.saturating_sub(current.0).max(1);
            if delta <= max_ticks {
                (delta, reason)
            } else {
                (max_ticks, NextEventReason::BudgetReached)
            }
        }
        None => (max_ticks, NextEventReason::BudgetReached),
    };
    let advance = advance_ticks(session, ticks)?;
    Ok(NextEventOutcome { advance, reason })
}

/// Earliest scheduled domain event after `current`.
///
/// Sources are the canonical due queues plus the remaining duration of a
/// running front action. Ties resolve by `(tick, Activity → Background →
/// Work → ActionCompletion)` for a deterministic reason.
fn next_scheduled_event(session: &GameSession, current: Tick) -> Option<(Tick, NextEventReason)> {
    let state = session.state();
    let context = &state.context;
    let mut candidates: Vec<(Tick, u8, NextEventReason)> = Vec::new();
    // The earliest key wins even if it is already in the past: an overdue
    // event is due now and is processed by the next complete step.
    if let Some(tick) = context.due_activities.keys().next().copied() {
        candidates.push((tick, 0, NextEventReason::ActivityDue { tick }));
    }
    if let Some(tick) = context.background_events.keys().next().copied() {
        candidates.push((tick, 1, NextEventReason::BackgroundEvent { tick }));
    }
    if let Some(tick) = context.due_work.keys().next().copied() {
        candidates.push((tick, 2, NextEventReason::WorkDue { tick }));
    }
    for sim in &state.world.sims {
        let Some(action) = sim.actions.front() else {
            continue;
        };
        if action.status != ActionStatus::Running {
            continue;
        }
        let tick = Tick(current.0.saturating_add(u64::from(action.remaining_ticks)));
        candidates.push((tick, 3, NextEventReason::ActionCompletion { sim: sim.id }));
    }
    candidates.sort_by_key(|(tick, priority, _)| (*tick, *priority));
    candidates.first().map(|(tick, _, reason)| (*tick, *reason))
}
