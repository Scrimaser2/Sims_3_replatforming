use super::*;

pub fn start_reserved_movement(
    world: &mut WorldState,
    reservations: &mut ReservationTable,
    request: RouteRequest,
    route: &RoutePlan,
    trace: &mut SimulationTrace,
) -> Result<ReservationGrant, RouteFailure> {
    let origin_matches_request = route.cells.first() == Some(&request.origin)
        && world
            .sim_positions
            .get(&request.sim_id)
            .is_none_or(|position| *position == request.origin);
    if !origin_matches_request {
        trace_route_failure(
            trace,
            request,
            route.explanation.expanded_nodes,
            RouteFailure::InvalidOrigin,
        );
        return Err(RouteFailure::InvalidOrigin);
    }
    if route.cells.len() != route.portals.len() + 1
        || route.traversal_ticks.len() != route.portals.len()
    {
        trace_route_failure(
            trace,
            request,
            route.explanation.expanded_nodes,
            RouteFailure::InvalidRoute,
        );
        return Err(RouteFailure::InvalidRoute);
    }
    let grant = match reservations.try_reserve(request, route, request.request_tick) {
        Ok(grant) => grant,
        Err(failure) => {
            trace_route_failure(trace, request, route.explanation.expanded_nodes, failure);
            return Err(failure);
        }
    };
    if !begin_movement(world, request.sim_id, route.cells.clone()) {
        reservations.release_sim(request.sim_id);
        trace_route_failure(
            trace,
            request,
            route.explanation.expanded_nodes,
            RouteFailure::InvalidOrigin,
        );
        return Err(RouteFailure::InvalidOrigin);
    }
    reservations.active_requests.insert(request.sim_id, request);
    reservations
        .replan_attempts
        .entry(request.sim_id)
        .or_insert(0);
    for sim_id in &grant.preempted {
        let action_id = reservations
            .active_request(*sim_id)
            .and_then(|request| request.action_id);
        interrupt_movement(world, *sim_id, trace);
        if let Some(action_id) = action_id {
            interrupt_action(world, *sim_id, action_id, trace);
        }
        trace.push(replatform_simulation::TraceEvent {
            tick: world.time.tick,
            name: "reservation_preempted",
            value: sim_id.0,
        });
    }
    let mut explanation = route.explanation.clone();
    explanation.reservation_conflicts = grant.preempted.len();
    explanation.replans = reservations.replan_attempts(request.sim_id);
    trace_route(trace, request.request_tick, &explanation);
    Ok(grant)
}

pub fn advance_reserved_movement(
    world: &mut WorldState,
    reservations: &mut ReservationTable,
    sim_id: SimId,
    trace: &mut SimulationTrace,
) -> Option<bool> {
    let movement = world.movements.get(&sim_id)?;
    let from = *world.sim_positions.get(&sim_id)?;
    let to = *movement.route.get(movement.next_step)?;
    let portal = world.layout.cell_neighbors(from).find(|portal| {
        let next = if portal.from == from {
            portal.to
        } else {
            portal.from
        };
        next == to
    });
    let valid = portal.is_some_and(|portal| {
        portal.open && reservations.has_reservation(sim_id, portal.id, from, to, world.time.tick)
    });
    let still_traversing = portal.is_some_and(|portal| {
        reservations.has_reservation(
            sim_id,
            portal.id,
            from,
            to,
            Tick(world.time.tick.0.saturating_add(1)),
        )
    });
    if !valid {
        let original_request = reservations.active_request(sim_id);
        let attempts = reservations.replan_attempts(sim_id);
        let action_id = original_request.and_then(|request| request.action_id);
        reservations.release_sim(sim_id);
        interrupt_movement(world, sim_id, trace);
        if let Some(action_id) = action_id {
            interrupt_action(world, sim_id, action_id, trace);
        }
        if let Some(request) = original_request {
            if attempts < MAX_REPLAN_ATTEMPTS {
                for next_attempt in (attempts + 1)..=MAX_REPLAN_ATTEMPTS {
                    let replan_request = RouteRequest {
                        sim_id,
                        origin: from,
                        target: request.target,
                        object_id: request.object_id,
                        action_id: request.action_id,
                        request_tick: world.time.tick,
                        request_sequence: request
                            .request_sequence
                            .saturating_add(u64::from(next_attempt)),
                    };
                    reservations.replan_attempts.insert(sim_id, next_attempt);
                    trace.push(replatform_simulation::TraceEvent {
                        tick: world.time.tick,
                        name: "movement_replan_requested",
                        value: u64::from(next_attempt),
                    });
                    match find_route(world, replan_request) {
                        Ok(route) => {
                            if start_reserved_movement(
                                world,
                                reservations,
                                replan_request,
                                &route,
                                trace,
                            )
                            .is_ok()
                            {
                                if let Some(action_id) = request.action_id {
                                    recover_action(world, sim_id, action_id, trace);
                                }
                                trace.push(replatform_simulation::TraceEvent {
                                    tick: world.time.tick,
                                    name: "movement_replanned",
                                    value: u64::from(next_attempt),
                                });
                                return Some(false);
                            }
                        }
                        Err(explanation) => trace_route(trace, world.time.tick, &explanation),
                    }
                }
            }
        }
        if let Some(action_id) = action_id {
            fail_action(world, sim_id, action_id, trace);
        }
        trace.push(replatform_simulation::TraceEvent {
            tick: world.time.tick,
            name: "movement_replan_exhausted",
            value: sim_id.0,
        });
        return Some(false);
    }
    if still_traversing {
        trace.push(replatform_simulation::TraceEvent {
            tick: world.time.tick,
            name: "movement_waiting",
            value: sim_id.0,
        });
        return Some(false);
    }
    let completed = advance_movement(world, sim_id, trace)?;
    if completed {
        reservations.release_sim(sim_id);
    }
    Some(completed)
}
