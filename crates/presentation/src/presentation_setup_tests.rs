//! Setup-form presentation regressions (TASK-121).

use super::*;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::ButtonState;
use replatform_simulation::TraitKind;

fn setup_frame(display_name: &str) -> PresentationFrame {
    let mut frame = frame_with(
        PresentationSnapshot {
            tick: Tick(0),
            replay_hash: 0,
            sims: Vec::new(),
            objects: Vec::new(),
            district: None,
        },
        Vec::new(),
        TimeControl::Paused,
        None,
    );
    frame.setup = Some(SetupProjection {
        display_name: display_name.to_owned(),
        traits: Traits::default(),
        household: None,
        home_lot: Some(LotId(1)),
        career: None,
        career_options: Vec::new(),
        free_lots: vec![LotId(1), LotId(2)],
        existing_households: vec![HouseholdId(3)],
        last_rejection: None,
    });
    frame
}

#[test]
fn setup_ui_exposes_form_controls_and_copy_intents() {
    let mut app = App::new();
    app.insert_resource(current_with(setup_frame("Ada"), 1));
    app.add_systems(Startup, setup_ui);
    app.world_mut().run_schedule(Startup);

    let mut text_query = app.world_mut().query::<&Text>();
    let texts: Vec<String> = text_query
        .iter(app.world())
        .map(|text| text.0.clone())
        .collect();
    for expected in ["New game setup", "Name: ▌", "Start game", "Cancel"] {
        assert!(
            texts.iter().any(|text| text == expected),
            "missing setup text {expected}"
        );
    }

    let mut intent_query = app.world_mut().query::<&UiIntent>();
    let intents: Vec<UiIntent> = intent_query.iter(app.world()).copied().collect();
    for expected in [
        UiIntent::Setup(SetupIntent::Start),
        UiIntent::Setup(SetupIntent::Cancel),
        UiIntent::Setup(SetupIntent::Name(SetupNameEdit::Backspace)),
        UiIntent::Setup(SetupIntent::Name(SetupNameEdit::Clear)),
        UiIntent::Setup(SetupIntent::Trait {
            kind: TraitKind::Empathy,
            delta: -10,
        }),
        UiIntent::Setup(SetupIntent::Trait {
            kind: TraitKind::Empathy,
            delta: 10,
        }),
    ] {
        assert!(
            intents.contains(&expected),
            "missing setup intent {expected:?}"
        );
    }
}

#[test]
fn refresh_setup_panel_renders_the_draft_and_rebuilds_choice_lists() {
    let mut app = App::new();
    app.insert_resource(current_with(setup_frame("Ada"), 1));
    app.add_systems(Startup, setup_ui);
    app.add_systems(Update, refresh_setup_panel);
    app.update();

    let mut text_query = app.world_mut().query::<(&SetupText, &Text)>();
    let texts: Vec<(SetupText, String)> = text_query
        .iter(app.world())
        .map(|(slot, text)| (*slot, text.0.clone()))
        .collect();
    assert!(texts.contains(&(SetupText::Name, "Name: Ada▌".to_owned())));
    assert!(texts.contains(&(SetupText::Home, "Home lot: 1".to_owned())));
    assert!(texts.contains(&(SetupText::Household, "Household: new".to_owned())));

    let mut intent_query = app.world_mut().query::<&UiIntent>();
    let intents: Vec<UiIntent> = intent_query.iter(app.world()).copied().collect();
    assert!(intents.contains(&UiIntent::Setup(SetupIntent::Home(LotId(1)))));
    assert!(intents.contains(&UiIntent::Setup(SetupIntent::Home(LotId(2)))));
    assert!(intents.contains(&UiIntent::Setup(SetupIntent::Household(None))));
    assert!(
        intents.contains(&UiIntent::Setup(SetupIntent::Household(Some(HouseholdId(
            3
        )))))
    );
}

#[test]
fn setup_text_input_applies_only_while_setup_is_active() {
    let mut app = App::new();
    app.add_event::<KeyboardInput>();
    app.insert_resource(current_with(setup_frame("Ada"), 1));
    app.insert_resource(PendingCommands::default());
    app.add_systems(Update, handle_setup_text_input);

    let _ = app
        .world_mut()
        .send_event(key_event(Key::Character("Z".into())));
    app.update();
    assert_eq!(
        app.world().resource::<PendingCommands>().0,
        vec![UiIntent::Setup(SetupIntent::Name(SetupNameEdit::Push('Z')))]
    );

    app.insert_resource(current_with(
        frame_with(
            PresentationSnapshot {
                tick: Tick(0),
                replay_hash: 0,
                sims: Vec::new(),
                objects: Vec::new(),
                district: None,
            },
            Vec::new(),
            TimeControl::Paused,
            None,
        ),
        2,
    ));
    app.world_mut().resource_mut::<PendingCommands>().0.clear();
    let _ = app
        .world_mut()
        .send_event(key_event(Key::Character("Q".into())));
    app.update();
    assert!(app.world().resource::<PendingCommands>().0.is_empty());
}

#[test]
fn game_hotkeys_are_suppressed_while_setup_is_active() {
    let mut app = App::new();
    app.insert_resource(current_with(setup_frame("Ada"), 1));
    app.insert_resource(PendingCommands::default());
    app.insert_resource(ButtonInput::<KeyCode>::default());
    app.add_systems(Update, handle_keyboard_controls);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Space);
    app.update();
    assert!(app.world().resource::<PendingCommands>().0.is_empty());

    app.insert_resource(current_with(
        frame_with(
            PresentationSnapshot {
                tick: Tick(0),
                replay_hash: 0,
                sims: Vec::new(),
                objects: Vec::new(),
                district: None,
            },
            Vec::new(),
            TimeControl::X1,
            None,
        ),
        2,
    ));
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Space);
    app.update();
    assert_eq!(
        app.world().resource::<PendingCommands>().0,
        vec![UiIntent::TogglePause]
    );
}

#[test]
fn inspection_projection_carries_the_authored_display_name() {
    let mut world = demo_world();
    world.sims.truncate(1);
    let mut context = SimulationContext::new(SimulationSeed(1));
    context.identities.insert(
        world.sims[0].id,
        replatform_simulation::SimIdentity {
            display_name: "Ada".to_owned(),
        },
    );
    let projected = project_sim_inspection(
        &world,
        &context,
        &DistrictLayout::default(),
        &StreamingState::default(),
        &Default::default(),
    );
    assert_eq!(projected[0].display_name, Some("Ada".to_owned()));

    context.identities.clear();
    let projected = project_sim_inspection(
        &world,
        &context,
        &DistrictLayout::default(),
        &StreamingState::default(),
        &Default::default(),
    );
    assert_eq!(projected[0].display_name, None);
}

fn key_event(logical_key: Key) -> KeyboardInput {
    KeyboardInput {
        key_code: KeyCode::KeyA,
        logical_key,
        state: ButtonState::Pressed,
        repeat: false,
        window: Entity::PLACEHOLDER,
    }
}
