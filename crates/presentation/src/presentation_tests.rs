use super::*;
use replatform_simulation::{enqueue_actions, Action, ActionId, ActionKind};
use replatform_world::{RegionId, RegionLease, RegionResidency, RegionSnapshot};

#[path = "presentation_navigation_tests.rs"]
mod navigation_feedback;
#[path = "presentation_view_tests.rs"]
mod view_controls;

#[test]
fn projection_maps_canonical_sim_objects_actions_and_streaming() {
    let mut world = demo_world();
    world.sims[0].hunger.value = 0.25;
    enqueue_actions(
        &mut world.sims[0],
        [Action::new(ActionId(7), ActionKind::Sleep, 12)],
    );
    world.sim_positions.insert(SimId(1), CellId(4));
    world.objects.push(replatform_simulation::WorldObject {
        id: ObjectId(3),
        kind: WorldObjectKind::Fridge,
    });
    let district = DistrictLayout {
        regions: [(
            RegionId(1),
            RegionSnapshot {
                id: RegionId(1),
                lot_ids: Vec::new(),
                macro_link_ids: Vec::new(),
            },
        )]
        .into_iter()
        .collect(),
        ..DistrictLayout::default()
    };
    let streaming = StreamingState {
        budget: 1,
        regions: [(
            RegionId(1),
            RegionLease {
                status: RegionResidency::Loaded,
                lease_count: 0,
                last_interest_tick: 3,
            },
        )]
        .into_iter()
        .collect(),
    };
    let trace = SimulationTrace::default();
    let snapshot = project(&world, &trace, Some(&district), Some(&streaming));

    assert_eq!(snapshot.tick, Tick(0));
    assert_eq!(snapshot.sims.len(), 1);
    assert_eq!(snapshot.sims[0].id, SimId(1));
    assert_eq!(snapshot.sims[0].position, Some(CellId(4)));
    assert_eq!(snapshot.sims[0].action.as_ref().unwrap().id, 1);
    assert_eq!(
        snapshot.sims[0].action.as_ref().unwrap().status,
        ActionStatus::Queued
    );
    assert_eq!(
        snapshot.objects,
        vec![ObjectProjection {
            id: ObjectId(3),
            kind: WorldObjectKind::Fridge,
            location: None,
        }]
    );
    assert_eq!(
        snapshot.district,
        Some(DistrictProjection {
            region_count: 1,
            loaded_region_count: 1
        })
    );
}

#[test]
fn projection_is_deterministic_and_does_not_mutate_canonical_world() {
    let mut world = demo_world();
    world.sims[0].hunger.value = 0.4;
    let before = world.clone();
    let trace = SimulationTrace::default();
    let first = project(&world, &trace, None, None);
    let second = project(&world, &trace, None, None);

    assert_eq!(first, second);
    assert_eq!(world, before);
}

#[test]
fn presentation_clock_uses_simulation_fixed_tick_duration() {
    let tick_duration = Duration::from_secs_f64(1.0 / TICKS_PER_SECOND as f64);
    assert_eq!(tick_duration, Duration::from_millis(50));
}

#[test]
fn scene_mapping_follows_canonical_sim_and_object_locations() {
    assert_eq!(
        scene_position(Some(CellId(5)), 2.0),
        Vec3::new(-140.0, -20.0, 2.0)
    );
    assert_eq!(
        object_scene_position(
            Some(WorldLocation {
                region_id: RegionId(1),
                lot_id: replatform_world::LotId(7),
                building_id: None,
                cell_id: Some(CellId(3)),
            }),
            1.0,
        ),
        Vec3::new(-188.0, -20.0, 1.0)
    );
}

#[test]
fn entity_sync_accepts_sim_and_object_queries_without_access_conflict() {
    let snapshot = PresentationSnapshot {
        tick: Tick(0),
        replay_hash: 0,
        sims: vec![SimProjection {
            id: SimId(1),
            hunger: 0.5,
            position: Some(CellId(2)),
            action: None,
        }],
        objects: vec![ObjectProjection {
            id: ObjectId(3),
            kind: WorldObjectKind::Fridge,
            location: Some(WorldLocation {
                region_id: RegionId(1),
                lot_id: replatform_world::LotId(1),
                building_id: None,
                cell_id: Some(CellId(4)),
            }),
        }],
        district: None,
    };
    let mut app = App::new();
    app.insert_resource(CurrentPresentation {
        snapshot,
        sims: Vec::new(),
    })
    .add_systems(Update, sync_entity_positions);
    app.world_mut()
        .spawn((PresentationSim(SimId(1)), Transform::default()));
    app.world_mut()
        .spawn((PresentationObject(ObjectId(3)), Transform::default()));

    app.update();
}

#[test]
fn generational_gui_boundary_is_versioned_and_explicitly_deferred() {
    let report = generational_gui_boundary_report();

    assert_eq!(report.schema_version, "generational-gui-boundary-v1");
    assert_eq!(report.source_task, "TASK-049");
    assert_eq!(
        report.fixture_id,
        "replatform-presentation-generational-gui-boundary-v1"
    );
    assert_eq!(
        report.disposition,
        GenerationalGuiBoundaryDisposition::Deferred
    );
    assert_eq!(report.missing_capabilities.len(), 3);
    assert!(report
        .missing_capabilities
        .contains(&"generational_lifecycle_projection"));
}

#[test]
fn generational_gui_boundary_preserves_fixed_tick_and_renderer_ownership() {
    let report = generational_gui_boundary_report();

    assert!(report.fixed_tick_authority);
    assert!(!report.renderer_authority);
    assert!(report.reason.contains("lifecycle"));
    assert!(report.reason.contains("provenance"));
}

#[test]
fn presentation_clock_applies_pause_and_each_supported_speed() {
    let world = demo_world();
    let context = SimulationContext::new(SimulationSeed(42));
    let trace = SimulationTrace::default();
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Time, trace_tick)
        .with_phase_system(SimulationPhase::Actions, advance_action_queues);
    let mut app = App::new();
    app.insert_resource(Time::<Real>::default());
    app.insert_resource(PresentationClock {
        paused: false,
        speed: 1,
    });
    app.insert_resource(TickAccumulator::default());
    app.insert_resource(PresentationSimulation {
        world,
        context,
        trace,
        scheduler,
        district: DistrictLayout::default(),
        streaming: StreamingState::default(),
    });
    app.add_systems(Update, advance_presentation_simulation);
    app.world_mut()
        .resource_mut::<Time<Real>>()
        .update_with_duration(Duration::ZERO);

    for (paused, speed, expected_ticks) in
        [(false, 1, 2), (true, 1, 2), (false, 2, 6), (false, 4, 14)]
    {
        {
            let mut real_time = app.world_mut().resource_mut::<Time<Real>>();
            real_time.update_with_duration(Duration::from_millis(100));
        }
        *app.world_mut().resource_mut::<PresentationClock>() = PresentationClock { paused, speed };
        app.world_mut().run_schedule(Update);
        assert_eq!(
            app.world()
                .resource::<PresentationSimulation>()
                .world
                .time
                .tick
                .0,
            expected_ticks
        );
    }
}

#[test]
fn sim_inspection_projection_reads_traits_emotions_household_and_location_without_mutation() {
    let world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    let id = world.sims[0].id;
    let household = world.sims[0].household;
    let traits = Traits::new(1, 2, 3, 4, 5);
    context.traits.insert(id, traits);
    let emotion = EmotionState {
        kind: replatform_simulation::EmotionKind::Joy,
        intensity: 12,
        updated_at: Tick(0),
        expires_at: None,
    };
    context.emotions.insert(id, vec![emotion]);
    context.sim_lots.insert(id, replatform_world::LotId(7));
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
    let before_world = world.clone();
    let before_context = context.snapshot();

    let projection = project_sim_inspection(&world, &context, &district);

    assert_eq!(projection.len(), 1);
    assert_eq!(projection[0].id, id);
    assert_eq!(projection[0].household, household);
    assert_eq!(projection[0].traits, traits);
    assert_eq!(projection[0].emotions, vec![emotion]);
    assert_eq!(
        projection[0].location.unwrap().lot_id,
        replatform_world::LotId(7)
    );
    assert_eq!(world, before_world);
    assert_eq!(context.snapshot(), before_context);
}

#[test]
fn typed_ui_commands_select_and_queue_existing_sim_actions() {
    let world = demo_world();
    let sim_id = world.sims[0].id;
    let context = SimulationContext::new(SimulationSeed(42));
    let mut app = App::new();
    app.insert_resource(PendingCommands(vec![
        UiCommand::Select(sim_id),
        UiCommand::Queue(ActionKind::Eat),
    ]));
    app.insert_resource(PresentationClock {
        paused: true,
        speed: 1,
    });
    app.insert_resource(SelectedSim(None));
    app.insert_resource(CurrentPresentation {
        snapshot: project(&world, &SimulationTrace::default(), None, None),
        sims: project_sim_inspection(&world, &context, &DistrictLayout::default()),
    });
    app.insert_resource(PresentationSimulation {
        world,
        context,
        trace: SimulationTrace::default(),
        scheduler: Scheduler::default(),
        district: DistrictLayout::default(),
        streaming: StreamingState::default(),
    });
    app.add_systems(Update, apply_pending_commands);

    app.world_mut().run_schedule(Update);

    let simulation = app.world().resource::<PresentationSimulation>();
    assert_eq!(app.world().resource::<SelectedSim>().0, Some(sim_id));
    assert_eq!(simulation.world.sims[0].actions.len(), 1);
    assert_eq!(simulation.world.sims[0].actions[0].kind, ActionKind::Eat);
}

#[test]
fn invalid_sim_selection_does_not_queue_or_mutate_simulation() {
    let world = demo_world();
    let before_world = world.clone();
    let context = SimulationContext::new(SimulationSeed(42));
    let mut app = App::new();
    app.insert_resource(PendingCommands(vec![
        UiCommand::Select(SimId(u64::MAX)),
        UiCommand::Queue(ActionKind::Sleep),
    ]));
    app.insert_resource(PresentationClock {
        paused: false,
        speed: 1,
    });
    app.insert_resource(SelectedSim(Some(SimId(u64::MAX))));
    app.insert_resource(CurrentPresentation {
        snapshot: project(&world, &SimulationTrace::default(), None, None),
        sims: project_sim_inspection(&world, &context, &DistrictLayout::default()),
    });
    app.insert_resource(PresentationSimulation {
        world,
        context,
        trace: SimulationTrace::default(),
        scheduler: Scheduler::default(),
        district: DistrictLayout::default(),
        streaming: StreamingState::default(),
    });
    app.add_systems(Update, apply_pending_commands);

    app.world_mut().run_schedule(Update);

    assert_eq!(app.world().resource::<SelectedSim>().0, None);
    assert_eq!(
        app.world().resource::<PresentationSimulation>().world,
        before_world
    );
}
