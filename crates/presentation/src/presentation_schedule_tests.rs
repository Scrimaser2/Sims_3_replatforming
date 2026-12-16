use super::*;
use bevy::time::{TimePlugin, TimeUpdateStrategy};

/// Headless app with the production time configuration and the production
/// `FixedUpdate` chain, driven frame-by-frame with manual durations.
fn schedule_app(world: WorldState, with_clamp: bool, speed: f64, frame: Duration) -> App {
    let context = SimulationContext::new(SimulationSeed(42));
    let trace = SimulationTrace::default();
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Time, trace_tick)
        .with_phase_system(SimulationPhase::Actions, advance_action_queues);
    let district = DistrictLayout::default();
    let streaming = StreamingState::default();
    let initial = CurrentPresentation {
        snapshot: project(&world, &trace, Some(&district), Some(&streaming)),
        sims: project_sim_inspection(&world, &context, &district),
        version: 1,
    };
    let mut app = App::new();
    app.add_plugins(TimePlugin);
    configure_presentation_time(&mut app);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(frame));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_relative_speed_f64(speed);
    app.insert_resource(PresentationSimulation {
        world,
        context,
        trace,
        scheduler,
        district,
        streaming,
    })
    .insert_resource(initial)
    .insert_resource(ProjectionDirty::default())
    .insert_resource(ClampedSimulationDebt::default());
    if with_clamp {
        app.add_systems(
            FixedUpdate,
            (
                clamp_fixed_catch_up,
                advance_presentation_simulation,
                refresh_projection,
            )
                .chain(),
        );
    } else {
        app.add_systems(
            FixedUpdate,
            (advance_presentation_simulation, refresh_projection).chain(),
        );
    }
    // Warmup: Bevy's first update always has a zero real-time delta (it only
    // initialises the clock), so consume it here; each subsequent
    // `app.update()` in a test is one measured frame.
    app.update();
    app
}

fn tick_of(app: &App) -> u64 {
    app.world()
        .resource::<PresentationSimulation>()
        .world
        .time
        .tick
        .0
}

fn version_of(app: &App) -> u64 {
    app.world().resource::<CurrentPresentation>().version
}

#[test]
fn fixed_timestep_is_pinned_to_canonical_tick_rate() {
    let app = schedule_app(demo_world(), true, 1.0, Duration::from_millis(16));
    assert_eq!(
        app.world().resource::<Time<Fixed>>().timestep(),
        Duration::from_millis(50)
    );
    assert_eq!(
        app.world().resource::<Time<Virtual>>().max_delta(),
        VIRTUAL_MAX_DELTA
    );
}

#[test]
fn huge_delta_at_max_speed_is_bounded_to_per_frame_cap() {
    // 60 s stall at 4x: the virtual clock admits 250 ms * 4 = 1 s (20 ticks),
    // the catch-up clamp executes exactly the cap and counts the rest.
    let mut app = schedule_app(demo_world(), true, 4.0, Duration::from_secs(60));
    app.update();
    assert_eq!(tick_of(&app), MAX_FIXED_STEPS_PER_FRAME);
    assert_eq!(app.world().resource::<ClampedSimulationDebt>().0, 16);
    assert_eq!(
        app.world()
            .resource::<CurrentPresentation>()
            .snapshot
            .tick
            .0,
        MAX_FIXED_STEPS_PER_FRAME
    );
    assert_eq!(version_of(&app), 1 + MAX_FIXED_STEPS_PER_FRAME);
}

#[test]
fn huge_delta_without_clamp_reproduces_unbounded_catch_up() {
    // Negative control: without the clamp system (and with the virtual
    // max-delta disabled, as in the pre-fix code) the same stall executes
    // thousands of steps in one frame — the regression this task fixes.
    let mut app = schedule_app(demo_world(), false, 4.0, Duration::from_secs(60));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::MAX);
    app.update();
    assert_eq!(tick_of(&app), 4800);
    assert!(tick_of(&app) > 1000);
}

#[test]
fn stall_at_normal_speed_is_bounded_and_clamped_debt_is_counted() {
    // 10 s stall at 1x: virtual time admits 250 ms = 5 ticks; the clamp runs
    // the cap (4) and counts the single discarded step. Tick numbers stay
    // consecutive; no tick is silently skipped.
    let mut app = schedule_app(demo_world(), true, 1.0, Duration::from_secs(10));
    app.update();
    assert_eq!(tick_of(&app), MAX_FIXED_STEPS_PER_FRAME);
    assert_eq!(app.world().resource::<ClampedSimulationDebt>().0, 1);
}

#[test]
fn pause_freezes_simulation_and_projection_and_speed_scales_ticks() {
    let mut app = schedule_app(demo_world(), true, 1.0, Duration::from_millis(50));
    app.update();
    assert_eq!(tick_of(&app), 1);

    app.world_mut().resource_mut::<Time<Virtual>>().pause();
    let version_before_pause = version_of(&app);
    app.update();
    app.update();
    assert_eq!(tick_of(&app), 1);
    assert_eq!(version_of(&app), version_before_pause);

    app.world_mut().resource_mut::<Time<Virtual>>().unpause();
    app.update();
    assert_eq!(tick_of(&app), 2);

    // 50 ms of real time per frame at 2x / 4x virtual speed.
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_relative_speed_f64(2.0);
    app.update();
    assert_eq!(tick_of(&app), 4);
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_relative_speed_f64(4.0);
    app.update();
    assert_eq!(tick_of(&app), 8);
    assert_eq!(app.world().resource::<ClampedSimulationDebt>().0, 0);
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
fn tab_key_with_no_selection_selects_first_sim() {
    let mut world = demo_world();
    let mut second = world.sims[0].clone();
    second.id = SimId(2);
    world.sims.push(second);
    let first_id = world.sims[0].id;
    let second_id = world.sims[1].id;
    let mut app = App::new();
    app.insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(Time::<Virtual>::default())
        .insert_resource(SelectedSim(None))
        .insert_resource(CurrentPresentation {
            snapshot: project(&world, &SimulationTrace::default(), None, None),
            sims: project_sim_inspection(
                &world,
                &SimulationContext::new(SimulationSeed(42)),
                &DistrictLayout::default(),
            ),
            version: 1,
        })
        .add_systems(Update, handle_keyboard_controls);

    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Tab);
    app.world_mut().run_schedule(Update);
    assert_eq!(app.world().resource::<SelectedSim>().0, Some(first_id));

    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(KeyCode::Tab);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Tab);
    app.world_mut().run_schedule(Update);
    assert_eq!(app.world().resource::<SelectedSim>().0, Some(second_id));
}

#[test]
fn prepare_demo_world_handles_empty_world_without_panic() {
    let mut world = demo_world();
    world.sims.clear();
    world.objects.clear();
    world.sim_positions.clear();
    prepare_demo_world(&mut world);
    assert!(world.sims.is_empty());
    assert_eq!(world.objects.len(), 1);
}

#[test]
fn prepare_demo_world_tunes_first_sim_when_present() {
    let mut world = demo_world();
    prepare_demo_world(&mut world);
    assert_eq!(world.sims[0].hunger.value, 0.35);
    assert_eq!(world.sims[0].actions.len(), 1);
    assert_eq!(world.sims[0].actions[0].kind, ActionKind::Eat);
}

#[test]
fn empty_world_projection_and_setup_do_not_panic() {
    let mut world = demo_world();
    world.sims.clear();
    world.objects.clear();
    world.sim_positions.clear();
    let snapshot = project(&world, &SimulationTrace::default(), None, None);
    assert!(snapshot.sims.is_empty());
    assert!(snapshot.objects.is_empty());

    let mut app = App::new();
    app.insert_resource(CurrentPresentation {
        snapshot,
        sims: Vec::new(),
        version: 1,
    })
    .insert_resource(SelectedSim(None))
    .insert_resource(CameraFraming::default())
    .add_systems(Startup, setup);
    app.world_mut().run_schedule(Startup);
    assert_eq!(app.world().resource::<SelectedSim>().0, None);
    let mut cameras = app
        .world_mut()
        .query_filtered::<&Camera2d, With<Camera2d>>();
    assert_eq!(cameras.iter(app.world()).count(), 1);
}
