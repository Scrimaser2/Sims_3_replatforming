use super::*;

pub fn enqueue_actions(sim: &mut Sim, actions: impl IntoIterator<Item = Action>) {
    for mut action in actions {
        action.id = ActionId(sim.next_action_id);
        sim.next_action_id += 1;
        sim.actions.push_back(action);
    }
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
        sim.hunger.sync_to(time);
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
                sim.hunger.restore(time, 1.0);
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
