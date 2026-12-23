//! Panel shell and presentation-locality regressions (TASK-120).

use super::*;

fn shell_frame() -> PresentationFrame {
    let sim = SimId(1);
    let location = WorldLocation {
        region_id: RegionId(1),
        lot_id: LotId(1),
        building_id: None,
        cell_id: Some(CellId(1)),
    };
    frame_with(
        PresentationSnapshot {
            tick: Tick(7),
            replay_hash: 0,
            sims: vec![SimProjection {
                id: sim,
                needs: NeedValues::full(0.5),
                location: Some(location),
                action: None,
            }],
            objects: Vec::new(),
            district: None,
        },
        vec![SimInspectionProjection {
            id: sim,
            display_name: None,
            needs: NeedValues::full(0.75),
            need_reasons: Default::default(),
            household: HouseholdId(1),
            traits: Traits::default(),
            emotions: Vec::new(),
            actions: Vec::new(),
            location: Some(location),
            region_residency: None,
        }],
        TimeControl::X1,
        Some(sim),
    )
}

#[test]
fn panel_intent_toggles_visibility_and_never_reaches_driver() {
    let world = demo_world();
    let context = SimulationContext::new(SimulationSeed(42));
    let (driver, handle) = TestDriver::new(world, context);
    let mut app = App::new();
    app.insert_resource(SessionDriverResource::new(driver));
    app.insert_resource(current_with(shell_frame(), 1));
    app.insert_resource(PendingCommands(vec![UiIntent::OpenPanel(PanelKind::Needs)]));
    app.insert_resource(CommandFeedback::default());
    app.insert_resource(PanelState::default());
    app.insert_resource(ProjectionDirty::default());
    app.add_systems(
        Update,
        (apply_pending_commands, apply_panel_visibility).chain(),
    );
    let body = app
        .world_mut()
        .spawn((PanelBody(PanelKind::Needs), Node::default()))
        .id();

    app.update();

    assert!(!app
        .world()
        .resource::<PanelState>()
        .is_open(PanelKind::Needs));
    assert_eq!(
        app.world().get::<Node>(body).expect("panel body").display,
        Display::None
    );
    assert!(handle.intents().is_empty());
}

#[test]
fn ui_shell_exposes_m1_panels_and_controls() {
    let mut app = App::new();
    app.insert_resource(current_with(shell_frame(), 1));
    app.add_systems(Startup, setup_ui);
    app.world_mut().run_schedule(Startup);

    let mut text_query = app.world_mut().query::<&Text>();
    let texts: Vec<String> = text_query
        .iter(app.world())
        .map(|text| text.0.clone())
        .collect();
    for expected in [
        "Needs",
        "Action queue",
        "Household",
        "Relationships",
        "Finances",
        "Notifications",
        "City overview",
        "M1: relationships off (TASK-130)",
        "M1: finances off (TASK-126)",
        "Save",
        "Load",
        "FF 100",
        "Queue Eat",
        "Queue Sleep",
        "Cancel queued",
    ] {
        assert!(
            texts.iter().any(|text| text == expected),
            "missing shell text {expected}"
        );
    }

    let mut intent_query = app.world_mut().query::<&UiIntent>();
    let intents: Vec<UiIntent> = intent_query.iter(app.world()).copied().collect();
    for expected in [
        UiIntent::OpenPanel(PanelKind::Needs),
        UiIntent::SetFastForward(100),
        UiIntent::Queue(ActionKind::Eat),
        UiIntent::Save,
        UiIntent::Load,
    ] {
        assert!(
            intents.contains(&expected),
            "missing shell intent {expected:?}"
        );
    }
}

#[test]
fn sim_button_list_rebuilds_only_when_content_changes() {
    let mut app = App::new();
    app.insert_resource(current_with(shell_frame(), 1));
    app.add_systems(Update, refresh_sim_buttons);
    let list = app.world_mut().spawn(SimButtonList).id();

    app.update();
    let first: Vec<Entity> = app
        .world()
        .get::<Children>(list)
        .map(|children| children.iter().copied().collect())
        .unwrap_or_default();
    assert_eq!(first.len(), 1);

    app.update();
    let second: Vec<Entity> = app
        .world()
        .get::<Children>(list)
        .map(|children| children.iter().copied().collect())
        .unwrap_or_default();
    assert_eq!(first, second);
}
