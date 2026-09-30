use replatform_simulation::{
    advance_autonomous_policy_system, advance_lifecycle, apply_social_interaction,
    process_due_events, relationship_disposition, AutonomousBirthConfig, AutonomousPolicyStage,
    GameTime, GenealogyEdge, InteractionId, LifeStage, LotId, PopulationEventKind,
    RelationshipDisposition, RelationshipKey, SimId, SimLifecycle, SimulationTrace, SocialContext,
    SocialInteractionKind, SocialInteractionRequest, Tick, Traits,
};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
#[path = "test_modules/demographic_positive_cohort.rs"]
mod demographic_positive_cohort_tests;

pub const DEMOGRAPHIC_FUNNEL_FIXTURE_ID: &str = "demographic-positive-cohort-v1";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DemographicPositiveCohortReport {
    pub fixture_id: &'static str,
    pub seed: u64,
    pub pair: (SimId, SimId),
    pub interaction_id: replatform_simulation::InteractionId,
    pub interaction_tick: Tick,
    pub family_event_id: replatform_simulation::PopulationEventId,
    pub family_decision_tick: Tick,
    pub household_join_applied: bool,
    pub birth_request_event_id: replatform_simulation::PopulationEventId,
    pub birth_tick: Tick,
    pub child_id: SimId,
    pub adult_transition_tick: Tick,
    pub downstream_interaction_id: InteractionId,
    pub downstream_interaction_tick: Tick,
    pub subsequent_birth_event_id: replatform_simulation::PopulationEventId,
    pub subsequent_birth_tick: Tick,
    pub subsequent_birth_child_id: SimId,
    pub subsequent_birth_participants: u64,
    pub repeated_equal: bool,
}

/// Runs canonical owners through a runtime-born Sim's adulthood and a later
/// BirthRequest in which that Sim participates as a parent.
pub fn run_demographic_positive_cohort_fixture(
    seed: u64,
) -> Result<DemographicPositiveCohortReport, &'static str> {
    let first = run_once(seed)?;
    let repeat = run_once(seed)?;
    let mut report = first;
    report.repeated_equal = report == repeat;
    if !report.repeated_equal {
        return Err("positive-cohort fixture is not deterministic");
    }
    Ok(report)
}

fn run_once(seed: u64) -> Result<DemographicPositiveCohortReport, &'static str> {
    let (mut world, mut context, family) = crate::run_autonomous_family_formation_scenario(seed)?;
    if !family.applied {
        return Err("positive-cohort household owner outcome is incomplete");
    }

    let pair = family.pair.ok_or("fixture has no joined pair")?;
    let relationship_key =
        RelationshipKey::new(pair.0, pair.1).ok_or("fixture pair contains duplicate Sim IDs")?;
    let relationship = context
        .relationships
        .get(&relationship_key)
        .ok_or("fixture relationship state is missing")?;
    let interaction_tick = relationship
        .last_interaction
        .ok_or("fixture relationship has no interaction tick")?;
    if relationship_disposition(&context, pair.0, pair.1) != RelationshipDisposition::Positive {
        return Err("fixture relationship is not positive at the household decision");
    }
    let interaction_id = family
        .provenance
        .iter()
        .rev()
        .find(|event| event.pair == pair && event.interaction_id.is_some())
        .and_then(|event| event.interaction_id)
        .ok_or("fixture has no relationship interaction identity")?;

    let family_event_id = family
        .queued_event
        .ok_or("fixture has no household join event identity")?;
    let applied_join = context
        .population
        .applied
        .get(&family_event_id)
        .ok_or("fixture household join is not present in owner-applied events")?;
    let family_decision_tick = applied_join.due_tick;
    let household_join_applied = matches!(
        &applied_join.kind,
        PopulationEventKind::HouseholdJoin {
            relationship_pair,
            relationship_tick,
            ..
        } if RelationshipKey::new(relationship_pair.0, relationship_pair.1)
            == Some(relationship_key)
            && *relationship_tick == interaction_tick
    );
    if !household_join_applied || family_decision_tick != interaction_tick {
        return Err("fixture household join is not present in owner-applied events");
    }

    context.lifecycle.policy.newborn_ticks = 2;
    for parent in [pair.0, pair.1] {
        context.lifecycle.records.insert(
            parent,
            SimLifecycle {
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
    let first_birth_tick = Tick(interaction_tick.0.saturating_add(1));
    world.time = GameTime::new(first_birth_tick);
    let mut trace = SimulationTrace::default();
    advance_autonomous_policy_system(&mut world, &mut context, &mut trace);
    let birth_request_event_id = context
        .population
        .pending
        .values()
        .find(|event| matches!(event.kind, PopulationEventKind::BirthRequest { .. }))
        .map(|event| event.id)
        .ok_or("later-tick Birth policy produced no BirthRequest")?;
    process_due_events(&mut world, &mut context, &mut trace)
        .map_err(|_| "positive-cohort BirthRequest owner processing failed")?;
    let birth_request = context
        .population
        .applied
        .get(&birth_request_event_id)
        .ok_or("fixture BirthRequest has no owner-applied event")?;
    let (parents, birth_tick) = match &birth_request.kind {
        PopulationEventKind::BirthRequest {
            parents,
            birth_tick,
            ..
        } => (parents.as_slice(), *birth_tick),
        _ => return Err("fixture birth event is not a BirthRequest"),
    };
    let child_id = unique_applied_child(
        parents,
        birth_tick,
        &context.lifecycle.records,
        &context.genealogy.edges,
    )
    .ok_or("fixture BirthRequest child is missing or ambiguous")?;
    if !world.sims.iter().any(|sim| sim.id == child_id) {
        return Err("fixture child identity does not match the owner-applied BirthRequest");
    }
    let adult_transition_tick = Tick(
        birth_tick
            .0
            .saturating_add(context.lifecycle.policy.newborn_ticks),
    );
    world.time = GameTime::new(adult_transition_tick);
    advance_lifecycle(&world, &mut context, &mut trace);
    if context
        .lifecycle
        .records
        .get(&child_id)
        .map(|record| record.stage)
        != Some(LifeStage::Adult)
    {
        return Err("runtime-born participant did not reach adulthood through lifecycle owner");
    }

    let other_id = SimId(world.sims.iter().map(|sim| sim.id.0).max().unwrap_or(0) + 1);
    let other_household = world
        .sims
        .iter()
        .find(|sim| sim.id == child_id)
        .map(|sim| sim.household)
        .ok_or("runtime-born participant is missing from world")?;
    let mut other = world
        .sims
        .iter()
        .find(|sim| sim.id == pair.0)
        .cloned()
        .ok_or("fixture seed Sim is missing")?;
    other.id = other_id;
    other.household = other_household;
    world.sims.push(other);
    context.lifecycle.records.insert(
        other_id,
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    context
        .traits
        .insert(other_id, Traits::new(100, 0, 100, 100, 0));
    context.sim_lots.insert(child_id, LotId(2));
    context.sim_lots.insert(other_id, LotId(2));

    let mut downstream_interaction_id = InteractionId(2_000);
    let mut downstream_interaction_tick = adult_transition_tick;
    for offset in 1..=12u64 {
        let tick = Tick(adult_transition_tick.0.saturating_add(offset));
        world.time = GameTime::new(tick);
        let interaction_id = InteractionId(2_000 + offset);
        apply_social_interaction(
            &world,
            &mut context,
            &mut trace,
            SocialInteractionRequest {
                interaction_id,
                actor: child_id,
                target: other_id,
                kind: SocialInteractionKind::Greet,
                context: SocialContext {
                    tick,
                    lot_id: Some(LotId(2)),
                },
            },
        )
        .map_err(|_| "runtime-born participant downstream social interaction failed")?;
        downstream_interaction_id = interaction_id;
        downstream_interaction_tick = tick;
        if relationship_disposition(&context, child_id, other_id)
            == RelationshipDisposition::Positive
        {
            break;
        }
    }
    if relationship_disposition(&context, child_id, other_id) != RelationshipDisposition::Positive {
        return Err("runtime-born participant did not reach positive downstream relationship");
    }

    context.autonomous_birth = AutonomousBirthConfig {
        max_parent_candidates: 4,
        max_pairs_per_step: 6,
        max_births_per_step: 1,
        cooldown_ticks: 100,
        max_household_members: None,
    };
    let subsequent_birth_tick = Tick(downstream_interaction_tick.0.saturating_add(1));
    world.time = GameTime::new(subsequent_birth_tick);
    advance_autonomous_policy_system(&mut world, &mut context, &mut trace);
    let subsequent_birth_event_id = context
        .population
        .pending
        .values()
        .find(|event| matches!(event.kind, PopulationEventKind::BirthRequest { .. }))
        .map(|event| event.id)
        .ok_or("later Birth policy produced no runtime-born participant BirthRequest")?;
    process_due_events(&mut world, &mut context, &mut trace)
        .map_err(|_| "runtime-born participant BirthRequest owner processing failed")?;
    let subsequent_birth = context
        .population
        .applied
        .get(&subsequent_birth_event_id)
        .ok_or("subsequent BirthRequest is not owner-applied")?;
    let (subsequent_parents, applied_tick) = match &subsequent_birth.kind {
        PopulationEventKind::BirthRequest {
            parents,
            birth_tick,
            ..
        } => (parents.as_slice(), *birth_tick),
        _ => return Err("subsequent owner-applied event is not a BirthRequest"),
    };
    if applied_tick != subsequent_birth_tick || !subsequent_parents.contains(&child_id) {
        return Err("subsequent BirthRequest does not identify runtime-born participant and tick");
    }
    let subsequent_birth_child_id = unique_applied_child(
        subsequent_parents,
        applied_tick,
        &context.lifecycle.records,
        &context.genealogy.edges,
    )
    .ok_or("subsequent BirthRequest child is missing or ambiguous")?;
    let subsequent_birth_participants = u64::from(subsequent_parents.contains(&child_id));

    Ok(DemographicPositiveCohortReport {
        fixture_id: DEMOGRAPHIC_FUNNEL_FIXTURE_ID,
        seed,
        pair,
        interaction_id,
        interaction_tick,
        family_event_id,
        family_decision_tick,
        household_join_applied,
        birth_request_event_id,
        birth_tick,
        child_id,
        adult_transition_tick,
        downstream_interaction_id,
        downstream_interaction_tick,
        subsequent_birth_event_id,
        subsequent_birth_tick,
        subsequent_birth_child_id,
        subsequent_birth_participants,
        repeated_equal: false,
    })
}

fn unique_applied_child(
    parents: &[SimId],
    birth_tick: Tick,
    lifecycle: &BTreeMap<SimId, replatform_simulation::SimLifecycle>,
    genealogy: &BTreeSet<GenealogyEdge>,
) -> Option<SimId> {
    let expected_parents = parents.iter().copied().collect::<BTreeSet<_>>();
    let mut matching = lifecycle
        .iter()
        .filter(|(child, record)| {
            if record.birth_tick != birth_tick {
                return false;
            }
            let actual_parents = genealogy
                .iter()
                .filter(|edge| edge.child == **child)
                .map(|edge| edge.parent)
                .collect::<BTreeSet<_>>();
            actual_parents == expected_parents
        })
        .map(|(child, _)| *child);
    let child = matching.next()?;
    matching.next().is_none().then_some(child)
}
