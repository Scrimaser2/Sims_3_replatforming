use super::*;

#[test]
fn birth_is_idempotent_and_stage_advances_from_game_time() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 2,
        elder_ticks: 5,
    };
    let mut newborn = world.sims[0].clone();
    newborn.id = SimId(2);

    assert_eq!(
        register_birth(&mut world, &mut context, newborn.clone(), Tick(0)).unwrap(),
        LifecycleApplyResult::Applied
    );
    assert_eq!(
        register_birth(&mut world, &mut context, newborn, Tick(0)).unwrap(),
        LifecycleApplyResult::AlreadyApplied
    );
    world.time = GameTime::new(Tick(2));
    let mut trace = SimulationTrace::default();
    assert_eq!(advance_lifecycle(&world, &mut context, &mut trace), 1);
    assert_eq!(context.lifecycle.records[&SimId(2)].stage, LifeStage::Adult);
    assert!(validate_lifecycle_state(&world, &context).is_ok());
}

#[test]
fn retirement_cleans_active_runtime_state_and_is_idempotent() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut retiring = world.sims[0].clone();
    retiring.id = SimId(2);
    register_birth(&mut world, &mut context, retiring, Tick(0)).unwrap();
    context.activities.insert(
        SimId(2),
        ActivityState {
            level: ActivityLevel::Active,
            next_due_tick: Some(Tick(1)),
        },
    );
    context
        .due_activities
        .insert(Tick(1), BTreeSet::from([SimId(2)]));
    context
        .background_events
        .insert(Tick(2), BTreeSet::from([SimId(2)]));
    context.sim_lots.insert(SimId(2), LotId(1));
    context.traits.insert(SimId(2), Traits::default());
    world.sim_positions.insert(SimId(2), CellId(1));
    let mut trace = SimulationTrace::default();

    assert_eq!(
        retire_sim(
            &mut world,
            &mut context,
            SimId(2),
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        )
        .unwrap(),
        LifecycleApplyResult::Applied
    );
    assert!(!world.sims.iter().any(|sim| sim.id == SimId(2)));
    assert!(!world.sim_positions.contains_key(&SimId(2)));
    assert!(!context.activities.contains_key(&SimId(2)));
    assert!(!context
        .due_activities
        .values()
        .flatten()
        .any(|id| *id == SimId(2)));
    assert!(!context
        .background_events
        .values()
        .flatten()
        .any(|id| *id == SimId(2)));
    assert_eq!(
        context.lifecycle.records[&SimId(2)].death_cause,
        Some(DeathCause::Scenario)
    );
    assert_eq!(
        retire_sim(
            &mut world,
            &mut context,
            SimId(2),
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        )
        .unwrap(),
        LifecycleApplyResult::AlreadyApplied
    );
}

#[test]
fn retirement_rejects_full_event_ledger_without_mutation() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut retiring = world.sims[0].clone();
    retiring.id = SimId(2);
    register_birth(&mut world, &mut context, retiring, Tick(0)).unwrap();
    for index in 0..(LIFECYCLE_EVENT_CAPACITY - context.lifecycle.events.len()) {
        context.lifecycle.events.insert(
            LifecycleEventKey::Birth(SimId(10_000 + index as u64)),
            Tick(0),
        );
    }
    let mut trace = SimulationTrace::default();

    assert_eq!(
        retire_sim(
            &mut world,
            &mut context,
            SimId(2),
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        ),
        Err(LifecycleError::CapacityExceeded)
    );
    assert!(world.sims.iter().any(|sim| sim.id == SimId(2)));
    assert_eq!(context.lifecycle.records[&SimId(2)].death_tick, None);
    assert!(!context
        .lifecycle
        .events
        .contains_key(&LifecycleEventKey::Death(SimId(2))));
    assert!(trace.events().next().is_none());
}

#[test]
fn retirement_rejects_invalid_death_tick_without_mutation() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut retiring = world.sims[0].clone();
    retiring.id = SimId(2);
    register_birth(&mut world, &mut context, retiring, Tick(0)).unwrap();
    world.time = GameTime::new(Tick(1));
    let mut trace = SimulationTrace::default();

    assert_eq!(
        retire_sim(
            &mut world,
            &mut context,
            SimId(2),
            DeathCause::Scenario,
            Tick(2),
            &mut trace,
        ),
        Err(LifecycleError::InvalidDeathTick)
    );
    assert!(world.sims.iter().any(|sim| sim.id == SimId(2)));
    assert_eq!(context.lifecycle.records[&SimId(2)].death_tick, None);
    assert!(trace.events().next().is_none());
}
