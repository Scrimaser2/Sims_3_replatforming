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

impl Action {
    /// Whether completing this action restores `need`.
    ///
    /// Legacy kinds map to their historical need, content-backed
    /// interactions resolve through the affordance catalog, and `UseObject`
    /// resolves from the targeted object kind. The answer is read-only and
    /// is used by autonomy interruption policy to avoid preempting the very
    /// action that serves a critical need.
    pub fn serves_need(&self, need: NeedKind, objects: &[WorldObject]) -> bool {
        match self.kind {
            ActionKind::SelectFood | ActionKind::PrepareEat | ActionKind::Eat => {
                need == NeedKind::Hunger
            }
            ActionKind::Sleep => need == NeedKind::Energy,
            ActionKind::Interact(affordance) => {
                affordance_definition(affordance).is_some_and(|definition| definition.serves(need))
            }
            ActionKind::UseObject => self.target.is_some_and(|target| {
                objects.iter().any(|object| {
                    object.id == target
                        && match object.kind {
                            WorldObjectKind::Bed => need == NeedKind::Energy,
                            WorldObjectKind::Fridge => need == NeedKind::Hunger,
                            _ => false,
                        }
                })
            }),
        }
    }
}

/// Terminalizes the front action as `Failed` for a bounded policy cancel.
///
/// Accepts `Queued`, `Running` and `Interrupted` fronts so one owner handles
/// stuck and retry-exhausted cancellation. Derived resources (object slot,
/// group membership) are released by their own owners: the Actions phase
/// releases slots for terminal actions, and the decision boundary removes
/// group membership. Returns the cancelled id, or `None` when there is no
/// front action or it is already terminal.
pub fn cancel_front_action(
    world: &mut WorldState,
    sim_id: SimId,
    trace: &mut SimulationTrace,
) -> Option<ActionId> {
    let tick = world.time.tick;
    let sim = world.sims.iter_mut().find(|sim| sim.id == sim_id)?;
    let action = sim.actions.front_mut()?;
    if matches!(
        action.status,
        ActionStatus::Completed | ActionStatus::Failed
    ) {
        return None;
    }
    let id = action.id;
    action.status = ActionStatus::Failed;
    trace.push(TraceEvent {
        tick,
        name: "action_failed",
        value: id.0,
    });
    Some(id)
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
    let object_kinds = world
        .objects
        .iter()
        .map(|object| (object.id, object.kind))
        .collect::<std::collections::BTreeMap<_, _>>();
    // Group owners advance before Sim queues: a completed session applies its
    // effects once and marks participant actions Completed.
    context.group_sessions.reconcile(world);
    context.group_sessions.tick(world, time);
    // Occupancy is derived from front running actions; no separate owner.
    let mut slots = ObjectSlotTable::from_world(world);

    for sim in &mut world.sims {
        let level = context
            .activities
            .get(&sim.id)
            .map_or(ActivityLevel::Active, |state| state.level);
        // Visits are counted for every Sim (bounded scan) but execution is
        // gated by the activity contract: Active every tick, NearBackground
        // every 10th tick or on a due event, Background only on a due event,
        // Historical never. Motives are synced only for Sims whose actions run
        // (the Motives phase also syncs Active/due Sims lazily).
        trace.record_action_entity_visit(level);
        let process = match level {
            ActivityLevel::Active => true,
            ActivityLevel::NearBackground => {
                time.tick
                    .0
                    .is_multiple_of(NEAR_BACKGROUND_ACTION_CADENCE_TICKS)
                    || background_event_due(context, sim.id, time.tick)
            }
            ActivityLevel::Background => background_event_due(context, sim.id, time.tick),
            ActivityLevel::Historical => false,
        };
        if !process {
            continue;
        }
        sim.needs.sync_all(time);
        let Some(action) = sim.actions.front_mut() else {
            continue;
        };

        match action.status {
            ActionStatus::Queued => {
                // Object-backed actions acquire a static slot before they run.
                let object_backed = action.target.is_some()
                    && matches!(action.kind, ActionKind::UseObject | ActionKind::Interact(_));
                if object_backed {
                    let target = action.target.expect("object-backed action has a target");
                    let Some(kind) = object_kinds.get(&target).copied() else {
                        action.status = ActionStatus::Failed;
                        trace.push(TraceEvent {
                            tick: time.tick,
                            name: "action_failed",
                            value: action.id.0,
                        });
                        sim.actions.pop_front();
                        continue;
                    };
                    if let Err(failure) = slots.try_acquire(target, kind.static_slots(), sim.id) {
                        action.status = ActionStatus::Failed;
                        trace.push(TraceEvent {
                            tick: time.tick,
                            name: "action_slot_rejected",
                            value: u64::from(failure_object(failure)),
                        });
                        sim.actions.pop_front();
                        continue;
                    }
                }
                if let ActionKind::Interact(affordance) = action.kind {
                    let target = action.target.expect("interact action has a target");
                    match affordance_definition(affordance) {
                        Some(definition) => {
                            if object_kinds.get(&target).copied() != Some(definition.object_kind) {
                                slots.release(target, sim.id);
                                action.status = ActionStatus::Failed;
                                trace.push(TraceEvent {
                                    tick: time.tick,
                                    name: "action_failed_affordance_mismatch",
                                    value: affordance.0 as u64,
                                });
                                sim.actions.pop_front();
                                continue;
                            }
                            if definition.is_group() {
                                let session = match context.group_sessions.find(affordance, target)
                                {
                                    Some(session_id) => context
                                        .group_sessions
                                        .join(session_id, sim.id, definition)
                                        .map(|()| session_id),
                                    None => {
                                        context.group_sessions.start(definition, target, [sim.id])
                                    }
                                };
                                match session {
                                    Ok(session_id) => {
                                        if let Some(remaining) =
                                            context.group_sessions.remaining(session_id)
                                        {
                                            action.remaining_ticks = remaining;
                                        }
                                    }
                                    Err(_) => {
                                        slots.release(target, sim.id);
                                        action.status = ActionStatus::Failed;
                                        trace.push(TraceEvent {
                                            tick: time.tick,
                                            name: "action_failed_group_capacity",
                                            value: affordance.0 as u64,
                                        });
                                        sim.actions.pop_front();
                                        continue;
                                    }
                                }
                            }
                        }
                        None => {
                            // Unknown affordance: typed failure, no effect.
                            slots.release(target, sim.id);
                            action.status = ActionStatus::Failed;
                            trace.push(TraceEvent {
                                tick: time.tick,
                                name: "action_failed_unknown_affordance",
                                value: affordance.0 as u64,
                            });
                            sim.actions.pop_front();
                            continue;
                        }
                    }
                }
                action.status = ActionStatus::Running;
                trace.push(TraceEvent {
                    tick: time.tick,
                    name: "action_started",
                    value: action.id.0,
                });
            }
            ActionStatus::Running => {}
            ActionStatus::Interrupted => {
                if let Some(target) = action.target {
                    slots.release(target, sim.id);
                }
                continue;
            }
            ActionStatus::Failed => {
                if let Some(target) = action.target {
                    slots.release(target, sim.id);
                }
                trace.push(TraceEvent {
                    tick: time.tick,
                    name: "action_discarded",
                    value: action.id.0,
                });
                sim.actions.pop_front();
                continue;
            }
            ActionStatus::Completed => {
                if let Some(target) = action.target {
                    slots.release(target, sim.id);
                }
                sim.actions.pop_front();
                continue;
            }
        }

        // A group participant's duration is owned by the session so every
        // member finishes synchronously.
        let group_participant = matches!(action.kind, ActionKind::Interact(_))
            && context.group_sessions.participant_session(sim.id).is_some();
        if action.remaining_ticks > 0 && !group_participant {
            action.remaining_ticks -= 1;
        }

        if action.remaining_ticks == 0 {
            if action.kind == ActionKind::UseObject
                && !action
                    .target
                    .is_some_and(|target| object_kinds.contains_key(&target))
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
            if let ActionKind::Interact(affordance) = action.kind {
                let Some(definition) = affordance_definition(affordance) else {
                    action.status = ActionStatus::Failed;
                    trace.push(TraceEvent {
                        tick: time.tick,
                        name: "action_failed_unknown_affordance",
                        value: affordance.0 as u64,
                    });
                    sim.actions.pop_front();
                    continue;
                };
                if group_participant {
                    // The session completes the action; never finish early.
                    if let Some((_, remaining)) = context.group_sessions.participant_session(sim.id)
                    {
                        action.remaining_ticks = remaining.max(1);
                    }
                    continue;
                }
                if !action.effect_applied {
                    apply_affordance_effects(&mut sim.needs, definition, time);
                    action.effect_applied = true;
                    trace.push(TraceEvent {
                        tick: time.tick,
                        name: "affordance_effect",
                        value: sim.id.0,
                    });
                }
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
                    .is_some_and(|target| object_kinds.contains_key(&target))
            {
                trace.push(TraceEvent {
                    tick: time.tick,
                    name: "object_used",
                    value: sim.id.0,
                });
            }
            if action.kind == ActionKind::Sleep && !action.effect_applied {
                sim.needs.restore(NeedKind::Energy, time, 1.0);
                action.effect_applied = true;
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

fn failure_object(failure: AffordanceFailure) -> u32 {
    match failure {
        AffordanceFailure::SlotOccupied { object, .. } => object.0 as u32,
        AffordanceFailure::UnknownObject(object) => object.0 as u32,
        AffordanceFailure::UnknownAffordance(affordance)
        | AffordanceFailure::NotGroupAffordance(affordance) => affordance.0,
        AffordanceFailure::MissingTarget
        | AffordanceFailure::ObjectKindMismatch { .. }
        | AffordanceFailure::UnknownSession(_)
        | AffordanceFailure::SessionCapacityExceeded
        | AffordanceFailure::GroupCapacityExceeded { .. }
        | AffordanceFailure::DuplicateParticipant(_)
        | AffordanceFailure::EmptyParticipants => 0,
    }
}
