//! Bounded opt-in home/public-lot navigation scenario.

use crate::{build_alpha_neighborhood, AlphaNeighborhoodFixture, AlphaNeighborhoodManifest};
use replatform_navigation::{
    advance_macro_route_progress, cancel_macro_route_progress, find_macro_route,
    start_macro_route_progress, MacroLinkReservations, MacroRouteProgress, MacroRouteRequest,
    MacroTripFailure,
};
use replatform_simulation::{LotId, SimId};
use replatform_world::{MacroLink, MacroLinkId, ZoneKind};

const MAX_ROUTINE_TICKS: u64 = 128;
const MAX_ROUTINE_RETRIES: u8 = 2;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HouseholdRoutineReport {
    pub sim_id: SimId,
    pub home: LotId,
    pub public_lot: LotId,
    pub visited_lots: Vec<LotId>,
    pub terminal_failure: Option<MacroTripFailure>,
    pub reservations_released: bool,
    pub leases_released: bool,
    pub movement_complete: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HouseholdRoutineStep {
    Running,
    Completed,
    Failed(MacroTripFailure),
}

/// Owns a household trip across caller-driven scheduler ticks.
pub struct HouseholdRoutineSession {
    fixture: AlphaNeighborhoodFixture,
    sim_id: SimId,
    home: LotId,
    public_lot: LotId,
    visited_lots: Vec<LotId>,
    destination_index: usize,
    retries: u8,
    progress: Option<MacroRouteProgress>,
    reservations: MacroLinkReservations,
    terminal_failure: Option<MacroTripFailure>,
    finalized: bool,
}

impl HouseholdRoutineSession {
    pub fn new(manifest: AlphaNeighborhoodManifest) -> Result<Self, &'static str> {
        let mut fixture = build_alpha_neighborhood(manifest).map_err(|_| "fixture_invalid")?;
        let sim_id = SimId(1);
        let household = fixture
            .world
            .sims
            .iter()
            .find(|sim| sim.id == sim_id)
            .ok_or("sim_missing")?
            .household;
        let home = *fixture
            .context
            .household_homes
            .get(&household)
            .ok_or("home_missing")?;
        let public_lot = fixture
            .district
            .lots
            .iter()
            .find_map(|(id, lot)| {
                fixture
                    .district
                    .zones
                    .get(&lot.zone_id)
                    .is_some_and(|zone| zone.kind == ZoneKind::Public)
                    .then_some(*id)
            })
            .ok_or("public_lot_missing")?;

        let home_cells = fixture
            .district
            .buildings
            .values()
            .find(|building| building.lot_id == home)
            .map(|building| {
                building
                    .layout
                    .portals
                    .iter()
                    .flat_map(|portal| [portal.from, portal.to])
                    .collect::<std::collections::BTreeSet<_>>()
                    .into_iter()
                    .collect::<Vec<_>>()
            })
            .filter(|cells: &Vec<_>| !cells.is_empty())
            .ok_or("home_cells_missing")?;
        let public_cell = replatform_world::CellId(10_000);
        fixture.district.lot_cells.insert(home, home_cells);
        fixture
            .district
            .lot_cells
            .insert(public_lot, vec![public_cell]);
        let home_region = fixture
            .district
            .lots
            .get(&home)
            .ok_or("home_lot_missing")?
            .region_id;
        fixture.district.macro_links.push(MacroLink {
            id: MacroLinkId(10_000),
            from_lot: home,
            to_lot: public_lot,
            traversal_ticks: 1,
            open: true,
            bidirectional: true,
            region_id: home_region,
        });
        let public_region = fixture
            .district
            .lots
            .get(&public_lot)
            .ok_or("public_lot_missing")?
            .region_id;
        for region_id in [home_region, public_region]
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
        {
            let region = fixture
                .district
                .regions
                .get_mut(&region_id)
                .ok_or("macro_link_region_missing")?;
            region.macro_link_ids.push(MacroLinkId(10_000));
            region.macro_link_ids.sort_unstable();
            region.macro_link_ids.dedup();
        }
        crate::validate_alpha_neighborhood(&fixture).map_err(|_| "fixture_invalid")?;
        let origin_cell = *fixture
            .world
            .sim_positions
            .get(&sim_id)
            .ok_or("position_missing")?;
        if !fixture.district.lot_cells[&home].contains(&origin_cell) {
            return Err("position_not_in_home");
        }

        Ok(Self {
            fixture,
            sim_id,
            home,
            public_lot,
            visited_lots: vec![home],
            destination_index: 0,
            retries: 0,
            progress: None,
            reservations: MacroLinkReservations::default(),
            terminal_failure: None,
            finalized: false,
        })
    }

    /// Advance at most one route edge or wait interval; progress persists between calls.
    pub fn step(&mut self) -> HouseholdRoutineStep {
        if let Some(failure) = self.terminal_failure {
            return HouseholdRoutineStep::Failed(failure);
        }
        if self.destination_index >= 2 {
            return HouseholdRoutineStep::Completed;
        }
        let tick = self.fixture.world.time.tick.0;
        if tick >= MAX_ROUTINE_TICKS {
            let failure = MacroTripFailure::Route(
                replatform_navigation::MacroRouteFailure::SearchBoundExceeded,
            );
            self.terminal_failure = Some(failure);
            self.finalize();
            return HouseholdRoutineStep::Failed(failure);
        }

        if self.progress.is_none() {
            let origin = match self.fixture.context.sim_lots.get(&self.sim_id).copied() {
                Some(origin) => origin,
                None => return self.fail(MacroTripFailure::InvalidLocation),
            };
            let destination = self.destination();
            let route = match find_macro_route(
                &self.fixture.district,
                &self.fixture.streaming,
                MacroRouteRequest {
                    origin,
                    target: destination,
                    request_tick: self.fixture.world.time.tick,
                },
            ) {
                Ok(route) => route,
                Err(failure) => return self.fail(MacroTripFailure::Route(failure)),
            };
            self.progress = match start_macro_route_progress(
                &self.fixture.district,
                &mut self.fixture.streaming,
                &mut self.reservations,
                &self.fixture.world,
                &self.fixture.context,
                route,
                self.sim_id,
                tick,
            ) {
                Ok(progress) => Some(progress),
                Err(failure) => return self.fail(failure),
            };
        }

        let Some(mut progress) = self.progress.take() else {
            return self.fail(MacroTripFailure::InvalidPlan);
        };
        let advance = advance_macro_route_progress(
            &self.fixture.district,
            &mut self.fixture.streaming,
            &mut self.reservations,
            &mut self.fixture.world,
            &mut self.fixture.context,
            &mut progress,
            tick,
        );
        match advance {
            Ok(Some(lot)) => {
                self.visited_lots.push(lot);
                if progress.is_complete() {
                    self.destination_index += 1;
                    self.retries = 0;
                } else {
                    self.progress = Some(progress);
                }
            }
            Ok(None) if progress.is_complete() => {
                self.destination_index += 1;
                self.retries = 0;
            }
            Ok(None) => self.progress = Some(progress),
            Err(failure) => {
                cancel_macro_route_progress(
                    &mut self.fixture.streaming,
                    &mut self.reservations,
                    &mut progress,
                    tick,
                );
                return self.fail(failure);
            }
        }

        self.fixture.world.time.tick.0 = tick.saturating_add(1);
        if self.destination_index >= 2 {
            self.finalize();
            HouseholdRoutineStep::Completed
        } else {
            HouseholdRoutineStep::Running
        }
    }

    /// Cancel any current progress and release trip and fixture residency interests.
    pub fn interrupt(&mut self) -> HouseholdRoutineStep {
        if let Some(failure) = self.terminal_failure {
            return HouseholdRoutineStep::Failed(failure);
        }
        if self.destination_index >= 2 {
            return HouseholdRoutineStep::Completed;
        }
        self.terminal_failure = Some(MacroTripFailure::Interrupted);
        self.finalize();
        HouseholdRoutineStep::Failed(MacroTripFailure::Interrupted)
    }

    pub fn fixture(&self) -> &AlphaNeighborhoodFixture {
        &self.fixture
    }

    /// Allows scenario drivers to change topology/residency between scheduler ticks.
    pub fn fixture_mut(&mut self) -> &mut AlphaNeighborhoodFixture {
        &mut self.fixture
    }

    pub fn report(&self) -> HouseholdRoutineReport {
        let movement_complete = self.fixture.context.sim_lots.get(&self.sim_id) == Some(&self.home)
            && self
                .fixture
                .district
                .lot_cells
                .get(&self.home)
                .is_some_and(|cells| {
                    self.fixture
                        .world
                        .sim_positions
                        .get(&self.sim_id)
                        .is_some_and(|cell| cells.contains(cell))
                });
        HouseholdRoutineReport {
            sim_id: self.sim_id,
            home: self.home,
            public_lot: self.public_lot,
            visited_lots: self.visited_lots.clone(),
            terminal_failure: self.terminal_failure,
            reservations_released: self.reservations.is_empty(),
            leases_released: self
                .fixture
                .streaming
                .regions
                .values()
                .all(|lease| lease.lease_count == 0),
            movement_complete,
        }
    }

    fn destination(&self) -> LotId {
        if self.destination_index == 0 {
            self.public_lot
        } else {
            self.home
        }
    }

    fn fail(&mut self, failure: MacroTripFailure) -> HouseholdRoutineStep {
        self.retries = self.retries.saturating_add(1);
        if self.retries > MAX_ROUTINE_RETRIES {
            self.terminal_failure = Some(failure);
            self.finalize();
            return HouseholdRoutineStep::Failed(failure);
        }
        self.fixture.world.time.tick.0 = self.fixture.world.time.tick.0.saturating_add(1);
        HouseholdRoutineStep::Running
    }

    fn finalize(&mut self) {
        if self.finalized {
            return;
        }
        if let Some(mut progress) = self.progress.take() {
            cancel_macro_route_progress(
                &mut self.fixture.streaming,
                &mut self.reservations,
                &mut progress,
                self.fixture.world.time.tick.0,
            );
        }
        let baseline_regions = self
            .fixture
            .streaming
            .regions
            .keys()
            .copied()
            .collect::<Vec<_>>();
        for region in baseline_regions {
            let _ = self
                .fixture
                .streaming
                .release_interest(region, self.fixture.world.time.tick.0);
        }
        self.finalized = true;
    }
}

pub fn run_household_routine_alpha(
    manifest: AlphaNeighborhoodManifest,
) -> Result<HouseholdRoutineReport, &'static str> {
    let mut session = HouseholdRoutineSession::new(manifest)?;
    loop {
        match session.step() {
            HouseholdRoutineStep::Running => {}
            HouseholdRoutineStep::Completed | HouseholdRoutineStep::Failed(_) => {
                return Ok(session.report());
            }
        }
    }
}
