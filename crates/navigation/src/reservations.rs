use super::*;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReservationGrant {
    pub preempted: Vec<SimId>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct OpenNode {
    cell: CellId,
    cost: u32,
    estimate: u32,
}

pub fn find_route(
    world: &WorldState,
    request: RouteRequest,
) -> Result<RoutePlan, RouteExplanation> {
    if request.origin == request.target {
        return Ok(RoutePlan {
            cells: vec![request.origin],
            portals: Vec::new(),
            traversal_ticks: Vec::new(),
            total_cost: 0,
            explanation: RouteExplanation {
                sim_id: request.sim_id,
                object_id: request.object_id,
                origin: request.origin,
                target: request.target,
                portals: Vec::new(),
                cells: vec![request.origin],
                total_cost: 0,
                expanded_nodes: 0,
                reservation_conflicts: 0,
                replans: 0,
                failure: None,
            },
        });
    }

    let heuristic = reverse_costs(world, request.target);
    let mut open = vec![OpenNode {
        cell: request.origin,
        cost: 0,
        estimate: heuristic.get(&request.origin).copied().unwrap_or(0),
    }];
    let mut best_cost = BTreeMap::from([(request.origin, 0_u32)]);
    let mut came_from = BTreeMap::<CellId, (CellId, PortalId)>::new();
    let mut expanded_nodes = 0;

    while !open.is_empty() {
        open.sort_by_key(|node| (node.estimate, node.cost, node.cell));
        let current = open.remove(0);
        expanded_nodes += 1;
        if expanded_nodes > DEFAULT_EXPANSION_BOUND {
            return Err(explanation_for_failure(
                request,
                expanded_nodes,
                RouteFailure::SearchBoundExceeded,
            ));
        }
        if current.cell == request.target {
            return Ok(build_route(
                world,
                request,
                current.cost,
                expanded_nodes,
                &came_from,
            ));
        }

        let mut neighbors = world
            .layout
            .cell_neighbors(current.cell)
            .collect::<Vec<_>>();
        neighbors.sort_by_key(|portal| portal.id);
        for portal in neighbors {
            let (next, portal_cost) = if portal.from == current.cell {
                (portal.to, portal.traversal_ticks)
            } else {
                (portal.from, portal.traversal_ticks)
            };
            let next_cost = current.cost.saturating_add(portal_cost);
            if best_cost
                .get(&next)
                .is_some_and(|known| *known <= next_cost)
            {
                continue;
            }
            best_cost.insert(next, next_cost);
            came_from.insert(next, (current.cell, portal.id));
            open.push(OpenNode {
                cell: next,
                cost: next_cost,
                estimate: next_cost.saturating_add(heuristic.get(&next).copied().unwrap_or(0)),
            });
        }
    }

    Err(explanation_for_failure(
        request,
        expanded_nodes,
        RouteFailure::NoRoute,
    ))
}

fn reverse_costs(world: &WorldState, target: CellId) -> BTreeMap<CellId, u32> {
    let mut distances = BTreeMap::from([(target, 0_u32)]);
    let mut frontier = vec![(0_u32, target)];
    while !frontier.is_empty() {
        frontier.sort_by_key(|(cost, cell)| (*cost, *cell));
        let (cost, current) = frontier.remove(0);
        if distances.get(&current).is_some_and(|known| *known < cost) {
            continue;
        }
        for portal in world.layout.portals.iter().copied().filter(|portal| {
            portal.open
                && (portal.to == current || (portal.bidirectional && portal.from == current))
        }) {
            let previous = if portal.to == current {
                portal.from
            } else {
                portal.to
            };
            let next_cost = cost.saturating_add(portal.traversal_ticks);
            if distances
                .get(&previous)
                .is_some_and(|known| *known <= next_cost)
            {
                continue;
            }
            distances.insert(previous, next_cost);
            frontier.push((next_cost, previous));
        }
    }
    distances
}

fn build_route(
    world: &WorldState,
    request: RouteRequest,
    total_cost: u32,
    expanded_nodes: usize,
    came_from: &BTreeMap<CellId, (CellId, PortalId)>,
) -> RoutePlan {
    let mut cells = vec![request.target];
    let mut portals = Vec::new();
    let mut current = request.target;
    while current != request.origin {
        let (previous, portal) = came_from[&current];
        portals.push(portal);
        cells.push(previous);
        current = previous;
    }
    cells.reverse();
    portals.reverse();
    let traversal_ticks = portals
        .iter()
        .map(|portal_id| {
            world
                .layout
                .portals
                .iter()
                .find(|portal| portal.id == *portal_id)
                .map_or(1, |portal| portal.traversal_ticks.max(1))
        })
        .collect::<Vec<_>>();
    RoutePlan {
        cells: cells.clone(),
        portals: portals.clone(),
        traversal_ticks,
        total_cost,
        explanation: RouteExplanation {
            sim_id: request.sim_id,
            object_id: request.object_id,
            origin: request.origin,
            target: request.target,
            portals,
            cells,
            total_cost,
            expanded_nodes,
            reservation_conflicts: 0,
            replans: 0,
            failure: None,
        },
    }
}

fn explanation_for_failure(
    request: RouteRequest,
    expanded_nodes: usize,
    failure: RouteFailure,
) -> RouteExplanation {
    RouteExplanation {
        sim_id: request.sim_id,
        object_id: request.object_id,
        origin: request.origin,
        target: request.target,
        portals: Vec::new(),
        cells: Vec::new(),
        total_cost: 0,
        expanded_nodes,
        reservation_conflicts: 0,
        replans: 0,
        failure: Some(failure),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Reservation {
    pub sim_id: SimId,
    pub portal_id: PortalId,
    pub from: CellId,
    pub to: CellId,
    pub tick: Tick,
    pub request_tick: Tick,
    pub request_sequence: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct OccupancyReservation {
    sim_id: SimId,
    cell: CellId,
    tick: Tick,
    request_tick: Tick,
    request_sequence: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Default)]
pub struct ReservationTable {
    reservations: Vec<Reservation>,
    occupancy: Vec<OccupancyReservation>,
    pub(crate) active_requests: BTreeMap<SimId, RouteRequest>,
    pub(crate) replan_attempts: BTreeMap<SimId, u32>,
}

impl ReservationTable {
    pub fn reservations(&self) -> &[Reservation] {
        &self.reservations
    }

    pub fn has_reservation(
        &self,
        sim_id: SimId,
        portal_id: PortalId,
        from: CellId,
        to: CellId,
        tick: Tick,
    ) -> bool {
        self.reservations.iter().any(|reservation| {
            reservation.sim_id == sim_id
                && reservation.portal_id == portal_id
                && reservation.from == from
                && reservation.to == to
                && reservation.tick == tick
        })
    }

    pub(crate) fn active_request(&self, sim_id: SimId) -> Option<RouteRequest> {
        self.active_requests.get(&sim_id).copied()
    }

    pub(crate) fn replan_attempts(&self, sim_id: SimId) -> u32 {
        self.replan_attempts.get(&sim_id).copied().unwrap_or(0)
    }

    pub fn try_reserve(
        &mut self,
        request: RouteRequest,
        route: &RoutePlan,
        start_tick: Tick,
    ) -> Result<ReservationGrant, RouteFailure> {
        if route.cells.len() != route.portals.len() + 1
            || route.traversal_ticks.len() != route.portals.len()
        {
            return Err(RouteFailure::InvalidRoute);
        }
        let mut requested = Vec::with_capacity(route.portals.len());
        let mut reservation_tick = start_tick;
        for (index, portal_id) in route.portals.iter().copied().enumerate() {
            let from = route.cells[index];
            let to = route.cells[index + 1];
            let duration = route.traversal_ticks[index].max(1);
            for offset in 0..duration {
                requested.push(Reservation {
                    sim_id: request.sim_id,
                    portal_id,
                    from,
                    to,
                    tick: Tick(reservation_tick.0 + u64::from(offset)),
                    request_tick: request.request_tick,
                    request_sequence: request.request_sequence,
                });
            }
            reservation_tick = Tick(reservation_tick.0 + u64::from(duration));
        }
        let requested_occupancy = route
            .cells
            .iter()
            .copied()
            .skip(1)
            .enumerate()
            .scan(start_tick, |arrival_tick, (index, cell)| {
                let duration = route.traversal_ticks[index].max(1);
                *arrival_tick = Tick(arrival_tick.0 + u64::from(duration));
                Some(OccupancyReservation {
                    sim_id: request.sim_id,
                    cell,
                    tick: *arrival_tick,
                    request_tick: request.request_tick,
                    request_sequence: request.request_sequence,
                })
            })
            .collect::<Vec<_>>();
        let incoming_priority = (
            request.request_tick,
            request.sim_id,
            request.request_sequence,
        );
        let conflicting_reservations = self
            .reservations
            .iter()
            .filter(|existing| {
                existing.sim_id != request.sim_id
                    && requested.iter().any(|candidate| {
                        candidate.tick == existing.tick && candidate.portal_id == existing.portal_id
                    })
            })
            .any(|existing| {
                (
                    existing.request_tick,
                    existing.sim_id,
                    existing.request_sequence,
                ) <= incoming_priority
            });
        let conflicting_occupancy = self
            .occupancy
            .iter()
            .filter(|existing| {
                existing.sim_id != request.sim_id
                    && requested_occupancy.iter().any(|candidate| {
                        candidate.tick == existing.tick && candidate.cell == existing.cell
                    })
            })
            .any(|existing| {
                (
                    existing.request_tick,
                    existing.sim_id,
                    existing.request_sequence,
                ) <= incoming_priority
            });
        if conflicting_reservations || conflicting_occupancy {
            return Err(RouteFailure::ReservationBlocked);
        }
        let mut preempted = Vec::new();
        for existing in &self.reservations {
            let conflicts = existing.sim_id != request.sim_id
                && requested.iter().any(|candidate| {
                    candidate.tick == existing.tick && candidate.portal_id == existing.portal_id
                });
            if conflicts && !preempted.contains(&existing.sim_id) {
                preempted.push(existing.sim_id);
            }
        }
        for existing in &self.occupancy {
            let conflicts = existing.sim_id != request.sim_id
                && requested_occupancy.iter().any(|candidate| {
                    candidate.tick == existing.tick && candidate.cell == existing.cell
                });
            if conflicts && !preempted.contains(&existing.sim_id) {
                preempted.push(existing.sim_id);
            }
        }
        self.reservations.retain(|existing| {
            existing.sim_id == request.sim_id
                || !requested.iter().any(|candidate| {
                    candidate.tick == existing.tick && candidate.portal_id == existing.portal_id
                })
        });
        self.occupancy.retain(|existing| {
            existing.sim_id == request.sim_id
                || !requested_occupancy.iter().any(|candidate| {
                    candidate.tick == existing.tick && candidate.cell == existing.cell
                })
        });
        self.reservations.extend(requested);
        self.occupancy.extend(requested_occupancy);
        self.reservations.sort_by_key(|reservation| {
            (reservation.tick, reservation.portal_id, reservation.sim_id)
        });
        preempted.sort();
        Ok(ReservationGrant { preempted })
    }

    pub fn release_sim(&mut self, sim_id: SimId) {
        self.reservations
            .retain(|reservation| reservation.sim_id != sim_id);
        self.occupancy
            .retain(|reservation| reservation.sim_id != sim_id);
        self.active_requests.remove(&sim_id);
        self.replan_attempts.remove(&sim_id);
    }
}
