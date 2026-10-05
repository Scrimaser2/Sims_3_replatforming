use super::*;

fn progress_fixture() -> (
    DistrictLayout,
    StreamingState,
    WorldState,
    SimulationContext,
) {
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
        .unwrap();
    let mut world = replatform_simulation::demo_world();
    world.sim_positions.insert(SimId(1), CellId(10));
    let mut context = SimulationContext::new(replatform_simulation::SimulationSeed(42));
    context.sim_lots.insert(SimId(1), LotId(1));
    (district, streaming, world, context)
}

#[test]
fn macro_route_progress_updates_lot_and_cell_across_edges_then_releases_resources() {
    let (district, mut streaming, mut world, mut context) = progress_fixture();
    let plan = find_macro_route(
        &district,
        &streaming,
        MacroRouteRequest {
            origin: LotId(1),
            target: LotId(3),
            request_tick: Tick(0),
        },
    )
    .unwrap();
    assert_eq!(plan.lots, vec![LotId(1), LotId(2), LotId(3)]);
    let mut reservations = MacroLinkReservations::default();
    let mut progress = start_macro_route_progress(
        &district,
        &mut streaming,
        &mut reservations,
        &world,
        &context,
        plan,
        SimId(1),
        1,
    )
    .unwrap();

    assert_eq!(context.sim_lots[&SimId(1)], LotId(1));
    assert_eq!(world.sim_positions[&SimId(1)], CellId(10));
    assert!(!reservations.is_empty());
    assert_eq!(streaming.regions[&RegionId(1)].lease_count, 2);

    assert_eq!(
        advance_macro_route_progress(
            &district,
            &mut streaming,
            &mut reservations,
            &mut world,
            &mut context,
            &mut progress,
            1,
        )
        .unwrap(),
        None,
        "a link with traversal_ticks=1 must wait until the next tick"
    );
    assert_eq!(context.sim_lots[&SimId(1)], LotId(1));
    assert_eq!(world.sim_positions[&SimId(1)], CellId(10));

    assert_eq!(
        advance_macro_route_progress(
            &district,
            &mut streaming,
            &mut reservations,
            &mut world,
            &mut context,
            &mut progress,
            2,
        )
        .unwrap(),
        Some(LotId(2))
    );
    assert_eq!(context.sim_lots[&SimId(1)], LotId(2));
    assert_eq!(world.sim_positions[&SimId(1)], CellId(20));
    assert!(!reservations.is_empty());

    assert_eq!(
        advance_macro_route_progress(
            &district,
            &mut streaming,
            &mut reservations,
            &mut world,
            &mut context,
            &mut progress,
            3,
        )
        .unwrap(),
        Some(LotId(3))
    );
    assert_eq!(context.sim_lots[&SimId(1)], LotId(3));
    assert_eq!(world.sim_positions[&SimId(1)], CellId(30));
    assert!(reservations.is_empty());
    assert_eq!(streaming.regions[&RegionId(1)].lease_count, 1);
}

#[test]
fn stale_macro_topology_rejects_step_without_location_mutation_and_cleans_up() {
    let (mut district, mut streaming, mut world, mut context) = progress_fixture();
    let plan = find_macro_route(
        &district,
        &streaming,
        MacroRouteRequest {
            origin: LotId(1),
            target: LotId(3),
            request_tick: Tick(0),
        },
    )
    .unwrap();
    let mut reservations = MacroLinkReservations::default();
    let mut progress = start_macro_route_progress(
        &district,
        &mut streaming,
        &mut reservations,
        &world,
        &context,
        plan,
        SimId(1),
        1,
    )
    .unwrap();
    district.macro_links[0].open = false;

    assert_eq!(
        advance_macro_route_progress(
            &district,
            &mut streaming,
            &mut reservations,
            &mut world,
            &mut context,
            &mut progress,
            2,
        ),
        Err(MacroTripFailure::StaleTopology)
    );
    assert_eq!(context.sim_lots[&SimId(1)], LotId(1));
    assert_eq!(world.sim_positions[&SimId(1)], CellId(10));
    assert!(reservations.is_empty());
    assert_eq!(streaming.regions[&RegionId(1)].lease_count, 1);
}

#[test]
fn conflicting_macro_link_claim_does_not_acquire_extra_lease() {
    let (district, mut streaming, mut world, mut context) = progress_fixture();
    let plan = find_macro_route(
        &district,
        &streaming,
        MacroRouteRequest {
            origin: LotId(1),
            target: LotId(3),
            request_tick: Tick(0),
        },
    )
    .unwrap();
    let mut second_sim = world.sims[0].clone();
    second_sim.id = SimId(2);
    world.sims.push(second_sim);
    world.sim_positions.insert(SimId(2), CellId(10));
    context.sim_lots.insert(SimId(2), LotId(1));
    let mut reservations = MacroLinkReservations::default();
    let _first = start_macro_route_progress(
        &district,
        &mut streaming,
        &mut reservations,
        &world,
        &context,
        plan.clone(),
        SimId(1),
        1,
    )
    .unwrap();
    let leases_before_conflict = streaming.regions[&RegionId(1)].lease_count;

    assert_eq!(
        start_macro_route_progress(
            &district,
            &mut streaming,
            &mut reservations,
            &world,
            &context,
            plan,
            SimId(2),
            1,
        ),
        Err(MacroTripFailure::ReservationBlocked)
    );
    assert_eq!(
        streaming.regions[&RegionId(1)].lease_count,
        leases_before_conflict
    );
    assert_eq!(context.sim_lots[&SimId(2)], LotId(1));
    assert_eq!(world.sim_positions[&SimId(2)], CellId(10));
}

#[test]
fn interrupted_macro_route_releases_resources_and_can_be_retried() {
    let (district, mut streaming, mut world, mut context) = progress_fixture();
    let request = MacroRouteRequest {
        origin: LotId(1),
        target: LotId(3),
        request_tick: Tick(0),
    };
    let plan = find_macro_route(&district, &streaming, request).unwrap();
    let mut reservations = MacroLinkReservations::default();
    let mut interrupted = start_macro_route_progress(
        &district,
        &mut streaming,
        &mut reservations,
        &world,
        &context,
        plan,
        SimId(1),
        1,
    )
    .unwrap();

    cancel_macro_route_progress(&mut streaming, &mut reservations, &mut interrupted, 2);
    assert!(reservations.is_empty());
    assert_eq!(streaming.regions[&RegionId(1)].lease_count, 1);
    assert_eq!(context.sim_lots[&SimId(1)], LotId(1));
    assert_eq!(world.sim_positions[&SimId(1)], CellId(10));

    let retry_plan = find_macro_route(&district, &streaming, request).unwrap();
    let mut retry = start_macro_route_progress(
        &district,
        &mut streaming,
        &mut reservations,
        &world,
        &context,
        retry_plan,
        SimId(1),
        3,
    )
    .unwrap();
    assert_eq!(
        advance_macro_route_progress(
            &district,
            &mut streaming,
            &mut reservations,
            &mut world,
            &mut context,
            &mut retry,
            4,
        )
        .unwrap(),
        Some(LotId(2))
    );
    assert_eq!(
        advance_macro_route_progress(
            &district,
            &mut streaming,
            &mut reservations,
            &mut world,
            &mut context,
            &mut retry,
            5,
        )
        .unwrap(),
        Some(LotId(3))
    );
    assert!(reservations.is_empty());
    assert_eq!(streaming.regions[&RegionId(1)].lease_count, 1);
    assert_eq!(context.sim_lots[&SimId(1)], LotId(3));
    assert_eq!(world.sim_positions[&SimId(1)], CellId(30));
}

#[test]
fn missing_route_leaves_location_and_residency_unchanged() {
    let (mut district, streaming, world, context) = progress_fixture();
    district.macro_links.clear();

    assert_eq!(
        find_macro_route(
            &district,
            &streaming,
            MacroRouteRequest {
                origin: LotId(1),
                target: LotId(3),
                request_tick: Tick(0),
            },
        ),
        Err(MacroRouteFailure::NoRoute)
    );
    assert_eq!(context.sim_lots[&SimId(1)], LotId(1));
    assert_eq!(world.sim_positions[&SimId(1)], CellId(10));
    assert_eq!(streaming.regions[&RegionId(1)].lease_count, 1);
}

#[test]
fn route_plan_includes_intermediate_lot_region_and_leases_it() {
    let (mut district, mut streaming, world, context) = progress_fixture();
    district.regions.insert(
        RegionId(2),
        RegionSnapshot {
            id: RegionId(2),
            lot_ids: vec![LotId(2)],
            macro_link_ids: vec![],
        },
    );
    district.lots.get_mut(&LotId(2)).unwrap().region_id = RegionId(2);
    streaming.budget = 2;
    streaming
        .acquire_interest(&district, RegionId(2), 0)
        .unwrap();

    let plan = find_macro_route(
        &district,
        &streaming,
        MacroRouteRequest {
            origin: LotId(1),
            target: LotId(3),
            request_tick: Tick(0),
        },
    )
    .unwrap();
    assert_eq!(plan.required_regions, vec![RegionId(1), RegionId(2)]);

    let mut reservations = MacroLinkReservations::default();
    let _progress = start_macro_route_progress(
        &district,
        &mut streaming,
        &mut reservations,
        &world,
        &context,
        plan,
        SimId(1),
        1,
    )
    .unwrap();
    assert_eq!(streaming.regions[&RegionId(1)].lease_count, 2);
    assert_eq!(streaming.regions[&RegionId(2)].lease_count, 2);
}

#[test]
fn one_sim_cannot_start_two_live_progress_objects_and_lost_claim_cannot_advance() {
    let (district, mut streaming, mut world, mut context) = progress_fixture();
    let plan = find_macro_route(
        &district,
        &streaming,
        MacroRouteRequest {
            origin: LotId(1),
            target: LotId(3),
            request_tick: Tick(0),
        },
    )
    .unwrap();
    let mut reservations = MacroLinkReservations::default();
    let mut progress = start_macro_route_progress(
        &district,
        &mut streaming,
        &mut reservations,
        &world,
        &context,
        plan.clone(),
        SimId(1),
        1,
    )
    .unwrap();
    assert_eq!(
        start_macro_route_progress(
            &district,
            &mut streaming,
            &mut reservations,
            &world,
            &context,
            plan,
            SimId(1),
            1,
        ),
        Err(MacroTripFailure::ReservationBlocked)
    );
    assert_eq!(streaming.regions[&RegionId(1)].lease_count, 2);

    reservations.release_sim(SimId(1));
    assert_eq!(
        advance_macro_route_progress(
            &district,
            &mut streaming,
            &mut reservations,
            &mut world,
            &mut context,
            &mut progress,
            2,
        ),
        Err(MacroTripFailure::ReservationLost)
    );
    assert_eq!(context.sim_lots[&SimId(1)], LotId(1));
    assert_eq!(world.sim_positions[&SimId(1)], CellId(10));
    assert!(reservations.is_empty());
    assert_eq!(streaming.regions[&RegionId(1)].lease_count, 1);
}

#[test]
fn cancelling_completed_progress_does_not_release_a_newer_route_for_the_same_sim() {
    let (district, mut streaming, mut world, mut context) = progress_fixture();
    let outbound = find_macro_route(
        &district,
        &streaming,
        MacroRouteRequest {
            origin: LotId(1),
            target: LotId(3),
            request_tick: Tick(0),
        },
    )
    .unwrap();
    let mut reservations = MacroLinkReservations::default();
    let mut completed_progress = start_macro_route_progress(
        &district,
        &mut streaming,
        &mut reservations,
        &world,
        &context,
        outbound,
        SimId(1),
        1,
    )
    .unwrap();
    assert_eq!(
        advance_macro_route_progress(
            &district,
            &mut streaming,
            &mut reservations,
            &mut world,
            &mut context,
            &mut completed_progress,
            2,
        )
        .unwrap(),
        Some(LotId(2))
    );
    assert_eq!(
        advance_macro_route_progress(
            &district,
            &mut streaming,
            &mut reservations,
            &mut world,
            &mut context,
            &mut completed_progress,
            3,
        )
        .unwrap(),
        Some(LotId(3))
    );
    assert!(completed_progress.is_complete());
    assert!(reservations.is_empty());

    let return_route = find_macro_route(
        &district,
        &streaming,
        MacroRouteRequest {
            origin: LotId(3),
            target: LotId(1),
            request_tick: Tick(4),
        },
    )
    .unwrap();
    let mut newer_progress = start_macro_route_progress(
        &district,
        &mut streaming,
        &mut reservations,
        &world,
        &context,
        return_route,
        SimId(1),
        4,
    )
    .unwrap();

    cancel_macro_route_progress(
        &mut streaming,
        &mut reservations,
        &mut completed_progress,
        4,
    );
    assert!(!reservations.is_empty());
    assert_eq!(
        advance_macro_route_progress(
            &district,
            &mut streaming,
            &mut reservations,
            &mut world,
            &mut context,
            &mut newer_progress,
            5,
        )
        .unwrap(),
        Some(LotId(2))
    );
}
