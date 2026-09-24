use replatform_simulation::{
    advance_autonomous_policy_system, build_autonomous_birth_requests, demo_world,
    has_canonical_sim_order, process_due_events, validate_population, AutonomousPolicyStage,
    GenealogyEdge, HouseholdId, LifeStage, Motive, PopulationProcessError, RelationshipKey,
    RelationshipState, Sim, SimId, SimLifecycle, SimulationContext, SimulationSeed,
    SimulationTrace, Tick, WorldState, SOCIAL_POSITIVE_THRESHOLD,
};
use std::collections::BTreeSet;
pub const BIRTH_RISK_FIXTURE_SEED: u64 = 42;
pub const BIRTH_RISK_FIXTURE_TICK: Tick = Tick(10);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AutonomousBirthRiskReport {
    pub enabled_stages: usize,
    pub candidates: usize,
    pub requests: usize,
    pub applied: usize,
    pub failed: usize,
    pub active_sims: usize,
    pub child_id: Option<SimId>,
    pub genealogy_edges: usize,
    pub canonical_sim_order: bool,
    pub population_valid: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutonomousBirthRiskError {
    Population(PopulationProcessError),
}

/// Runs the explicit opt-in birth-policy fixture used by the headless smoke.
/// The production default remains disabled because this function owns the only
/// fixture-side activation of the Birth stage.
pub fn run_autonomous_birth_risk_scenario(
    seed: u64,
) -> Result<(WorldState, SimulationContext, AutonomousBirthRiskReport), AutonomousBirthRiskError> {
    let mut world = demo_world();
    world.time.tick = BIRTH_RISK_FIXTURE_TICK;
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: replatform_simulation::ActionQueue::new(),
        next_action_id: 1,
    });

    let mut context = SimulationContext::new(SimulationSeed(seed));
    context.lifecycle.policy.newborn_ticks = 0;
    context.population.policy.max_active_sims = Some(3);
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
        RelationshipKey::new(SimId(1), SimId(2)).expect("fixture parents differ"),
        RelationshipState {
            affinity: SOCIAL_POSITIVE_THRESHOLD,
            ..RelationshipState::default()
        },
    );
    context
        .autonomous_policy
        .enabled_stages
        .insert(AutonomousPolicyStage::Birth);

    let planned_requests = build_autonomous_birth_requests(&world, &context);
    let candidates = planned_requests
        .iter()
        .flat_map(|request| match &request.kind {
            replatform_simulation::PopulationEventKind::BirthRequest { parents, .. } => {
                parents.to_vec()
            }
            _ => Vec::new(),
        })
        .collect::<BTreeSet<_>>()
        .len();
    let mut trace = SimulationTrace::default();
    advance_autonomous_policy_system(&mut world, &mut context, &mut trace);
    let requests = context.population.pending.len();
    let applied = process_due_events(&mut world, &mut context, &mut trace)
        .map_err(AutonomousBirthRiskError::Population)?;
    let child_id = world
        .sims
        .iter()
        .map(|sim| sim.id)
        .find(|id| *id != SimId(1) && *id != SimId(2));
    let genealogy_edges = context
        .genealogy
        .edges
        .iter()
        .filter(|edge| matches!(edge, GenealogyEdge { child, .. } if Some(*child) == child_id))
        .count();

    let report = AutonomousBirthRiskReport {
        enabled_stages: context.autonomous_policy.enabled_stages.len(),
        candidates,
        requests,
        applied: applied.applied,
        failed: applied.failed,
        active_sims: world.sims.len(),
        child_id,
        genealogy_edges,
        canonical_sim_order: has_canonical_sim_order(&world),
        population_valid: validate_population(&world, &context).is_ok(),
    };
    Ok((world, context, report))
}
