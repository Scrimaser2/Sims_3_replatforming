#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashMap, HashSet};

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

mod hud;
mod pacing;
mod projection;
mod session;
mod setup;

pub(crate) use hud::*;

pub use pacing::{SimulationPacing, MAX_FIXED_STEPS_PER_FRAME, NANOS_PER_TICK, VIRTUAL_MAX_DELTA};
pub use projection::*;
pub use session::{
    AdvanceError, AdvanceOutcome, HouseholdControlRejection, IntentOutcome, NextEventOutcome,
    NextEventReason, PanelKind, PresentationFrame, SaveLoadRejection, SessionDriver,
    SessionDriverResource, TimeControl, TimeControlError, UiIntent,
};
pub use setup::{CareerOption, SetupIntent, SetupNameEdit, SetupProjection, SetupRejection};

const CONTROL_PANEL_MARGIN_PX: f32 = 12.0;
const CONTROL_PANEL_WIDTH_PX: f32 = 340.0;
const CONTROL_PANEL_HEIGHT_FRACTION: f32 = 0.96;
const CONTROL_PANEL_TOTAL_WIDTH_PX: f32 = CONTROL_PANEL_MARGIN_PX + CONTROL_PANEL_WIDTH_PX;
const CAMERA_VIEWPORT_MARGIN_PX: f32 = 48.0;
const CAMERA_MIN_AVAILABLE_WIDTH_PX: f32 = 320.0;
const CAMERA_MIN_AVAILABLE_HEIGHT_PX: f32 = 240.0;

fn pointer_over_control_panel(cursor: Vec2, viewport: Vec2) -> bool {
    cursor.x >= viewport.x - CONTROL_PANEL_TOTAL_WIDTH_PX
        && cursor.y >= CONTROL_PANEL_MARGIN_PX
        && cursor.y <= viewport.y * CONTROL_PANEL_HEIGHT_FRACTION + CONTROL_PANEL_MARGIN_PX
}
use replatform_simulation::{ActionKind, HouseholdId, SimId};
use replatform_world::{LotId, ObjectId, WorldLocation};

/// Cache key for camera fitting: refit when either the viewport or the
/// scene bounds change (M-PR-05), not only on resize.
#[derive(Clone, Copy, Debug, PartialEq)]
struct CameraFitKey {
    viewport: Vec2,
    minimum: Vec2,
    maximum: Vec2,
}

#[derive(Resource, Default)]
struct CameraFraming(Option<CameraFitKey>);

/// Typed outcome of a player queue command (TASK-091).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlayerQueueOutcome {
    QueuedFront(u64),
    QueuedBehindRunning(u64),
}

/// Typed rejection of a player queue command; never mutates canonical state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlayerQueueRejection {
    MissingSim,
    MissingFoodObject,
    MissingBedObject,
    QueueFull,
    UnsupportedKind,
}

/// Typed rejection of a player cancel command.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlayerCancelRejection {
    MissingSim,
    NoQueuedAction,
}

#[derive(Resource, Default)]
struct PendingCommands(Vec<UiIntent>);

/// Cached presentation frame pulled from the session driver.
#[derive(Resource, Default)]
struct CurrentPresentation {
    frame: Option<PresentationFrame>,
    /// Driver frame version this cache was built from; gates entity
    /// reconciliation, position sync and HUD formatting so a paused frame
    /// does no clone/format work (M-PR-02).
    version: u64,
}

/// Set when an intent may have changed the session outside a tick (e.g.
/// queueing an action while paused); the next `Update` pulls the frame once.
#[derive(Resource, Default)]
struct ProjectionDirty(bool);

#[derive(Component)]
struct PresentationSim(SimId);

#[derive(Component)]
struct PresentationObject(ObjectId);

type UiCommandButtonQuery<'world, 'state> = Query<
    'world,
    'state,
    (&'static Interaction, &'static UiIntent),
    (Changed<Interaction>, With<Button>),
>;

impl CurrentPresentation {
    fn frame(&self) -> Option<&PresentationFrame> {
        self.frame.as_ref()
    }

    fn snapshot(&self) -> Option<&PresentationSnapshot> {
        self.frame.as_ref().map(|frame| &frame.snapshot)
    }

    fn sims(&self) -> &[SimInspectionProjection] {
        self.frame.as_ref().map_or(&[], |frame| &frame.sims)
    }

    fn overview(&self) -> Option<&OverviewProjection> {
        self.frame.as_ref().map(|frame| &frame.overview)
    }

    fn finances(&self) -> Option<&BTreeMap<HouseholdId, HouseholdFinancesProjection>> {
        self.frame.as_ref().map(|frame| &frame.finances)
    }

    fn notifications(&self) -> &[StoryEvent] {
        self.frame
            .as_ref()
            .map_or(&[], |frame| &frame.notifications)
    }

    fn controlled_sim(&self) -> Option<SimId> {
        self.frame.as_ref().and_then(|frame| frame.controlled_sim)
    }

    fn controlled_household(&self) -> Option<HouseholdId> {
        self.frame
            .as_ref()
            .and_then(|frame| frame.controlled_household)
    }

    fn time_control(&self) -> TimeControl {
        self.frame
            .as_ref()
            .map_or(TimeControl::X1, |frame| frame.time_control)
    }

    fn setup(&self) -> Option<&SetupProjection> {
        self.frame.as_ref().and_then(|frame| frame.setup.as_ref())
    }

    /// Lot currently rendered by the scene.
    ///
    /// Follows the controlled Sim, then the controlled household's home,
    /// then the first canonical lot. Scene layout stays lot-local: `CellId`
    /// values from different lots are never compared as one coordinate
    /// space.
    fn active_lot(&self) -> Option<LotId> {
        active_lot(self.frame()?)
    }
}

/// Resolves the lot the scene is anchored to.
fn active_lot(frame: &PresentationFrame) -> Option<LotId> {
    let sim_lot = frame
        .controlled_sim
        .and_then(|id| frame.sims.iter().find(|sim| sim.id == id))
        .and_then(|sim| sim.location)
        .map(|location| location.lot_id);
    sim_lot
        .or_else(|| {
            frame
                .controlled_household
                .and_then(|id| {
                    frame
                        .overview
                        .households
                        .iter()
                        .find(|household| household.id == id)
                })
                .and_then(|household| household.home_lot)
        })
        .or_else(|| frame.overview.lots.first().map(|lot| lot.id))
}

/// Starts the GUI with a session driver assembled by the application
/// composition root.
pub fn run_with_session(driver: impl SessionDriver + 'static) {
    let initial = CurrentPresentation {
        version: driver.frame_version(),
        frame: Some(driver.frame()),
    };

    let mut app = App::new();
    app.insert_resource(SessionDriverResource::new(driver));
    app.insert_resource(initial);
    app.insert_resource(SimulationPacing::default());
    app.insert_resource(ProjectionDirty::default());
    app.insert_resource(CameraFraming::default());
    app.insert_resource(PendingCommands::default());
    app.insert_resource(CommandFeedback::default());
    app.insert_resource(PanelState::default());
    app.add_plugins(DefaultPlugins);
    app.add_systems(Startup, (setup, setup_ui));
    configure_presentation_schedule(&mut app).run();
}

fn configure_presentation_schedule(app: &mut App) -> &mut App {
    app.add_systems(
        Update,
        (
            (
                handle_keyboard_controls,
                handle_setup_text_input,
                handle_ui_commands,
                apply_pending_commands,
                apply_panel_visibility,
                advance_session,
                refresh_projection,
                refresh_setup_panel,
            ),
            refresh_hud,
            refresh_needs_panel,
            refresh_queue_panel,
            refresh_household_panel,
            refresh_finances_panel,
            refresh_finances_catalog,
            refresh_finances_career,
            refresh_notifications_panel,
            refresh_overview_panel,
            refresh_sim_buttons,
            refresh_household_buttons,
            reconcile_projection_entities,
            sync_entity_positions,
            fit_camera_to_scene,
            scroll_control_panel,
            update_camera_controls,
        )
            .chain(),
    )
}

fn setup(mut commands: Commands, current: Res<CurrentPresentation>) {
    commands.spawn(Camera2d);
    let active = current.active_lot();
    let (minimum, maximum) = current
        .snapshot()
        .map(|snapshot| scene_bounds(snapshot, active))
        .unwrap_or((Vec2::new(-450.0, -260.0), Vec2::new(450.0, 260.0)));
    let center = (minimum + maximum) / 2.0;
    let background_size = Vec2::new((maximum.x - minimum.x + 128.0).max(900.0), 520.0);
    commands.spawn((
        Sprite::from_color(Color::srgb(0.08, 0.10, 0.15), background_size),
        Transform::from_xyz(center.x, center.y, -1.0),
    ));
    if let Some(snapshot) = current.snapshot() {
        spawn_projection_entities(&mut commands, snapshot, active);
    }
}

/// Tab cycles the selection. With no (or a stale) selection it selects the
/// first Sim — not the second (M-PR-04).
fn next_tab_selection(selected: Option<SimId>, sim_ids: &[SimId]) -> Option<SimId> {
    match selected {
        Some(current) => match sim_ids.iter().position(|id| *id == current) {
            Some(index) => sim_ids
                .get(index + 1)
                .copied()
                .or_else(|| sim_ids.first().copied()),
            None => sim_ids.first().copied(),
        },
        None => sim_ids.first().copied(),
    }
}

fn handle_keyboard_controls(
    keys: Res<ButtonInput<KeyCode>>,
    current: Res<CurrentPresentation>,
    mut pending: ResMut<PendingCommands>,
) {
    // The setup form owns keyboard input while it is active.
    if current.setup().is_some() {
        return;
    }
    if keys.just_pressed(KeyCode::Space) {
        pending.0.push(UiIntent::TogglePause);
    }
    for (key, speed) in [
        (KeyCode::Digit1, 1),
        (KeyCode::Digit2, 2),
        (KeyCode::Digit3, 4),
    ] {
        if keys.just_pressed(key) {
            pending.0.push(UiIntent::SetSpeed(speed));
        }
    }
    if keys.just_pressed(KeyCode::Tab) {
        let sim_ids: Vec<SimId> = current.sims().iter().map(|sim| sim.id).collect();
        if let Some(id) = next_tab_selection(current.controlled_sim(), &sim_ids) {
            pending.0.push(UiIntent::Select(id));
        }
    }
    if keys.just_pressed(KeyCode::KeyF) {
        pending.0.push(UiIntent::SetFastForward(100));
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
    mut driver: ResMut<SessionDriverResource>,
    mut dirty: ResMut<ProjectionDirty>,
    mut feedback: Option<ResMut<CommandFeedback>>,
    mut panels: ResMut<PanelState>,
) {
    for intent in pending.0.drain(..) {
        // Panel visibility is presentation state; it never crosses the driver.
        if let UiIntent::OpenPanel(kind) = intent {
            panels.toggle(kind);
            continue;
        }
        let outcome = driver.0.apply_intent(intent);
        set_feedback(&mut feedback, format_intent_outcome(&outcome));
        // Pull the frame once this Update so the outcome is visible even when
        // the intent was rejected without mutation.
        dirty.0 = true;
    }
}

/// Converts this frame's real elapsed time into bounded fixed steps and asks
/// the session to execute them.
///
/// `Time<Virtual>` no longer drives the simulation: the session's
/// `TimeControl` is the single speed/pause authority, and presentation only
/// supplies the wall-clock delta and the per-frame cap.
fn advance_session(
    real_time: Res<Time<Real>>,
    mut pacing: ResMut<SimulationPacing>,
    mut driver: ResMut<SessionDriverResource>,
) {
    let control = driver.0.time_control();
    let requested = pacing.requested_steps(control, real_time.delta(), VIRTUAL_MAX_DELTA);
    let executed = pacing.clamp_to_frame_cap(requested, control);
    if executed == 0 {
        return;
    }
    if driver.0.advance_ticks(executed).is_err() {
        // The cap keeps the request inside the driver's bound; a rejection
        // here would be an invariant violation, so count it as unexecuted
        // debt instead of panicking in the render loop.
        pacing.record_unexecuted(executed);
    }
}

/// Pulls the session frame when the driver version or an intent changed.
/// On a paused frame with no mutation this is a flag/version check only —
/// no cloning or formatting (M-PR-02).
fn refresh_projection(
    driver: Res<SessionDriverResource>,
    mut current: ResMut<CurrentPresentation>,
    mut dirty: ResMut<ProjectionDirty>,
) {
    let version = driver.0.frame_version();
    if !dirty.0 && version == current.version {
        return;
    }
    current.frame = Some(driver.0.frame());
    current.version = version;
    dirty.0 = false;
}

/// Everything the HUD renders is owned by `hud.rs`; the scene below only
/// maps canonical positions into presentation coordinates.
fn update_camera_controls(
    keys: Res<ButtonInput<KeyCode>>,
    current: Res<CurrentPresentation>,
    mut wheel: EventReader<MouseWheel>,
    mut cameras: Query<(&mut Transform, &mut OrthographicProjection), With<Camera2d>>,
    real_time: Res<Time<Real>>,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    // WASD belongs to the setup name field while the form is active.
    if current.setup().is_some() {
        wheel.clear();
        return;
    }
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
            pointer_over_control_panel(cursor, Vec2::new(window.width(), window.height()))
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
    if !pointer_over_control_panel(cursor, Vec2::new(window.width(), window.height())) {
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
    let Some(snapshot) = current.snapshot() else {
        return;
    };
    let (minimum, maximum) = scene_bounds(snapshot, current.active_lot());
    let sprite_half_extent = Vec2::new(21.0, 32.0);
    let minimum = minimum - sprite_half_extent;
    let maximum = maximum + sprite_half_extent;
    // Refit when the scene bounds change, not only when the viewport does
    // (M-PR-05); manual pan/zoom between refits is left alone.
    let key = CameraFitKey {
        viewport,
        minimum,
        maximum,
    };
    if framing.0 == Some(key) {
        return;
    }
    let Ok((mut transform, mut projection)) = cameras.get_single_mut() else {
        return;
    };
    let bounds = maximum - minimum;
    let available_width = (viewport.x - CONTROL_PANEL_TOTAL_WIDTH_PX - CAMERA_VIEWPORT_MARGIN_PX)
        .max(CAMERA_MIN_AVAILABLE_WIDTH_PX);
    let available_height =
        (viewport.y - CAMERA_VIEWPORT_MARGIN_PX).max(CAMERA_MIN_AVAILABLE_HEIGHT_PX);
    let scale = (bounds.x / available_width)
        .max(bounds.y / available_height)
        .max(1.0);
    let center = (minimum + maximum) / 2.0;
    transform.translation.x = center.x + ((viewport.x - available_width) / 2.0) * scale;
    transform.translation.y = center.y;
    projection.scale = scale;
    framing.0 = Some(key);
}

/// Horizontal pitch kept between lot bands.
///
/// `CellId` is lot-local, so positions from different lots must never share
/// one origin even if their cell numbers match.
const LOT_SCENE_PITCH: f32 = 1024.0;

fn sim_in_lot(sim: &SimProjection, active: Option<LotId>) -> bool {
    match active {
        Some(lot) => sim.location.is_some_and(|location| location.lot_id == lot),
        None => true,
    }
}

fn object_in_lot(object: &ObjectProjection, active: Option<LotId>) -> bool {
    match active {
        Some(lot) => object
            .location
            .is_some_and(|location| location.lot_id == lot),
        None => true,
    }
}

fn scene_bounds(snapshot: &PresentationSnapshot, active: Option<LotId>) -> (Vec2, Vec2) {
    let positions = snapshot
        .sims
        .iter()
        .filter(|sim| sim_in_lot(sim, active))
        .map(|sim| scene_position(sim.location, 0.0).truncate())
        .chain(
            snapshot
                .objects
                .iter()
                .filter(|object| object_in_lot(object, active))
                .map(|object| scene_position(object.location, 0.0).truncate()),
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

/// Deterministic per-Sim in-world cue color (TASK-093 readability):
/// Sims are distinguishable by color alone, keyed by stable SimId.
/// Ids wrap with period 10 (`SimId(11)` reuses `SimId(1)`'s color).
pub fn sim_cue_color(sim_id: SimId) -> Color {
    const PALETTE: [(f32, f32, f32); 10] = [
        (0.95, 0.65, 0.25),
        (0.90, 0.30, 0.25),
        (0.95, 0.85, 0.25),
        (0.35, 0.80, 0.35),
        (0.25, 0.75, 0.70),
        (0.30, 0.50, 0.95),
        (0.65, 0.40, 0.90),
        (0.95, 0.45, 0.75),
        (0.65, 0.45, 0.25),
        (0.92, 0.92, 0.92),
    ];
    let (red, green, blue) = PALETTE[(sim_id.0 % 10) as usize];
    Color::srgb(red, green, blue)
}

fn spawn_sim_entity(commands: &mut Commands, sim: &SimProjection) {
    commands.spawn((
        Sprite::from_color(sim_cue_color(sim.id), Vec2::new(32.0, 54.0)),
        Transform::from_translation(scene_position(sim.location, 2.0)),
        PresentationSim(sim.id),
    ));
}

fn spawn_object_entity(commands: &mut Commands, object: &ObjectProjection) {
    commands.spawn((
        Sprite::from_color(Color::srgb(0.2, 0.7, 0.9), Vec2::new(42.0, 64.0)),
        Transform::from_translation(scene_position(object.location, 1.0)),
        PresentationObject(object.id),
    ));
}

/// Reconciles scene entities with the snapshot by stable ID (M-PR-03):
/// spawns entities for new Sims/objects, despawns entities whose canonical
/// counterpart disappeared or left the active lot, and tolerates reordering.
/// Runs only when the projection version or active lot changed.
fn reconcile_projection_entities(
    mut commands: Commands,
    current: Res<CurrentPresentation>,
    sims: Query<(Entity, &PresentationSim)>,
    objects: Query<(Entity, &PresentationObject)>,
    mut reconciled_key: Local<Option<(u64, Option<LotId>)>>,
) {
    let key = (current.version, current.active_lot());
    if *reconciled_key == Some(key) {
        return;
    }
    *reconciled_key = Some(key);
    let Some(snapshot) = current.snapshot() else {
        return;
    };
    let active = current.active_lot();

    let desired_sims: HashSet<SimId> = snapshot
        .sims
        .iter()
        .filter(|sim| sim_in_lot(sim, active))
        .map(|sim| sim.id)
        .collect();
    let existing_sims: HashMap<SimId, Entity> =
        sims.iter().map(|(entity, sim)| (sim.0, entity)).collect();
    for (entity, sim) in &sims {
        if !desired_sims.contains(&sim.0) {
            commands.entity(entity).despawn();
        }
    }
    for sim in snapshot.sims.iter().filter(|sim| sim_in_lot(sim, active)) {
        if !existing_sims.contains_key(&sim.id) {
            spawn_sim_entity(&mut commands, sim);
        }
    }

    let desired_objects: HashSet<ObjectId> = snapshot
        .objects
        .iter()
        .filter(|object| object_in_lot(object, active))
        .map(|object| object.id)
        .collect();
    let existing_objects: HashMap<ObjectId, Entity> = objects
        .iter()
        .map(|(entity, object)| (object.0, entity))
        .collect();
    for (entity, object) in &objects {
        if !desired_objects.contains(&object.0) {
            commands.entity(entity).despawn();
        }
    }
    for object in snapshot
        .objects
        .iter()
        .filter(|object| object_in_lot(object, active))
    {
        if !existing_objects.contains_key(&object.id) {
            spawn_object_entity(&mut commands, object);
        }
    }
}

/// Cache key for scene position sync: version, selection and active lot.
type SceneSyncKey = (u64, Option<SimId>, Option<LotId>);

/// Applies canonical positions to scene entities. Runs only when the
/// projection version, selection or active lot changed; position lookup is
/// O(entities) via maps built once per key instead of per frame (M-PR-02).
fn sync_entity_positions(
    current: Res<CurrentPresentation>,
    mut sims: Query<(&PresentationSim, &mut Transform), Without<PresentationObject>>,
    mut objects: Query<(&PresentationObject, &mut Transform), Without<PresentationSim>>,
    mut synced_key: Local<Option<SceneSyncKey>>,
) {
    let active = current.active_lot();
    let selection_key = (current.version, current.controlled_sim(), active);
    if *synced_key == Some(selection_key) {
        return;
    }
    *synced_key = Some(selection_key);
    let Some(snapshot) = current.snapshot() else {
        return;
    };
    let sim_positions: HashMap<SimId, Vec3> = snapshot
        .sims
        .iter()
        .filter(|sim| sim_in_lot(sim, active))
        .map(|sim| (sim.id, scene_position(sim.location, 2.0)))
        .collect();
    let selected_id = current.controlled_sim();
    for (entity, mut transform) in &mut sims {
        if let Some(position) = sim_positions.get(&entity.0) {
            transform.translation = *position;
        }
        // Selection cue (TASK-093): the selected Sim is scaled up.
        let scale = if selected_id == Some(entity.0) {
            1.4
        } else {
            1.0
        };
        transform.scale = Vec3::splat(scale);
    }
    let object_positions: HashMap<ObjectId, Vec3> = snapshot
        .objects
        .iter()
        .filter(|object| object_in_lot(object, active))
        .map(|object| (object.id, scene_position(object.location, 1.0)))
        .collect();
    for (entity, mut transform) in &mut objects {
        if let Some(position) = object_positions.get(&entity.0) {
            transform.translation = *position;
        }
    }
}

/// Maps a lot-local location into scene coordinates.
///
/// The lot contributes an anchor band and the cell is interpreted only
/// inside that band. A missing location is not treated as lot 0.
fn scene_position(location: Option<WorldLocation>, z: f32) -> Vec3 {
    let Some(location) = location else {
        return Vec3::new(-260.0, -20.0, z);
    };
    let lot_anchor = location.lot_id.0 as f32 * LOT_SCENE_PITCH;
    let cell = location.cell_id.map_or(0, |cell| cell.0);
    Vec3::new(lot_anchor - 260.0 + cell as f32 * 24.0, -20.0, z)
}

fn spawn_projection_entities(
    commands: &mut Commands,
    snapshot: &PresentationSnapshot,
    active: Option<LotId>,
) {
    for object in snapshot
        .objects
        .iter()
        .filter(|object| object_in_lot(object, active))
    {
        spawn_object_entity(commands, object);
    }
    for sim in snapshot.sims.iter().filter(|sim| sim_in_lot(sim, active)) {
        spawn_sim_entity(commands, sim);
    }
}

#[cfg(test)]
#[path = "presentation_test_support.rs"]
pub(crate) mod test_support;

#[cfg(test)]
#[path = "presentation_tests.rs"]
mod tests;
