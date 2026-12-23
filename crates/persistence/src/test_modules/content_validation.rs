use super::*;

#[test]
fn content_registry_rejects_invalid_duplicates_and_accepts_data_definitions() {
    let mut registry = ContentRegistry::default();
    let object = ObjectDefinition {
        id: ContentId(1),
        name: "Test Fridge".to_owned(),
        kind: WorldObjectKind::Fridge,
        capabilities: vec!["store_food".to_owned()],
    };
    registry.register_object(object.clone()).unwrap();
    assert_eq!(
        registry.register_object(object),
        Err(ContentError::DuplicateId(ContentId(1)))
    );
    assert_eq!(
        registry.register_action(ActionDefinition {
            id: ContentId(2),
            name: "Use".to_owned(),
            kind: Some(replatform_simulation::ActionKind::UseObject),
            duration_ticks: 0,
            target_required: true,
            effects: Vec::new(),
        }),
        Err(ContentError::InvalidDuration(ContentId(2)))
    );
    registry
        .register_action(ActionDefinition {
            id: ContentId(2),
            name: "Use".to_owned(),
            kind: Some(replatform_simulation::ActionKind::UseObject),
            duration_ticks: TICKS_PER_SECOND as u32,
            target_required: true,
            effects: vec![ActionEffect::TraceMarker("use".to_owned())],
        })
        .unwrap();
    assert_eq!(registry.objects[&ContentId(1)].instantiate().id.0, 1);
    assert_eq!(
        registry.actions[&ContentId(2)]
            .instantiate_builtin()
            .unwrap()
            .kind,
        ActionKind::UseObject
    );
    assert_eq!(
        registry.actions[&ContentId(2)].instantiate().effects,
        vec![ActionEffect::TraceMarker("use".to_owned())]
    );
}

#[test]
fn district_and_streaming_state_survive_full_restore() {
    let (world, context) = fixture();
    let district = replatform_world::DistrictLayout::default();
    let streaming = replatform_world::StreamingState::default();
    let encoded = encode(snapshot(
        &world,
        &context,
        Some(district.clone()),
        Some(streaming.clone()),
    ))
    .unwrap();
    let restored = restore(decode(&encoded).unwrap()).unwrap();
    assert_eq!(restored.district, Some(district));
    assert_eq!(restored.streaming, Some(streaming));
}

#[test]
fn partial_restore_api_rejects_optional_state_instead_of_dropping_it() {
    let (mut world, mut context) = fixture();
    let payload = snapshot(
        &world,
        &context,
        Some(replatform_world::DistrictLayout::default()),
        None,
    );
    assert_eq!(
        restore_into(&mut world, &mut context, payload),
        Err(SaveError::PartialRestoreRequiresFullState)
    );
}

#[test]
fn streaming_validation_rejects_unknown_district_region() {
    let (world, context) = fixture();
    let streaming = replatform_world::StreamingState {
        budget: 1,
        regions: std::collections::BTreeMap::from([(
            replatform_world::RegionId(9),
            replatform_world::RegionLease {
                status: replatform_world::RegionResidency::Loaded,
                lease_count: 0,
                last_interest_tick: 0,
            },
        )]),
    };
    let result = encode(snapshot(
        &world,
        &context,
        Some(replatform_world::DistrictLayout::default()),
        Some(streaming),
    ));
    assert!(
        matches!(result, Err(SaveError::InvalidPayload(message)) if message.contains("unknown district region"))
    );
}

#[test]
fn data_driven_effects_execute_against_live_simulation() {
    let (mut world, mut context) = fixture();
    world.sims[0].needs.hunger.value = 0.5;
    let action = DataDrivenAction {
        id: ContentId(7),
        name: "Recover".to_owned(),
        duration_ticks: 1,
        target_required: false,
        effects: vec![
            ActionEffect::TraceMarker("recover".to_owned()),
            ActionEffect::RestoreMotive {
                need: replatform_simulation::NeedKind::Hunger,
                amount_milli: 250,
            },
        ],
    };
    let mut trace = SimulationTrace::default();
    let sim_id = world.sims[0].id;
    execute_data_action(
        &mut world,
        &mut context,
        &mut trace,
        &action,
        sim_id,
        replatform_simulation::Tick(0),
    )
    .unwrap();
    assert!(world.sims[0].needs.hunger.value > 0.5);
    assert_eq!(trace.events().count(), 2);
    assert_eq!(
        query_content_events(&trace, Some(sim_id), Some(ContentId(7)), Some("recover")).len(),
        1
    );
    assert_eq!(
        inspect_sim(&world, &context, &trace, sim_id)
            .unwrap()
            .recent_content_events
            .len(),
        1
    );
}

#[test]
fn data_driven_target_requirement_is_enforced() {
    let (mut world, mut context) = fixture();
    world.objects.push(WorldObject {
        id: ObjectId(5),
        kind: WorldObjectKind::Fridge,
    });
    let action = DataDrivenAction {
        id: ContentId(8),
        name: "Use fridge".to_owned(),
        duration_ticks: 1,
        target_required: true,
        effects: Vec::new(),
    };
    let mut trace = SimulationTrace::default();
    let sim_id = world.sims[0].id;
    assert_eq!(
        execute_data_action(
            &mut world,
            &mut context,
            &mut trace,
            &action,
            sim_id,
            replatform_simulation::Tick(0),
        ),
        Err(ContentExecutionError::MissingTarget)
    );
    assert_eq!(
        execute_data_action_with_target(
            &mut world,
            &mut context,
            &mut trace,
            &action,
            sim_id,
            Some(ObjectId(99)),
            replatform_simulation::Tick(0),
        ),
        Err(ContentExecutionError::UnknownObject(ObjectId(99)))
    );
    execute_data_action_with_target(
        &mut world,
        &mut context,
        &mut trace,
        &action,
        sim_id,
        Some(ObjectId(5)),
        replatform_simulation::Tick(0),
    )
    .unwrap();
}

#[test]
fn validation_rejects_invalid_action_queue_and_motive_state() {
    let (world, context) = fixture();
    let mut payload = snapshot(&world, &context, None, None);
    payload.world.sims[0]
        .actions
        .push_back(Action::new(ActionId(1), ActionKind::Sleep, 0));
    assert!(matches!(
        encode(payload),
        Err(SaveError::InvalidPayload(message))
            if message.contains("active action has no remaining ticks")
    ));

    let mut payload = snapshot(&world, &context, None, None);
    payload.world.sims[0].needs.hunger.value = f32::NAN;
    assert!(matches!(
        encode(payload),
        Err(SaveError::InvalidPayload(message))
            if message.contains("need state is outside its valid range")
    ));

    // Every need motive is validated, which is the invariant that makes the
    // manual `Eq` impls on population types sound (M-S-08).
    let mut payload = snapshot(&world, &context, None, None);
    payload.world.sims[0].needs.social.value = f32::NAN;
    assert!(matches!(
        encode(payload),
        Err(SaveError::InvalidPayload(message))
            if message.contains("need state is outside its valid range")
    ));
}

#[test]
fn validation_rejects_non_canonical_relationship_keys() {
    let mut world = fixture().0;
    world.sims.push(Sim {
        id: SimId(2),
        household: world.sims[0].household,
        needs: replatform_simulation::Needs::default(),
        actions: std::collections::VecDeque::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.relationships.insert(
        RelationshipKey(SimId(2), SimId(1)),
        RelationshipState::default(),
    );
    assert!(matches!(
        encode(snapshot(&world, &context, None, None)),
        Err(SaveError::InvalidPayload(message))
            if message.contains("relationship key is not canonical")
    ));
}

#[test]
fn restore_motive_targets_the_declared_need_and_rejects_unknown_kinds() {
    let (mut world, mut context) = fixture();
    world.sims[0].needs.energy.value = 0.1;
    let action = DataDrivenAction {
        id: ContentId(8),
        name: "Rest".to_owned(),
        duration_ticks: 1,
        target_required: false,
        effects: vec![ActionEffect::RestoreMotive {
            need: replatform_simulation::NeedKind::Energy,
            amount_milli: 500,
        }],
    };
    let sim_id = world.sims[0].id;
    execute_data_action(
        &mut world,
        &mut context,
        &mut SimulationTrace::default(),
        &action,
        sim_id,
        replatform_simulation::Tick(0),
    )
    .unwrap();
    assert!((world.sims[0].needs.energy.value - 0.6).abs() < f32::EPSILON);
    assert_eq!(world.sims[0].needs.hunger.value, 1.0);

    // A malformed kind is a typed decode rejection, never a silent Hunger.
    let malformed = r#"{"RestoreMotive":{"need":"Comfort","amount_milli":250}}"#;
    assert!(serde_json::from_str::<ActionEffect>(malformed).is_err());
}
