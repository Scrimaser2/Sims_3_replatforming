use super::*;

#[test]
fn macro_route_requires_loaded_regions_and_is_deterministic() {
    let layout = DistrictLayout {
        regions: BTreeMap::from([
            (
                RegionId(1),
                RegionSnapshot {
                    id: RegionId(1),
                    lot_ids: vec![LotId(1)],
                    macro_link_ids: vec![MacroLinkId(1)],
                },
            ),
            (
                RegionId(2),
                RegionSnapshot {
                    id: RegionId(2),
                    lot_ids: vec![LotId(2)],
                    macro_link_ids: vec![MacroLinkId(1)],
                },
            ),
        ]),
        lots: BTreeMap::from([
            (
                LotId(1),
                Lot {
                    id: LotId(1),
                    region_id: RegionId(1),
                    building_id: None,
                    public_place_id: None,
                    zone_id: ZoneId(1),
                },
            ),
            (
                LotId(2),
                Lot {
                    id: LotId(2),
                    region_id: RegionId(2),
                    building_id: None,
                    public_place_id: None,
                    zone_id: ZoneId(1),
                },
            ),
        ]),
        zones: BTreeMap::from([(
            ZoneId(1),
            Zone {
                id: ZoneId(1),
                kind: ZoneKind::Road,
            },
        )]),
        macro_links: vec![MacroLink {
            id: MacroLinkId(1),
            from_lot: LotId(1),
            to_lot: LotId(2),
            traversal_ticks: 3,
            open: true,
            bidirectional: true,
            region_id: RegionId(1),
        }],
        lot_cells: BTreeMap::from([(LotId(1), vec![CellId(1)]), (LotId(2), vec![CellId(2)])]),
        ..DistrictLayout::default()
    };
    let mut streaming = StreamingState {
        budget: 2,
        ..StreamingState::default()
    };
    streaming.acquire_interest(&layout, RegionId(1), 0).unwrap();

    let request = MacroRouteRequest {
        origin: LotId(1),
        target: LotId(2),
        request_tick: Tick(0),
    };
    assert_eq!(
        find_macro_route(&layout, &streaming, request),
        Err(MacroRouteFailure::RegionUnavailable)
    );

    streaming.acquire_interest(&layout, RegionId(2), 1).unwrap();
    let route = find_macro_route(&layout, &streaming, request).unwrap();
    assert_eq!(route.lots, vec![LotId(1), LotId(2)]);
    assert_eq!(route.links, vec![MacroLinkId(1)]);
    assert_eq!(route.required_regions, vec![RegionId(1), RegionId(2)]);
    assert_eq!(route.total_cost, 3);

    let lease = acquire_macro_route_lease(&layout, &mut streaming, &route, 2).unwrap();
    let mut context = SimulationContext::new(replatform_simulation::SimulationSeed(42));
    let mut world = WorldState::default();
    world.sims.push(replatform_simulation::Sim {
        id: SimId(1),
        household: replatform_simulation::HouseholdId(1),
        hunger: replatform_simulation::Motive::default(),
        social_need: replatform_simulation::Motive::default(),
        actions: Default::default(),
        next_action_id: 1,
    });
    let mut movement = lease
        .start_movement(
            &layout,
            &mut streaming,
            SimId(1),
            route.clone(),
            2,
            &mut context,
        )
        .unwrap();
    assert_eq!(context.sim_lots[&SimId(1)], LotId(1));
    movement.advance(&mut world, &mut context, 3);
    assert_eq!(context.sim_lots[&SimId(1)], LotId(2));
    assert_eq!(
        world.sim_positions[&SimId(1)],
        layout.lot_cells[&LotId(2)].iter().min().copied().unwrap()
    );
    drop(movement);
    assert_eq!(streaming.regions[&RegionId(1)].lease_count, 1);
    assert_eq!(streaming.regions[&RegionId(2)].lease_count, 1);
    let malformed_lease = acquire_macro_route_lease(&layout, &mut streaming, &route, 4).unwrap();
    assert!(matches!(
        malformed_lease.start_movement(
            &layout,
            &mut streaming,
            SimId(1),
            MacroRoutePlan {
                lots: Vec::new(),
                links: Vec::new(),
                required_regions: Vec::new(),
                total_cost: 0,
                expanded_nodes: 0,
            },
            4,
            &mut context,
        ),
        Err(MacroRouteFailure::InvalidRoute)
    ));
    assert_eq!(streaming.regions[&RegionId(1)].lease_count, 1);

    // Advance is atomic and guarded: lot drift and a missing Sim yield `None`
    // without changing canonical location.
    let lease = acquire_macro_route_lease(&layout, &mut streaming, &route, 5).unwrap();
    let mut drifted = lease
        .start_movement(
            &layout,
            &mut streaming,
            SimId(1),
            route.clone(),
            5,
            &mut context,
        )
        .unwrap();
    let position_before = world.sim_positions[&SimId(1)];
    context.sim_lots.insert(SimId(1), LotId(2));
    assert_eq!(drifted.advance(&mut world, &mut context, 6), None);
    assert_eq!(world.sim_positions[&SimId(1)], position_before);
    context.sim_lots.insert(SimId(1), LotId(1));
    world.sims.clear();
    assert_eq!(drifted.advance(&mut world, &mut context, 7), None);
    assert_eq!(context.sim_lots[&SimId(1)], LotId(1));
    drop(drifted);
}
