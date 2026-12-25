use crate::{
    advance_autonomous_relationship_policy, AutonomousRelationshipConfig, InteractionCoordinator,
};
use replatform_navigation::ReservationTable;
use replatform_simulation::{
    advance_autonomous_policy_system_with_requests, apply_social_interaction, demo_world,
    has_canonical_sim_order, process_due_events, relationship_disposition, AutonomousPolicyRequest,
    AutonomousPolicyRequestOutcome, AutonomousPolicyStage, GameTime, HouseholdId, InteractionId,
    LotId, Motive, Needs, PopulationEventKind, RelationshipDisposition, RelationshipKey, Sim,
    SimId, SimulationContext, SimulationSeed, SimulationTrace, SocialContext,
    SocialInteractionKind, SocialInteractionRequest, Tick, Traits, WorldState,
};
use std::collections::BTreeSet;

pub const HOUSEHOLD_POLICY_MAX_PAIRS: usize = 64;

pub const FAMILY_FORMATION_MAX_RELATIONSHIP_STEPS: usize = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutonomousFamilyFormationProvenanceStage {
    RelationshipEvidence,
    FamilyDecision,
    TransitionAttempt,
    OwnerOutcome,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutonomousFamilyFormationProvenanceOutcome {
    Completed,
    Qualified,
    Queued,
    AlreadyPresent,
    Rejected,
    OwnerApplied,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutonomousFamilyFormationBottleneck {
    NoQualifiedCrossHouseholdPair,
    RelationshipQualificationBudget,
    PolicyRequestRejected,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutonomousFamilyFormationProvenance {
    pub stage: &'static str,
    pub typed_stage: AutonomousFamilyFormationProvenanceStage,
    pub pair: (SimId, SimId),
    pub interaction_id: Option<InteractionId>,
    pub population_event_id: Option<replatform_simulation::PopulationEventId>,
    pub outcome: &'static str,
    pub typed_outcome: AutonomousFamilyFormationProvenanceOutcome,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AutonomousFamilyFormationReport {
    pub pair: Option<(SimId, SimId)>,
    pub relationship_steps: usize,
    pub relationship_interactions: usize,
    pub family_decisions: usize,
    pub transition_attempts: usize,
    pub queued_event: Option<replatform_simulation::PopulationEventId>,
    pub applied: bool,
    pub already_present: bool,
    pub rejected: bool,
    pub bottleneck: Option<&'static str>,
    pub typed_bottleneck: Option<AutonomousFamilyFormationBottleneck>,
    pub provenance: Vec<AutonomousFamilyFormationProvenance>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutonomousHouseholdSplitCandidate {
    pub pair: (SimId, SimId),
    pub selected_member: SimId,
    pub source_household: HouseholdId,
    pub destination_household: HouseholdId,
    pub destination_home: replatform_simulation::LotId,
    pub topology_epoch: u64,
}

/// Why a bounded household-policy pair scan produced no candidate
/// (M-APP-03): the scan either visited every pair (`NoPair`) or stopped at
/// `HOUSEHOLD_POLICY_MAX_PAIRS` before the remaining pairs were considered.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AutonomousHouseholdScanOutcome {
    #[default]
    NoPair,
    PairBudgetExhausted,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AutonomousHouseholdPolicyReport {
    pub candidate: Option<AutonomousHouseholdSplitCandidate>,
    pub relationship_interaction: Option<replatform_simulation::InteractionId>,
    pub queued_event: Option<replatform_simulation::PopulationEventId>,
    pub already_present: bool,
    pub rejected: bool,
    pub scan_outcome: AutonomousHouseholdScanOutcome,
}

/// Builds a runtime-qualified join into the existing destination household.
/// Relationship evidence is read-only; population remains the commit owner.
pub fn build_autonomous_family_formation_request(
    world: &WorldState,
    context: &SimulationContext,
) -> Option<AutonomousPolicyRequest> {
    build_autonomous_family_formation_request_with_outcome(world, context).0
}

/// Same scan as [`build_autonomous_family_formation_request`], additionally
/// reporting whether `HOUSEHOLD_POLICY_MAX_PAIRS` stopped the search early.
pub fn build_autonomous_family_formation_request_with_outcome(
    world: &WorldState,
    context: &SimulationContext,
) -> (
    Option<AutonomousPolicyRequest>,
    AutonomousHouseholdScanOutcome,
) {
    if !context
        .autonomous_policy
        .enabled_stages
        .contains(&AutonomousPolicyStage::Household)
        || !has_canonical_sim_order(world)
    {
        return (None, AutonomousHouseholdScanOutcome::NoPair);
    }
    let candidate_limit = context
        .autonomous_policy
        .max_candidates_per_stage
        .min(world.sims.len());
    let candidates = world
        .sims
        .iter()
        .take(candidate_limit)
        .filter(|sim| replatform_simulation::is_live_policy_eligible(world, context, sim.id))
        .collect::<Vec<_>>();
    let mut pairs_considered = 0usize;
    for (index, first) in candidates.iter().enumerate() {
        for second in candidates.iter().skip(index + 1) {
            if pairs_considered >= HOUSEHOLD_POLICY_MAX_PAIRS {
                return (None, AutonomousHouseholdScanOutcome::PairBudgetExhausted);
            }
            pairs_considered += 1;
            let Some(pair) = RelationshipKey::new(first.id, second.id) else {
                continue;
            };
            if first.household == second.household
                || relationship_disposition(context, pair.0, pair.1)
                    != RelationshipDisposition::Positive
            {
                continue;
            }
            // A pair without a last-interaction tick cannot evidence a join,
            // but it must not abort the search for later pairs (M-APP-03).
            let Some(relationship_tick) = context
                .relationships
                .get(&pair)
                .and_then(|relationship| relationship.last_interaction)
            else {
                continue;
            };
            let Some(source_household) = world
                .sims
                .iter()
                .find(|sim| sim.id == pair.1)
                .map(|sim| sim.household)
            else {
                continue;
            };
            let Some(destination_household) = world
                .sims
                .iter()
                .find(|sim| sim.id == pair.0)
                .map(|sim| sim.household)
            else {
                continue;
            };
            return (
                Some(AutonomousPolicyRequest {
                    stage: AutonomousPolicyStage::Household,
                    due_tick: world.time.tick,
                    kind: PopulationEventKind::HouseholdJoin {
                        source_household,
                        destination_household,
                        member_id: pair.1,
                        relationship_pair: pair,
                        relationship_tick,
                    },
                }),
                AutonomousHouseholdScanOutcome::NoPair,
            );
        }
    }
    (None, AutonomousHouseholdScanOutcome::NoPair)
}

/// Queues one runtime family-formation join without mutating canonical state.
pub fn advance_autonomous_family_formation_policy(
    world: &WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
) -> AutonomousFamilyFormationReport {
    let (request, scan_outcome) =
        build_autonomous_family_formation_request_with_outcome(world, context);
    let Some(request) = request else {
        let (bottleneck, typed_bottleneck) = match scan_outcome {
            AutonomousHouseholdScanOutcome::PairBudgetExhausted => (
                "RelationshipQualificationBudget",
                AutonomousFamilyFormationBottleneck::RelationshipQualificationBudget,
            ),
            AutonomousHouseholdScanOutcome::NoPair => (
                "NoQualifiedCrossHouseholdPair",
                AutonomousFamilyFormationBottleneck::NoQualifiedCrossHouseholdPair,
            ),
        };
        return AutonomousFamilyFormationReport {
            bottleneck: Some(bottleneck),
            typed_bottleneck: Some(typed_bottleneck),
            ..AutonomousFamilyFormationReport::default()
        };
    };
    let relationship_key = match &request.kind {
        PopulationEventKind::HouseholdJoin {
            relationship_pair, ..
        } => *relationship_pair,
        _ => unreachable!("family formation builder emits only HouseholdJoin"),
    };
    let pair = (relationship_key.0, relationship_key.1);
    let policy_report = advance_autonomous_policy_system_with_requests(
        world,
        context,
        trace,
        &context.autonomous_policy.clone(),
        std::slice::from_ref(&request),
    );
    let mut result = AutonomousFamilyFormationReport {
        pair: Some(pair),
        family_decisions: 1,
        provenance: vec![AutonomousFamilyFormationProvenance {
            stage: "family_decision",
            typed_stage: AutonomousFamilyFormationProvenanceStage::FamilyDecision,
            pair,
            interaction_id: None,
            population_event_id: None,
            outcome: "qualified",
            typed_outcome: AutonomousFamilyFormationProvenanceOutcome::Qualified,
        }],
        ..AutonomousFamilyFormationReport::default()
    };
    match policy_report.outcomes.first() {
        Some(AutonomousPolicyRequestOutcome::Queued(id)) => {
            result.queued_event = Some(*id);
            result.transition_attempts = 1;
            result.provenance.push(AutonomousFamilyFormationProvenance {
                stage: "transition_attempt",
                typed_stage: AutonomousFamilyFormationProvenanceStage::TransitionAttempt,
                pair,
                interaction_id: None,
                population_event_id: Some(*id),
                outcome: "queued",
                typed_outcome: AutonomousFamilyFormationProvenanceOutcome::Queued,
            });
        }
        Some(AutonomousPolicyRequestOutcome::AlreadyPresent) => {
            result.already_present = true;
            result.provenance.push(AutonomousFamilyFormationProvenance {
                stage: "transition_attempt",
                typed_stage: AutonomousFamilyFormationProvenanceStage::TransitionAttempt,
                pair,
                interaction_id: None,
                population_event_id: None,
                outcome: "already_present",
                typed_outcome: AutonomousFamilyFormationProvenanceOutcome::AlreadyPresent,
            });
        }
        Some(AutonomousPolicyRequestOutcome::Rejected(_)) | None => {
            result.rejected = true;
            result.bottleneck = Some("PolicyRequestRejected");
            result.typed_bottleneck =
                Some(AutonomousFamilyFormationBottleneck::PolicyRequestRejected);
            result.provenance.push(AutonomousFamilyFormationProvenance {
                stage: "transition_attempt",
                typed_stage: AutonomousFamilyFormationProvenanceStage::TransitionAttempt,
                pair,
                interaction_id: None,
                population_event_id: None,
                outcome: "rejected",
                typed_outcome: AutonomousFamilyFormationProvenanceOutcome::Rejected,
            });
        }
    }
    result
}

/// Runs an opt-in causal scenario: neutral relationship → runtime interactions
/// → existing-destination HouseholdJoin. The default runtime does not call it.
pub fn run_autonomous_family_formation_scenario(
    seed: u64,
) -> Result<
    (
        WorldState,
        SimulationContext,
        AutonomousFamilyFormationReport,
    ),
    &'static str,
> {
    let mut world = demo_world();
    world
        .households
        .push(replatform_simulation::Household { id: HouseholdId(2) });
    let template = world.sims.first().cloned().ok_or("missing fixture Sim")?;
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(2),
        needs: Needs {
            social: Motive::new(0.2, 0.0, GameTime::new(Tick(0))),
            ..template.needs
        },
        ..template
    });
    let mut context = SimulationContext::new(SimulationSeed(seed));
    context.household_homes.insert(HouseholdId(1), LotId(1));
    context.household_homes.insert(HouseholdId(2), LotId(2));
    context.sim_lots.insert(SimId(1), LotId(2));
    context.sim_lots.insert(SimId(2), LotId(2));
    context
        .traits
        .insert(SimId(1), Traits::new(0, 0, 100, 0, 0));
    context
        .traits
        .insert(SimId(2), Traits::new(0, 0, 100, 0, 0));
    context
        .autonomous_policy
        .enabled_stages
        .insert(AutonomousPolicyStage::Household);
    context.autonomous_policy.max_candidates_per_stage = 8;
    world.time = GameTime::new(Tick(1));
    world
        .sim_positions
        .insert(SimId(1), replatform_simulation::CellId(1));
    world
        .sim_positions
        .insert(SimId(2), replatform_simulation::CellId(1));

    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = ReservationTable::default();
    let mut report = AutonomousFamilyFormationReport::default();
    let mut relationship_provenance = Vec::new();
    for step in 0..FAMILY_FORMATION_MAX_RELATIONSHIP_STEPS {
        report.relationship_steps += 1;
        for sim in &mut world.sims {
            sim.needs.social = Motive::new(0.2, 0.0, world.time);
        }
        let relationship_report = advance_autonomous_relationship_policy(
            &mut world,
            &mut context,
            &mut coordinator,
            &mut reservations,
            &mut trace,
            &AutonomousRelationshipConfig {
                enabled: true,
                max_pairs_per_step: 1,
                negative_enabled: false,
                ..AutonomousRelationshipConfig::default()
            },
        );
        report.relationship_interactions = report
            .relationship_interactions
            .saturating_add(relationship_report.completed);
        for completion in relationship_report.completed_interactions {
            relationship_provenance.push(AutonomousFamilyFormationProvenance {
                stage: "relationship_evidence",
                typed_stage: AutonomousFamilyFormationProvenanceStage::RelationshipEvidence,
                pair: completion.pair,
                interaction_id: Some(completion.interaction_id),
                population_event_id: None,
                outcome: "completed",
                typed_outcome: AutonomousFamilyFormationProvenanceOutcome::Completed,
            });
        }
        if report.relationship_interactions >= 2
            && build_autonomous_family_formation_request(&world, &context).is_some()
        {
            break;
        }
        world.time = GameTime::new(Tick(2 + step as u64 * 3));
    }
    if report.relationship_interactions < 2 {
        report.bottleneck = Some("RelationshipQualificationBudget");
        report.typed_bottleneck =
            Some(AutonomousFamilyFormationBottleneck::RelationshipQualificationBudget);
        report.provenance = relationship_provenance;
        return Ok((world, context, report));
    }
    let mut family_report =
        advance_autonomous_family_formation_policy(&world, &mut context, &mut trace);
    family_report.relationship_steps = report.relationship_steps;
    family_report.relationship_interactions = report.relationship_interactions;
    family_report
        .provenance
        .splice(0..0, relationship_provenance);
    if let Some(event_id) = family_report.queued_event {
        process_due_events(&mut world, &mut context, &mut trace)
            .map_err(|_| "family formation population processing failed")?;
        if context.population.applied.contains_key(&event_id) {
            family_report.applied = true;
            if let Some(pair) = family_report.pair {
                family_report
                    .provenance
                    .push(AutonomousFamilyFormationProvenance {
                        stage: "owner_outcome",
                        typed_stage: AutonomousFamilyFormationProvenanceStage::OwnerOutcome,
                        pair,
                        interaction_id: None,
                        population_event_id: Some(event_id),
                        outcome: "owner_applied",
                        typed_outcome: AutonomousFamilyFormationProvenanceOutcome::OwnerApplied,
                    });
            }
        }
    }
    Ok((world, context, family_report))
}

/// Builds one bounded relationship-caused household split request.
///
/// The builder is read-only with respect to canonical world state. Population
/// owns event identity, deduplication and the eventual atomic household commit.
pub fn build_autonomous_household_split_request(
    world: &WorldState,
    context: &SimulationContext,
) -> Option<(AutonomousHouseholdSplitCandidate, AutonomousPolicyRequest)> {
    build_autonomous_household_split_request_with_outcome(world, context).0
}

/// Same scan as [`build_autonomous_household_split_request`], additionally
/// reporting whether `HOUSEHOLD_POLICY_MAX_PAIRS` stopped the search early.
pub fn build_autonomous_household_split_request_with_outcome(
    world: &WorldState,
    context: &SimulationContext,
) -> (
    Option<(AutonomousHouseholdSplitCandidate, AutonomousPolicyRequest)>,
    AutonomousHouseholdScanOutcome,
) {
    let no_pair = AutonomousHouseholdScanOutcome::NoPair;
    if !context
        .autonomous_policy
        .enabled_stages
        .contains(&AutonomousPolicyStage::Household)
        || !has_canonical_sim_order(world)
    {
        return (None, no_pair);
    }
    // Do not propose a split when the household cap is reached even if a
    // free lot exists: the population owner would reject it every tick and
    // pollute the failed ledger (TASK-128 failure storm).
    if context
        .population
        .policy
        .max_households
        .is_some_and(|limit| world.households.len() >= limit)
    {
        return (None, no_pair);
    }

    let candidate_limit = context
        .autonomous_policy
        .max_candidates_per_stage
        .min(world.sims.len());
    let candidates = world
        .sims
        .iter()
        .take(candidate_limit)
        .filter(|sim| replatform_simulation::is_live_policy_eligible(world, context, sim.id))
        .collect::<Vec<_>>();
    let mut household_sizes = std::collections::BTreeMap::new();
    for sim in &world.sims {
        *household_sizes.entry(sim.household).or_insert(0usize) += 1;
    }
    let mut pairs_considered = 0usize;
    let mut pair = None;
    let mut budget_exhausted = false;
    'outer: for (index, first) in candidates.iter().enumerate() {
        for second in candidates.iter().skip(index + 1) {
            if pairs_considered >= HOUSEHOLD_POLICY_MAX_PAIRS {
                budget_exhausted = true;
                break 'outer;
            }
            pairs_considered += 1;
            if first.household != second.household
                || relationship_disposition(context, first.id, second.id)
                    != RelationshipDisposition::Positive
            {
                continue;
            }
            if household_sizes.get(&first.household).copied().unwrap_or(0) <= 1 {
                continue;
            }
            // A positive pair without a last-interaction tick cannot evidence
            // a split, but later pairs must still be considered (M-APP-03).
            let Some(relationship_pair) = RelationshipKey::new(first.id, second.id) else {
                continue;
            };
            let Some(relationship_tick) = context
                .relationships
                .get(&relationship_pair)
                .and_then(|relationship| relationship.last_interaction)
            else {
                continue;
            };
            pair = Some((
                first.id,
                second.id,
                first.household,
                relationship_pair,
                relationship_tick,
            ));
            break 'outer;
        }
    }
    let Some((first, second, source_household, relationship_pair, relationship_tick)) = pair else {
        let outcome = if budget_exhausted {
            AutonomousHouseholdScanOutcome::PairBudgetExhausted
        } else {
            no_pair
        };
        return (None, outcome);
    };
    let selected_member = first.max(second);
    let Some(destination_household) = world
        .households
        .iter()
        .map(|household| household.id)
        .max()
        .and_then(|id| id.0.checked_add(1))
        .map(HouseholdId)
    else {
        return (None, no_pair);
    };
    let Some(topology_epoch) = context.population.policy.topology_epoch else {
        return (None, no_pair);
    };
    let Some(known_lots) = context.population.policy.known_lots.as_ref() else {
        return (None, no_pair);
    };
    let assigned_lots = context
        .household_homes
        .values()
        .copied()
        .collect::<BTreeSet<_>>();
    let Some(destination_home) = known_lots
        .iter()
        .copied()
        .find(|lot| !assigned_lots.contains(lot))
    else {
        return (None, no_pair);
    };

    let candidate = AutonomousHouseholdSplitCandidate {
        pair: (first, second),
        selected_member,
        source_household,
        destination_household,
        destination_home,
        topology_epoch,
    };
    let request = AutonomousPolicyRequest {
        stage: AutonomousPolicyStage::Household,
        due_tick: world.time.tick,
        kind: PopulationEventKind::CohabitationSplit {
            source_household,
            member_ids: vec![selected_member],
            destination_household,
            destination_home,
            topology_epoch,
            relationship_pair,
            relationship_tick,
        },
    };
    (Some((candidate, request)), no_pair)
}

/// Queues at most one relationship-caused split through the existing policy
/// request adapter. It does not commit the transition; the population phase
/// remains the sole mutation owner.
pub fn advance_autonomous_household_policy(
    world: &WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
) -> AutonomousHouseholdPolicyReport {
    let (candidate_request, scan_outcome) =
        build_autonomous_household_split_request_with_outcome(world, context);
    let Some((candidate, request)) = candidate_request else {
        return AutonomousHouseholdPolicyReport {
            scan_outcome,
            ..AutonomousHouseholdPolicyReport::default()
        };
    };
    let requests = [request];
    let report = advance_autonomous_policy_system_with_requests(
        world,
        context,
        trace,
        &context.autonomous_policy.clone(),
        &requests,
    );
    let mut result = AutonomousHouseholdPolicyReport {
        candidate: Some(candidate),
        ..AutonomousHouseholdPolicyReport::default()
    };
    match report.outcomes.first() {
        Some(AutonomousPolicyRequestOutcome::Queued(id)) => result.queued_event = Some(*id),
        Some(AutonomousPolicyRequestOutcome::AlreadyPresent) => result.already_present = true,
        Some(AutonomousPolicyRequestOutcome::Rejected(_)) => result.rejected = true,
        None => result.rejected = true,
    }
    result
}

/// Runs the explicit opt-in household fixture used by the headless boundary.
/// The default runtime does not call this scenario.
pub fn run_autonomous_household_scenario(
    seed: u64,
) -> Result<
    (
        WorldState,
        SimulationContext,
        AutonomousHouseholdPolicyReport,
    ),
    &'static str,
> {
    let mut world = demo_world();
    let template = world.sims.first().cloned().ok_or("missing fixture Sim")?;
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        needs: Needs {
            social: Motive::new(0.2, 0.0, GameTime::new(Tick(0))),
            ..template.needs
        },
        ..template
    });
    let mut context = SimulationContext::new(SimulationSeed(seed));
    context.population.policy.max_households = Some(2);
    context.population.policy.known_lots = Some([LotId(2), LotId(3)].into_iter().collect());
    context.population.policy.topology_epoch = Some(7);
    context.household_homes.insert(HouseholdId(1), LotId(2));
    context.sim_lots.insert(SimId(1), LotId(2));
    context.sim_lots.insert(SimId(2), LotId(2));
    context
        .traits
        .insert(SimId(1), Traits::new(0, 0, 100, 0, 0));
    context
        .traits
        .insert(SimId(2), Traits::new(0, 0, 100, 0, 0));
    context
        .autonomous_policy
        .enabled_stages
        .insert(AutonomousPolicyStage::Household);
    context.autonomous_policy.max_candidates_per_stage = 8;
    world.time = GameTime::new(Tick(1));
    for sim in &mut world.sims {
        sim.needs.social = Motive::new(0.2, 0.0, world.time);
    }
    world
        .sim_positions
        .insert(SimId(1), replatform_simulation::CellId(1));
    world
        .sim_positions
        .insert(SimId(2), replatform_simulation::CellId(1));
    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = ReservationTable::default();
    let relationship_report = advance_autonomous_relationship_policy(
        &mut world,
        &mut context,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRelationshipConfig {
            enabled: true,
            max_pairs_per_step: 1,
            ..AutonomousRelationshipConfig::default()
        },
    );
    if relationship_report.completed != 1 {
        return Err("household fixture social progression did not complete");
    }
    let mut relationship_interaction = relationship_report.last_completed_interaction;
    for index in 0..4u64 {
        if relationship_disposition(&context, SimId(1), SimId(2))
            == RelationshipDisposition::Positive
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
        .map_err(|_| "household fixture social progression failed")?;
        relationship_interaction = Some(interaction_id);
    }
    if relationship_disposition(&context, SimId(1), SimId(2)) != RelationshipDisposition::Positive {
        return Err("household fixture social progression did not reach positive disposition");
    }
    let mut report = advance_autonomous_household_policy(&world, &mut context, &mut trace);
    report.relationship_interaction = relationship_interaction;
    if report.queued_event.is_none() {
        return Err("household fixture did not queue a split");
    }
    process_due_events(&mut world, &mut context, &mut trace)
        .map_err(|_| "household fixture population processing failed")?;
    Ok((world, context, report))
}

/// Scheduler adapter for the household policy; the report is observability
/// only and the canonical population ledger mutation stays in the policy.
pub fn advance_autonomous_household_policy_system(
    world: &mut WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
) {
    let _ = advance_autonomous_household_policy(world, context, trace);
}
