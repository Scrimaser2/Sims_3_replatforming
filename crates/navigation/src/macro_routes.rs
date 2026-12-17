use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RouteRequest {
    pub sim_id: SimId,
    pub origin: CellId,
    pub target: CellId,
    pub object_id: Option<ObjectId>,
    pub action_id: Option<ActionId>,
    /// Priority is `(request_tick, request_sequence, sim_id)`: earlier tick
    /// wins, then earlier sequence (request order within a tick) across
    /// Sims, then lower `sim_id` as the deterministic final tie-break
    /// (TASK-101 M-N-08).
    pub request_tick: Tick,
    pub request_sequence: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RouteFailure {
    InvalidOrigin,
    InvalidRoute,
    NoRoute,
    SearchBoundExceeded,
    ReservationBlocked,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RouteExplanation {
    pub sim_id: SimId,
    pub object_id: Option<ObjectId>,
    pub origin: CellId,
    pub target: CellId,
    pub portals: Vec<PortalId>,
    pub cells: Vec<CellId>,
    pub total_cost: u32,
    pub expanded_nodes: usize,
    pub reservation_conflicts: usize,
    pub replans: u32,
    pub failure: Option<RouteFailure>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoutePlan {
    pub cells: Vec<CellId>,
    pub portals: Vec<PortalId>,
    pub traversal_ticks: Vec<u32>,
    pub total_cost: u32,
    pub explanation: RouteExplanation,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MacroRouteRequest {
    pub origin: LotId,
    pub target: LotId,
    pub request_tick: Tick,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MacroRouteFailure {
    InvalidOrigin,
    InvalidRoute,
    RegionUnavailable,
    NoRoute,
    SearchBoundExceeded,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MacroRoutePlan {
    pub lots: Vec<LotId>,
    pub links: Vec<MacroLinkId>,
    pub required_regions: Vec<RegionId>,
    pub total_cost: u32,
    pub expanded_nodes: usize,
}

pub struct MacroRouteLease {
    regions: Vec<RegionId>,
}

pub struct MacroMovement<'a> {
    plan: MacroRoutePlan,
    streaming: &'a mut StreamingState,
    regions: Vec<RegionId>,
    sim_id: SimId,
    last_tick: u64,
    next_lot: usize,
    /// Canonical (smallest) cell of each planned lot, captured from the
    /// validated layout at start. `advance` keeps `sim_positions` and
    /// `sim_lots` consistent using this table.
    lot_cells: Vec<Option<CellId>>,
}

/// Reservations for macro links, kept separate from house portal reservations.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MacroLinkReservations {
    links: BTreeMap<MacroLinkId, (SimId, u64)>,
    active_sims: BTreeMap<SimId, u64>,
    next_reservation_id: u64,
}

impl MacroLinkReservations {
    pub fn is_empty(&self) -> bool {
        self.links.is_empty() && self.active_sims.is_empty()
    }

    pub fn release_sim(&mut self, sim_id: SimId) {
        self.links.retain(|_, (owner, _)| *owner != sim_id);
        self.active_sims.remove(&sim_id);
    }

    fn claim(&mut self, sim_id: SimId, links: &[MacroLinkId]) -> Result<u64, MacroTripFailure> {
        if self.active_sims.contains_key(&sim_id)
            || links.iter().any(|link| self.links.contains_key(link))
        {
            return Err(MacroTripFailure::ReservationBlocked);
        }
        let reservation_id = self
            .next_reservation_id
            .checked_add(1)
            .ok_or(MacroTripFailure::ReservationSequenceExhausted)?;
        self.next_reservation_id = reservation_id;
        for link in links {
            self.links.insert(*link, (sim_id, reservation_id));
        }
        self.active_sims.insert(sim_id, reservation_id);
        Ok(reservation_id)
    }

    fn owns(&self, sim_id: SimId, reservation_id: u64, links: &[MacroLinkId]) -> bool {
        self.active_sims.get(&sim_id) == Some(&reservation_id)
            && links
                .iter()
                .all(|link| self.links.get(link) == Some(&(sim_id, reservation_id)))
    }

    fn release_progress(&mut self, sim_id: SimId, reservation_id: u64, links: &[MacroLinkId]) {
        if self.active_sims.get(&sim_id) != Some(&reservation_id) {
            return;
        }
        for link in links {
            if self.links.get(link) == Some(&(sim_id, reservation_id)) {
                self.links.remove(link);
            }
        }
        self.active_sims.remove(&sim_id);
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct MacroRouteProgress {
    plan: MacroRoutePlan,
    sim_id: SimId,
    next_lot: usize,
    ready_at: u64,
    reservation_id: u64,
    finished: bool,
    regions: Vec<RegionId>,
}

impl MacroRouteProgress {
    pub fn is_complete(&self) -> bool {
        self.finished
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MacroTripFailure {
    Route(MacroRouteFailure),
    InvalidPlan,
    StaleTopology,
    InvalidLocation,
    MissingLotPosition,
    RegionUnavailable,
    ReservationBlocked,
    ReservationLost,
    ReservationSequenceExhausted,
    Interrupted,
}

/// Acquire link claims and region leases without changing canonical location.
// The five mutable/immutable owners and route identity/timing inputs have
// separate ownership boundaries; bundling their references would obscure them.
#[allow(clippy::too_many_arguments)]
pub fn start_macro_route_progress(
    layout: &DistrictLayout,
    streaming: &mut StreamingState,
    reservations: &mut MacroLinkReservations,
    world: &WorldState,
    context: &SimulationContext,
    plan: MacroRoutePlan,
    sim_id: SimId,
    tick: u64,
) -> Result<MacroRouteProgress, MacroTripFailure> {
    validate_macro_plan(layout, &plan)?;
    let origin = *plan.lots.first().ok_or(MacroTripFailure::InvalidPlan)?;
    if !world.sims.iter().any(|sim| sim.id == sim_id)
        || context.sim_lots.get(&sim_id) != Some(&origin)
        || !world.sim_positions.get(&sim_id).is_some_and(|position| {
            layout
                .lot_cells
                .get(&origin)
                .is_some_and(|cells| cells.contains(position))
        })
    {
        return Err(MacroTripFailure::InvalidLocation);
    }
    let reservation_id = reservations.claim(sim_id, &plan.links)?;
    let mut acquired = Vec::new();
    for region in &plan.required_regions {
        if streaming.acquire_interest(layout, *region, tick).is_err() {
            for acquired_region in acquired {
                let _ = streaming.release_interest(acquired_region, tick);
            }
            reservations.release_progress(sim_id, reservation_id, &plan.links);
            return Err(MacroTripFailure::RegionUnavailable);
        }
        acquired.push(*region);
    }
    Ok(MacroRouteProgress {
        ready_at: tick.saturating_add(
            plan.links
                .first()
                .and_then(|link_id| layout.macro_links.iter().find(|link| link.id == *link_id))
                .map_or(0, |link| u64::from(link.traversal_ticks)),
        ),
        plan,
        sim_id,
        next_lot: 0,
        finished: false,
        reservation_id,
        regions: acquired,
    })
}

/// Advance one macro edge after revalidating the live topology and both location references.
pub fn advance_macro_route_progress(
    layout: &DistrictLayout,
    streaming: &mut StreamingState,
    reservations: &mut MacroLinkReservations,
    world: &mut WorldState,
    context: &mut SimulationContext,
    progress: &mut MacroRouteProgress,
    tick: u64,
) -> Result<Option<LotId>, MacroTripFailure> {
    if progress.is_complete() {
        return Ok(None);
    }
    if !reservations.owns(
        progress.sim_id,
        progress.reservation_id,
        &progress.plan.links,
    ) {
        release_macro_progress(streaming, reservations, progress, tick);
        return Err(MacroTripFailure::ReservationLost);
    }
    if tick < progress.ready_at {
        return Ok(None);
    }
    if let Err(failure) = validate_macro_plan(layout, &progress.plan) {
        release_macro_progress(streaming, reservations, progress, tick);
        return Err(failure);
    }
    if progress.plan.links.is_empty() {
        progress.finished = true;
        release_macro_progress(streaming, reservations, progress, tick);
        return Ok(None);
    }
    let from = progress.plan.lots[progress.next_lot];
    let target = progress.plan.lots[progress.next_lot + 1];
    let target_cell = match layout
        .lot_cells
        .get(&target)
        .and_then(|cells| cells.iter().min().copied())
    {
        Some(cell) => cell,
        None => {
            release_macro_progress(streaming, reservations, progress, tick);
            return Err(MacroTripFailure::MissingLotPosition);
        }
    };
    if context.sim_lots.get(&progress.sim_id) != Some(&from)
        || !world.sims.iter().any(|sim| sim.id == progress.sim_id)
        || !world
            .sim_positions
            .get(&progress.sim_id)
            .is_some_and(|position| {
                layout
                    .lot_cells
                    .get(&from)
                    .is_some_and(|cells| cells.contains(position))
            })
    {
        release_macro_progress(streaming, reservations, progress, tick);
        return Err(MacroTripFailure::InvalidLocation);
    }
    if !set_sim_position(world, progress.sim_id, target_cell) {
        release_macro_progress(streaming, reservations, progress, tick);
        return Err(MacroTripFailure::InvalidLocation);
    }
    set_sim_lot(context, progress.sim_id, target);
    progress.next_lot += 1;
    if progress.next_lot >= progress.plan.links.len() {
        progress.finished = true;
        release_macro_progress(streaming, reservations, progress, tick);
    } else {
        let next_link_id = progress.plan.links[progress.next_lot];
        let duration = layout
            .macro_links
            .iter()
            .find(|link| link.id == next_link_id)
            .map_or(0, |link| u64::from(link.traversal_ticks));
        progress.ready_at = tick.saturating_add(duration);
    }
    Ok(Some(target))
}

pub fn cancel_macro_route_progress(
    streaming: &mut StreamingState,
    reservations: &mut MacroLinkReservations,
    progress: &mut MacroRouteProgress,
    tick: u64,
) {
    release_macro_progress(streaming, reservations, progress, tick);
}

fn release_macro_progress(
    streaming: &mut StreamingState,
    reservations: &mut MacroLinkReservations,
    progress: &mut MacroRouteProgress,
    tick: u64,
) {
    for region in progress.regions.drain(..) {
        let _ = streaming.release_interest(region, tick);
    }
    reservations.release_progress(
        progress.sim_id,
        progress.reservation_id,
        &progress.plan.links,
    );
}

fn validate_macro_plan(
    layout: &DistrictLayout,
    plan: &MacroRoutePlan,
) -> Result<(), MacroTripFailure> {
    if plan.lots.is_empty()
        || plan.links.len() + 1 != plan.lots.len()
        || plan.required_regions.is_empty()
        || plan.lots.iter().any(|lot| !layout.lots.contains_key(lot))
        || plan
            .required_regions
            .iter()
            .any(|region| !layout.regions.contains_key(region))
    {
        return Err(MacroTripFailure::InvalidPlan);
    }
    let mut route_cost = 0_u32;
    let mut required_regions = BTreeSet::new();
    for lot in &plan.lots {
        required_regions.insert(layout.lots[lot].region_id);
    }
    for (index, link_id) in plan.links.iter().enumerate() {
        let from = plan.lots[index];
        let to = plan.lots[index + 1];
        let Some(link) = layout.macro_links.iter().find(|link| {
            link.id == *link_id
                && link.open
                && ((link.from_lot == from && link.to_lot == to)
                    || (link.bidirectional && link.from_lot == to && link.to_lot == from))
        }) else {
            return Err(MacroTripFailure::StaleTopology);
        };
        route_cost = route_cost.saturating_add(link.traversal_ticks);
        required_regions.insert(link.region_id);
    }
    if route_cost != plan.total_cost
        || required_regions.into_iter().collect::<Vec<_>>() != plan.required_regions
    {
        return Err(MacroTripFailure::StaleTopology);
    }
    if plan.lots.iter().any(|lot| {
        layout
            .lot_cells
            .get(lot)
            .is_none_or(|cells| cells.is_empty())
    }) {
        return Err(MacroTripFailure::MissingLotPosition);
    }
    Ok(())
}

impl MacroRouteLease {
    pub fn release(self, streaming: &mut StreamingState, tick: u64) {
        for region_id in self.regions {
            let _ = streaming.release_interest(region_id, tick);
        }
    }

    pub fn start_movement<'a>(
        self,
        layout: &DistrictLayout,
        streaming: &'a mut StreamingState,
        sim_id: SimId,
        plan: MacroRoutePlan,
        tick: u64,
        context: &mut SimulationContext,
    ) -> Result<MacroMovement<'a>, MacroRouteFailure> {
        // Reject a malformed or stale plan before touching canonical state
        // (M-N-06), releasing this lease's region interests on the error path.
        if let Err(failure) = validate_macro_plan(layout, &plan).map_err(|failure| match failure {
            MacroTripFailure::Route(route) => route,
            _ => MacroRouteFailure::InvalidRoute,
        }) {
            for region_id in self.regions {
                let _ = streaming.release_interest(region_id, tick);
            }
            return Err(failure);
        }
        let lot_cells = plan
            .lots
            .iter()
            .map(|lot| {
                layout
                    .lot_cells
                    .get(lot)
                    .and_then(|cells| cells.iter().min().copied())
            })
            .collect::<Vec<_>>();
        if lot_cells.iter().any(Option::is_none) {
            for region_id in self.regions {
                let _ = streaming.release_interest(region_id, tick);
            }
            return Err(MacroRouteFailure::InvalidRoute);
        }
        set_sim_lot(context, sim_id, plan.lots[0]);
        Ok(MacroMovement {
            plan,
            streaming,
            regions: self.regions,
            sim_id,
            last_tick: tick,
            next_lot: 0,
            lot_cells,
        })
    }
}

impl MacroMovement<'_> {
    pub fn current_lot(&self) -> LotId {
        self.plan.lots[self.next_lot]
    }

    /// Advances one macro link, keeping the Sim's lot and position together.
    ///
    /// The plan is validated at start; this method refuses to advance if the
    /// Sim's canonical lot drifted from the route, and it places the Sim on
    /// the canonical (smallest) cell of the entered lot. `MacroRouteProgress`
    /// remains the preferred API because it also reserves macro links and
    /// revalidates live topology on every edge.
    pub fn advance(
        &mut self,
        world: &mut WorldState,
        context: &mut SimulationContext,
        tick: u64,
    ) -> Option<LotId> {
        if self.next_lot + 1 >= self.plan.lots.len() {
            return None;
        }
        if context.sim_lots.get(&self.sim_id).copied() != Some(self.current_lot()) {
            return None;
        }
        let next_lot = self.plan.lots[self.next_lot + 1];
        let cell = self.lot_cells.get(self.next_lot + 1).copied().flatten()?;
        if !set_sim_position(world, self.sim_id, cell) {
            return None;
        }
        self.next_lot += 1;
        self.last_tick = tick;
        set_sim_lot(context, self.sim_id, next_lot);
        Some(next_lot)
    }
}

impl Drop for MacroMovement<'_> {
    fn drop(&mut self) {
        for region_id in self.regions.drain(..) {
            let _ = self.streaming.release_interest(region_id, self.last_tick);
        }
    }
}

pub(crate) fn acquire_macro_route_lease(
    layout: &DistrictLayout,
    streaming: &mut StreamingState,
    plan: &MacroRoutePlan,
    tick: u64,
) -> Result<MacroRouteLease, MacroRouteFailure> {
    let mut acquired = Vec::new();
    for region_id in &plan.required_regions {
        if streaming
            .acquire_interest(layout, *region_id, tick)
            .is_err()
        {
            for acquired_region in acquired {
                let _ = streaming.release_interest(acquired_region, tick);
            }
            return Err(MacroRouteFailure::RegionUnavailable);
        }
        acquired.push(*region_id);
    }
    Ok(MacroRouteLease { regions: acquired })
}

pub fn start_macro_movement<'a>(
    layout: &DistrictLayout,
    streaming: &'a mut StreamingState,
    plan: MacroRoutePlan,
    sim_id: SimId,
    tick: u64,
    context: &mut SimulationContext,
) -> Result<MacroMovement<'a>, MacroRouteFailure> {
    validate_macro_plan(layout, &plan).map_err(|failure| match failure {
        MacroTripFailure::Route(route) => route,
        _ => MacroRouteFailure::InvalidRoute,
    })?;
    let lease = acquire_macro_route_lease(layout, streaming, &plan, tick)?;
    lease.start_movement(layout, streaming, sim_id, plan, tick, context)
}

pub fn find_macro_route(
    layout: &DistrictLayout,
    streaming: &StreamingState,
    request: MacroRouteRequest,
) -> Result<MacroRoutePlan, MacroRouteFailure> {
    let origin_lot = layout
        .lots
        .get(&request.origin)
        .ok_or(MacroRouteFailure::InvalidOrigin)?;
    let target_lot = layout
        .lots
        .get(&request.target)
        .ok_or(MacroRouteFailure::InvalidOrigin)?;
    if !streaming.is_loaded(origin_lot.region_id) || !streaming.is_loaded(target_lot.region_id) {
        return Err(MacroRouteFailure::RegionUnavailable);
    }
    if request.origin == request.target {
        return Ok(MacroRoutePlan {
            lots: vec![request.origin],
            links: Vec::new(),
            required_regions: vec![origin_lot.region_id],
            total_cost: 0,
            expanded_nodes: 0,
        });
    }

    let mut open = vec![(0_u32, request.origin)];
    let mut best_cost = BTreeMap::from([(request.origin, 0_u32)]);
    let mut came_from = BTreeMap::<LotId, (LotId, MacroLinkId)>::new();
    let mut expanded_nodes = 0;

    while !open.is_empty() {
        open.sort_by_key(|(cost, lot)| (*cost, *lot));
        let (cost, current) = open.remove(0);
        if best_cost.get(&current).is_some_and(|known| *known < cost) {
            continue;
        }
        expanded_nodes += 1;
        if expanded_nodes > DEFAULT_EXPANSION_BOUND {
            return Err(MacroRouteFailure::SearchBoundExceeded);
        }
        if current == request.target {
            let mut lots = vec![current];
            let mut links = Vec::new();
            let mut cursor = current;
            while let Some((previous, link_id)) = came_from.get(&cursor).copied() {
                lots.push(previous);
                links.push(link_id);
                cursor = previous;
            }
            lots.reverse();
            links.reverse();
            let mut required_regions = lots
                .iter()
                .filter_map(|lot_id| layout.lots.get(lot_id).map(|lot| lot.region_id))
                .collect::<BTreeSet<_>>();
            for link_id in &links {
                if let Some(link) = layout.macro_links.iter().find(|link| link.id == *link_id) {
                    required_regions.insert(link.region_id);
                }
            }
            return Ok(MacroRoutePlan {
                lots,
                links,
                required_regions: required_regions.into_iter().collect(),
                total_cost: cost,
                expanded_nodes,
            });
        }

        let mut neighbors = layout.macro_neighbors(current).collect::<Vec<_>>();
        neighbors.sort_by_key(|link| link.id);
        for link in neighbors {
            if !streaming.is_loaded(link.region_id) {
                continue;
            }
            let next = if link.from_lot == current {
                link.to_lot
            } else {
                link.from_lot
            };
            let Some(next_lot) = layout.lots.get(&next) else {
                continue;
            };
            if !streaming.is_loaded(next_lot.region_id) {
                continue;
            }
            let next_cost = cost.saturating_add(link.traversal_ticks);
            if best_cost
                .get(&next)
                .is_some_and(|known| *known <= next_cost)
            {
                continue;
            }
            best_cost.insert(next, next_cost);
            came_from.insert(next, (current, link.id));
            open.push((next_cost, next));
        }
    }

    let _ = request.request_tick;
    Err(MacroRouteFailure::NoRoute)
}
