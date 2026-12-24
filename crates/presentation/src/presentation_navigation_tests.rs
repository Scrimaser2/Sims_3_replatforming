use super::*;

fn inspection(sim_id: SimId, region_residency: Option<RegionResidency>) -> SimInspectionProjection {
    SimInspectionProjection {
        id: sim_id,
        display_name: None,
        needs: NeedValues::full(1.0),
        need_reasons: Default::default(),
        household: HouseholdId(1),
        traits: Traits::default(),
        emotions: Vec::new(),
        actions: Vec::new(),
        location: Some(WorldLocation {
            region_id: RegionId(3),
            lot_id: replatform_world::LotId(7),
            building_id: None,
            cell_id: None,
        }),
        region_residency,
        career: None,
    }
}

fn navigation_app(residency: Option<RegionResidency>) -> (App, TestDriverHandle, Entity) {
    let world = demo_world();
    let sim_id = world.sims[0].id;
    let (driver, handle) = TestDriver::new(world, SimulationContext::new(SimulationSeed(42)));
    let frame = frame_with(
        PresentationSnapshot {
            tick: Tick(0),
            replay_hash: 0,
            sims: Vec::new(),
            objects: Vec::new(),
            district: None,
        },
        vec![inspection(sim_id, residency)],
        TimeControl::X1,
        Some(sim_id),
    );
    let mut app = App::new();
    app.insert_resource(SessionDriverResource::new(driver))
        .insert_resource(current_with(frame, 1))
        .insert_resource(SimulationPacing::default())
        .add_systems(Update, refresh_hud);
    let label = app.world_mut().spawn((Text::new(""), NavigationLabel)).id();
    (app, handle, label)
}

#[test]
fn navigation_feedback_reflects_streaming_and_selected_sim_location() {
    let (mut app, _handle, label) = navigation_app(Some(RegionResidency::Loading));
    app.world_mut().run_schedule(Update);
    assert_eq!(
        app.world().get::<Text>(label).unwrap().0,
        "Navigation: region 3 is loading"
    );

    app.world_mut()
        .resource_mut::<CurrentPresentation>()
        .frame
        .as_mut()
        .expect("frame")
        .sims[0]
        .region_residency = Some(RegionResidency::Loaded);
    app.world_mut().run_schedule(Update);
    assert_eq!(
        app.world().get::<Text>(label).unwrap().0,
        "Navigation: at lot 7, cell None (no player route command wired)"
    );

    app.world_mut()
        .resource_mut::<CurrentPresentation>()
        .frame
        .as_mut()
        .expect("frame")
        .sims[0]
        .region_residency = Some(RegionResidency::Evicting);
    app.world_mut().run_schedule(Update);
    assert_eq!(
        app.world().get::<Text>(label).unwrap().0,
        "Navigation: location unavailable"
    );
}
