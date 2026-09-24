use super::*;

pub fn trace_route(trace: &mut SimulationTrace, tick: Tick, explanation: &RouteExplanation) {
    if let Some(object_id) = explanation.object_id {
        trace.push(replatform_simulation::TraceEvent {
            tick,
            name: "route_object",
            value: object_id.0,
        });
    }
    trace.push(replatform_simulation::TraceEvent {
        tick,
        name: "route_expanded_nodes",
        value: explanation.expanded_nodes as u64,
    });
    trace.push(replatform_simulation::TraceEvent {
        tick,
        name: "route_conflicts",
        value: explanation.reservation_conflicts as u64,
    });
    trace.push(replatform_simulation::TraceEvent {
        tick,
        name: "route_replans",
        value: explanation.replans as u64,
    });
    if let Some(failure) = explanation.failure {
        trace.push(replatform_simulation::TraceEvent {
            tick,
            name: "route_failed",
            value: failure as u64,
        });
    } else {
        trace.push(replatform_simulation::TraceEvent {
            tick,
            name: "route_selected",
            value: explanation.sim_id.0,
        });
    }
}

pub fn trace_route_failure(
    trace: &mut SimulationTrace,
    request: RouteRequest,
    expanded_nodes: usize,
    failure: RouteFailure,
) {
    let explanation = RouteExplanation {
        sim_id: request.sim_id,
        object_id: request.object_id,
        origin: request.origin,
        target: request.target,
        portals: Vec::new(),
        cells: Vec::new(),
        total_cost: 0,
        expanded_nodes,
        reservation_conflicts: usize::from(failure == RouteFailure::ReservationBlocked),
        replans: 0,
        failure: Some(failure),
    };
    trace_route(trace, request.request_tick, &explanation);
}
