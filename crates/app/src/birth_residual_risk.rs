use replatform_persistence::{
    compact, decode, encode, materialize_compacted, restore, snapshot, CompactionPolicy,
};
use replatform_simulation::{
    advance_autonomous_policy_system, demo_world, enqueue_event, process_due_events,
    AutonomousBirthConfig, AutonomousPolicyStage, GameTime, HouseholdId, Motive, PopulationEvent,
    PopulationEventId, PopulationEventKind, PopulationFailure, PopulationFailureCode,
    RelationshipKey, RelationshipState, SimId, SimulationContext, SimulationSeed, SimulationTrace,
    Tick, WorldState,
};

pub const BIRTH_RESIDUAL_RISK_SCHEMA_VERSION: &str = "birth-n-plus-one-residual-risk-v1";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BirthResidualRiskReport {
    pub schema_version: &'static str,
    pub births_requested: usize,
    pub births_applied: usize,
    pub children: Vec<SimId>,
    pub genealogy_edges: usize,
    pub lifecycle_valid: bool,
    pub population_valid: bool,
    pub capacity_rejected: bool,
    pub capacity_failure: Option<PopulationFailureCode>,
    pub capacity_no_mutation: bool,
    pub save_load_equal: bool,
    pub compact_semantic_equal: bool,
    pub allocator_exhaustion: &'static str,
    pub deterministic: bool,
}

fn birth_step(world: &mut WorldState, context: &mut SimulationContext) -> usize {
    let mut trace = SimulationTrace::default();
    advance_autonomous_policy_system(world, context, &mut trace);
    process_due_events(world, context, &mut trace)
        .map(|report| report.applied)
        .unwrap_or_default()
}

fn semantic_equal(
    left_world: &WorldState,
    left_context: &SimulationContext,
    right_world: &WorldState,
    right_context: &SimulationContext,
) -> bool {
    left_world == right_world && left_context.snapshot() == right_context.snapshot()
}

fn birth_ledger_metrics(context: &SimulationContext) -> (usize, usize, usize, Vec<SimId>) {
    let births_applied = context
        .population
        .applied
        .values()
        .filter(|event| {
            matches!(
                event.kind,
                PopulationEventKind::Birth { .. } | PopulationEventKind::BirthRequest { .. }
            )
        })
        .count();
    let birth_failures = context
        .population
        .failed
        .values()
        .filter(|failure| {
            matches!(
                failure.event.kind,
                PopulationEventKind::Birth { .. } | PopulationEventKind::BirthRequest { .. }
            )
        })
        .count();
    let pending_births = context
        .population
        .pending
        .values()
        .filter(|event| {
            matches!(
                event.kind,
                PopulationEventKind::Birth { .. } | PopulationEventKind::BirthRequest { .. }
            )
        })
        .count();
    let births_requested = births_applied
        .saturating_add(birth_failures)
        .saturating_add(pending_births);
    let genealogy_edges = context.genealogy.edges.len();
    let mut children = context
        .genealogy
        .edges
        .iter()
        .map(|edge| edge.child)
        .collect::<Vec<_>>();
    children.sort_unstable();
    children.dedup();
    (births_requested, births_applied, genealogy_edges, children)
}

fn continue_one_birth(
    world: &mut WorldState,
    context: &mut SimulationContext,
) -> Result<SimId, &'static str> {
    world.time = GameTime::new(Tick(world.time.tick.0.saturating_add(1)));
    if birth_step(world, context) != 1 {
        return Err("post-checkpoint Birth continuation was not applied");
    }
    world
        .sims
        .iter()
        .map(|sim| sim.id)
        .max()
        .ok_or("post-checkpoint child is missing")
}

fn run_birth_residual_risk_once(
    seed: u64,
) -> Result<(WorldState, SimulationContext, BirthResidualRiskReport), &'static str> {
    let mut world = demo_world();
    world.time = GameTime::new(Tick(10));
    let template = world.sims.first().cloned().ok_or("missing fixture Sim")?;
    world.sims.push(replatform_simulation::Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: template.actions.clone(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(seed));
    context.lifecycle.policy.newborn_ticks = 0;
    for id in [SimId(1), SimId(2)] {
        context.lifecycle.records.insert(
            id,
            replatform_simulation::SimLifecycle {
                birth_tick: Tick(0),
                stage: replatform_simulation::LifeStage::Adult,
                death_tick: None,
                death_cause: None,
            },
        );
        if let Some(sim) = world.sims.iter_mut().find(|sim| sim.id == id) {
            sim.social_need = Motive::default();
        }
    }
    context.relationships.insert(
        RelationshipKey::new(SimId(1), SimId(2)).ok_or("invalid parent pair")?,
        RelationshipState {
            affinity: replatform_simulation::SOCIAL_POSITIVE_THRESHOLD,
            ..RelationshipState::default()
        },
    );
    context
        .autonomous_policy
        .enabled_stages
        .insert(AutonomousPolicyStage::Birth);
    context.autonomous_policy.max_candidates_per_stage = 4;
    context.autonomous_birth = AutonomousBirthConfig {
        max_parent_candidates: 4,
        max_pairs_per_step: 1,
        max_births_per_step: 1,
        cooldown_ticks: 1,
        max_household_members: None,
    };
    context.population.policy.max_active_sims = Some(5);

    let first_applied = birth_step(&mut world, &mut context);
    world.time = GameTime::new(Tick(11));
    let second_applied = birth_step(&mut world, &mut context);
    let children = world
        .sims
        .iter()
        .map(|sim| sim.id)
        .filter(|id| *id != SimId(1) && *id != SimId(2))
        .collect::<Vec<_>>();
    if first_applied + second_applied != 2 || children != vec![SimId(3), SimId(4)] {
        return Err("bounded repeated Birth did not create deterministic children");
    }

    let checkpoint = snapshot(&world, &context, None, None);
    let restored = restore(
        decode(&encode(checkpoint.clone()).map_err(|_| "birth checkpoint encode failed")?)
            .map_err(|_| "birth checkpoint decode failed")?,
    )
    .map_err(|_| "birth checkpoint restore failed")?;
    let compacted = compact(
        &checkpoint,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .map_err(|_| "birth checkpoint compaction failed")?;
    let compact_restored = restore(
        materialize_compacted(&compacted).map_err(|_| "birth checkpoint materialization failed")?,
    )
    .map_err(|_| "birth compact checkpoint restore failed")?;
    let continuous_child = continue_one_birth(&mut world, &mut context)?;
    let mut restored_world = restored.world;
    let mut restored_context = restored.context;
    let restored_child = continue_one_birth(&mut restored_world, &mut restored_context)?;
    let mut compact_world = compact_restored.world;
    let mut compact_context = compact_restored.context;
    let compact_child = continue_one_birth(&mut compact_world, &mut compact_context)?;
    let save_load_equal = continuous_child == restored_child
        && semantic_equal(&world, &context, &restored_world, &restored_context);
    let compact_semantic_equal = continuous_child == compact_child
        && semantic_equal(&world, &context, &compact_world, &compact_context);

    world.time = GameTime::new(Tick(13));
    context.population.policy.max_active_sims = Some(world.sims.len());
    let world_before = world.clone();
    let event_id = PopulationEventId(context.population.next_event_id);
    enqueue_event(
        &mut context.population,
        PopulationEvent {
            id: event_id,
            due_tick: world.time.tick,
            kind: PopulationEventKind::BirthRequest {
                parents: vec![SimId(1), SimId(2)],
                household_id: HouseholdId(1),
                birth_tick: world.time.tick,
            },
        },
    )
    .map_err(|_| "capacity request enqueue failed")?;
    let failed_event = context
        .population
        .pending
        .get(&event_id)
        .cloned()
        .ok_or("capacity request missing after enqueue")?;
    let mut expected_context = context.snapshot();
    expected_context.population.pending.remove(&event_id);
    expected_context.population.failed.insert(
        event_id,
        PopulationFailure {
            event: failed_event,
            code: PopulationFailureCode::PolicyBoundExceeded,
        },
    );
    let mut trace = SimulationTrace::default();
    let process = process_due_events(&mut world, &mut context, &mut trace)
        .map_err(|_| "capacity request processing failed")?;
    let capacity_no_mutation =
        process.applied == 0 && world == world_before && context.snapshot() == expected_context;
    let capacity_failure = context
        .population
        .failed
        .get(&event_id)
        .map(|failure| failure.code);

    let lifecycle_valid = replatform_simulation::validate_lifecycle_state(&world, &context).is_ok();
    let population_valid = replatform_simulation::validate_population(&world, &context).is_ok();
    let (births_requested, births_applied, genealogy_edges, report_children) =
        birth_ledger_metrics(&context);
    Ok((
        world,
        context,
        BirthResidualRiskReport {
            schema_version: BIRTH_RESIDUAL_RISK_SCHEMA_VERSION,
            births_requested,
            births_applied,
            children: report_children,
            genealogy_edges,
            lifecycle_valid,
            population_valid,
            capacity_rejected: process.failed == 1,
            capacity_failure,
            capacity_no_mutation,
            save_load_equal,
            compact_semantic_equal,
            allocator_exhaustion: "Deferred: no safe runtime allocator-exhaustion seam",
            deterministic: false,
        },
    ))
}

pub fn run_birth_residual_risk_scenario(
    seed: u64,
) -> Result<(WorldState, SimulationContext, BirthResidualRiskReport), &'static str> {
    let first = run_birth_residual_risk_once(seed)?;
    let second = run_birth_residual_risk_once(seed)?;
    let deterministic = first.0 == second.0
        && first.1.snapshot() == second.1.snapshot()
        && first.2.children == second.2.children;
    let mut report = first.2;
    report.deterministic = deterministic;
    Ok((first.0, first.1, report))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn residual_birth_harness_proves_repetition_and_capacity_recovery() {
        let (world, context, report) = run_birth_residual_risk_scenario(42).unwrap();

        assert_eq!(report.children, vec![SimId(3), SimId(4), SimId(5)]);
        assert_eq!(report.births_requested, 4);
        assert_eq!(report.births_applied, 3);
        assert_eq!(report.genealogy_edges, 6);
        assert!(report.lifecycle_valid && report.population_valid);
        assert!(report.capacity_rejected && report.capacity_no_mutation);
        assert_eq!(
            report.capacity_failure,
            Some(PopulationFailureCode::PolicyBoundExceeded)
        );
        assert_eq!(world.sims.len(), 5);
        assert_eq!(context.autonomous_birth_last.len(), 1);
        assert!(report.deterministic);
    }

    #[test]
    fn residual_birth_harness_is_equal_seed_deterministic() {
        let first = run_birth_residual_risk_scenario(42).unwrap();
        let second = run_birth_residual_risk_scenario(42).unwrap();

        assert_eq!(first.0, second.0);
        assert_eq!(first.1.snapshot(), second.1.snapshot());
        assert_eq!(first.2, second.2);
    }

    #[test]
    fn report_metrics_are_derived_from_the_ledger() {
        let (_, mut context, report) = run_birth_residual_risk_scenario(42).unwrap();
        let expected = (
            report.births_requested,
            report.births_applied,
            report.genealogy_edges,
            report.children.clone(),
        );
        assert_eq!(birth_ledger_metrics(&context), expected);

        let removed_child = expected.3[0];
        context
            .genealogy
            .edges
            .retain(|edge| edge.child != removed_child);
        let (_, _, edges, children) = birth_ledger_metrics(&context);
        assert!(edges < expected.2, "edge removal must change the metric");
        assert!(
            !children.contains(&removed_child),
            "child identity set is derived from edges"
        );
    }
}
