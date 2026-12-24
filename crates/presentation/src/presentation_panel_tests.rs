//! Panel shell and presentation-locality regressions (TASK-120).

use super::*;
use replatform_simulation::CareerId;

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
            career: None,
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
fn finances_panel_shows_budget_catalog_and_career_actions() {
    let mut frame = shell_frame();
    frame.controlled_household = Some(HouseholdId(1));
    frame.sims[0].career = Some(CareerProjection {
        id: 3,
        name: "Professional",
        wage: 200,
    });
    frame.finances.insert(
        HouseholdId(1),
        HouseholdFinancesProjection {
            household: 1,
            balance: 760,
            debt: 0,
            income_total: 280,
            expense_total: 120,
            debt_increases: 0,
            recent_transactions: vec![TransactionProjection {
                id: 1,
                tick: 100,
                direction: TransactionDirection::Expense,
                amount: 50,
                source: TransactionSource::External,
            }],
            catalog: vec![
                CatalogItemProjection {
                    object_id: 20_001,
                    kind: replatform_simulation::WorldObjectKind::Tv,
                    price: 220,
                    owned: false,
                    owner: None,
                },
                CatalogItemProjection {
                    object_id: 20_002,
                    kind: replatform_simulation::WorldObjectKind::Desk,
                    price: 140,
                    owned: true,
                    owner: Some(1),
                },
            ],
        },
    );

    let mut app = App::new();
    app.insert_resource(current_with(frame, 1));
    app.add_systems(Startup, setup_ui);
    app.add_systems(
        Update,
        (
            refresh_finances_panel,
            refresh_finances_catalog,
            refresh_finances_career,
        )
            .chain(),
    );
    app.update();
    app.update();

    let texts: Vec<String> = app
        .world_mut()
        .query::<&Text>()
        .iter(app.world())
        .map(|t| t.0.clone())
        .collect();
    assert!(
        texts.iter().any(|text| text.contains("Balance: 760")),
        "finances summary missing balance"
    );
    assert!(
        texts
            .iter()
            .any(|text| text.contains("Career: Professional (wage 200)")),
        "career label missing"
    );
    let intents: Vec<UiIntent> = app
        .world_mut()
        .query::<&UiIntent>()
        .iter(app.world())
        .copied()
        .collect();
    assert!(
        intents.contains(&UiIntent::PurchaseObject(ObjectId(20_001))),
        "unowned catalog item must offer Buy"
    );
    assert!(
        intents.contains(&UiIntent::AssignCareer(CareerId(2))),
        "career buttons must offer catalog changes"
    );
    assert!(
        !intents.contains(&UiIntent::PurchaseObject(ObjectId(20_002))),
        "owned catalog item must not offer Buy"
    );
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
        "Finances: unavailable",
        "Catalog:",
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
