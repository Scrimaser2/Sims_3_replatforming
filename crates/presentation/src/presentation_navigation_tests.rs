use super::*;

#[test]
fn navigation_feedback_reflects_streaming_and_selected_sim_location() {
    let world = demo_world();
    let sim_id = world.sims[0].id;
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.sim_lots.insert(sim_id, replatform_world::LotId(7));
    let district = DistrictLayout {
        lots: [(
            replatform_world::LotId(7),
            replatform_world::Lot {
                id: replatform_world::LotId(7),
                region_id: RegionId(3),
                building_id: None,
                public_place_id: None,
                zone_id: replatform_world::ZoneId(1),
            },
        )]
        .into_iter()
        .collect(),
        ..DistrictLayout::default()
    };
    let mut streaming = StreamingState {
        budget: 1,
        regions: [(
            RegionId(3),
            replatform_world::RegionLease {
                status: RegionResidency::Loading,
                lease_count: 0,
                last_interest_tick: 0,
            },
        )]
        .into_iter()
        .collect(),
    };
    let trace = SimulationTrace::default();
    let current = CurrentPresentation {
        snapshot: project(&world, &trace, Some(&district), Some(&streaming)),
        sims: project_sim_inspection(&world, &context, &district),
        version: 1,
    };
    let mut app = App::new();
    app.insert_resource(current)
        .insert_resource(SelectedSim(Some(sim_id)))
        .insert_resource(Time::<Virtual>::default())
        .insert_resource(ClampedSimulationDebt::default())
        .insert_resource(PresentationSimulation {
            world,
            context,
            trace,
            scheduler: Scheduler::default(),
            district,
            streaming: streaming.clone(),
        })
        .add_systems(Update, refresh_hud);
    let label = app.world_mut().spawn((Text::new(""), NavigationLabel)).id();

    app.world_mut().run_schedule(Update);
    assert_eq!(
        app.world().get::<Text>(label).unwrap().0,
        "Navigation: region 3 is loading"
    );

    streaming.regions.get_mut(&RegionId(3)).unwrap().status = RegionResidency::Loaded;
    app.world_mut()
        .resource_mut::<PresentationSimulation>()
        .streaming = streaming;
    app.world_mut().run_schedule(Update);
    assert_eq!(
        app.world().get::<Text>(label).unwrap().0,
        "Navigation: at lot 7, cell None (no player route command wired)"
    );

    app.world_mut()
        .resource_mut::<PresentationSimulation>()
        .streaming
        .regions
        .get_mut(&RegionId(3))
        .unwrap()
        .status = RegionResidency::Evicting;
    app.world_mut().run_schedule(Update);
    assert_eq!(
        app.world().get::<Text>(label).unwrap().0,
        "Navigation: location unavailable"
    );
}
