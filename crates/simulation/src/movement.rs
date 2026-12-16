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

/// Starts movement along `route`, placing the Sim at `route[0]`.
///
/// A single-cell route is already complete: the position is set and no
/// [`MovementState`] is stored, so a same-cell request cannot strand a Sim
/// in a movement that `advance_movement` could never finish (TASK-101 I-11).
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
    if route.len() == 1 {
        world.movements.remove(&sim_id);
        return true;
    }
    world.movements.insert(
        sim_id,
        MovementState {
            route,
            next_step: 1,
        },
    );
    true
}

/// Advances movement by one cell, returning whether the route completed.
///
/// `next_step >= route.len()` (including single-cell and empty routes, e.g.
/// restored state) is completion, not a stuck `None`: the Sim is placed at
/// the last cell when one exists, the movement state is removed, and
/// `Some(true)` is returned (TASK-101 I-11).
pub fn advance_movement(
    world: &mut WorldState,
    sim_id: SimId,
    trace: &mut SimulationTrace,
) -> Option<bool> {
    // `entered` is `Some` only when this call actually moves into a cell;
    // an already-finished (e.g. restored) state enters nothing new.
    let (entered, final_position, completed) = {
        let movement = world.movements.get_mut(&sim_id)?;
        if movement.next_step >= movement.route.len() {
            (None, movement.route.last().copied(), true)
        } else {
            let position = movement.route[movement.next_step];
            movement.next_step = movement.next_step.saturating_add(1);
            let completed = movement.next_step >= movement.route.len();
            (Some(position), Some(position), completed)
        }
    };
    if let Some(position) = final_position {
        world.sim_positions.insert(sim_id, position);
    }
    if let Some(position) = entered {
        trace.push(TraceEvent {
            tick: world.time.tick,
            name: "movement_step",
            value: u64::from(position.0),
        });
    }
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
