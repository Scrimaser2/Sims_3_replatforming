use super::{
    advance_trip_route, has_valid_final_locations, install_public_route,
    streaming_lease_counts_match_baseline, DayState,
};
use crate::{build_alpha_neighborhood, AlphaNeighborhoodManifest};
use replatform_navigation::{
    find_macro_route, start_macro_route_progress, MacroLinkReservations, MacroRouteRequest,
    ReservationTable,
};
use replatform_simulation::{demo_world, SimId, SimulationContext, SimulationSeed, Tick};
use replatform_world::{
    CellId, DistrictLayout, Lot, LotId, MacroLink, MacroLinkId, RegionId, RegionSnapshot,
    StreamingState, ZoneId,
};
use std::collections::{BTreeMap, BTreeSet};

fn fixture_with_routes() -> crate::AlphaNeighborhoodFixture {
    let mut fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest::default())
        .expect("default neighborhood fixture should build");
    install_public_route(&mut fixture.district, &fixture.context)
        .expect("public routes should be installed for every household");
    fixture
}

#[test]
fn final_location_validation_rejects_missing_lot_mapping_and_unassigned_cell() {
    let mut fixture = fixture_with_routes();
    assert!(has_valid_final_locations(
        &fixture.world,
        &fixture.context,
        &fixture.district
    ));

    let sim_id = fixture.world.sims[0].id;
    let home = fixture.context.sim_lots[&sim_id];
    fixture.context.sim_lots.remove(&sim_id);
    assert!(!has_valid_final_locations(
        &fixture.world,
        &fixture.context,
        &fixture.district
    ));

    fixture.context.sim_lots.insert(sim_id, LotId(u32::MAX));
    assert!(!has_valid_final_locations(
        &fixture.world,
        &fixture.context,
        &fixture.district
    ));

    fixture.context.sim_lots.insert(sim_id, home);
    fixture.world.sim_positions.insert(sim_id, CellId(u32::MAX));
    assert!(!has_valid_final_locations(
        &fixture.world,
        &fixture.context,
        &fixture.district
    ));
}

#[test]
fn streaming_lease_validation_rejects_counts_above_fixture_baseline() {
    let mut fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest::default())
        .expect("default neighborhood fixture should build");
    let expected = fixture
        .streaming
        .regions
        .iter()
        .map(|(region, lease)| (*region, lease.lease_count))
        .collect();
    assert!(streaming_lease_counts_match_baseline(
        &fixture.streaming,
        &expected
    ));

    let region = *fixture
        .streaming
        .regions
        .keys()
        .next()
        .expect("fixture should retain a loaded Sim region");
    let lease = fixture
        .streaming
        .regions
        .get_mut(&region)
        .expect("selected region should remain present");
    lease.lease_count = lease.lease_count.saturating_add(1);
    assert!(!streaming_lease_counts_match_baseline(
        &fixture.streaming,
        &expected
    ));

    fixture.streaming.regions.remove(&region);
    assert!(!streaming_lease_counts_match_baseline(
        &fixture.streaming,
        &expected
    ));
}

fn multi_link_day_state() -> DayState {
    let district = DistrictLayout {
        regions: [(
            RegionId(1),
            RegionSnapshot {
                id: RegionId(1),
                lot_ids: vec![LotId(1), LotId(2), LotId(3)],
                macro_link_ids: vec![MacroLinkId(1), MacroLinkId(2)],
            },
        )]
        .into_iter()
        .collect(),
        lots: (1..=3)
            .map(|id| {
                (
                    LotId(id),
                    Lot {
                        id: LotId(id),
                        region_id: RegionId(1),
                        building_id: None,
                        public_place_id: None,
                        zone_id: ZoneId(1),
                    },
                )
            })
            .collect(),
        macro_links: vec![
            MacroLink {
                id: MacroLinkId(1),
                from_lot: LotId(1),
                to_lot: LotId(2),
                traversal_ticks: 1,
                open: true,
                bidirectional: true,
                region_id: RegionId(1),
            },
            MacroLink {
                id: MacroLinkId(2),
                from_lot: LotId(2),
                to_lot: LotId(3),
                traversal_ticks: 1,
                open: true,
                bidirectional: true,
                region_id: RegionId(1),
            },
        ],
        lot_cells: BTreeMap::from([
            (LotId(1), vec![CellId(10)]),
            (LotId(2), vec![CellId(20)]),
            (LotId(3), vec![CellId(30)]),
        ]),
        ..DistrictLayout::default()
    };
    let mut streaming = StreamingState {
        budget: 1,
        ..StreamingState::default()
    };
    streaming
        .acquire_interest(&district, RegionId(1), 0)
        .expect("baseline region lease");
    let mut world = demo_world();
    world.sim_positions.insert(SimId(1), CellId(10));
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.sim_lots.insert(SimId(1), LotId(1));
    let plan = find_macro_route(
        &district,
        &streaming,
        MacroRouteRequest {
            origin: LotId(1),
            target: LotId(3),
            request_tick: Tick(1),
        },
    )
    .expect("two-link macro route");
    let mut macro_reservations = MacroLinkReservations::default();
    let progress = start_macro_route_progress(
        &district,
        &mut streaming,
        &mut macro_reservations,
        &world,
        &context,
        plan,
        SimId(1),
        1,
    )
    .expect("macro route progress starts");
    DayState {
        world,
        context,
        district,
        streaming,
        expected_streaming_lease_counts: BTreeMap::from([(RegionId(1), 1)]),
        trace: Default::default(),
        reservations: ReservationTable::default(),
        macro_reservations,
        interactions: crate::InteractionCoordinator::new(),
        public_lot: LotId(3),
        route: Some(progress),
        trip_done: false,
        owner_events: Vec::new(),
        owner_event_count: 0,
        owner_event_counts: BTreeMap::new(),
        owner_event_digest: 14_695_981_039_346_656_037,
        owner_tail_digest: None,
        action_progress: BTreeMap::new(),
        stalled_actions: BTreeSet::new(),
        action_effects_by_sim: BTreeMap::new(),
        daily_runtime: crate::DailyRuntime::default(),
    }
}

#[test]
fn multi_link_trip_route_releases_resources_only_on_completion() {
    // I-9: the first edge returns Some(intermediate lot) but must not drop
    // the route or its leases/reservations; only completion releases them.
    let mut state = multi_link_day_state();
    assert!(!state.macro_reservations.is_empty());
    assert_eq!(state.streaming.regions[&RegionId(1)].lease_count, 2);

    assert!(!advance_trip_route(&mut state, 2).expect("first edge advances"));
    assert_eq!(state.context.sim_lots[&SimId(1)], LotId(2));
    assert_eq!(state.world.sim_positions[&SimId(1)], CellId(20));
    assert!(state.route.is_some(), "route must survive the first edge");
    assert!(!state.trip_done);
    assert!(!state.macro_reservations.is_empty());
    assert_eq!(state.streaming.regions[&RegionId(1)].lease_count, 2);
    assert_eq!(state.owner_event_count, 0);

    assert!(advance_trip_route(&mut state, 3).expect("final edge completes"));
    assert_eq!(state.context.sim_lots[&SimId(1)], LotId(3));
    assert_eq!(state.world.sim_positions[&SimId(1)], CellId(30));
    assert!(state.route.is_none());
    assert!(state.trip_done);
    assert!(state.macro_reservations.is_empty());
    assert!(streaming_lease_counts_match_baseline(
        &state.streaming,
        &state.expected_streaming_lease_counts
    ));
    assert_eq!(state.owner_event_count, 1);
    assert_eq!(
        state
            .owner_event_counts
            .get(&super::IntegratedAlphaDayEventKind::MultiLotTravelCompleted),
        Some(&1)
    );
}
