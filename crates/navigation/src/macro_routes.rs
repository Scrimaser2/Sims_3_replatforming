use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RouteRequest {
    pub sim_id: SimId,
    pub origin: CellId,
    pub target: CellId,
    pub object_id: Option<ObjectId>,
    pub action_id: Option<ActionId>,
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
}

impl MacroRouteLease {
    pub fn release(self, streaming: &mut StreamingState, tick: u64) {
        for region_id in self.regions {
            streaming.release_interest(region_id, tick);
        }
    }

    pub fn start_movement<'a>(
        self,
        streaming: &'a mut StreamingState,
        sim_id: SimId,
        plan: MacroRoutePlan,
        tick: u64,
        context: &mut SimulationContext,
    ) -> Result<MacroMovement<'a>, MacroRouteFailure> {
        if plan.lots.is_empty()
            || plan.links.len() + 1 != plan.lots.len()
            || plan.required_regions.is_empty()
        {
            for region_id in self.regions {
                streaming.release_interest(region_id, tick);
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
        })
    }
}

impl MacroMovement<'_> {
    pub fn current_lot(&self) -> LotId {
        self.plan.lots[self.next_lot]
    }

    pub fn advance(&mut self, context: &mut SimulationContext, tick: u64) -> Option<LotId> {
        if self.next_lot + 1 >= self.plan.lots.len() {
            return None;
        }
        self.next_lot += 1;
        self.last_tick = tick;
        let lot_id = self.current_lot();
        set_sim_lot(context, self.sim_id, lot_id);
        Some(lot_id)
    }
}

impl Drop for MacroMovement<'_> {
    fn drop(&mut self) {
        for region_id in self.regions.drain(..) {
            self.streaming.release_interest(region_id, self.last_tick);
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
                streaming.release_interest(acquired_region, tick);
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
    let lease = acquire_macro_route_lease(layout, streaming, &plan, tick)?;
    lease.start_movement(streaming, sim_id, plan, tick, context)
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
            let mut required_regions = BTreeSet::from([origin_lot.region_id, target_lot.region_id]);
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
