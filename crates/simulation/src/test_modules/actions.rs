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
            hunger: Motive::new(0.1, 0.0, GameTime::new(Tick(0))),
            social_need: Motive::default(),
            actions: VecDeque::from([Action::new(ActionId(1), ActionKind::Eat, 1)]),
            next_action_id: 2,
        }],
        ..WorldState::default()
    };
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();

    advance_action_queues(&mut world, &mut context, &mut trace);
    let restored = world.sims[0].hunger.value;
    advance_action_queues(&mut world, &mut context, &mut trace);

    assert_eq!(restored, 1.0);
    assert_eq!(world.sims[0].hunger.value, restored);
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
            hunger: Motive::default(),
            social_need: Motive::default(),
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
            hunger: Motive::new(0.1, 0.0, GameTime::new(Tick(0))),
            social_need: Motive::default(),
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
    assert_eq!(world.sims[0].hunger.value, 0.1);
    assert!(!trace.events().any(|event| event.name == "hunger_restored"));
}

#[test]
fn failed_action_is_discarded_without_applying_effect() {
    let mut world = WorldState {
        sims: vec![Sim {
            id: SimId(1),
            household: HouseholdId(1),
            hunger: Motive::new(0.1, 0.0, GameTime::new(Tick(0))),
            social_need: Motive::default(),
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
    assert_eq!(world.sims[0].hunger.value, 0.1);
    assert!(!trace.events().any(|event| event.name == "hunger_restored"));
}

#[test]
fn targeted_object_action_fails_for_missing_target() {
    let mut world = WorldState {
        sims: vec![Sim {
            id: SimId(1),
            household: HouseholdId(1),
            hunger: Motive::default(),
            social_need: Motive::default(),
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
        hunger: Motive::default(),
        social_need: Motive::default(),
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
