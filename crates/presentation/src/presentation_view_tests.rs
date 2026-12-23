use super::*;
use bevy::input::mouse::MouseScrollUnit;
use replatform_world::{CellId, RegionId};

fn snapshot_at_cells(cells: &[u32]) -> PresentationSnapshot {
    PresentationSnapshot {
        tick: Tick(0),
        replay_hash: 0,
        sims: cells
            .iter()
            .enumerate()
            .map(|(index, cell)| SimProjection {
                id: SimId(index as u64 + 1),
                needs: NeedValues::full(0.5),
                location: Some(WorldLocation {
                    region_id: RegionId(1),
                    lot_id: LotId(1),
                    building_id: None,
                    cell_id: Some(CellId(*cell)),
                }),
                action: None,
            })
            .collect(),
        objects: Vec::new(),
        district: None,
    }
}

fn input_app(cursor: Vec2) -> (App, Entity) {
    let mut app = App::new();
    app.insert_resource(current_with(
        frame_with(
            snapshot_at_cells(&[0, 66]),
            Vec::new(),
            TimeControl::X1,
            None,
        ),
        1,
    ))
    .insert_resource(CameraFraming::default())
    .insert_resource(Time::<Real>::default())
    .insert_resource(ButtonInput::<KeyCode>::default())
    .add_event::<MouseWheel>()
    .add_systems(
        Update,
        (scroll_control_panel, update_camera_controls).chain(),
    );

    let mut window = Window::default();
    window.resolution.set(1280.0, 720.0);
    window.set_cursor_position(Some(cursor));
    let window_entity = app.world_mut().spawn((window, PrimaryWindow)).id();
    app.world_mut().spawn((
        Camera2d,
        Transform::default(),
        OrthographicProjection::default_2d(),
    ));
    app.world_mut()
        .spawn((ControlPanel, ScrollPosition::default()));

    (app, window_entity)
}

fn send_wheel(app: &mut App, window: Entity, unit: MouseScrollUnit, y: f32) {
    app.world_mut()
        .resource_mut::<Events<MouseWheel>>()
        .send(MouseWheel {
            unit,
            x: 0.0,
            y,
            window,
        });
}

#[test]
fn camera_framing_keeps_all_rendered_sims_on_screen_and_out_of_panel() {
    let mut app = App::new();
    app.insert_resource(current_with(
        frame_with(
            snapshot_at_cells(&[0, 7, 14, 21, 28, 35, 42, 49, 56, 66]),
            Vec::new(),
            TimeControl::X1,
            None,
        ),
        1,
    ))
    .insert_resource(CameraFraming::default())
    .add_systems(Update, fit_camera_to_scene);

    let mut window = Window::default();
    window.resolution.set(1280.0, 720.0);
    app.world_mut().spawn((window, PrimaryWindow));
    let camera = app
        .world_mut()
        .spawn((
            Camera2d,
            Transform::default(),
            OrthographicProjection::default_2d(),
        ))
        .id();

    app.world_mut().run_schedule(Update);

    let transform = app.world().get::<Transform>(camera).unwrap();
    let projection = app.world().get::<OrthographicProjection>(camera).unwrap();
    let (minimum, maximum) = scene_bounds(
        app.world()
            .resource::<CurrentPresentation>()
            .snapshot()
            .expect("frame"),
        None,
    );
    for position in [minimum, maximum] {
        let screen_x = 640.0 + (position.x - transform.translation.x) / projection.scale;
        let screen_y = 360.0 + (position.y - transform.translation.y) / projection.scale;
        let sprite_half_width = 16.0 / projection.scale;
        let sprite_half_height = 27.0 / projection.scale;
        assert!(screen_x - sprite_half_width >= 0.0);
        assert!(screen_x + sprite_half_width <= 928.0);
        assert!(screen_y - sprite_half_height >= 0.0);
        assert!(screen_y + sprite_half_height <= 720.0);
    }
}

#[test]
fn wheel_events_are_not_replayed_after_pointer_crosses_panel_boundary() {
    let (mut app, window) = input_app(Vec2::new(1100.0, 100.0));
    send_wheel(&mut app, window, MouseScrollUnit::Line, -1.0);
    app.world_mut().run_schedule(Update);
    let mut panel_query = app
        .world_mut()
        .query_filtered::<&ScrollPosition, With<ControlPanel>>();
    assert_eq!(panel_query.single(app.world()).offset_y, 32.0);

    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(200.0, 100.0)));
    send_wheel(&mut app, window, MouseScrollUnit::Line, 1.0);
    app.world_mut().run_schedule(Update);

    let mut camera_query = app
        .world_mut()
        .query_filtered::<&OrthographicProjection, With<Camera2d>>();
    let camera_scale = camera_query.single(app.world()).scale;
    assert!((camera_scale - 0.92).abs() < f32::EPSILON);
}

#[test]
fn scene_wheel_events_are_not_replayed_as_panel_scroll() {
    let (mut app, window) = input_app(Vec2::new(200.0, 100.0));
    send_wheel(&mut app, window, MouseScrollUnit::Line, -1.0);
    app.world_mut().run_schedule(Update);

    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(1100.0, 100.0)));
    send_wheel(&mut app, window, MouseScrollUnit::Line, -1.0);
    app.world_mut().run_schedule(Update);

    let mut panel_query = app
        .world_mut()
        .query_filtered::<&ScrollPosition, With<ControlPanel>>();
    assert_eq!(panel_query.single(app.world()).offset_y, 32.0);
}

#[test]
fn pixel_wheel_scroll_is_normalized_to_logical_panel_pixels() {
    let (mut app, window) = input_app(Vec2::new(1100.0, 100.0));
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .resolution
        .set_scale_factor_override(Some(2.0));

    send_wheel(&mut app, window, MouseScrollUnit::Pixel, -64.0);
    app.world_mut().run_schedule(Update);

    let mut panel_query = app
        .world_mut()
        .query_filtered::<&ScrollPosition, With<ControlPanel>>();
    assert_eq!(panel_query.single(app.world()).offset_y, 32.0);
}

fn framing_app(cells: &[u32]) -> (App, Entity) {
    let mut app = App::new();
    app.insert_resource(current_with(
        frame_with(snapshot_at_cells(cells), Vec::new(), TimeControl::X1, None),
        1,
    ))
    .insert_resource(CameraFraming::default())
    .add_systems(Update, fit_camera_to_scene);
    let mut window = Window::default();
    window.resolution.set(1280.0, 720.0);
    app.world_mut().spawn((window, PrimaryWindow));
    let camera = app
        .world_mut()
        .spawn((
            Camera2d,
            Transform::default(),
            OrthographicProjection::default_2d(),
        ))
        .id();
    (app, camera)
}

#[test]
fn camera_refits_when_scene_bounds_change_without_viewport_change() {
    let (mut app, camera) = framing_app(&[0]);
    app.world_mut().run_schedule(Update);
    let first_scale = app
        .world()
        .get::<OrthographicProjection>(camera)
        .unwrap()
        .scale;
    let first_key = app.world().resource::<CameraFraming>().0.unwrap();
    assert_eq!(first_scale, 1.0);

    // Same viewport, wider scene: the old viewport-only cache kept the
    // first framing; the fit key must now include the new bounds.
    app.world_mut()
        .resource_mut::<CurrentPresentation>()
        .frame
        .as_mut()
        .expect("frame")
        .snapshot = snapshot_at_cells(&[0, 66]);
    app.world_mut().run_schedule(Update);
    let second_scale = app
        .world()
        .get::<OrthographicProjection>(camera)
        .unwrap()
        .scale;
    let second_key = app.world().resource::<CameraFraming>().0.unwrap();
    assert!(second_scale > first_scale);
    assert_ne!(second_key.maximum, first_key.maximum);
    assert_eq!(second_key.viewport, first_key.viewport);
}

#[test]
fn single_cell_scene_fits_camera_without_panic() {
    let (mut app, camera) = framing_app(&[0]);
    app.world_mut().run_schedule(Update);
    let projection = app.world().get::<OrthographicProjection>(camera).unwrap();
    assert!(projection.scale.is_finite());
    assert_eq!(projection.scale, 1.0);
}

#[test]
fn pixel_wheel_zoom_is_normalized_by_window_scale_factor() {
    let (mut app, window) = input_app(Vec2::new(200.0, 100.0));
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .resolution
        .set_scale_factor_override(Some(2.0));

    send_wheel(&mut app, window, MouseScrollUnit::Pixel, 64.0);
    app.world_mut().run_schedule(Update);

    let mut camera_query = app
        .world_mut()
        .query_filtered::<&OrthographicProjection, With<Camera2d>>();
    let camera_scale = camera_query.single(app.world()).scale;
    assert!((camera_scale - 0.92).abs() < f32::EPSILON);
}
