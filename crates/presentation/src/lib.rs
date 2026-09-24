use bevy::prelude::*;
use replatform_simulation::{
    advance_action_queues, demo_world, trace_tick, ActionStatus, GameTime, Scheduler, SimId,
    SimulationContext, SimulationPhase, SimulationSeed, SimulationTrace, Tick, WorldState,
    TICKS_PER_SECOND,
};
use replatform_world::{
    CellId, DistrictLayout, ObjectId, RegionId, RegionLease, RegionResidency, RegionSnapshot,
    StreamingState, WorldLocation, WorldObjectKind,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActionProjection {
    pub id: u64,
    pub status: ActionStatus,
    pub remaining_ticks: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SimProjection {
    pub id: SimId,
    pub hunger: f32,
    pub position: Option<CellId>,
    pub action: Option<ActionProjection>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObjectProjection {
    pub id: ObjectId,
    pub kind: WorldObjectKind,
    pub location: Option<WorldLocation>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DistrictProjection {
    pub region_count: usize,
    pub loaded_region_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PresentationSnapshot {
    pub tick: Tick,
    pub replay_hash: u64,
    pub sims: Vec<SimProjection>,
    pub objects: Vec<ObjectProjection>,
    pub district: Option<DistrictProjection>,
}

/// Versioned outcome for the generational presentation boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GenerationalGuiBoundaryDisposition {
    /// The current presentation model cannot safely expose the required state yet.
    Deferred,
    /// The boundary is intentionally not supported by the current runtime.
    Unsupported,
}

/// Provenance-bearing report for the opt-in generational GUI capability check.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GenerationalGuiBoundaryReport {
    pub schema_version: &'static str,
    pub source_task: &'static str,
    pub fixture_id: &'static str,
    pub disposition: GenerationalGuiBoundaryDisposition,
    pub reason: &'static str,
    pub missing_capabilities: &'static [&'static str],
    pub fixed_tick_authority: bool,
    pub renderer_authority: bool,
}

/// Returns the explicit current generational GUI boundary without mutating runtime state.
pub const fn generational_gui_boundary_report() -> GenerationalGuiBoundaryReport {
    GenerationalGuiBoundaryReport {
        schema_version: "generational-gui-boundary-v1",
        source_task: "TASK-049",
        fixture_id: "replatform-presentation-generational-gui-boundary-v1",
        disposition: GenerationalGuiBoundaryDisposition::Deferred,
        reason: "PresentationSnapshot does not yet represent generational lifecycle/provenance or reconcile lifecycle membership",
        missing_capabilities: &[
            "generational_lifecycle_projection",
            "stable_generation_and_provenance_fields",
            "lifecycle_entity_reconciliation",
        ],
        fixed_tick_authority: true,
        renderer_authority: false,
    }
}

pub fn project(
    world: &WorldState,
    trace: &SimulationTrace,
    district: Option<&DistrictLayout>,
    streaming: Option<&StreamingState>,
) -> PresentationSnapshot {
    let sims = world
        .sims
        .iter()
        .map(|sim| SimProjection {
            id: sim.id,
            hunger: sim.hunger.value_at(GameTime::new(world.time.tick)),
            position: world.sim_positions.get(&sim.id).copied(),
            action: sim.actions.front().map(|action| ActionProjection {
                id: action.id.0,
                status: action.status,
                remaining_ticks: action.remaining_ticks,
            }),
        })
        .collect();
    let objects = world
        .objects
        .iter()
        .map(|object| ObjectProjection {
            id: object.id,
            kind: object.kind,
            location: district
                .and_then(|district| district.object_locations.get(&object.id).copied()),
        })
        .collect();
    let district = district.map(|district| DistrictProjection {
        region_count: district.regions.len(),
        loaded_region_count: streaming.map_or(0, StreamingState::loaded_count),
    });
    PresentationSnapshot {
        tick: world.time.tick,
        replay_hash: trace.replay_hash(),
        sims,
        objects,
        district,
    }
}

#[derive(Resource)]
struct PresentationSimulation {
    world: WorldState,
    context: SimulationContext,
    trace: SimulationTrace,
    scheduler: Scheduler,
    district: DistrictLayout,
    streaming: StreamingState,
}

#[derive(Resource, Clone)]
struct CurrentPresentation(PresentationSnapshot);

#[derive(Component)]
struct PresentationSim(SimId);

#[derive(Component)]
struct PresentationObject(ObjectId);

#[derive(Component)]
struct PresentationHud;

pub fn run() {
    let mut world = demo_world();
    world.sims[0].hunger.value = 0.35;
    world.objects.push(replatform_simulation::WorldObject {
        id: ObjectId(1),
        kind: WorldObjectKind::Fridge,
    });
    replatform_simulation::enqueue_actions(
        &mut world.sims[0],
        [replatform_simulation::Action::new(
            replatform_simulation::ActionId(1),
            replatform_simulation::ActionKind::Eat,
            20,
        )],
    );
    let context = SimulationContext::new(SimulationSeed(42));
    let trace = SimulationTrace::default();
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Time, trace_tick)
        .with_phase_system(SimulationPhase::Actions, advance_action_queues);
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
                last_interest_tick: 0,
            },
        )]
        .into_iter()
        .collect(),
    };
    let initial = project(&world, &trace, Some(&district), Some(&streaming));

    let mut app = App::new();
    app.insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND as f64));
    app.insert_resource(PresentationSimulation {
        world,
        context,
        trace,
        scheduler,
        district,
        streaming,
    });
    app.insert_resource(CurrentPresentation(initial));
    app.add_plugins(DefaultPlugins);
    app.add_systems(Startup, setup);
    configure_presentation_schedule(&mut app).run();
}

fn configure_presentation_schedule(app: &mut App) -> &mut App {
    app.add_systems(
        FixedUpdate,
        (advance_presentation_simulation, refresh_projection).chain(),
    )
    .add_systems(Update, (refresh_hud, sync_entity_positions))
}

fn setup(mut commands: Commands, current: Res<CurrentPresentation>) {
    commands.spawn(Camera2d);
    commands.spawn((
        Sprite::from_color(Color::srgb(0.08, 0.10, 0.15), Vec2::new(900.0, 520.0)),
        Transform::from_xyz(0.0, 0.0, -1.0),
    ));
    commands.spawn((
        Text2d::new("Initializing presentation"),
        TextFont {
            font_size: 22.0,
            ..default()
        },
        TextColor(Color::WHITE),
        Transform::from_xyz(-430.0, 240.0, 10.0),
        PresentationHud,
    ));
    spawn_projection_entities(&mut commands, &current.0);
}

fn advance_presentation_simulation(mut simulation: ResMut<PresentationSimulation>) {
    let PresentationSimulation {
        world,
        context,
        trace,
        scheduler,
        ..
    } = &mut *simulation;
    scheduler.step(world, context, trace);
}

fn refresh_projection(
    simulation: Res<PresentationSimulation>,
    mut current: ResMut<CurrentPresentation>,
) {
    current.0 = project(
        &simulation.world,
        &simulation.trace,
        Some(&simulation.district),
        Some(&simulation.streaming),
    );
}

fn refresh_hud(
    current: Res<CurrentPresentation>,
    mut commands: Commands,
    huds: Query<Entity, With<PresentationHud>>,
) {
    if !current.is_changed() {
        return;
    }
    let snapshot = &current.0;
    let sim = snapshot.sims.first();
    let action = sim.and_then(|sim| sim.action.as_ref()).map_or_else(
        || "idle".to_owned(),
        |action| format!("{:?}", action.status),
    );
    let text = format!(
        "Tick: {}  Sim: {}  Hunger: {:.2}  Action: {}  Replay: {}",
        snapshot.tick.0,
        sim.map_or(0, |sim| sim.id.0),
        sim.map_or(0.0, |sim| sim.hunger),
        action,
        snapshot.replay_hash,
    );
    for entity in &huds {
        commands.entity(entity).insert(Text2d::new(text.clone()));
    }
}

fn sync_entity_positions(
    current: Res<CurrentPresentation>,
    mut sims: Query<(&PresentationSim, &mut Transform), Without<PresentationObject>>,
    mut objects: Query<(&PresentationObject, &mut Transform), Without<PresentationSim>>,
) {
    for (entity, mut transform) in &mut sims {
        if let Some(sim) = current.0.sims.iter().find(|sim| sim.id == entity.0) {
            transform.translation = scene_position(sim.position, 2.0);
        }
    }
    for (entity, mut transform) in &mut objects {
        if let Some(object) = current
            .0
            .objects
            .iter()
            .find(|object| object.id == entity.0)
        {
            transform.translation = object_scene_position(object.location, 1.0);
        }
    }
}

fn scene_position(cell: Option<CellId>, z: f32) -> Vec3 {
    let cell = cell.unwrap_or(CellId(0));
    Vec3::new(-260.0 + cell.0 as f32 * 24.0, -20.0, z)
}

fn object_scene_position(location: Option<WorldLocation>, z: f32) -> Vec3 {
    if let Some(cell) = location.and_then(|location| location.cell_id) {
        return scene_position(Some(cell), z);
    }
    if let Some(location) = location {
        return Vec3::new(-260.0 + location.lot_id.0 as f32 * 36.0, -20.0, z);
    }
    scene_position(None, z)
}

fn spawn_projection_entities(commands: &mut Commands, snapshot: &PresentationSnapshot) {
    for (index, object) in snapshot.objects.iter().enumerate() {
        commands.spawn((
            Sprite::from_color(Color::srgb(0.2, 0.7, 0.9), Vec2::new(42.0, 64.0)),
            Transform::from_xyz(-120.0 + index as f32 * 70.0, -20.0, 1.0),
            PresentationObject(object.id),
        ));
    }
    for (index, sim) in snapshot.sims.iter().enumerate() {
        commands.spawn((
            Sprite::from_color(Color::srgb(0.95, 0.65, 0.25), Vec2::new(32.0, 54.0)),
            Transform::from_xyz(-260.0 + index as f32 * 70.0, -20.0, 2.0),
            PresentationSim(sim.id),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use replatform_simulation::{enqueue_actions, Action, ActionId, ActionKind};
    use replatform_world::{RegionId, RegionLease, RegionResidency, RegionSnapshot};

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
    fn presentation_fixed_time_matches_simulation_tick_rate() {
        let fixed = Time::<Fixed>::from_hz(TICKS_PER_SECOND as f64);
        assert_eq!(
            fixed.timestep().as_secs_f32(),
            1.0 / TICKS_PER_SECOND as f32
        );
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
        app.insert_resource(CurrentPresentation(snapshot))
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
    fn configured_schedule_keeps_update_read_only_and_fixed_update_authoritative() {
        let world = demo_world();
        let context = SimulationContext::new(SimulationSeed(42));
        let trace = SimulationTrace::default();
        let scheduler = Scheduler::default().with_phase_system(SimulationPhase::Time, trace_tick);
        let initial = project(&world, &trace, None, None);
        let initial_world = world.clone();
        let initial_tick = world.time.tick;
        let mut app = App::new();
        app.insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND as f64));
        app.insert_resource(PresentationSimulation {
            world,
            context,
            trace,
            scheduler,
            district: DistrictLayout::default(),
            streaming: StreamingState::default(),
        });
        app.insert_resource(CurrentPresentation(initial.clone()));
        configure_presentation_schedule(&mut app);

        app.world_mut().run_schedule(Update);

        let after_update = app.world().resource::<PresentationSimulation>();
        assert_eq!(after_update.world, initial_world);
        assert_eq!(after_update.world.time.tick, initial_tick);
        assert_eq!(&app.world().resource::<CurrentPresentation>().0, &initial);

        app.world_mut().run_schedule(FixedUpdate);

        let after_fixed = app.world().resource::<PresentationSimulation>();
        assert_eq!(after_fixed.world.time.tick, Tick(initial_tick.0 + 1));
        assert_eq!(
            app.world().resource::<CurrentPresentation>().0.tick,
            after_fixed.world.time.tick
        );
    }
}
