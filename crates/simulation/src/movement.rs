use super::*;

pub fn trace_tick(
    world: &mut WorldState,
    _context: &mut SimulationContext,
    trace: &mut SimulationTrace,
) {
    trace.push(TraceEvent {
        tick: world.time.tick,
        name: "tick",
        value: world.sims.len() as u64,
    });
}

pub fn set_sim_position(world: &mut WorldState, sim_id: SimId, position: CellId) -> bool {
    if !world.sims.iter().any(|sim| sim.id == sim_id) {
        return false;
    }
    world.sim_positions.insert(sim_id, position);
    true
}

pub fn begin_movement(world: &mut WorldState, sim_id: SimId, route: Vec<CellId>) -> bool {
    if route.is_empty() || !world.sims.iter().any(|sim| sim.id == sim_id) {
        return false;
    }
    if world
        .sim_positions
        .get(&sim_id)
        .is_some_and(|position| *position != route[0])
    {
        return false;
    }
    world.sim_positions.insert(sim_id, route[0]);
    world.movements.insert(
        sim_id,
        MovementState {
            route,
            next_step: 1,
        },
    );
    true
}

pub fn advance_movement(
    world: &mut WorldState,
    sim_id: SimId,
    trace: &mut SimulationTrace,
) -> Option<bool> {
    let movement = world.movements.get_mut(&sim_id)?;
    let position = *movement.route.get(movement.next_step)?;
    world.sim_positions.insert(sim_id, position);
    movement.next_step += 1;
    let completed = movement.next_step == movement.route.len();
    trace.push(TraceEvent {
        tick: world.time.tick,
        name: "movement_step",
        value: position.0 as u64,
    });
    if completed {
        world.movements.remove(&sim_id);
        trace.push(TraceEvent {
            tick: world.time.tick,
            name: "movement_completed",
            value: sim_id.0,
        });
    }
    Some(completed)
}

pub fn interrupt_movement(
    world: &mut WorldState,
    sim_id: SimId,
    trace: &mut SimulationTrace,
) -> bool {
    if world.movements.remove(&sim_id).is_none() {
        return false;
    }
    trace.push(TraceEvent {
        tick: world.time.tick,
        name: "movement_interrupted",
        value: sim_id.0,
    });
    true
}
