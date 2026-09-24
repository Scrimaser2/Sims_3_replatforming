use super::birth_risk::run_autonomous_birth_risk_scenario;
use replatform_persistence::{decode, encode, restore, snapshot};
use replatform_simulation::{
    advance_autonomous_policy_system, demo_world, ActionQueue, HouseholdId, LifeStage, Motive,
    RelationshipKey, RelationshipState, Sim, SimId, SimLifecycle, SimulationContext,
    SimulationSeed, SimulationTrace, Tick, SOCIAL_POSITIVE_THRESHOLD,
};

#[test]
fn birth_risk_fixture_is_explicit_and_deterministic() {
    let (world_a, context_a, report_a) = run_autonomous_birth_risk_scenario(42).unwrap();
    let (world_b, context_b, report_b) = run_autonomous_birth_risk_scenario(42).unwrap();

    assert_eq!(world_a, world_b);
    assert_eq!(context_a.snapshot(), context_b.snapshot());
    assert_eq!(report_a, report_b);
    assert_eq!(report_a.enabled_stages, 1);
    assert_eq!(report_a.requests, 1);
    assert_eq!(report_a.applied, 1);
    assert_eq!(report_a.failed, 0);
    assert_eq!(report_a.active_sims, 3);
    assert_eq!(report_a.child_id.map(|id| id.0), Some(3));
    assert_eq!(report_a.genealogy_edges, 2);
    assert!(report_a.canonical_sim_order);
    assert!(report_a.population_valid);
}

#[test]
fn birth_policy_remains_disabled_in_default_context() {
    let mut world = demo_world();
    world.time.tick = Tick(10);
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(42));
    for id in [SimId(1), SimId(2)] {
        context.lifecycle.records.insert(
            id,
            SimLifecycle {
                birth_tick: Tick(0),
                stage: LifeStage::Adult,
                death_tick: None,
                death_cause: None,
            },
        );
    }
    context.relationships.insert(
        RelationshipKey::new(SimId(1), SimId(2)).unwrap(),
        RelationshipState {
            affinity: SOCIAL_POSITIVE_THRESHOLD,
            ..RelationshipState::default()
        },
    );
    let mut trace = SimulationTrace::default();

    advance_autonomous_policy_system(&mut world, &mut context, &mut trace);

    assert!(context.autonomous_policy.enabled_stages.is_empty());
    assert!(context.population.pending.is_empty());
    assert_eq!(world.sims.len(), 2);
}

#[test]
fn birth_risk_save_load_preserves_continuation() {
    let (mut continuous_world, mut continuous_context, _) =
        run_autonomous_birth_risk_scenario(42).unwrap();
    let payload = snapshot(&continuous_world, &continuous_context, None, None);
    let restored = restore(decode(&encode(payload).unwrap()).unwrap()).unwrap();
    let (mut restored_world, mut restored_context) = (restored.world, restored.context);
    continuous_world.time.tick = Tick(11);
    restored_world.time.tick = Tick(11);
    let mut continuous_trace = SimulationTrace::default();
    let mut restored_trace = SimulationTrace::default();

    advance_autonomous_policy_system(
        &mut continuous_world,
        &mut continuous_context,
        &mut continuous_trace,
    );
    advance_autonomous_policy_system(
        &mut restored_world,
        &mut restored_context,
        &mut restored_trace,
    );

    assert_eq!(continuous_world, restored_world);
    assert_eq!(continuous_context.snapshot(), restored_context.snapshot());
}
