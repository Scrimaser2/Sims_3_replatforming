use super::*;
use replatform_world::Portal;

/// Unified traversal duration for cost, heuristic and reservation windows:
/// a portal always occupies at least one tick (TASK-101 M-N-04).
pub(crate) fn traversal_duration(traversal_ticks: u32) -> u32 {
    traversal_ticks.max(1)
}

/// Request priority (TASK-101 M-N-08): smaller is higher priority.
/// Order is `(request_tick, request_sequence, sim_id)` — earlier tick first,
/// then earlier sequence across Sims at the same tick, then lower `sim_id`.
pub(crate) fn request_priority(
    request_tick: Tick,
    request_sequence: u64,
    sim_id: SimId,
) -> (Tick, u64, SimId) {
    (request_tick, request_sequence, sim_id)
}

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
        // Stale open entries (a cheaper entry for this cell was pushed
        // later) must not consume the expansion bound (TASK-101 M-N-02).
        if best_cost
            .get(&current.cell)
            .is_some_and(|known| current.cost > *known)
        {
            continue;
        }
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
                (portal.to, traversal_duration(portal.traversal_ticks))
            } else {
                (portal.from, traversal_duration(portal.traversal_ticks))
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
    reverse_costs_with_limit(world, target, MAX_REVERSE_COST_EXPANSIONS)
}

/// Exact reverse distances to `target` for at most `limit` settled cells.
///
/// Only settled (expanded) cells are returned; reaching the bound leaves the
/// remaining cells without a heuristic entry, which `find_route` treats as
/// `0`. The heuristic therefore bounds its work (TASK-101 M-N-03) while the
/// A* search itself still decides the route.
pub(crate) fn reverse_costs_with_limit(
    world: &WorldState,
    target: CellId,
    limit: usize,
) -> BTreeMap<CellId, u32> {
    // Predecessor adjacency is built once per call instead of scanning every
    // portal for every settled cell.
    let mut predecessors = BTreeMap::<CellId, Vec<Portal>>::new();
    for portal in world
        .layout
        .portals
        .iter()
        .copied()
        .filter(|portal| portal.open)
    {
        predecessors.entry(portal.to).or_default().push(portal);
        if portal.bidirectional {
            predecessors.entry(portal.from).or_default().push(portal);
        }
    }
    for portal_list in predecessors.values_mut() {
        portal_list.sort_by_key(|portal| portal.id);
    }

    let mut tentative = BTreeMap::from([(target, 0_u32)]);
    let mut settled = BTreeMap::new();
    let mut frontier = vec![(0_u32, target)];
    while !frontier.is_empty() {
        frontier.sort_by_key(|(cost, cell)| (*cost, *cell));
        let (cost, current) = frontier.remove(0);
        if settled.contains_key(&current) {
            continue;
        }
        if tentative.get(&current).is_some_and(|known| *known < cost) {
            continue;
        }
        if settled.len() >= limit {
            break;
        }
        settled.insert(current, cost);
        let Some(previous_portals) = predecessors.get(&current) else {
            continue;
        };
        for portal in previous_portals {
            let previous = if portal.to == current {
                portal.from
            } else {
                portal.to
            };
            let next_cost = cost.saturating_add(traversal_duration(portal.traversal_ticks));
            if tentative
                .get(&previous)
                .is_some_and(|known| *known <= next_cost)
            {
                continue;
            }
            tentative.insert(previous, next_cost);
            frontier.push((next_cost, previous));
        }
    }
    settled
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
                .map_or(1, |portal| traversal_duration(portal.traversal_ticks))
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

/// Portal and occupancy reservations owned per Sim.
///
/// Occupancy model (TASK-101 M-N-05): a moving Sim claims its origin cell at
/// the departure tick and each entered cell at its arrival tick, exclusively
/// against other moving Sims at the same tick. Portal reservations claim a
/// specific `PortalId` for every traversal tick, so parallel portals between
/// the same cells never alias. Standing Sims (no active route) hold no table
/// entry: this table has no world-position input, and entering a standing
/// Sim's cell is an allowed interaction pattern — standing occupancy is
/// therefore explicitly outside this table's contract.
///
/// Lifecycle: `release_sim` (idempotent) and preemption in `try_reserve`
/// clear *all* state of a Sim (portal/occupancy reservations, active
/// request, portal plan, replan budget/generation). `expire_before` prunes
/// time-expired entries; the movement entrypoints additionally release
/// active requests whose Sim has neither a movement nor any reservation.
#[derive(Clone, Debug, Eq, PartialEq, Default)]
pub struct ReservationTable {
    reservations: Vec<Reservation>,
    occupancy: Vec<OccupancyReservation>,
    pub(crate) active_requests: BTreeMap<SimId, RouteRequest>,
    /// `(generation, attempts)`; attempts from an older generation are stale.
    pub(crate) replan_attempts: BTreeMap<SimId, (u64, u32)>,
    pub(crate) request_generations: BTreeMap<SimId, u64>,
    /// Planned `PortalId` per step index for each active movement. This is
    /// the navigation-side equivalent of carrying a `PortalId` in
    /// `MovementState` for reserved movement (TASK-101 M-N-05).
    pub(crate) active_portals: BTreeMap<SimId, Vec<PortalId>>,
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

    pub(crate) fn has_any_reservation(&self, sim_id: SimId) -> bool {
        self.reservations
            .iter()
            .any(|reservation| reservation.sim_id == sim_id)
            || self
                .occupancy
                .iter()
                .any(|reservation| reservation.sim_id == sim_id)
    }

    pub(crate) fn active_portal(&self, sim_id: SimId, step_index: usize) -> Option<PortalId> {
        self.active_portals
            .get(&sim_id)
            .and_then(|portals| portals.get(step_index).copied())
    }

    pub(crate) fn active_request(&self, sim_id: SimId) -> Option<RouteRequest> {
        self.active_requests.get(&sim_id).copied()
    }

    /// Replan attempts for the Sim's current request generation. Attempts
    /// recorded under an older generation (previous request) count as zero.
    pub(crate) fn replan_attempts(&self, sim_id: SimId) -> u32 {
        let generation = self.request_generations.get(&sim_id).copied().unwrap_or(0);
        self.replan_attempts
            .get(&sim_id)
            .and_then(|(tagged, attempts)| (*tagged == generation).then_some(*attempts))
            .unwrap_or(0)
    }

    pub(crate) fn set_replan_attempts(&mut self, sim_id: SimId, attempts: u32) {
        let generation = self.request_generations.get(&sim_id).copied().unwrap_or(0);
        self.replan_attempts.insert(sim_id, (generation, attempts));
    }

    /// Starts a new request generation with a full replan budget
    /// (TASK-101 M-N-01).
    pub(crate) fn begin_request_generation(&mut self, sim_id: SimId) {
        let generation = self
            .request_generations
            .get(&sim_id)
            .copied()
            .unwrap_or(0)
            .saturating_add(1);
        self.request_generations.insert(sim_id, generation);
        self.replan_attempts.insert(sim_id, (generation, 0));
    }

    fn clear_sim_state(&mut self, sim_id: SimId) {
        self.reservations
            .retain(|reservation| reservation.sim_id != sim_id);
        self.occupancy
            .retain(|reservation| reservation.sim_id != sim_id);
        self.active_requests.remove(&sim_id);
        self.replan_attempts.remove(&sim_id);
        self.request_generations.remove(&sim_id);
        self.active_portals.remove(&sim_id);
    }

    /// Removes portal/occupancy entries with `tick < before` and returns how
    /// many entries were removed. Active requests are left in place; the
    /// movement entrypoints release requests left without any reservation or
    /// movement. Repeated calls are harmless.
    pub fn expire_before(&mut self, before: Tick) -> usize {
        let total_before = self.reservations.len() + self.occupancy.len();
        self.reservations
            .retain(|reservation| reservation.tick >= before);
        self.occupancy
            .retain(|reservation| reservation.tick >= before);
        total_before - (self.reservations.len() + self.occupancy.len())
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
        // Build the complete request with checked tick arithmetic first, so
        // an overflowing route fails typedly without mutating the table
        // (TASK-101 M-N-04).
        let mut requested = Vec::with_capacity(route.portals.len());
        let mut reservation_tick = start_tick;
        for (index, portal_id) in route.portals.iter().copied().enumerate() {
            let from = route.cells[index];
            let to = route.cells[index + 1];
            let duration = traversal_duration(route.traversal_ticks[index]);
            for offset in 0..duration {
                let tick = reservation_tick
                    .0
                    .checked_add(u64::from(offset))
                    .ok_or(RouteFailure::InvalidRoute)?;
                requested.push(Reservation {
                    sim_id: request.sim_id,
                    portal_id,
                    from,
                    to,
                    tick: Tick(tick),
                    request_tick: request.request_tick,
                    request_sequence: request.request_sequence,
                });
            }
            reservation_tick = Tick(
                reservation_tick
                    .0
                    .checked_add(u64::from(duration))
                    .ok_or(RouteFailure::InvalidRoute)?,
            );
        }
        // Occupancy: origin cell at the departure tick, then each entered
        // cell at its arrival tick (TASK-101 M-N-05).
        let mut requested_occupancy = Vec::with_capacity(route.cells.len());
        let mut arrival_tick = start_tick;
        for (index, cell) in route.cells.iter().copied().enumerate() {
            if index > 0 {
                arrival_tick = Tick(
                    arrival_tick
                        .0
                        .checked_add(u64::from(traversal_duration(
                            route.traversal_ticks[index - 1],
                        )))
                        .ok_or(RouteFailure::InvalidRoute)?,
                );
            }
            requested_occupancy.push(OccupancyReservation {
                sim_id: request.sim_id,
                cell,
                tick: arrival_tick,
                request_tick: request.request_tick,
                request_sequence: request.request_sequence,
            });
        }
        let incoming_priority = request_priority(
            request.request_tick,
            request.request_sequence,
            request.sim_id,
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
                request_priority(
                    existing.request_tick,
                    existing.request_sequence,
                    existing.sim_id,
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
                request_priority(
                    existing.request_tick,
                    existing.request_sequence,
                    existing.sim_id,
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
        // Preemption clears ALL reservation/request/replan state of each
        // preempted Sim, not only the exact conflicting entries, so no
        // participant stays busy forever (TASK-101 I-10).
        for sim_id in &preempted {
            self.clear_sim_state(*sim_id);
        }
        // A new grant also replaces the requesting Sim's own previous plan.
        self.reservations
            .retain(|existing| existing.sim_id != request.sim_id);
        self.occupancy
            .retain(|existing| existing.sim_id != request.sim_id);
        self.reservations.extend(requested);
        self.occupancy.extend(requested_occupancy);
        self.reservations.sort_by_key(|reservation| {
            (reservation.tick, reservation.portal_id, reservation.sim_id)
        });
        preempted.sort();
        Ok(ReservationGrant { preempted })
    }

    /// Releases every reservation-table resource owned by `sim_id`.
    /// Repeated release (including for unknown Sims) is harmless.
    pub fn release_sim(&mut self, sim_id: SimId) {
        self.clear_sim_state(sim_id);
    }
}
