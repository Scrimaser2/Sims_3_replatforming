use super::*;

/// How a started movement's replan budget is (re)initialised.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ReplanBudget {
    /// External new request: fresh generation with full budget (M-N-01).
    NewRequest,
    /// Internal replan restart: keep counting within the same episode.
    Existing(u32),
}

pub fn start_reserved_movement(
    world: &mut WorldState,
    reservations: &mut ReservationTable,
    request: RouteRequest,
    route: &RoutePlan,
    trace: &mut SimulationTrace,
) -> Result<ReservationGrant, RouteFailure> {
    start_reserved_movement_inner(
        world,
        reservations,
        request,
        route,
        trace,
        ReplanBudget::NewRequest,
    )
}

pub(crate) fn start_reserved_movement_for_replan(
    world: &mut WorldState,
    reservations: &mut ReservationTable,
    request: RouteRequest,
    route: &RoutePlan,
    trace: &mut SimulationTrace,
    attempts: u32,
) -> Result<ReservationGrant, RouteFailure> {
    start_reserved_movement_inner(
        world,
        reservations,
        request,
        route,
        trace,
        ReplanBudget::Existing(attempts),
    )
}

fn start_reserved_movement_inner(
    world: &mut WorldState,
    reservations: &mut ReservationTable,
    request: RouteRequest,
    route: &RoutePlan,
    trace: &mut SimulationTrace,
    budget: ReplanBudget,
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
    expire_stale_reservations(world, reservations, request.request_tick, request.sim_id);
    // `try_reserve` clears all state of preempted Sims, including their
    // active requests, so capture their action ids before granting.
    let prior_action_ids = reservations
        .active_requests
        .iter()
        .map(|(sim_id, active)| (*sim_id, active.action_id))
        .collect::<BTreeMap<SimId, Option<ActionId>>>();
    let grant = match reservations.try_reserve(request, route, request.request_tick) {
        Ok(grant) => grant,
        Err(failure) => {
            trace_route_failure(trace, request, route.explanation.expanded_nodes, failure);
            return Err(failure);
        }
    };
    if !begin_movement(world, request.sim_id, route.cells.clone()) {
        interrupt_preempted(world, &prior_action_ids, &grant.preempted, trace);
        reservations.release_sim(request.sim_id);
        trace_route_failure(
            trace,
            request,
            route.explanation.expanded_nodes,
            RouteFailure::InvalidOrigin,
        );
        return Err(RouteFailure::InvalidOrigin);
    }
    if route.cells.len() == 1 {
        // Same-cell route: `begin_movement` placed the Sim and stored no
        // movement, so the request is already complete. Release everything
        // (including any previous plan of this Sim) instead of stranding
        // an active request (TASK-101 I-11).
        reservations.release_sim(request.sim_id);
        interrupt_preempted(world, &prior_action_ids, &grant.preempted, trace);
        let mut explanation = route.explanation.clone();
        explanation.reservation_conflicts = grant.preempted.len();
        explanation.replans = 0;
        trace_route(trace, request.request_tick, &explanation);
        trace.push(replatform_simulation::TraceEvent {
            tick: world.time.tick,
            name: "movement_completed",
            value: request.sim_id.0,
        });
        return Ok(grant);
    }
    reservations.active_requests.insert(request.sim_id, request);
    reservations
        .active_portals
        .insert(request.sim_id, route.portals.clone());
    match budget {
        ReplanBudget::NewRequest => reservations.begin_request_generation(request.sim_id),
        ReplanBudget::Existing(attempts) => {
            reservations.set_replan_attempts(request.sim_id, attempts)
        }
    }
    interrupt_preempted(world, &prior_action_ids, &grant.preempted, trace);
    let mut explanation = route.explanation.clone();
    explanation.reservation_conflicts = grant.preempted.len();
    explanation.replans = reservations.replan_attempts(request.sim_id);
    trace_route(trace, request.request_tick, &explanation);
    Ok(grant)
}

fn interrupt_preempted(
    world: &mut WorldState,
    prior_action_ids: &BTreeMap<SimId, Option<ActionId>>,
    preempted: &[SimId],
    trace: &mut SimulationTrace,
) {
    for sim_id in preempted {
        let action_id = prior_action_ids.get(sim_id).copied().flatten();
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
}

/// Tick-based expiry sweep run by the movement entrypoints (TASK-101 I-10):
/// prunes entries before `now`, then releases active requests/portal plans
/// whose Sim has no movement and no remaining reservation (e.g. movement was
/// interrupted outside this table). `exclude` (the Sim this call operates
/// on) is never released by the sweep.
fn expire_stale_reservations(
    world: &WorldState,
    reservations: &mut ReservationTable,
    now: Tick,
    exclude: SimId,
) {
    reservations.expire_before(now);
    let orphaned_requests = reservations
        .active_requests
        .keys()
        .copied()
        .filter(|sim_id| {
            *sim_id != exclude
                && !world.movements.contains_key(sim_id)
                && !reservations.has_any_reservation(*sim_id)
        })
        .collect::<Vec<_>>();
    for sim_id in orphaned_requests {
        reservations.release_sim(sim_id);
    }
    let orphaned_portals = reservations
        .active_portals
        .keys()
        .copied()
        .filter(|sim_id| {
            *sim_id != exclude
                && !world.movements.contains_key(sim_id)
                && !reservations.has_any_reservation(*sim_id)
        })
        .collect::<Vec<_>>();
    for sim_id in orphaned_portals {
        reservations.active_portals.remove(&sim_id);
    }
}

pub fn advance_reserved_movement(
    world: &mut WorldState,
    reservations: &mut ReservationTable,
    sim_id: SimId,
    trace: &mut SimulationTrace,
) -> Option<bool> {
    expire_stale_reservations(world, reservations, world.time.tick, sim_id);
    let (route_len, next_step) = {
        let movement = world.movements.get(&sim_id)?;
        (movement.route.len(), movement.next_step)
    };
    if next_step >= route_len {
        // Already-finished state (single-cell or restored): completion,
        // never a stranded `None` (TASK-101 I-11).
        let completed = advance_movement(world, sim_id, trace);
        reservations.release_sim(sim_id);
        return completed.or(Some(true));
    }
    let from = *world.sim_positions.get(&sim_id)?;
    let to = world
        .movements
        .get(&sim_id)?
        .route
        .get(next_step)
        .copied()?;
    // The reserved portal is identified by the stored portal plan, not by
    // the first portal matching the endpoints, so parallel portals between
    // the same cells cannot alias (TASK-101 M-N-05). Without a stored plan
    // (movement created outside this table), fall back to the endpoint
    // portal this Sim actually reserved.
    let stored_portal = if next_step > 0 {
        reservations.active_portal(sim_id, next_step - 1)
    } else {
        None
    };
    let mut endpoint_portals = world
        .layout
        .portals
        .iter()
        .copied()
        .filter(|portal| {
            (portal.from == from && portal.to == to)
                || (portal.bidirectional && portal.from == to && portal.to == from)
        })
        .collect::<Vec<_>>();
    endpoint_portals.sort_by_key(|portal| portal.id);
    let next_tick = Tick(world.time.tick.0.saturating_add(1));
    let portal_id = stored_portal
        .or_else(|| {
            endpoint_portals
                .iter()
                .find(|portal| {
                    reservations.has_reservation(sim_id, portal.id, from, to, world.time.tick)
                        || reservations.has_reservation(sim_id, portal.id, from, to, next_tick)
                })
                .map(|portal| portal.id)
        })
        .or_else(|| endpoint_portals.first().map(|portal| portal.id));
    let portal = portal_id.and_then(|id| {
        world
            .layout
            .portals
            .iter()
            .find(|candidate| candidate.id == id)
            .copied()
    });
    let direction_matches = portal.is_some_and(|portal| {
        (portal.from == from && portal.to == to)
            || (portal.bidirectional && portal.from == to && portal.to == from)
    });
    let valid = portal.is_some_and(|portal| portal.open && direction_matches)
        && portal_id
            .is_some_and(|id| reservations.has_reservation(sim_id, id, from, to, world.time.tick));
    let still_traversing = valid
        && portal_id
            .is_some_and(|id| reservations.has_reservation(sim_id, id, from, to, next_tick));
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
                    trace.push(replatform_simulation::TraceEvent {
                        tick: world.time.tick,
                        name: "movement_replan_requested",
                        value: u64::from(next_attempt),
                    });
                    match find_route(world, replan_request) {
                        Ok(route) => {
                            if start_reserved_movement_for_replan(
                                world,
                                reservations,
                                replan_request,
                                &route,
                                trace,
                                next_attempt,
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
                                // A same-cell replan completes immediately
                                // and stores no movement.
                                return Some(!world.movements.contains_key(&sim_id));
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
        // Exhaustion must not poison future routes (TASK-101 M-N-01):
        // the next new request starts with a full budget.
        reservations.release_sim(sim_id);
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
