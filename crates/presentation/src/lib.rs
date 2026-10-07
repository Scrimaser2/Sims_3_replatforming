use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use replatform_simulation::{
    advance_action_queues, demo_world, enqueue_actions, trace_tick, Action, ActionId, ActionKind,
    ActionStatus, EmotionState, GameTime, HouseholdId, Scheduler, SimId, SimulationContext,
    SimulationPhase, SimulationSeed, SimulationTrace, Tick, Traits, WorldState, TICKS_PER_SECOND,
};
use replatform_world::{
    CellId, DistrictLayout, ObjectId, RegionId, RegionResidency, StreamingState, WorldLocation,
    WorldObjectKind,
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

#[derive(Clone, Debug, PartialEq)]
struct SimInspectionProjection {
    id: SimId,
    social_need: f32,
    household: HouseholdId,
    traits: Traits,
    emotions: Vec<EmotionState>,
    actions: Vec<ActionProjection>,
    location: Option<WorldLocation>,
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

fn project_sim_inspection(
    world: &WorldState,
    context: &SimulationContext,
    district: &DistrictLayout,
) -> Vec<SimInspectionProjection> {
    world
        .sims
        .iter()
        .map(|sim| SimInspectionProjection {
            id: sim.id,
            social_need: sim.social_need.value_at(GameTime::new(world.time.tick)),
            household: sim.household,
            traits: context.traits.get(&sim.id).copied().unwrap_or_default(),
            emotions: context.emotions.get(&sim.id).cloned().unwrap_or_default(),
            actions: sim
                .actions
                .iter()
                .map(|action| ActionProjection {
                    id: action.id.0,
                    status: action.status,
                    remaining_ticks: action.remaining_ticks,
                })
                .collect(),
            location: context
                .sim_lots
                .get(&sim.id)
                .and_then(|lot_id| district.lots.get(lot_id))
                .map(|lot| WorldLocation {
                    region_id: lot.region_id,
                    lot_id: lot.id,
                    building_id: lot.building_id,
                    cell_id: world.sim_positions.get(&sim.id).copied(),
                }),
        })
        .collect()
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

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Resource)]
struct PresentationClock {
    paused: bool,
    speed: u8,
}

#[derive(Resource, Default)]
struct TickAccumulator(Duration);

#[derive(Resource, Default)]
struct SelectedSim(Option<SimId>);

#[derive(Resource, Default)]
struct CameraFraming(Option<Vec2>);

#[derive(Clone, Copy, Component)]
enum UiCommand {
    TogglePause,
    SetSpeed(u8),
    Select(SimId),
    Queue(ActionKind),
}

#[derive(Resource, Default)]
struct PendingCommands(Vec<UiCommand>);

#[derive(Resource, Clone)]
struct CurrentPresentation {
    snapshot: PresentationSnapshot,
    sims: Vec<SimInspectionProjection>,
}

#[derive(Component)]
struct PresentationSim(SimId);

#[derive(Component)]
struct PresentationObject(ObjectId);

#[derive(Component)]
struct SimDetails;

type SimDetailsTextQuery<'world, 'state> = Query<
    'world,
    'state,
    &'static mut Text,
    (
        With<SimDetails>,
        Without<ClockLabel>,
        Without<NavigationLabel>,
    ),
>;

#[derive(Component)]
struct ClockLabel;

type ClockLabelTextQuery<'world, 'state> = Query<
    'world,
    'state,
    &'static mut Text,
    (
        With<ClockLabel>,
        Without<SimDetails>,
        Without<NavigationLabel>,
    ),
>;

#[derive(Component)]
struct NavigationLabel;

type NavigationLabelTextQuery<'world, 'state> = Query<
    'world,
    'state,
    &'static mut Text,
    (
        With<NavigationLabel>,
        Without<SimDetails>,
        Without<ClockLabel>,
    ),
>;

type UiCommandButtonQuery<'world, 'state> = Query<
    'world,
    'state,
    (&'static Interaction, &'static UiCommand),
    (Changed<Interaction>, With<Button>),
>;

#[derive(Component)]
struct ControlPanel;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum NavigationFeedback {
    AtLocation { lot: u32, cell: Option<u32> },
    Loading(RegionId),
    Unavailable,
}

use std::time::Duration;

pub struct PresentationStartup {
    pub world: WorldState,
    pub context: SimulationContext,
    pub district: DistrictLayout,
    pub streaming: StreamingState,
}

/// Launches the small built-in presentation scene for callers without an app-owned fixture.
pub fn run() {
    let mut world = demo_world();
    world.sims[0].hunger.value = 0.35;
    world.objects.push(replatform_simulation::WorldObject {
        id: ObjectId(1),
        kind: WorldObjectKind::Fridge,
    });
    enqueue_actions(
        &mut world.sims[0],
        [Action::new(ActionId(0), ActionKind::Eat, 20)],
    );
    run_with_startup(PresentationStartup {
        world,
        context: SimulationContext::new(SimulationSeed(42)),
        district: DistrictLayout::default(),
        streaming: StreamingState::default(),
    });
}

/// Starts the GUI with canonical state assembled by the application composition root.
pub fn run_with_startup(startup: PresentationStartup) {
    let PresentationStartup {
        world,
        context,
        district,
        streaming,
    } = startup;
    let trace = SimulationTrace::default();
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Time, trace_tick)
        .with_phase_system(SimulationPhase::Actions, advance_action_queues);
    let initial = CurrentPresentation {
        snapshot: project(&world, &trace, Some(&district), Some(&streaming)),
        sims: project_sim_inspection(&world, &context, &district),
    };

    let mut app = App::new();
    app.insert_resource(PresentationSimulation {
        world,
        context,
        trace,
        scheduler,
        district,
        streaming,
    });
    app.insert_resource(initial);
    app.insert_resource(PresentationClock {
        paused: false,
        speed: 1,
    });
    app.insert_resource(TickAccumulator::default());
    app.insert_resource(SelectedSim(None));
    app.insert_resource(CameraFraming::default());
    app.insert_resource(PendingCommands::default());
    app.add_plugins(DefaultPlugins);
    app.add_systems(Startup, setup);
    configure_presentation_schedule(&mut app).run();
}

fn configure_presentation_schedule(app: &mut App) -> &mut App {
    app.add_systems(Startup, setup_ui).add_systems(
        Update,
        (
            handle_keyboard_controls,
            handle_ui_commands,
            apply_pending_commands,
            advance_presentation_simulation,
            refresh_projection,
            refresh_hud,
            sync_entity_positions,
            fit_camera_to_scene,
            scroll_control_panel,
            update_camera_controls,
        )
            .chain(),
    )
}

fn setup(
    mut commands: Commands,
    current: Res<CurrentPresentation>,
    mut selected: ResMut<SelectedSim>,
) {
    commands.spawn(Camera2d);
    let (minimum, maximum) = scene_bounds(&current.snapshot);
    let center = (minimum + maximum) / 2.0;
    let background_size = Vec2::new((maximum.x - minimum.x + 128.0).max(900.0), 520.0);
    commands.spawn((
        Sprite::from_color(Color::srgb(0.08, 0.10, 0.15), background_size),
        Transform::from_xyz(center.x, center.y, -1.0),
    ));
    selected.0 = current.snapshot.sims.first().map(|sim| sim.id);
    spawn_projection_entities(&mut commands, &current.snapshot);
}

fn setup_ui(mut commands: Commands, current: Res<CurrentPresentation>) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(12.0),
                top: Val::Px(12.0),
                width: Val::Px(340.0),
                height: Val::Percent(96.0),
                padding: UiRect::all(Val::Px(14.0)),
                row_gap: Val::Px(8.0),
                flex_direction: FlexDirection::Column,
                overflow: Overflow::scroll_y(),
                ..default()
            },
            BackgroundColor(Color::srgba(0.035, 0.055, 0.09, 0.94)),
            ScrollPosition::default(),
            ControlPanel,
        ))
        .with_children(|panel| {
            panel.spawn((Text::new("REPLATFORM  •  ALPHA"), text_style(19.0)));
            panel.spawn((Text::new("Tick 0 | 1x"), text_style(15.0), ClockLabel));
            button(panel, "Pause / Resume  [Space]", UiCommand::TogglePause);
            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|row| {
                    button(row, "1x", UiCommand::SetSpeed(1));
                    button(row, "2x", UiCommand::SetSpeed(2));
                    button(row, "4x", UiCommand::SetSpeed(4));
                });
            panel.spawn((Text::new("Sims"), text_style(17.0)));
            for sim in &current.sims {
                button(
                    panel,
                    &format!("Sim {}  •  Household {}", sim.id.0, sim.household.0),
                    UiCommand::Select(sim.id),
                );
            }
            panel.spawn((Text::new("Selected Sim"), text_style(17.0)));
            panel.spawn((Text::new("Loading…"), text_style(14.0), SimDetails));
            panel.spawn((Text::new("Actions"), text_style(17.0)));
            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|row| {
                    button(row, "Queue Eat", UiCommand::Queue(ActionKind::Eat));
                    button(row, "Queue Sleep", UiCommand::Queue(ActionKind::Sleep));
                });
            panel.spawn((Text::new("Camera: WASD pan, wheel zoom"), text_style(12.0)));
            panel.spawn((
                Text::new("Navigation: unavailable"),
                text_style(12.0),
                NavigationLabel,
            ));
        });
}

fn text_style(font_size: f32) -> TextFont {
    TextFont {
        font_size,
        ..default()
    }
}

fn button(parent: &mut ChildBuilder, label: &str, command: UiCommand) {
    parent
        .spawn((
            Button,
            Node {
                min_height: Val::Px(28.0),
                padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.12, 0.22, 0.34)),
            command,
        ))
        .with_children(|button| {
            button.spawn((
                Text::new(label.to_owned()),
                text_style(13.0),
                TextColor(Color::WHITE),
            ));
        });
}

fn handle_keyboard_controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut clock: ResMut<PresentationClock>,
    mut selected: ResMut<SelectedSim>,
    current: Res<CurrentPresentation>,
) {
    if keys.just_pressed(KeyCode::Space) {
        clock.paused = !clock.paused;
    }
    for (key, speed) in [
        (KeyCode::Digit1, 1),
        (KeyCode::Digit2, 2),
        (KeyCode::Digit3, 4),
    ] {
        if keys.just_pressed(key) {
            clock.speed = speed;
        }
    }
    if keys.just_pressed(KeyCode::Tab) && !current.sims.is_empty() {
        let index = current
            .sims
            .iter()
            .position(|sim| Some(sim.id) == selected.0)
            .unwrap_or(0);
        selected.0 = Some(current.sims[(index + 1) % current.sims.len()].id);
    }
}

fn handle_ui_commands(
    mut buttons: UiCommandButtonQuery<'_, '_>,
    mut pending: ResMut<PendingCommands>,
) {
    for (interaction, command) in &mut buttons {
        if *interaction == Interaction::Pressed {
            pending.0.push(*command);
        }
    }
}

fn apply_pending_commands(
    mut pending: ResMut<PendingCommands>,
    mut clock: ResMut<PresentationClock>,
    mut selected: ResMut<SelectedSim>,
    current: Res<CurrentPresentation>,
    mut simulation: ResMut<PresentationSimulation>,
) {
    for command in pending.0.drain(..) {
        match command {
            UiCommand::TogglePause => clock.paused = !clock.paused,
            UiCommand::SetSpeed(speed) => clock.speed = speed,
            UiCommand::Select(id) => {
                selected.0 = current.sims.iter().any(|sim| sim.id == id).then_some(id);
            }
            UiCommand::Queue(kind) => {
                let Some(id) = selected.0 else { continue };
                if let Some(sim) = simulation.world.sims.iter_mut().find(|sim| sim.id == id) {
                    enqueue_actions(
                        sim,
                        [Action::new(
                            replatform_simulation::ActionId(0),
                            kind,
                            20 * 10,
                        )],
                    );
                }
            }
        }
    }
}

fn advance_presentation_simulation(
    real_time: Res<Time<Real>>,
    clock: Res<PresentationClock>,
    mut accumulator: ResMut<TickAccumulator>,
    mut simulation: ResMut<PresentationSimulation>,
) {
    if clock.paused {
        return;
    }
    accumulator.0 += real_time.delta().mul_f64(f64::from(clock.speed));
    let tick_duration = Duration::from_secs_f64(1.0 / TICKS_PER_SECOND as f64);
    while accumulator.0 >= tick_duration {
        let PresentationSimulation {
            world,
            context,
            trace,
            scheduler,
            ..
        } = &mut *simulation;
        scheduler.step(world, context, trace);
        accumulator.0 -= tick_duration;
    }
}

fn refresh_projection(
    simulation: Res<PresentationSimulation>,
    mut current: ResMut<CurrentPresentation>,
) {
    current.snapshot = project(
        &simulation.world,
        &simulation.trace,
        Some(&simulation.district),
        Some(&simulation.streaming),
    );
    current.sims =
        project_sim_inspection(&simulation.world, &simulation.context, &simulation.district);
}

fn refresh_hud(
    current: Res<CurrentPresentation>,
    simulation: Res<PresentationSimulation>,
    selected: Res<SelectedSim>,
    clock: Res<PresentationClock>,
    mut details: SimDetailsTextQuery<'_, '_>,
    mut labels: ClockLabelTextQuery<'_, '_>,
    mut navigation_labels: NavigationLabelTextQuery<'_, '_>,
) {
    let sim = current.sims.iter().find(|sim| Some(sim.id) == selected.0);
    let navigation =
        sim.and_then(|sim| sim.location)
            .map_or(NavigationFeedback::Unavailable, |location| match simulation
                .streaming
                .regions
                .get(&location.region_id)
                .map(|lease| lease.status)
            {
                Some(RegionResidency::Loaded) => NavigationFeedback::AtLocation {
                    lot: location.lot_id.0,
                    cell: location.cell_id.map(|cell| cell.0),
                },
                Some(RegionResidency::Requested | RegionResidency::Loading) => {
                    NavigationFeedback::Loading(location.region_id)
                }
                Some(RegionResidency::Unloaded | RegionResidency::Evicting) | None => {
                    NavigationFeedback::Unavailable
                }
            });
    for mut text in &mut details {
        text.0 = sim.map_or_else(|| "No Sim selected".to_owned(), |sim| {
            let hunger = current.snapshot.sims.iter().find(|candidate| candidate.id == sim.id).map_or(0.0, |candidate| candidate.hunger);
            let traits = sim.traits;
            let emotions = sim.emotions.iter().map(|e| format!("{:?} {}", e.kind, e.intensity)).collect::<Vec<_>>().join(", ");
            let actions = sim.actions.iter().map(|a| format!("{:?}#{} {:?}", a.status, a.id, a.remaining_ticks)).collect::<Vec<_>>().join(" → ");
            let location = sim.location.map_or_else(|| "unknown".to_owned(), |loc| format!("lot {} / cell {:?}", loc.lot_id.0, loc.cell_id));
            format!("Sim {}\nHousehold {}\nHunger {:.2}  Social {:.2}\nTraits E{} A{} S{} H{} T{}\nEmotions {}\nQueue {}\nLocation {}", sim.id.0, sim.household.0, hunger, sim.social_need, traits.empathy, traits.assertiveness, traits.sociability, traits.honesty, traits.temper, if emotions.is_empty() { "none" } else { &emotions }, if actions.is_empty() { "empty" } else { &actions }, location)
        });
    }
    for mut text in &mut labels {
        text.0 = format!(
            "Tick {} | {}{}",
            current.snapshot.tick.0,
            clock.speed,
            if clock.paused { "x  •  PAUSED" } else { "x" }
        );
    }
    for mut text in &mut navigation_labels {
        text.0 = match navigation {
            NavigationFeedback::AtLocation { lot, cell } => {
                format!("Navigation: at lot {lot}, cell {cell:?} (no player route command wired)")
            }
            NavigationFeedback::Loading(region) => {
                format!("Navigation: region {} is loading", region.0)
            }
            NavigationFeedback::Unavailable => "Navigation: location unavailable".to_owned(),
        };
    }
}

fn update_camera_controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut wheel: EventReader<MouseWheel>,
    mut cameras: Query<(&mut Transform, &mut OrthographicProjection), With<Camera2d>>,
    real_time: Res<Time<Real>>,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    let wheel_events: Vec<_> = wheel.read().copied().collect();
    let Ok((mut transform, mut projection)) = cameras.get_single_mut() else {
        return;
    };
    let mut direction = Vec2::ZERO;
    if keys.pressed(KeyCode::KeyA) {
        direction.x -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) {
        direction.x += 1.0;
    }
    if keys.pressed(KeyCode::KeyW) {
        direction.y += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) {
        direction.y -= 1.0;
    }
    transform.translation += (direction * 420.0 * real_time.delta_secs()).extend(0.0);
    let window = windows.get_single().ok();
    let scale_factor = window.map_or(1.0, Window::scale_factor);
    let pointer_over_panel = window.is_some_and(|window| {
        window.cursor_position().is_some_and(|cursor| {
            cursor.x >= window.width() - 352.0
                && cursor.y >= 12.0
                && cursor.y <= window.height() * 0.96 + 12.0
        })
    });
    if !pointer_over_panel {
        for event in wheel_events {
            let delta_lines = wheel_delta_lines(event, scale_factor);
            projection.scale = (projection.scale * (1.0 - delta_lines * 0.08)).clamp(0.35, 3.0);
        }
    }
}

fn scroll_control_panel(
    mut wheel: EventReader<MouseWheel>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut panels: Query<&mut ScrollPosition, With<ControlPanel>>,
) {
    let wheel_events: Vec<_> = wheel.read().copied().collect();
    let Ok(window) = windows.get_single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    if cursor.x < window.width() - 352.0
        || cursor.y < 12.0
        || cursor.y > window.height() * 0.96 + 12.0
    {
        return;
    }
    let Ok(mut scroll) = panels.get_single_mut() else {
        return;
    };
    let scale_factor = window.scale_factor();
    for event in wheel_events {
        let delta_pixels = wheel_delta_lines(event, scale_factor) * 32.0;
        scroll.offset_y = (scroll.offset_y - delta_pixels).max(0.0);
    }
}

fn wheel_delta_lines(event: MouseWheel, scale_factor: f32) -> f32 {
    match event.unit {
        MouseScrollUnit::Line => event.y,
        MouseScrollUnit::Pixel => event.y / scale_factor / 32.0,
    }
}

fn fit_camera_to_scene(
    current: Res<CurrentPresentation>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut cameras: Query<(&mut Transform, &mut OrthographicProjection), With<Camera2d>>,
    mut framing: ResMut<CameraFraming>,
) {
    let Ok(window) = windows.get_single() else {
        return;
    };
    let viewport = Vec2::new(window.width(), window.height());
    if framing.0 == Some(viewport) {
        return;
    }
    let Ok((mut transform, mut projection)) = cameras.get_single_mut() else {
        return;
    };
    let (minimum, maximum) = scene_bounds(&current.snapshot);
    let sprite_half_extent = Vec2::new(21.0, 32.0);
    let minimum = minimum - sprite_half_extent;
    let maximum = maximum + sprite_half_extent;
    let bounds = maximum - minimum;
    let available_width = (viewport.x - 400.0).max(320.0);
    let available_height = (viewport.y - 48.0).max(240.0);
    let scale = (bounds.x / available_width)
        .max(bounds.y / available_height)
        .max(1.0);
    let center = (minimum + maximum) / 2.0;
    transform.translation.x = center.x + ((viewport.x - available_width) / 2.0) * scale;
    transform.translation.y = center.y;
    projection.scale = scale;
    framing.0 = Some(viewport);
}

fn scene_bounds(snapshot: &PresentationSnapshot) -> (Vec2, Vec2) {
    let positions = snapshot
        .sims
        .iter()
        .map(|sim| scene_position(sim.position, 0.0).truncate())
        .chain(
            snapshot
                .objects
                .iter()
                .map(|object| object_scene_position(object.location, 0.0).truncate()),
        );
    positions
        .fold(None::<(Vec2, Vec2)>, |bounds, position| {
            Some(match bounds {
                Some((minimum, maximum)) => (minimum.min(position), maximum.max(position)),
                None => (position, position),
            })
        })
        .unwrap_or((Vec2::new(-450.0, -260.0), Vec2::new(450.0, 260.0)))
}

fn sync_entity_positions(
    current: Res<CurrentPresentation>,
    mut sims: Query<(&PresentationSim, &mut Transform), Without<PresentationObject>>,
    mut objects: Query<(&PresentationObject, &mut Transform), Without<PresentationSim>>,
) {
    for (entity, mut transform) in &mut sims {
        if let Some(sim) = current.snapshot.sims.iter().find(|sim| sim.id == entity.0) {
            transform.translation = scene_position(sim.position, 2.0);
        }
    }
    for (entity, mut transform) in &mut objects {
        if let Some(object) = current
            .snapshot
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
#[path = "presentation_tests.rs"]
mod tests;
