//! Bounded opt-in home/public-lot navigation scenario.

use crate::{build_alpha_neighborhood, AlphaNeighborhoodManifest};
use replatform_navigation::{
    advance_macro_route_progress, cancel_macro_route_progress, find_macro_route,
    start_macro_route_progress, MacroLinkReservations, MacroRouteRequest, MacroTripFailure,
};
use replatform_simulation::{LotId, SimId};
use replatform_world::{MacroLink, MacroLinkId, ZoneKind};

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

pub fn run_household_routine_alpha(
    manifest: AlphaNeighborhoodManifest,
) -> Result<HouseholdRoutineReport, &'static str> {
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

    let mut reservations = MacroLinkReservations::default();
    let mut visited_lots = vec![home];
    let mut terminal_failure = None;
    for destination in [public_lot, home] {
        let mut completed = false;
        let mut failures = 0_u8;
        while !completed && fixture.world.time.tick.0 < 128 {
            let tick = fixture.world.time.tick.0;
            let origin = *fixture
                .context
                .sim_lots
                .get(&sim_id)
                .ok_or("sim_lot_missing")?;
            let route = match find_macro_route(
                &fixture.district,
                &fixture.streaming,
                MacroRouteRequest {
                    origin,
                    target: destination,
                    request_tick: fixture.world.time.tick,
                },
            ) {
                Ok(route) => route,
                Err(failure) => {
                    failures = failures.saturating_add(1);
                    if failures > 2 {
                        terminal_failure = Some(MacroTripFailure::Route(failure));
                        break;
                    }
                    fixture.world.time.tick.0 = tick.saturating_add(1);
                    continue;
                }
            };
            let mut progress = match start_macro_route_progress(
                &fixture.district,
                &mut fixture.streaming,
                &mut reservations,
                &fixture.world,
                &fixture.context,
                route,
                sim_id,
                tick,
            ) {
                Ok(progress) => progress,
                Err(failure) => {
                    failures = failures.saturating_add(1);
                    if failures > 2 {
                        terminal_failure = Some(failure);
                        break;
                    }
                    fixture.world.time.tick.0 = tick.saturating_add(1);
                    continue;
                }
            };
            loop {
                let current_tick = fixture.world.time.tick.0;
                match advance_macro_route_progress(
                    &fixture.district,
                    &mut fixture.streaming,
                    &mut reservations,
                    &mut fixture.world,
                    &mut fixture.context,
                    &mut progress,
                    current_tick,
                ) {
                    Ok(Some(lot)) => {
                        visited_lots.push(lot);
                        if progress.is_complete() {
                            completed = true;
                            break;
                        }
                        fixture.world.time.tick.0 = fixture.world.time.tick.0.saturating_add(1);
                    }
                    Ok(None) if progress.is_complete() => {
                        completed = true;
                        break;
                    }
                    Ok(None) => {
                        fixture.world.time.tick.0 = fixture.world.time.tick.0.saturating_add(1);
                    }
                    Err(failure) => {
                        cancel_macro_route_progress(
                            &mut fixture.streaming,
                            &mut reservations,
                            &mut progress,
                            fixture.world.time.tick.0,
                        );
                        failures = failures.saturating_add(1);
                        if failures > 2 {
                            terminal_failure = Some(failure);
                            break;
                        }
                        fixture.world.time.tick.0 = fixture.world.time.tick.0.saturating_add(1);
                        break;
                    }
                }
            }
            if terminal_failure.is_some() {
                break;
            }
        }
        if !completed && terminal_failure.is_none() {
            terminal_failure = Some(MacroTripFailure::Route(
                replatform_navigation::MacroRouteFailure::SearchBoundExceeded,
            ));
        }
        if terminal_failure.is_some() {
            break;
        }
    }
    // The fixture owns one residency interest before the trip begins. Release
    // that baseline once; any leaked trip lease remains observable below.
    let baseline_regions = fixture
        .streaming
        .regions
        .keys()
        .copied()
        .collect::<Vec<_>>();
    for region in baseline_regions {
        fixture
            .streaming
            .release_interest(region, fixture.world.time.tick.0);
    }
    let movement_complete = fixture.context.sim_lots.get(&sim_id) == Some(&home)
        && fixture.district.lot_cells.get(&home).is_some_and(|cells| {
            fixture
                .world
                .sim_positions
                .get(&sim_id)
                .is_some_and(|cell| cells.contains(cell))
        });
    let leases_released = fixture
        .streaming
        .regions
        .values()
        .all(|lease| lease.lease_count == 0);
    let reservations_released = reservations.is_empty();
    Ok(HouseholdRoutineReport {
        sim_id,
        home,
        public_lot,
        visited_lots,
        terminal_failure,
        reservations_released,
        leases_released,
        movement_complete,
    })
}
