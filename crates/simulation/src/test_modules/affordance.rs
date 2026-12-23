use super::*;

fn world_with_object(kind: WorldObjectKind, id: ObjectId) -> WorldState {
    WorldState {
        objects: vec![WorldObject { id, kind }],
        ..WorldState::default()
    }
}

fn sim_with_action(id: SimId, action: Action) -> Sim {
    let next_action_id = action.id.0 + 1;
    Sim {
        id,
        household: HouseholdId(1),
        needs: Needs::default(),
        actions: VecDeque::from([action]),
        next_action_id,
    }
}

#[test]
fn catalog_covers_every_need_and_has_group_activity() {
    for need in NeedKind::ALL {
        assert!(
            affordances_for_need(need).next().is_some(),
            "no affordance serves {need:?}"
        );
    }
    for need in [
        NeedKind::Hunger,
        NeedKind::Social,
        NeedKind::Energy,
        NeedKind::Hygiene,
        NeedKind::Fun,
    ] {
        assert!(
            affordances_for_need(need).count() >= 2,
            "key need {need:?} has fewer than two affordances"
        );
    }
    assert!(affordance_catalog()
        .iter()
        .any(AffordanceDefinition::is_group));
    for definition in affordance_catalog() {
        assert!(WorldObjectKind::ALL.contains(&definition.object_kind));
        assert!(!definition.name.trim().is_empty());
        assert!(definition.capacity >= 1);
        assert!(definition.duration_ticks > 0);
        assert!(definition
            .effects
            .iter()
            .all(|effect| matches!(effect, AffordanceEffect::RestoreMotive { amount_milli, .. } if *amount_milli > 0)));
    }
}

#[test]
fn object_slots_are_single_owner_and_release_is_exact() {
    let mut slots = ObjectSlotTable::default();
    slots.try_acquire(ObjectId(1), 1, SimId(1)).unwrap();
    assert_eq!(
        slots.try_acquire(ObjectId(1), 1, SimId(2)),
        Err(AffordanceFailure::SlotOccupied {
            object: ObjectId(1),
            capacity: 1
        })
    );
    // Re-acquiring for the same owner is idempotent, not a second slot.
    slots.try_acquire(ObjectId(1), 1, SimId(1)).unwrap();
    assert_eq!(slots.occupants(ObjectId(1)).count(), 1);
    assert!(slots.release(ObjectId(1), SimId(1)));
    slots.try_acquire(ObjectId(1), 1, SimId(2)).unwrap();
    assert!(!slots.release(ObjectId(1), SimId(1)));
}

#[test]
fn interact_applies_effect_once_and_frees_the_slot() {
    let mut world = world_with_object(WorldObjectKind::Bed, ObjectId(1));
    world.sims.push(sim_with_action(
        SimId(1),
        Action::new_targeted(
            ActionId(1),
            ActionKind::Interact(AFFORDANCE_BED_SLEEP),
            ObjectId(1),
            1,
        ),
    ));
    world.sims[0].needs.energy = Motive::new(0.0, 0.0, world.time);
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();

    advance_action_queues(&mut world, &mut context, &mut trace);
    assert!(world.sims[0].actions.is_empty());
    assert_eq!(world.sims[0].needs.energy.value, 1.0);
    assert_eq!(
        trace
            .events()
            .filter(|event| event.name == "affordance_effect")
            .count(),
        1
    );

    // A second pass cannot duplicate the restoration.
    advance_action_queues(&mut world, &mut context, &mut trace);
    assert_eq!(world.sims[0].needs.energy.value, 1.0);
    assert_eq!(
        trace
            .events()
            .filter(|event| event.name == "affordance_effect")
            .count(),
        1
    );
}

#[test]
fn second_sim_gets_typed_slot_rejection() {
    let mut world = world_with_object(WorldObjectKind::Bed, ObjectId(1));
    for sim_id in [SimId(1), SimId(2)] {
        world.sims.push(sim_with_action(
            sim_id,
            Action::new_targeted(
                ActionId(sim_id.0),
                ActionKind::Interact(AFFORDANCE_BED_SLEEP),
                ObjectId(1),
                5,
            ),
        ));
    }
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();

    advance_action_queues(&mut world, &mut context, &mut trace);

    assert_eq!(
        world.sims[0].actions.front().unwrap().status,
        ActionStatus::Running
    );
    assert!(world.sims[1].actions.is_empty());
    assert!(trace
        .events()
        .any(|event| event.name == "action_slot_rejected"));
}

#[test]
fn unknown_affordance_fails_without_partial_effect() {
    let mut world = world_with_object(WorldObjectKind::Bed, ObjectId(1));
    world.sims.push(sim_with_action(
        SimId(1),
        Action::new_targeted(
            ActionId(1),
            ActionKind::Interact(AffordanceId(999)),
            ObjectId(1),
            1,
        ),
    ));
    world.sims[0].needs.energy = Motive::new(0.5, 0.0, world.time);
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();

    advance_action_queues(&mut world, &mut context, &mut trace);

    assert!(world.sims[0].actions.is_empty());
    assert_eq!(world.sims[0].needs.energy.value, 0.5);
    assert!(trace
        .events()
        .any(|event| event.name == "action_failed_unknown_affordance"));
}

#[test]
fn affordance_object_kind_mismatch_fails_without_effect() {
    let mut world = world_with_object(WorldObjectKind::Fridge, ObjectId(1));
    world.sims.push(sim_with_action(
        SimId(1),
        Action::new_targeted(
            ActionId(1),
            ActionKind::Interact(AFFORDANCE_BED_SLEEP),
            ObjectId(1),
            1,
        ),
    ));
    world.sims[0].needs.energy = Motive::new(0.5, 0.0, world.time);
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();

    advance_action_queues(&mut world, &mut context, &mut trace);

    assert!(world.sims[0].actions.is_empty());
    assert_eq!(world.sims[0].needs.energy.value, 0.5);
    assert!(trace
        .events()
        .any(|event| event.name == "action_failed_affordance_mismatch"));
}

#[test]
fn interrupt_releases_the_object_slot() {
    let mut world = world_with_object(WorldObjectKind::Bed, ObjectId(1));
    world.sims.push(sim_with_action(
        SimId(1),
        Action::new_targeted(
            ActionId(1),
            ActionKind::Interact(AFFORDANCE_BED_SLEEP),
            ObjectId(1),
            5,
        ),
    ));
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();
    advance_action_queues(&mut world, &mut context, &mut trace);
    assert_eq!(
        ObjectSlotTable::from_world(&world)
            .occupants(ObjectId(1))
            .count(),
        1
    );

    assert!(interrupt_current_action(&mut world, SimId(1), &mut trace));
    assert_eq!(
        ObjectSlotTable::from_world(&world)
            .occupants(ObjectId(1))
            .count(),
        0
    );
}

#[test]
fn group_session_capacity_join_leave_and_effect_once() {
    let definition = affordance_definition(AFFORDANCE_TV_WATCH_TOGETHER).unwrap();
    let mut sessions = GroupAffordanceSessions::default();
    let session_id = sessions.start(definition, ObjectId(1), [SimId(1)]).unwrap();
    sessions.join(session_id, SimId(2), definition).unwrap();
    assert_eq!(
        sessions.join(session_id, SimId(3), definition),
        Err(AffordanceFailure::GroupCapacityExceeded {
            session: session_id
        })
    );
    assert!(sessions.leave(session_id, SimId(2)));
    sessions.join(session_id, SimId(3), definition).unwrap();

    let mut world = WorldState {
        objects: vec![WorldObject {
            id: ObjectId(1),
            kind: WorldObjectKind::Tv,
        }],
        ..WorldState::default()
    };
    let mut running = Action::new_targeted(
        ActionId(1),
        ActionKind::Interact(AFFORDANCE_TV_WATCH_TOGETHER),
        ObjectId(1),
        definition.duration_ticks,
    );
    running.status = ActionStatus::Running;
    for sim_id in [SimId(1), SimId(3)] {
        world.sims.push(Sim {
            id: sim_id,
            household: HouseholdId(1),
            needs: Needs {
                fun: Motive::new(0.0, 0.0, world.time),
                social: Motive::new(0.0, 0.0, world.time),
                ..Needs::default()
            },
            actions: VecDeque::from([running.clone()]),
            next_action_id: 2,
        });
    }
    sessions.validate(&world).unwrap();
    let time = world.time;
    for _ in 0..definition.duration_ticks {
        sessions.tick(&mut world, time);
    }
    assert!(sessions.sessions.is_empty());
    for sim in &world.sims {
        assert!((sim.needs.fun.value - 0.4).abs() < f32::EPSILON);
        assert!((sim.needs.social.value - 0.4).abs() < f32::EPSILON);
        // The session completes the action; the queue owner pops it.
        assert_eq!(sim.actions.front().unwrap().status, ActionStatus::Completed);
        assert!(sim.actions.front().unwrap().effect_applied);
    }
}

#[test]
fn group_session_validation_rejects_inconsistent_state() {
    let definition = affordance_definition(AFFORDANCE_TV_WATCH_TOGETHER).unwrap();
    let mut sessions = GroupAffordanceSessions::default();
    let session_id = sessions
        .start(definition, ObjectId(1), [SimId(1), SimId(2)])
        .unwrap();
    assert_eq!(
        sessions.remaining(session_id),
        Some(definition.duration_ticks)
    );

    let world = WorldState {
        objects: vec![WorldObject {
            id: ObjectId(1),
            kind: WorldObjectKind::Tv,
        }],
        ..WorldState::default()
    };
    assert!(sessions.validate(&world).is_err());

    sessions.remove_sim(SimId(2));
    assert_eq!(
        sessions.sessions[&session_id].participants,
        BTreeSet::from([SimId(1)])
    );
}

#[test]
fn group_session_actions_complete_together_with_one_effect() {
    let definition = affordance_definition(AFFORDANCE_TV_WATCH_TOGETHER).unwrap();
    let mut world = world_with_object(WorldObjectKind::Tv, ObjectId(1));
    for sim_id in [SimId(1), SimId(2)] {
        world.sims.push(sim_with_action(
            sim_id,
            Action::new_targeted(
                ActionId(sim_id.0),
                ActionKind::Interact(AFFORDANCE_TV_WATCH_TOGETHER),
                ObjectId(1),
                definition.duration_ticks,
            ),
        ));
        world.sims.last_mut().unwrap().needs.fun = Motive::new(0.0, 0.0, world.time);
        world.sims.last_mut().unwrap().needs.social = Motive::new(0.0, 0.0, world.time);
    }
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();

    for _ in 0..=definition.duration_ticks {
        advance_action_queues(&mut world, &mut context, &mut trace);
    }

    assert!(context.group_sessions.sessions.is_empty());
    for sim in &world.sims {
        assert!(sim.actions.is_empty());
        assert!((sim.needs.fun.value - 0.4).abs() < f32::EPSILON);
        assert!((sim.needs.social.value - 0.4).abs() < f32::EPSILON);
    }
}
