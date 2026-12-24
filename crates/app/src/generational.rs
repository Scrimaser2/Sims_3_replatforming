use crate::{
    advance_autonomous_household_policy, advance_autonomous_relationship_policy,
    AutonomousRelationshipConfig, InteractionCoordinator,
};
use replatform_navigation::ReservationTable;
use replatform_persistence::{
    compact, decode, encode, materialize_compacted, restore, snapshot, CompactionPolicy,
};
use replatform_simulation::{
    advance_autonomous_career_system, advance_autonomous_policy_system, advance_lifecycle,
    apply_social_interaction, demo_world, open_account, process_due_events, register_birth,
    register_work_definition, register_work_income, AutonomousBirthConfig, AutonomousCareerConfig,
    AutonomousPolicyStage, CareerId, GameTime, HouseholdId, InteractionId, LifeStage,
    LifeStagePolicy, LotId, Money, Motive, Sim, SimId, SimulationContext, SimulationSeed,
    SimulationTrace, SocialContext, SocialInteractionKind, SocialInteractionRequest, Tick, Traits,
    WorkDefinition, WorkUnitId, WorldState,
};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AutonomousGenerationalReport {
    pub parent_interaction: Option<InteractionId>,
    pub birth_event: Option<replatform_simulation::PopulationEventId>,
    pub child_id: Option<SimId>,
    pub newborn_stage: Option<LifeStage>,
    pub adult_transitioned: bool,
    pub career_assigned: bool,
    pub downstream_interaction: Option<InteractionId>,
    pub household_event: Option<replatform_simulation::PopulationEventId>,
    pub applied_household_events: usize,
    pub failed_household_events: usize,
    pub child_household: Option<HouseholdId>,
    pub child_home: Option<LotId>,
    pub genealogy_edges: usize,
    pub population_valid: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AutonomousJoinedGenerationalReport {
    pub join_pair: Option<(SimId, SimId)>,
    pub join_event: Option<replatform_simulation::PopulationEventId>,
    pub join_applied: bool,
    pub birth_pair: Option<(SimId, SimId)>,
    pub birth_event: Option<replatform_simulation::PopulationEventId>,
    pub birth_household: Option<HouseholdId>,
    pub birth_applied: bool,
    pub child_id: Option<SimId>,
    pub newborn_stage: Option<LifeStage>,
    pub adult_transitioned: bool,
    pub downstream_interaction: Option<InteractionId>,
    pub save_load_continuation_equal: bool,
    pub compact_continuation_equal: bool,
    pub family_provenance: Vec<crate::AutonomousFamilyFormationProvenance>,
    pub provenance: Vec<AutonomousJoinedGenerationalProvenance>,
    pub genealogy_edges: usize,
    pub population_valid: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutonomousJoinedGenerationalProvenanceStage {
    FamilyFormation,
    BirthRequest,
    BirthCommit,
    LifecycleTransition,
    DownstreamConsumer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutonomousJoinedGenerationalProvenanceOutcome {
    Applied,
    Observed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AutonomousJoinedGenerationalProvenance {
    pub stage: AutonomousJoinedGenerationalProvenanceStage,
    pub outcome: AutonomousJoinedGenerationalProvenanceOutcome,
    pub population_event_id: Option<replatform_simulation::PopulationEventId>,
    pub child_id: Option<SimId>,
}

fn joined_semantic_equal(
    left_world: &WorldState,
    left_context: &SimulationContext,
    right_world: &WorldState,
    right_context: &SimulationContext,
) -> bool {
    // Normalized full-snapshot comparison. Archival compaction intentionally
    // drops transient runtime queues and the applied-interaction window
    // (CompactedSnapshot carries no such fields; materialization rebuilds
    // them empty), so exactly those four fields are normalized away with a
    // documented reason. Every other canonical field is compared directly.
    fn normalize(
        snapshot: replatform_simulation::SimulationContextSnapshot,
    ) -> replatform_simulation::SimulationContextSnapshot {
        let mut snapshot = snapshot;
        snapshot.due_activities.clear();
        snapshot.background_events.clear();
        snapshot.applied_interactions.clear();
        snapshot.applied_interaction_order.clear();
        snapshot
    }
    left_world == right_world
        && normalize(left_context.snapshot()) == normalize(right_context.snapshot())
}

fn continue_joined_child_to_adult_and_social(
    world: &mut WorldState,
    context: &mut SimulationContext,
    child_id: SimId,
) -> Result<AutonomousJoinedGenerationalReport, &'static str> {
    let birth_tick = context
        .lifecycle
        .records
        .get(&child_id)
        .map(|record| record.birth_tick)
        .ok_or("joined child has no lifecycle record")?;
    let adult_tick = birth_tick
        .0
        .saturating_add(context.lifecycle.policy.newborn_ticks);
    world.time = GameTime::new(Tick(world.time.tick.0.max(adult_tick)));
    let mut trace = SimulationTrace::default();
    advance_lifecycle(world, context, &mut trace);
    let adult_transitioned = context
        .lifecycle
        .records
        .get(&child_id)
        .is_some_and(|record| record.stage == LifeStage::Adult);
    if !adult_transitioned {
        return Err("joined child did not reach Adult stage");
    }

    register_work_definition(
        context,
        WorkDefinition {
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
        },
    )
    .map_err(|_| "joined career definition registration failed")?;
    register_work_income(context, WorkUnitId(1), Money(100))
        .map_err(|_| "joined career income registration failed")?;
    open_account(world, context, HouseholdId(1), Money(0))
        .map_err(|_| "joined household account registration failed")?;
    context.autonomous_career = AutonomousCareerConfig {
        enabled: true,
        max_candidates_per_step: 4,
        max_assignments_per_step: 1,
        schedule_duration_ticks: 2,
        ..Default::default()
    };
    for _ in 0..3 {
        advance_autonomous_career_system(world, context, &mut trace);
    }

    let interaction_id = InteractionId(900);
    world.time = GameTime::new(Tick(world.time.tick.0.saturating_add(1)));
    apply_social_interaction(
        world,
        context,
        &mut trace,
        SocialInteractionRequest {
            interaction_id,
            actor: child_id,
            target: SimId(1),
            kind: SocialInteractionKind::Greet,
            context: SocialContext {
                tick: world.time.tick,
                lot_id: Some(LotId(2)),
            },
        },
    )
    .map_err(|_| "joined child downstream interaction failed")?;

    Ok(AutonomousJoinedGenerationalReport {
        child_id: Some(child_id),
        adult_transitioned,
        downstream_interaction: Some(interaction_id),
        genealogy_edges: context.genealogy.edges.len(),
        population_valid: replatform_simulation::validate_population(world, context).is_ok(),
        ..AutonomousJoinedGenerationalReport::default()
    })
}

/// Checked classification of a population event for parent-pair reporting.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum BirthPairOutcome {
    Pair(SimId, SimId),
    NotBirthRequest,
    Malformed,
}

/// Derives the canonical parent pair without indexing; malformed requests are explicit.
fn classify_birth_pair(kind: &replatform_simulation::PopulationEventKind) -> BirthPairOutcome {
    let replatform_simulation::PopulationEventKind::BirthRequest { parents, .. } = kind else {
        return BirthPairOutcome::NotBirthRequest;
    };
    match parents.as_slice() {
        [first, second, ..] => BirthPairOutcome::Pair(*first, *second),
        _ => BirthPairOutcome::Malformed,
    }
}

/// Runs the opt-in TASK-061 path: runtime HouseholdJoin, existing BirthRequest,
/// newborn lifecycle and ordinary downstream participation.
pub fn run_autonomous_joined_generational_scenario(
    seed: u64,
) -> Result<
    (
        WorldState,
        SimulationContext,
        AutonomousJoinedGenerationalReport,
    ),
    &'static str,
> {
    let (mut world, mut context, family) = crate::run_autonomous_family_formation_scenario(seed)?;
    let pair = family.pair.ok_or("family formation produced no pair")?;
    let join_event = family.queued_event;
    if !family.applied || join_event.is_none() {
        return Err("runtime household join was not applied");
    }
    context.lifecycle.policy.newborn_ticks = 2;
    for parent in [pair.0, pair.1] {
        context.lifecycle.records.insert(
            parent,
            replatform_simulation::SimLifecycle {
                birth_tick: Tick(0),
                stage: LifeStage::Adult,
                death_tick: None,
                death_cause: None,
            },
        );
    }
    context
        .autonomous_policy
        .enabled_stages
        .insert(AutonomousPolicyStage::Birth);
    context.autonomous_birth = AutonomousBirthConfig {
        max_parent_candidates: 4,
        max_pairs_per_step: 1,
        max_births_per_step: 1,
        cooldown_ticks: 1,
        max_household_members: None,
    };
    let mut trace = SimulationTrace::default();
    advance_autonomous_policy_system(&mut world, &mut context, &mut trace);
    let birth_event = context
        .population
        .pending
        .values()
        .find(|event| {
            matches!(
                event.kind,
                replatform_simulation::PopulationEventKind::BirthRequest { .. }
            )
        })
        .map(|event| event.id);
    let birth_pair = match birth_event
        .and_then(|event_id| context.population.pending.get(&event_id))
        .map(|event| classify_birth_pair(&event.kind))
    {
        Some(BirthPairOutcome::Pair(first, second)) => Some((first, second)),
        Some(BirthPairOutcome::Malformed) => {
            return Err("BirthRequest must carry at least two parents");
        }
        Some(BirthPairOutcome::NotBirthRequest) | None => None,
    };
    let birth_household = birth_event.and_then(|event_id| {
        context.population.pending.get(&event_id).and_then(|event| {
            if let replatform_simulation::PopulationEventKind::BirthRequest {
                household_id, ..
            } = event.kind
            {
                Some(household_id)
            } else {
                None
            }
        })
    });
    let birth_applied = if birth_event.is_some() {
        process_due_events(&mut world, &mut context, &mut trace)
            .map_err(|_| "joined birth population processing failed")?
            .applied
            == 1
    } else {
        false
    };
    if !birth_applied {
        return Err("runtime BirthRequest was not applied");
    }
    let child_id = world
        .sims
        .iter()
        .map(|sim| sim.id)
        .max()
        .filter(|id| *id != pair.0 && *id != pair.1)
        .ok_or("joined birth did not create a child")?;
    context.sim_lots.insert(child_id, LotId(2));
    world
        .sim_positions
        .insert(child_id, replatform_simulation::CellId(1));
    context
        .traits
        .insert(child_id, Traits::new(0, 0, 100, 0, 0));
    let newborn_stage = context
        .lifecycle
        .records
        .get(&child_id)
        .map(|record| record.stage);

    let checkpoint = snapshot(&world, &context, None, None);
    let restored = restore(
        decode(&encode(checkpoint.clone()).map_err(|_| "joined checkpoint encode failed")?)
            .map_err(|_| "joined checkpoint decode failed")?,
    )
    .map_err(|_| "joined checkpoint restore failed")?;
    let compacted = compact(
        &checkpoint,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .map_err(|_| "joined checkpoint compaction failed")?;
    let compact_restored = restore(
        materialize_compacted(&compacted)
            .map_err(|_| "joined checkpoint materialization failed")?,
    )
    .map_err(|_| "joined compact checkpoint restore failed")?;
    let mut restored_world = restored.world;
    let mut restored_context = restored.context;
    let mut compact_world = compact_restored.world;
    let mut compact_context = compact_restored.context;
    let mut continuation =
        continue_joined_child_to_adult_and_social(&mut world, &mut context, child_id)?;
    let _restored_continuation = continue_joined_child_to_adult_and_social(
        &mut restored_world,
        &mut restored_context,
        child_id,
    )?;
    let _compact_continuation = continue_joined_child_to_adult_and_social(
        &mut compact_world,
        &mut compact_context,
        child_id,
    )?;
    let save_load_continuation_equal =
        joined_semantic_equal(&world, &context, &restored_world, &restored_context);
    let compact_continuation_equal =
        joined_semantic_equal(&world, &context, &compact_world, &compact_context);
    continuation.provenance = vec![
        AutonomousJoinedGenerationalProvenance {
            stage: AutonomousJoinedGenerationalProvenanceStage::FamilyFormation,
            outcome: AutonomousJoinedGenerationalProvenanceOutcome::Applied,
            population_event_id: join_event,
            child_id: None,
        },
        AutonomousJoinedGenerationalProvenance {
            stage: AutonomousJoinedGenerationalProvenanceStage::BirthRequest,
            outcome: AutonomousJoinedGenerationalProvenanceOutcome::Observed,
            population_event_id: birth_event,
            child_id: Some(child_id),
        },
        AutonomousJoinedGenerationalProvenance {
            stage: AutonomousJoinedGenerationalProvenanceStage::BirthCommit,
            outcome: AutonomousJoinedGenerationalProvenanceOutcome::Applied,
            population_event_id: birth_event,
            child_id: Some(child_id),
        },
        AutonomousJoinedGenerationalProvenance {
            stage: AutonomousJoinedGenerationalProvenanceStage::LifecycleTransition,
            outcome: AutonomousJoinedGenerationalProvenanceOutcome::Applied,
            population_event_id: None,
            child_id: Some(child_id),
        },
        AutonomousJoinedGenerationalProvenance {
            stage: AutonomousJoinedGenerationalProvenanceStage::DownstreamConsumer,
            outcome: AutonomousJoinedGenerationalProvenanceOutcome::Applied,
            population_event_id: None,
            child_id: Some(child_id),
        },
    ];
    continuation.join_pair = Some(pair);
    continuation.join_event = join_event;
    continuation.join_applied = family.applied;
    continuation.family_provenance = family.provenance;
    continuation.birth_pair = birth_pair;
    continuation.birth_event = birth_event;
    continuation.birth_household = birth_household;
    continuation.birth_applied = birth_applied;
    continuation.newborn_stage = newborn_stage;
    continuation.save_load_continuation_equal = save_load_continuation_equal;
    continuation.compact_continuation_equal = compact_continuation_equal;
    Ok((world, context, continuation))
}

/// Runs the explicit bounded generational continuation fixture.
///
/// Parent relationship progression, birth, lifecycle advancement and the
/// downstream career/social/household consumers remain owned by their
/// existing modules; this function only orchestrates the opt-in scenario.
pub fn run_autonomous_generational_pre_adult_scenario(
    seed: u64,
) -> Result<(WorldState, SimulationContext, AutonomousGenerationalReport), &'static str> {
    let template = demo_world()
        .sims
        .first()
        .cloned()
        .ok_or("missing fixture Sim")?;
    let mut world = demo_world();
    world.sims.clear();
    world.time = GameTime::new(Tick(2));
    let mut context = SimulationContext::new(SimulationSeed(seed));
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 2,
        elder_ticks: 10_000,
    };
    context.population.policy.max_active_sims = Some(4);
    context.population.policy.max_households = Some(2);
    context.population.policy.known_lots = Some([LotId(2), LotId(3)].into_iter().collect());
    context.population.policy.topology_epoch = Some(1);
    context.household_homes.insert(HouseholdId(1), LotId(2));

    for id in [SimId(1), SimId(2)] {
        let mut sim = Sim {
            id,
            household: HouseholdId(1),
            ..template.clone()
        };
        sim.needs.social = Motive::new(0.2, 0.0, world.time);
        register_birth(&mut world, &mut context, sim, Tick(0))
            .map_err(|_| "parent lifecycle registration failed")?;
        context.sim_lots.insert(id, LotId(2));
        world
            .sim_positions
            .insert(id, replatform_simulation::CellId(1));
        context.traits.insert(id, Traits::new(0, 0, 100, 0, 0));
    }

    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = ReservationTable::default();
    let first_relationship = advance_autonomous_relationship_policy(
        &mut world,
        &mut context,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRelationshipConfig {
            enabled: true,
            max_pairs_per_step: 1,
            ..Default::default()
        },
    );
    if first_relationship.completed != 1 {
        return Err("parent social progression did not complete");
    }
    let mut parent_interaction = first_relationship.last_completed_interaction;
    for index in 0..4u64 {
        if replatform_simulation::relationship_disposition(&context, SimId(1), SimId(2))
            == replatform_simulation::RelationshipDisposition::Positive
        {
            break;
        }
        let tick = Tick(4 + index.saturating_mul(3));
        world.time = GameTime::new(tick);
        let interaction_id = InteractionId(100 + index);
        apply_social_interaction(
            &world,
            &mut context,
            &mut trace,
            SocialInteractionRequest {
                interaction_id,
                actor: SimId(1),
                target: SimId(2),
                kind: SocialInteractionKind::Greet,
                context: SocialContext {
                    tick,
                    lot_id: Some(LotId(2)),
                },
            },
        )
        .map_err(|_| "parent social progression failed")?;
        parent_interaction = Some(interaction_id);
    }
    if replatform_simulation::relationship_disposition(&context, SimId(1), SimId(2))
        != replatform_simulation::RelationshipDisposition::Positive
    {
        return Err("parent relationship did not become positive");
    }

    context.autonomous_policy.max_candidates_per_stage = 4;
    context
        .autonomous_policy
        .enabled_stages
        .insert(AutonomousPolicyStage::Birth);
    context.autonomous_birth = AutonomousBirthConfig {
        max_parent_candidates: 2,
        max_pairs_per_step: 1,
        max_births_per_step: 1,
        cooldown_ticks: 1,
        max_household_members: None,
    };
    advance_autonomous_policy_system(&mut world, &mut context, &mut trace);
    let birth_event = context
        .population
        .pending
        .values()
        .next()
        .map(|event| event.id);
    if birth_event.is_none() {
        return Err("birth policy did not queue a request");
    }
    process_due_events(&mut world, &mut context, &mut trace)
        .map_err(|_| "birth population processing failed")?;
    let child_id = world
        .sims
        .iter()
        .map(|sim| sim.id)
        .filter(|id| *id != SimId(1) && *id != SimId(2))
        .max()
        .ok_or("birth did not create a child")?;
    context.sim_lots.insert(child_id, LotId(2));
    world
        .sim_positions
        .insert(child_id, replatform_simulation::CellId(1));
    context
        .traits
        .insert(child_id, Traits::new(0, 0, 100, 0, 0));
    let newborn_stage = context
        .lifecycle
        .records
        .get(&child_id)
        .map(|record| record.stage);

    Ok((
        world,
        context,
        AutonomousGenerationalReport {
            parent_interaction,
            birth_event,
            child_id: Some(child_id),
            newborn_stage,
            ..AutonomousGenerationalReport::default()
        },
    ))
}

/// Continues a checkpoint through Adult, Career and social progression and
/// returns immediately before the canonical Household commit.
pub fn continue_autonomous_generational_to_downstream_checkpoint(
    mut world: WorldState,
    mut context: SimulationContext,
    mut report: AutonomousGenerationalReport,
) -> Result<(WorldState, SimulationContext, AutonomousGenerationalReport), &'static str> {
    let child_id = report.child_id.ok_or("checkpoint has no child")?;
    let birth_tick = context
        .lifecycle
        .records
        .get(&child_id)
        .map(|record| record.birth_tick)
        .ok_or("checkpoint child has no lifecycle record")?;
    let adult_tick = birth_tick
        .0
        .saturating_add(context.lifecycle.policy.newborn_ticks);
    world.time = GameTime::new(Tick(world.time.tick.0.max(adult_tick)));
    let mut trace = SimulationTrace::default();
    advance_lifecycle(&world, &mut context, &mut trace);
    report.adult_transitioned = context
        .lifecycle
        .records
        .get(&child_id)
        .is_some_and(|record| record.stage == LifeStage::Adult);
    if !report.adult_transitioned {
        return Err("child did not reach Adult stage");
    }

    register_work_definition(
        &mut context,
        WorkDefinition {
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
        },
    )
    .map_err(|_| "career definition registration failed")?;
    register_work_income(&mut context, WorkUnitId(1), Money(100))
        .map_err(|_| "career income registration failed")?;
    open_account(&world, &mut context, HouseholdId(1), Money(0))
        .map_err(|_| "household account registration failed")?;
    context.autonomous_career = AutonomousCareerConfig {
        enabled: true,
        max_candidates_per_step: 4,
        max_assignments_per_step: 1,
        schedule_duration_ticks: 2,
        ..Default::default()
    };
    for _ in 0..3 {
        advance_autonomous_career_system(&mut world, &mut context, &mut trace);
    }
    report.career_assigned = context.work_assignments.contains_key(&child_id);
    if !report.career_assigned {
        return Err("child was not assigned a career");
    }

    let mut next_tick = world.time.tick.0.saturating_add(1);
    let mut downstream_interaction = None;
    for index in 0..7u64 {
        let tick = Tick(next_tick);
        world.time = GameTime::new(tick);
        let interaction_id = InteractionId(700 + index);
        apply_social_interaction(
            &world,
            &mut context,
            &mut trace,
            SocialInteractionRequest {
                interaction_id,
                actor: child_id,
                target: SimId(1),
                kind: SocialInteractionKind::Greet,
                context: SocialContext {
                    tick,
                    lot_id: Some(LotId(2)),
                },
            },
        )
        .map_err(|_| "child downstream social interaction failed")?;
        downstream_interaction = Some(interaction_id);
        next_tick = next_tick.saturating_add(3);
    }
    report.downstream_interaction = downstream_interaction;

    let mut parent_interaction = None;
    for index in 0..4u64 {
        let tick = Tick(next_tick);
        world.time = GameTime::new(tick);
        let interaction_id = InteractionId(800 + index);
        apply_social_interaction(
            &world,
            &mut context,
            &mut trace,
            SocialInteractionRequest {
                interaction_id,
                actor: SimId(1),
                target: SimId(2),
                kind: SocialInteractionKind::Challenge,
                context: SocialContext {
                    tick,
                    lot_id: Some(LotId(2)),
                },
            },
        )
        .map_err(|_| "parent separation interaction failed")?;
        parent_interaction = Some(interaction_id);
        next_tick = next_tick.saturating_add(3);
        if replatform_simulation::relationship_disposition(&context, SimId(1), SimId(2))
            != replatform_simulation::RelationshipDisposition::Positive
        {
            break;
        }
    }
    if replatform_simulation::relationship_disposition(&context, SimId(1), SimId(2))
        == replatform_simulation::RelationshipDisposition::Positive
    {
        return Err("parent relationship remained positive");
    }

    let _ = parent_interaction;
    Ok((world, context, report))
}

/// Continues a checkpoint through the ordinary downstream systems.
pub fn continue_autonomous_generational_scenario(
    world: WorldState,
    context: SimulationContext,
    report: AutonomousGenerationalReport,
) -> Result<(WorldState, SimulationContext, AutonomousGenerationalReport), &'static str> {
    let (mut world, mut context, mut report) =
        continue_autonomous_generational_to_downstream_checkpoint(world, context, report)?;
    let child_id = report.child_id.ok_or("checkpoint has no child")?;
    let mut trace = SimulationTrace::default();
    context
        .autonomous_policy
        .enabled_stages
        .insert(AutonomousPolicyStage::Household);
    let household_report = advance_autonomous_household_policy(&world, &mut context, &mut trace);
    report.household_event = household_report.queued_event;
    let process = process_due_events(&mut world, &mut context, &mut trace)
        .map_err(|_| "household population processing failed")?;
    report.applied_household_events = process.applied;
    report.failed_household_events = process.failed;
    report.child_household = world
        .sims
        .iter()
        .find(|sim| sim.id == child_id)
        .map(|sim| sim.household);
    report.child_home = report
        .child_household
        .and_then(|household| context.household_homes.get(&household).copied());
    report.genealogy_edges = context.genealogy.edges.len();
    report.population_valid = replatform_simulation::validate_population(&world, &context).is_ok();
    if report.household_event.is_none() {
        return Err("household continuation did not queue an event");
    }
    if report.applied_household_events != 1 || report.failed_household_events != 0 {
        return Err("household continuation did not apply exactly one event");
    }
    if report.child_household != Some(HouseholdId(2)) || report.child_home != Some(LotId(3)) {
        return Err("household continuation placed child in an unexpected destination");
    }
    if report.genealogy_edges != 2 || !report.population_valid {
        return Err("household continuation left invalid population state");
    }
    Ok((world, context, report))
}

/// Runs the complete explicit bounded generational continuation fixture.
pub fn run_autonomous_generational_scenario(
    seed: u64,
) -> Result<(WorldState, SimulationContext, AutonomousGenerationalReport), &'static str> {
    let (world, context, report) = run_autonomous_generational_pre_adult_scenario(seed)?;
    continue_autonomous_generational_scenario(world, context, report)
}

#[cfg(test)]
mod joined_semantic_equal_tests {
    use super::*;
    use replatform_simulation::{SimulationContext, SimulationSeed};

    #[test]
    fn joined_semantic_equal_detects_canonical_divergence() {
        let world = replatform_simulation::demo_world();
        let mut left = SimulationContext::new(SimulationSeed(7));
        let right = SimulationContext::new(SimulationSeed(7));
        assert!(joined_semantic_equal(&world, &left, &world, &right));

        // A canonical (non-normalized) divergence must be detected.
        left.seed = SimulationSeed(8);
        assert!(!joined_semantic_equal(&world, &left, &world, &right));
    }
}

#[cfg(test)]
mod birth_pair_tests {
    use super::{classify_birth_pair, BirthPairOutcome};
    use replatform_simulation::{HouseholdId, PopulationEventKind, SimId, Tick};

    fn birth_request(parents: Vec<SimId>) -> PopulationEventKind {
        PopulationEventKind::BirthRequest {
            parents,
            household_id: HouseholdId(1),
            birth_tick: Tick(0),
        }
    }

    #[test]
    fn birth_pair_classification_is_checked_for_every_parent_count() {
        assert_eq!(
            classify_birth_pair(&birth_request(vec![SimId(1), SimId(2)])),
            BirthPairOutcome::Pair(SimId(1), SimId(2))
        );
        assert_eq!(
            classify_birth_pair(&birth_request(Vec::new())),
            BirthPairOutcome::Malformed
        );
        assert_eq!(
            classify_birth_pair(&birth_request(vec![SimId(1)])),
            BirthPairOutcome::Malformed
        );
        assert_eq!(
            classify_birth_pair(&PopulationEventKind::Death {
                sim_id: SimId(1),
                cause: replatform_simulation::DeathCause::Natural,
                death_tick: Tick(0),
            }),
            BirthPairOutcome::NotBirthRequest
        );
    }
}
