use super::*;

/// Hard bound on actions retained in one Sim's queue (M-S-12).
///
/// This is the simulation-layer backstop: it matches the persistence
/// layer's saved-action limit, so anything this queue retains can be
/// saved. Stricter producer policies remain the caller's concern (e.g.
/// the autonomy planner admits at most 3 queued actions); this constant
/// only guarantees the queue itself is bounded regardless of caller.
pub const MAX_SIM_ACTION_QUEUE_LENGTH: usize = 1_024;

/// Observable result of [`try_enqueue_actions`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EnqueueActionsOutcome {
    /// Actions actually appended to the queue.
    pub enqueued: usize,
    /// True when at least one iterator item could not be enqueued because
    /// the queue or the id space was exhausted. The iterator is not drained
    /// further (documented saturation contract).
    pub truncated: bool,
}

/// Appends `actions` to `sim`, allocating each action a fresh id from
/// `sim.next_action_id` (M-S-12), and reports saturation instead of hiding
/// it (N5). Same bounds as [`enqueue_actions`].
pub fn try_enqueue_actions(
    sim: &mut Sim,
    actions: impl IntoIterator<Item = Action>,
) -> EnqueueActionsOutcome {
    let mut outcome = EnqueueActionsOutcome::default();
    let mut actions = actions.into_iter().peekable();
    loop {
        if sim.actions.len() >= MAX_SIM_ACTION_QUEUE_LENGTH || sim.next_action_id == u64::MAX {
            outcome.truncated = actions.peek().is_some();
            break;
        }
        let Some(mut action) = actions.next() else {
            break;
        };
        action.id = ActionId(sim.next_action_id);
        sim.next_action_id += 1;
        sim.actions.push_back(action);
        outcome.enqueued += 1;
    }
    outcome
}

/// Appends `actions` to `sim`, allocating each action a fresh id from
/// `sim.next_action_id` (M-S-12). The signature is retained for existing
/// callers, so saturation is silent truncation, by design:
///
/// - at most [`MAX_SIM_ACTION_QUEUE_LENGTH`] actions are retained; excess
///   iterator items are dropped without draining the iterator further,
///   and no id is consumed for a dropped action;
/// - ids use checked arithmetic: `u64::MAX` is the exhausted sentinel and
///   is never allocated, so `next_action_id` never wraps (or panics in
///   debug builds). Once exhausted, no further action is enqueued.
///
/// Callers that must observe truncation use [`try_enqueue_actions`].
pub fn enqueue_actions(sim: &mut Sim, actions: impl IntoIterator<Item = Action>) {
    let _ = try_enqueue_actions(sim, actions);
}

pub fn interrupt_current_action(
    world: &mut WorldState,
    sim_id: SimId,
    trace: &mut SimulationTrace,
) -> bool {
    let Some(sim) = world.sims.iter_mut().find(|sim| sim.id == sim_id) else {
        return false;
    };
    let Some(action) = sim.actions.front_mut() else {
        return false;
    };
    if action.status != ActionStatus::Running {
        return false;
    }
    action.status = ActionStatus::Interrupted;
    trace.push(TraceEvent {
        tick: world.time.tick,
        name: "action_interrupted",
        value: action.id.0,
    });
    true
}

pub fn interrupt_action(
    world: &mut WorldState,
    sim_id: SimId,
    action_id: ActionId,
    trace: &mut SimulationTrace,
) -> bool {
    let Some(sim) = world.sims.iter_mut().find(|sim| sim.id == sim_id) else {
        return false;
    };
    let Some(action) = sim.actions.iter_mut().find(|action| action.id == action_id) else {
        return false;
    };
    if action.status != ActionStatus::Running {
        return false;
    }
    action.status = ActionStatus::Interrupted;
    trace.push(TraceEvent {
        tick: world.time.tick,
        name: "action_interrupted",
        value: action.id.0,
    });
    true
}

pub fn recover_interrupted_action(
    world: &mut WorldState,
    sim_id: SimId,
    trace: &mut SimulationTrace,
) -> bool {
    let Some(sim) = world.sims.iter_mut().find(|sim| sim.id == sim_id) else {
        return false;
    };
    let Some(action) = sim.actions.front_mut() else {
        return false;
    };
    if action.status != ActionStatus::Interrupted {
        return false;
    }
    action.status = ActionStatus::Queued;
    trace.push(TraceEvent {
        tick: world.time.tick,
        name: "action_requeued",
        value: action.id.0,
    });
    true
}

pub fn recover_action(
    world: &mut WorldState,
    sim_id: SimId,
    action_id: ActionId,
    trace: &mut SimulationTrace,
) -> bool {
    let Some(sim) = world.sims.iter_mut().find(|sim| sim.id == sim_id) else {
        return false;
    };
    let Some(action) = sim.actions.iter_mut().find(|action| action.id == action_id) else {
        return false;
    };
    if action.status != ActionStatus::Interrupted {
        return false;
    }
    action.status = ActionStatus::Queued;
    trace.push(TraceEvent {
        tick: world.time.tick,
        name: "action_requeued",
        value: action.id.0,
    });
    true
}

pub fn fail_current_action(
    world: &mut WorldState,
    sim_id: SimId,
    trace: &mut SimulationTrace,
) -> bool {
    let Some(sim) = world.sims.iter_mut().find(|sim| sim.id == sim_id) else {
        return false;
    };
    let Some(action) = sim.actions.front_mut() else {
        return false;
    };
    if action.status != ActionStatus::Running {
        return false;
    }
    action.status = ActionStatus::Failed;
    trace.push(TraceEvent {
        tick: world.time.tick,
        name: "action_failed",
        value: action.id.0,
    });
    true
}

pub fn fail_interrupted_action(
    world: &mut WorldState,
    sim_id: SimId,
    trace: &mut SimulationTrace,
) -> bool {
    let Some(sim) = world.sims.iter_mut().find(|sim| sim.id == sim_id) else {
        return false;
    };
    let Some(action) = sim.actions.front_mut() else {
        return false;
    };
    if action.status != ActionStatus::Interrupted {
        return false;
    }
    action.status = ActionStatus::Failed;
    trace.push(TraceEvent {
        tick: world.time.tick,
        name: "action_failed",
        value: action.id.0,
    });
    true
}

pub fn fail_action(
    world: &mut WorldState,
    sim_id: SimId,
    action_id: ActionId,
    trace: &mut SimulationTrace,
) -> bool {
    let Some(sim) = world.sims.iter_mut().find(|sim| sim.id == sim_id) else {
        return false;
    };
    let Some(action) = sim.actions.iter_mut().find(|action| action.id == action_id) else {
        return false;
    };
    if action.status != ActionStatus::Interrupted {
        return false;
    }
    action.status = ActionStatus::Failed;
    trace.push(TraceEvent {
        tick: world.time.tick,
        name: "action_failed",
        value: action.id.0,
    });
    true
}

pub fn advance_action_queues(
    world: &mut WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
) {
    let time = world.time;
    let object_ids = world
        .objects
        .iter()
        .map(|object| object.id)
        .collect::<Vec<_>>();
    for sim in &mut world.sims {
        trace.record_action_entity_visit(
            context
                .activities
                .get(&sim.id)
                .map_or(ActivityLevel::Active, |state| state.level),
        );
        sim.needs.sync_all(time);
        let Some(action) = sim.actions.front_mut() else {
            continue;
        };

        match action.status {
            ActionStatus::Queued => {
                action.status = ActionStatus::Running;
                trace.push(TraceEvent {
                    tick: time.tick,
                    name: "action_started",
                    value: action.id.0,
                });
            }
            ActionStatus::Running => {}
            ActionStatus::Interrupted => continue,
            ActionStatus::Failed => {
                trace.push(TraceEvent {
                    tick: time.tick,
                    name: "action_discarded",
                    value: action.id.0,
                });
                sim.actions.pop_front();
                continue;
            }
            ActionStatus::Completed => {
                sim.actions.pop_front();
                continue;
            }
        }

        if action.remaining_ticks > 0 {
            action.remaining_ticks -= 1;
        }

        if action.remaining_ticks == 0 {
            if action.kind == ActionKind::UseObject
                && !action
                    .target
                    .is_some_and(|target| object_ids.contains(&target))
            {
                action.status = ActionStatus::Failed;
                trace.push(TraceEvent {
                    tick: time.tick,
                    name: "action_failed",
                    value: action.id.0,
                });
                sim.actions.pop_front();
                continue;
            }
            action.status = ActionStatus::Completed;
            if action.kind == ActionKind::Eat && !action.effect_applied {
                sim.needs.restore(NeedKind::Hunger, time, 1.0);
                action.effect_applied = true;
                trace.push(TraceEvent {
                    tick: time.tick,
                    name: "hunger_restored",
                    value: sim.id.0,
                });
            }
            if action.kind == ActionKind::UseObject
                && action
                    .target
                    .is_some_and(|target| object_ids.contains(&target))
            {
                trace.push(TraceEvent {
                    tick: time.tick,
                    name: "object_used",
                    value: sim.id.0,
                });
            }
            if action.kind == ActionKind::Sleep {
                sim.needs.restore(NeedKind::Energy, time, 1.0);
                trace.push(TraceEvent {
                    tick: time.tick,
                    name: "sleep_completed",
                    value: sim.id.0,
                });
            }
            trace.push(TraceEvent {
                tick: time.tick,
                name: "action_completed",
                value: action.id.0,
            });
            sim.actions.pop_front();
        }
    }
}
