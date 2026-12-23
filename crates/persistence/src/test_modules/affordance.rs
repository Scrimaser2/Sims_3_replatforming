use super::*;
use replatform_simulation::{
    affordance_definition, ActionStatus, GroupAffordanceSessions, Motive, AFFORDANCE_BED_SLEEP,
    AFFORDANCE_TOILET_USE, AFFORDANCE_TV_WATCH_TOGETHER,
};

fn running_interact(affordance: replatform_world::AffordanceId, target: ObjectId) -> Action {
    let mut action = Action::new_targeted(
        ActionId(1),
        replatform_simulation::ActionKind::Interact(affordance),
        target,
        5,
    );
    action.status = ActionStatus::Running;
    action
}

#[test]
fn content_registry_registers_affordances_without_duplication() {
    let mut registry = ContentRegistry::default();
    let definition = affordance_definition(AFFORDANCE_TOILET_USE)
        .unwrap()
        .clone();
    registry.register_affordance(definition.clone()).unwrap();
    assert_eq!(registry.affordances[&definition.id], definition);
    assert_eq!(
        registry.register_affordance(definition.clone()),
        Err(ContentError::DuplicateAffordance(definition.id))
    );

    let mut invalid = definition;
    invalid.id = replatform_world::AffordanceId(999);
    invalid.duration_ticks = 0;
    assert_eq!(
        registry.register_affordance(invalid),
        Err(ContentError::InvalidAffordance(
            replatform_world::AffordanceId(999)
        ))
    );
}

#[test]
fn content_executor_applies_catalog_affordance() {
    let (mut world, mut context) = fixture();
    world.sims[0].needs.bladder = Motive::new(0.5, 0.0, world.time);
    let action = DataDrivenAction {
        id: ContentId(9),
        name: "Toilet".to_owned(),
        duration_ticks: 1,
        target_required: false,
        effects: vec![ActionEffect::ApplyAffordance(AFFORDANCE_TOILET_USE)],
    };
    let mut trace = SimulationTrace::default();

    execute_data_action(
        &mut world,
        &mut context,
        &mut trace,
        &action,
        SimId(1),
        Tick(0),
    )
    .unwrap();

    assert!(world.sims[0].needs.bladder.value > 0.5);
}

#[test]
fn content_executor_rejects_unknown_affordance_before_any_effect() {
    let (mut world, mut context) = fixture();
    world.sims[0].needs.bladder = Motive::new(0.5, 0.0, world.time);
    let action = DataDrivenAction {
        id: ContentId(9),
        name: "Broken".to_owned(),
        duration_ticks: 1,
        target_required: false,
        effects: vec![
            ActionEffect::TraceMarker("first".to_owned()),
            ActionEffect::ApplyAffordance(replatform_world::AffordanceId(999)),
        ],
    };
    let mut trace = SimulationTrace::default();

    let result = execute_data_action(
        &mut world,
        &mut context,
        &mut trace,
        &action,
        SimId(1),
        Tick(0),
    );

    assert_eq!(
        result,
        Err(ContentExecutionError::UnknownAffordance(
            replatform_world::AffordanceId(999)
        ))
    );
    assert_eq!(world.sims[0].needs.bladder.value, 0.5);
    assert_eq!(trace.events().count(), 0);
}

#[test]
fn save_rejects_interact_with_unknown_affordance() {
    let (mut world, context) = fixture();
    world.objects.push(WorldObject {
        id: ObjectId(1),
        kind: WorldObjectKind::Bed,
    });
    world.sims[0].actions.push_back(Action::new_targeted(
        ActionId(1),
        replatform_simulation::ActionKind::Interact(replatform_world::AffordanceId(999)),
        ObjectId(1),
        3,
    ));
    world.sims[0].next_action_id = 2;

    let result = encode(snapshot(&world, &context, None, None));

    assert!(
        matches!(result, Err(SaveError::InvalidPayload(message)) if message.contains("unknown affordance"))
    );
}

#[test]
fn save_rejects_affordance_object_kind_mismatch() {
    let (mut world, context) = fixture();
    world.objects.push(WorldObject {
        id: ObjectId(1),
        kind: WorldObjectKind::Fridge,
    });
    world.sims[0].actions.push_back(Action::new_targeted(
        ActionId(1),
        replatform_simulation::ActionKind::Interact(AFFORDANCE_BED_SLEEP),
        ObjectId(1),
        3,
    ));
    world.sims[0].next_action_id = 2;

    let result = encode(snapshot(&world, &context, None, None));

    assert!(
        matches!(result, Err(SaveError::InvalidPayload(message)) if message.contains("does not match the object kind"))
    );
}

#[test]
fn save_rejects_two_running_users_of_one_slot() {
    let (mut world, context) = fixture();
    world.objects.push(WorldObject {
        id: ObjectId(1),
        kind: WorldObjectKind::Bed,
    });
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        needs: Needs::default(),
        actions: VecDeque::new(),
        next_action_id: 2,
    });
    for sim in &mut world.sims {
        sim.actions
            .push_back(running_interact(AFFORDANCE_BED_SLEEP, ObjectId(1)));
        sim.next_action_id = 2;
    }

    let result = encode(snapshot(&world, &context, None, None));

    assert!(
        matches!(result, Err(SaveError::InvalidPayload(message)) if message.contains("static capacity"))
    );
}

#[test]
fn save_rejects_group_session_without_matching_action() {
    let (mut world, mut context) = fixture();
    world.objects.push(WorldObject {
        id: ObjectId(1),
        kind: WorldObjectKind::Tv,
    });
    let definition = affordance_definition(AFFORDANCE_TV_WATCH_TOGETHER).unwrap();
    context
        .group_sessions
        .start(definition, ObjectId(1), [SimId(1)])
        .unwrap();

    let result = encode(snapshot(&world, &context, None, None));

    assert!(
        matches!(result, Err(SaveError::InvalidPayload(message)) if message.contains("no matching running action"))
    );
}

#[test]
fn group_session_survives_save_restore() {
    let (mut world, mut context) = fixture();
    world.objects.push(WorldObject {
        id: ObjectId(1),
        kind: WorldObjectKind::Tv,
    });
    world.sims[0]
        .actions
        .push_back(running_interact(AFFORDANCE_TV_WATCH_TOGETHER, ObjectId(1)));
    world.sims[0].next_action_id = 2;
    let definition = affordance_definition(AFFORDANCE_TV_WATCH_TOGETHER).unwrap();
    context
        .group_sessions
        .start(definition, ObjectId(1), [SimId(1)])
        .unwrap();

    let payload = snapshot(&world, &context, None, None);
    let restored = restore(decode(&encode(payload).unwrap()).unwrap()).unwrap();

    assert_eq!(restored.context.group_sessions, context.group_sessions);
    assert_eq!(restored.world, world);
}

#[test]
fn empty_group_sessions_re_encode_legacy_shape() {
    let (world, context) = fixture();
    let value = serde_json::to_value(context.snapshot()).unwrap();
    assert!(value.get("group_sessions").is_none());
    let payload = snapshot(&world, &context, None, None);
    let decoded: SimulationContextSnapshot =
        serde_json::from_slice(&serde_json::to_vec(&payload.context).unwrap()).unwrap();
    assert_eq!(decoded.group_sessions, GroupAffordanceSessions::default());
}
