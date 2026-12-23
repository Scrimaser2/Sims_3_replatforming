use super::*;

#[test]
fn simulation_position_update_is_owner_scoped() {
    let mut world = demo_world();

    assert!(set_sim_position(&mut world, SimId(1), CellId(7)));
    assert_eq!(world.sim_positions.get(&SimId(1)), Some(&CellId(7)));
    assert!(!set_sim_position(&mut world, SimId(99), CellId(8)));
}

#[test]
fn motive_lazily_decays_and_restores_with_clamping() {
    let mut hunger = Motive::new(0.8, -0.01, GameTime::new(Tick(0)));

    assert!((hunger.value_at(GameTime::new(Tick(10))) - 0.7).abs() < f32::EPSILON);
    hunger.restore(GameTime::new(Tick(10)), 0.5);

    assert_eq!(hunger.value, 1.0);
    assert_eq!(hunger.updated_at.tick, Tick(10));
}

#[test]
fn eat_effect_is_applied_once_when_action_completes() {
    let mut world = WorldState {
        sims: vec![Sim {
            id: SimId(1),
            household: HouseholdId(1),
            needs: Needs {
                hunger: Motive::new(0.1, 0.0, GameTime::new(Tick(0))),
                ..Needs::default()
            },
            actions: VecDeque::from([Action::new(ActionId(1), ActionKind::Eat, 1)]),
            next_action_id: 2,
        }],
        ..WorldState::default()
    };
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();

    advance_action_queues(&mut world, &mut context, &mut trace);
    let restored = world.sims[0].needs.hunger.value;
    advance_action_queues(&mut world, &mut context, &mut trace);

    assert_eq!(restored, 1.0);
    assert_eq!(world.sims[0].needs.hunger.value, restored);
    assert_eq!(
        trace
            .events()
            .filter(|event| event.name == "hunger_restored")
            .count(),
        1
    );
}

#[test]
fn running_action_can_be_interrupted_and_requeued() {
    let mut world = WorldState {
        sims: vec![Sim {
            id: SimId(1),
            household: HouseholdId(1),
            needs: Needs::default(),
            actions: VecDeque::from([Action::new(ActionId(1), ActionKind::Sleep, 3)]),
            next_action_id: 2,
        }],
        ..WorldState::default()
    };
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();

    advance_action_queues(&mut world, &mut context, &mut trace);
    assert!(interrupt_current_action(&mut world, SimId(1), &mut trace));
    assert_eq!(
        world.sims[0].actions.front().map(|action| action.status),
        Some(ActionStatus::Interrupted)
    );
    assert!(recover_interrupted_action(&mut world, SimId(1), &mut trace));
    assert_eq!(
        world.sims[0].actions.front().map(|action| action.status),
        Some(ActionStatus::Queued)
    );
    assert_eq!(
        trace
            .events()
            .filter(|event| event.name == "action_requeued")
            .count(),
        1
    );
}

#[test]
fn interrupted_action_waits_without_progress_or_effect() {
    let mut world = WorldState {
        sims: vec![Sim {
            id: SimId(1),
            household: HouseholdId(1),
            needs: Needs {
                hunger: Motive::new(0.1, 0.0, GameTime::new(Tick(0))),
                ..Needs::default()
            },
            actions: VecDeque::from([Action::new(ActionId(1), ActionKind::Eat, 2)]),
            next_action_id: 2,
        }],
        ..WorldState::default()
    };
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();

    advance_action_queues(&mut world, &mut context, &mut trace);
    assert!(interrupt_current_action(&mut world, SimId(1), &mut trace));
    let remaining = world.sims[0]
        .actions
        .front()
        .map(|action| action.remaining_ticks);

    advance_action_queues(&mut world, &mut context, &mut trace);

    assert_eq!(
        world.sims[0].actions.front().map(|action| action.status),
        Some(ActionStatus::Interrupted)
    );
    assert_eq!(
        world.sims[0]
            .actions
            .front()
            .map(|action| action.remaining_ticks),
        remaining
    );
    assert_eq!(world.sims[0].needs.hunger.value, 0.1);
    assert!(!trace.events().any(|event| event.name == "hunger_restored"));
}

#[test]
fn failed_action_is_discarded_without_applying_effect() {
    let mut world = WorldState {
        sims: vec![Sim {
            id: SimId(1),
            household: HouseholdId(1),
            needs: Needs {
                hunger: Motive::new(0.1, 0.0, GameTime::new(Tick(0))),
                ..Needs::default()
            },
            actions: VecDeque::from([Action::new(ActionId(1), ActionKind::Eat, 2)]),
            next_action_id: 2,
        }],
        ..WorldState::default()
    };
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();

    advance_action_queues(&mut world, &mut context, &mut trace);
    assert!(fail_current_action(&mut world, SimId(1), &mut trace));
    advance_action_queues(&mut world, &mut context, &mut trace);

    assert!(world.sims[0].actions.is_empty());
    assert_eq!(world.sims[0].needs.hunger.value, 0.1);
    assert!(!trace.events().any(|event| event.name == "hunger_restored"));
}

#[test]
fn targeted_object_action_fails_for_missing_target() {
    let mut world = WorldState {
        sims: vec![Sim {
            id: SimId(1),
            household: HouseholdId(1),
            needs: Needs::default(),
            actions: VecDeque::from([Action::new_targeted(
                ActionId(1),
                ActionKind::UseObject,
                ObjectId(99),
                1,
            )]),
            next_action_id: 2,
        }],
        ..WorldState::default()
    };
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();

    advance_action_queues(&mut world, &mut context, &mut trace);

    assert!(world.sims[0].actions.is_empty());
    assert!(trace.events().any(|event| event.name == "action_failed"));
    assert!(!trace.events().any(|event| event.name == "object_used"));
}

#[test]
fn enqueue_allocates_unique_owner_scoped_action_ids() {
    let mut sim = Sim {
        id: SimId(1),
        household: HouseholdId(1),
        needs: Needs::default(),
        actions: ActionQueue::new(),
        next_action_id: 10,
    };

    enqueue_actions(
        &mut sim,
        [
            Action::new(ActionId(0), ActionKind::UseObject, 1),
            Action::new(ActionId(0), ActionKind::Sleep, 1),
        ],
    );

    let ids = sim
        .actions
        .iter()
        .map(|action| action.id)
        .collect::<Vec<_>>();
    assert_eq!(ids, vec![ActionId(10), ActionId(11)]);
}

#[test]
fn enqueue_actions_is_bounded_by_queue_capacity_without_consuming_extra_ids() {
    let mut sim = Sim {
        id: SimId(1),
        household: HouseholdId(1),
        needs: Needs::default(),
        actions: (0..MAX_SIM_ACTION_QUEUE_LENGTH as u64)
            .map(|id| Action::new(ActionId(id), ActionKind::Sleep, 1))
            .collect(),
        next_action_id: MAX_SIM_ACTION_QUEUE_LENGTH as u64,
    };
    let next_before = sim.next_action_id;

    enqueue_actions(
        &mut sim,
        [
            Action::new(ActionId(0), ActionKind::Eat, 1),
            Action::new(ActionId(0), ActionKind::Sleep, 1),
        ],
    );

    assert_eq!(sim.actions.len(), MAX_SIM_ACTION_QUEUE_LENGTH);
    assert_eq!(sim.next_action_id, next_before);
    assert_eq!(
        sim.actions.back().map(|action| action.id),
        Some(ActionId(MAX_SIM_ACTION_QUEUE_LENGTH as u64 - 1))
    );

    // Positive control: one free slot admits exactly one action.
    sim.actions.pop_front();
    enqueue_actions(
        &mut sim,
        [
            Action::new(ActionId(0), ActionKind::Eat, 1),
            Action::new(ActionId(0), ActionKind::Sleep, 1),
        ],
    );
    assert_eq!(sim.actions.len(), MAX_SIM_ACTION_QUEUE_LENGTH);
    assert_eq!(sim.next_action_id, next_before + 1);
    assert_eq!(
        sim.actions.back().map(|action| action.id),
        Some(ActionId(next_before))
    );
}

#[test]
fn enqueue_actions_at_id_exhaustion_never_wraps() {
    let mut sim = Sim {
        id: SimId(1),
        household: HouseholdId(1),
        needs: Needs::default(),
        actions: ActionQueue::new(),
        next_action_id: u64::MAX - 1,
    };

    enqueue_actions(
        &mut sim,
        [
            Action::new(ActionId(0), ActionKind::Sleep, 1),
            Action::new(ActionId(0), ActionKind::Eat, 1),
        ],
    );

    // Only the pre-sentinel id is allocated; the next action is dropped
    // instead of wrapping `next_action_id` to 0.
    assert_eq!(sim.actions.len(), 1);
    assert_eq!(
        sim.actions.front().map(|action| action.id),
        Some(ActionId(u64::MAX - 1))
    );
    assert_eq!(sim.next_action_id, u64::MAX);

    enqueue_actions(&mut sim, [Action::new(ActionId(0), ActionKind::Sleep, 1)]);
    assert_eq!(sim.actions.len(), 1);
    assert_eq!(sim.next_action_id, u64::MAX);
}

#[test]
fn try_enqueue_actions_reports_truncation_without_consuming_ids() {
    let mut sim = Sim {
        id: SimId(1),
        household: HouseholdId(1),
        needs: Needs::default(),
        actions: (0..MAX_SIM_ACTION_QUEUE_LENGTH as u64)
            .map(|id| Action::new(ActionId(id), ActionKind::Sleep, 1))
            .collect(),
        next_action_id: MAX_SIM_ACTION_QUEUE_LENGTH as u64,
    };
    let next_before = sim.next_action_id;
    let outcome = try_enqueue_actions(
        &mut sim,
        [
            Action::new(ActionId(0), ActionKind::Eat, 1),
            Action::new(ActionId(0), ActionKind::Sleep, 1),
        ],
    );
    assert_eq!(
        outcome,
        EnqueueActionsOutcome {
            enqueued: 0,
            truncated: true
        }
    );
    assert_eq!(sim.next_action_id, next_before);

    // One free slot: exactly one action admitted, truncation still reported.
    sim.actions.pop_front();
    let outcome = try_enqueue_actions(
        &mut sim,
        [
            Action::new(ActionId(0), ActionKind::Eat, 1),
            Action::new(ActionId(0), ActionKind::Sleep, 1),
        ],
    );
    assert_eq!(
        outcome,
        EnqueueActionsOutcome {
            enqueued: 1,
            truncated: true
        }
    );
    assert_eq!(sim.next_action_id, next_before + 1);

    // No truncation when everything fits.
    sim.actions.clear();
    let outcome = try_enqueue_actions(&mut sim, [Action::new(ActionId(0), ActionKind::Eat, 1)]);
    assert_eq!(
        outcome,
        EnqueueActionsOutcome {
            enqueued: 1,
            truncated: false
        }
    );
}

#[test]
fn action_serves_need_maps_legacy_interact_and_object_kinds() {
    let objects = [
        WorldObject {
            id: ObjectId(1),
            kind: WorldObjectKind::Bed,
        },
        WorldObject {
            id: ObjectId(2),
            kind: WorldObjectKind::Fridge,
        },
    ];

    assert!(Action::new(ActionId(1), ActionKind::Eat, 1).serves_need(NeedKind::Hunger, &objects));
    assert!(!Action::new(ActionId(1), ActionKind::Eat, 1).serves_need(NeedKind::Energy, &objects));
    assert!(Action::new(ActionId(1), ActionKind::Sleep, 1).serves_need(NeedKind::Energy, &objects));
    assert!(Action::new_targeted(
        ActionId(1),
        ActionKind::Interact(AFFORDANCE_TOILET_USE),
        ObjectId(1),
        1
    )
    .serves_need(NeedKind::Bladder, &objects));
    assert!(
        Action::new_targeted(ActionId(1), ActionKind::UseObject, ObjectId(1), 1)
            .serves_need(NeedKind::Energy, &objects)
    );
    assert!(
        Action::new_targeted(ActionId(1), ActionKind::UseObject, ObjectId(2), 1)
            .serves_need(NeedKind::Hunger, &objects)
    );
    assert!(
        !Action::new_targeted(ActionId(1), ActionKind::UseObject, ObjectId(2), 1)
            .serves_need(NeedKind::Energy, &objects)
    );
}

#[test]
fn cancel_front_action_terminalizes_any_non_terminal_front_once() {
    let mut world = WorldState {
        sims: vec![Sim {
            id: SimId(1),
            household: HouseholdId(1),
            needs: Needs::default(),
            actions: VecDeque::from([
                Action::new(ActionId(4), ActionKind::Sleep, 3),
                Action::new(ActionId(5), ActionKind::Eat, 1),
            ]),
            next_action_id: 6,
        }],
        ..WorldState::default()
    };
    let mut trace = SimulationTrace::default();

    assert_eq!(
        cancel_front_action(&mut world, SimId(1), &mut trace),
        Some(ActionId(4))
    );
    assert_eq!(
        world.sims[0].actions.front().map(|action| action.status),
        Some(ActionStatus::Failed)
    );
    assert_eq!(world.sims[0].actions.len(), 2);
    assert_eq!(cancel_front_action(&mut world, SimId(1), &mut trace), None);
    assert_eq!(cancel_front_action(&mut world, SimId(99), &mut trace), None);
    assert_eq!(
        trace
            .events()
            .filter(|event| event.name == "action_failed")
            .count(),
        1
    );
}
