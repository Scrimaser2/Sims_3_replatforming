use super::*;
use bevy::time::{TimePlugin, TimeUpdateStrategy};

/// Headless app with the production pacing chain, driven frame-by-frame with
/// manual durations.
fn schedule_app(control: TimeControl, frame: Duration, with_cap: bool) -> (App, TestDriverHandle) {
    let world = demo_world();
    let context = SimulationContext::new(SimulationSeed(42));
    let (driver, handle) = TestDriver::new(world, context);
    let initial = CurrentPresentation {
        version: driver.frame_version(),
        frame: Some(driver.frame()),
    };
    let mut app = App::new();
    app.add_plugins(TimePlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(frame));
    app.insert_resource(SessionDriverResource::new(driver));
    app.insert_resource(SimulationPacing::default());
    app.insert_resource(initial);
    app.insert_resource(ProjectionDirty::default());
    if with_cap {
        app.add_systems(Update, (advance_session, refresh_projection).chain());
    } else {
        app.add_systems(Update, (advance_unclamped, refresh_projection).chain());
    }
    // Warmup: Bevy's first update always has a zero real-time delta (it only
    // initialises the clock), so consume it here at 1x; each subsequent
    // `app.update()` in a test is one measured frame. The control under test
    // is applied after warmup so `FastForward` is not consumed by it.
    app.update();
    handle.set_time_control(control);
    (app, handle)
}

/// Negative control: the same request without the per-frame cap.
fn advance_unclamped(
    real_time: Res<Time<Real>>,
    mut pacing: ResMut<SimulationPacing>,
    mut driver: ResMut<SessionDriverResource>,
) {
    let control = driver.0.time_control();
    let requested = pacing.requested_steps(control, real_time.delta(), Duration::MAX);
    if requested > 0 {
        let _ = driver.0.advance_ticks(requested);
    }
}

#[test]
fn pacing_uses_canonical_tick_rate_and_bounds() {
    assert_eq!(NANOS_PER_TICK, 50_000_000);
    assert_eq!(MAX_FIXED_STEPS_PER_FRAME, 4);
    assert_eq!(VIRTUAL_MAX_DELTA, Duration::from_millis(250));
}

#[test]
fn huge_delta_at_max_speed_is_bounded_to_per_frame_cap() {
    // 60 s stall at 4x: elapsed is clamped to 250 ms * 4 = 1 s (20 ticks),
    // the cap executes exactly 4 and counts the other 16 as debt.
    let (mut app, handle) = schedule_app(TimeControl::X4, Duration::from_secs(60), true);
    app.update();
    assert_eq!(handle.advance_calls(), vec![MAX_FIXED_STEPS_PER_FRAME]);
    assert_eq!(app.world().resource::<SimulationPacing>().debt(), 16);
    assert_eq!(handle.tick().0, MAX_FIXED_STEPS_PER_FRAME);
    let current = app.world().resource::<CurrentPresentation>();
    assert_eq!(
        current.snapshot().expect("frame").tick.0,
        MAX_FIXED_STEPS_PER_FRAME
    );
}

#[test]
fn huge_delta_without_cap_reproduces_unbounded_catch_up() {
    // Negative control: without the frame cap the same stall requests and
    // executes thousands of steps in one frame.
    let (mut app, handle) = schedule_app(TimeControl::X4, Duration::from_secs(60), false);
    app.update();
    assert_eq!(handle.advance_calls(), vec![4_800]);
    assert_eq!(handle.tick().0, 4_800);
}

#[test]
fn stall_at_normal_speed_is_bounded_and_clamped_debt_is_counted() {
    // 10 s stall at 1x: elapsed is clamped to 250 ms = 5 ticks; the cap runs
    // 4 and counts the single discarded step. Tick numbers stay consecutive.
    let (mut app, handle) = schedule_app(TimeControl::X1, Duration::from_secs(10), true);
    app.update();
    assert_eq!(handle.advance_calls(), vec![MAX_FIXED_STEPS_PER_FRAME]);
    assert_eq!(app.world().resource::<SimulationPacing>().debt(), 1);
}

#[test]
fn pause_freezes_simulation_and_speed_scales_ticks() {
    let (mut app, handle) = schedule_app(TimeControl::X1, Duration::from_millis(50), true);
    app.update();
    assert_eq!(handle.tick().0, 1);

    handle.set_time_control(TimeControl::Paused);
    app.update();
    app.update();
    assert_eq!(handle.tick().0, 1);

    handle.set_time_control(TimeControl::X1);
    app.update();
    assert_eq!(handle.tick().0, 2);

    handle.set_time_control(TimeControl::X2);
    app.update();
    assert_eq!(handle.tick().0, 4);
    handle.set_time_control(TimeControl::X4);
    app.update();
    assert_eq!(handle.tick().0, 8);
    assert_eq!(app.world().resource::<SimulationPacing>().debt(), 0);
}

#[test]
fn fast_forward_requests_the_validated_step_count() {
    let (mut app, handle) = schedule_app(
        TimeControl::FastForward { ticks_per_step: 12 },
        Duration::from_millis(16),
        true,
    );
    app.update();
    assert_eq!(handle.advance_calls(), vec![12]);
    assert_eq!(handle.tick().0, 12);
    assert_eq!(app.world().resource::<SimulationPacing>().debt(), 0);
}

#[test]
fn tab_without_selection_selects_first_sim_not_second() {
    let ids = [SimId(1), SimId(2), SimId(3)];
    assert_eq!(next_tab_selection(None, &ids), Some(SimId(1)));
    assert_eq!(next_tab_selection(Some(SimId(1)), &ids), Some(SimId(2)));
    assert_eq!(next_tab_selection(Some(SimId(3)), &ids), Some(SimId(1)));
    assert_eq!(next_tab_selection(Some(SimId(99)), &ids), Some(SimId(1)));
    assert_eq!(next_tab_selection(None, &[]), None);
    assert_eq!(next_tab_selection(Some(SimId(1)), &[]), None);
}

#[test]
fn tab_key_emits_select_intent_for_next_sim() {
    let mut world = demo_world();
    let mut second = world.sims[0].clone();
    second.id = SimId(2);
    world.sims.push(second);
    let first_id = world.sims[0].id;
    let second_id = world.sims[1].id;
    let (driver, _handle) = TestDriver::new(world, SimulationContext::new(SimulationSeed(42)));
    let mut app = App::new();
    app.insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(PendingCommands::default())
        .insert_resource(SessionDriverResource::new(driver))
        .insert_resource(CurrentPresentation {
            version: 1,
            frame: Some(frame_with_sims(&[first_id, second_id], None)),
        })
        .add_systems(Update, handle_keyboard_controls);

    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Tab);
    app.world_mut().run_schedule(Update);
    assert_eq!(
        app.world().resource::<PendingCommands>().0,
        vec![UiIntent::Select(first_id)]
    );

    // Simulate the next pulled frame with the first Sim controlled.
    app.world_mut()
        .resource_mut::<CurrentPresentation>()
        .frame
        .as_mut()
        .expect("frame")
        .controlled_sim = Some(first_id);
    app.world_mut().resource_mut::<PendingCommands>().0.clear();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(KeyCode::Tab);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Tab);
    app.world_mut().run_schedule(Update);
    assert_eq!(
        app.world().resource::<PendingCommands>().0,
        vec![UiIntent::Select(second_id)]
    );
}

fn frame_with_sims(sim_ids: &[SimId], controlled_sim: Option<SimId>) -> PresentationFrame {
    PresentationFrame {
        snapshot: PresentationSnapshot {
            tick: Tick(0),
            replay_hash: 0,
            sims: sim_ids
                .iter()
                .map(|id| SimProjection {
                    id: *id,
                    needs: NeedValues::full(1.0),
                    location: None,
                    action: None,
                })
                .collect(),
            objects: Vec::new(),
            district: None,
        },
        sims: sim_ids
            .iter()
            .map(|id| SimInspectionProjection {
                id: *id,
                display_name: None,
                needs: NeedValues::full(1.0),
                need_reasons: Default::default(),
                household: HouseholdId(1),
                traits: Traits::default(),
                emotions: Vec::new(),
                actions: Vec::new(),
                location: None,
                region_residency: None,
                career: None,
            })
            .collect(),
        time_control: TimeControl::X1,
        controlled_sim,
        controlled_household: None,
        finances: BTreeMap::new(),
        overview: OverviewProjection::default(),
        notifications: Vec::new(),
        story_summary: None,
        setup: None,
    }
}

#[test]
fn empty_world_projection_and_setup_do_not_panic() {
    let mut world = demo_world();
    world.sims.clear();
    world.objects.clear();
    world.sim_positions.clear();
    let context = SimulationContext::new(SimulationSeed(42));
    let snapshot = project(&world, &context, &SimulationTrace::default(), None, None);
    assert!(snapshot.sims.is_empty());
    assert!(snapshot.objects.is_empty());

    let mut app = App::new();
    app.insert_resource(CurrentPresentation {
        version: 1,
        frame: Some(PresentationFrame {
            snapshot,
            sims: Vec::new(),
            time_control: TimeControl::X1,
            controlled_sim: None,
            controlled_household: None,
            finances: BTreeMap::new(),
            overview: OverviewProjection::default(),
            notifications: Vec::new(),
            story_summary: None,
            setup: None,
        }),
    })
    .insert_resource(CameraFraming::default())
    .add_systems(Startup, setup);
    app.world_mut().run_schedule(Startup);
    let mut cameras = app
        .world_mut()
        .query_filtered::<&Camera2d, With<Camera2d>>();
    assert_eq!(cameras.iter(app.world()).count(), 1);
}
