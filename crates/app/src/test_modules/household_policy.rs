use super::*;
use crate::household_policy::{
    build_autonomous_family_formation_request_with_outcome,
    build_autonomous_household_split_request_with_outcome, AutonomousHouseholdScanOutcome,
};
use replatform_persistence::{decode, encode, restore, snapshot};
use replatform_simulation::{
    demo_world, enqueue_event, process_due_events, relationship_disposition, GameTime, HouseholdId,
    PopulationEvent, PopulationEventId, PopulationEventKind, PopulationFailureCode,
    RelationshipDisposition, RelationshipKey, RelationshipState, Sim, SimId, SimulationContext,
    SimulationSeed, SimulationTrace, Tick, Traits, WorldState,
};
use std::collections::BTreeSet;

fn fixture() -> (WorldState, SimulationContext) {
    let mut world = demo_world();
    let template = world.sims[0].clone();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        ..template
    });
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.population.policy.max_households = Some(2);
    context.population.policy.known_lots = Some(BTreeSet::from([
        replatform_simulation::LotId(2),
        replatform_simulation::LotId(3),
    ]));
    context.population.policy.topology_epoch = Some(7);
    context
        .autonomous_policy
        .enabled_stages
        .insert(replatform_simulation::AutonomousPolicyStage::Household);
    context.autonomous_policy.max_candidates_per_stage = 8;
    context
        .household_homes
        .insert(HouseholdId(1), replatform_simulation::LotId(2));
    context.relationships.insert(
        RelationshipKey::new(SimId(1), SimId(2)).unwrap(),
        RelationshipState {
            affinity: replatform_simulation::SOCIAL_POSITIVE_THRESHOLD,
            interaction_count: 1,
            last_interaction: Some(Tick(0)),
            ..RelationshipState::default()
        },
    );
    (world, context)
}

fn family_fixture() -> (WorldState, SimulationContext) {
    let mut world = demo_world();
    world
        .households
        .push(replatform_simulation::Household { id: HouseholdId(2) });
    let template = world.sims[0].clone();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(2),
        needs: replatform_simulation::Needs {
            social: replatform_simulation::Motive::new(0.2, 0.0, GameTime::new(Tick(0))),
            ..template.needs
        },
        ..template
    });
    let mut context = SimulationContext::new(SimulationSeed(42));
    context
        .household_homes
        .insert(HouseholdId(1), replatform_simulation::LotId(1));
    context
        .household_homes
        .insert(HouseholdId(2), replatform_simulation::LotId(2));
    context
        .sim_lots
        .insert(SimId(1), replatform_simulation::LotId(2));
    context
        .sim_lots
        .insert(SimId(2), replatform_simulation::LotId(2));
    context
        .traits
        .insert(SimId(1), Traits::new(0, 0, 100, 0, 0));
    context
        .traits
        .insert(SimId(2), Traits::new(0, 0, 100, 0, 0));
    context
        .autonomous_policy
        .enabled_stages
        .insert(replatform_simulation::AutonomousPolicyStage::Household);
    context.autonomous_policy.max_candidates_per_stage = 8;
    context.relationships.insert(
        RelationshipKey::new(SimId(1), SimId(2)).unwrap(),
        RelationshipState {
            affinity: replatform_simulation::SOCIAL_POSITIVE_THRESHOLD,
            interaction_count: 2,
            last_interaction: Some(Tick(0)),
            ..RelationshipState::default()
        },
    );
    (world, context)
}

#[test]
fn household_policy_selects_deterministic_positive_pair_and_free_home() {
    let (world, context) = fixture();
    let first = build_autonomous_household_split_request(&world, &context);
    let second = build_autonomous_household_split_request(&world, &context);

    assert_eq!(first, second);
    let (candidate, request) = first.unwrap();
    assert_eq!(candidate.pair, (SimId(1), SimId(2)));
    assert_eq!(candidate.selected_member, SimId(2));
    assert_eq!(candidate.source_household, HouseholdId(1));
    assert_eq!(candidate.destination_household, HouseholdId(2));
    assert_eq!(candidate.destination_home, replatform_simulation::LotId(3));
    assert_eq!(candidate.topology_epoch, 7);
    assert_eq!(
        relationship_disposition(&context, SimId(1), SimId(2)),
        RelationshipDisposition::Positive
    );
    assert_eq!(request.due_tick, Tick(0));
    assert!(matches!(
        request.kind,
        PopulationEventKind::CohabitationSplit {
            source_household: HouseholdId(1),
            member_ids,
            destination_household: HouseholdId(2),
            destination_home: replatform_simulation::LotId(3),
            topology_epoch: 7,
            relationship_pair,
            relationship_tick: Tick(0),
        } if member_ids == vec![SimId(2)]
            && relationship_pair == RelationshipKey::new(SimId(1), SimId(2)).unwrap()
    ));
}

#[test]
fn household_policy_queues_and_population_commits_atomically() {
    let (mut world, mut context) = fixture();
    let economy_before = context.economy.clone();
    let mut trace = SimulationTrace::default();

    let report = advance_autonomous_household_policy(&world, &mut context, &mut trace);
    assert_eq!(report.queued_event.map(|id| id.0), Some(0));
    assert_eq!(context.population.pending.len(), 1);

    let process = process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(process.applied, 1);
    assert_eq!(
        replatform_simulation::household_members(&world, HouseholdId(2)),
        vec![SimId(2)]
    );
    assert_eq!(
        context.household_homes.get(&HouseholdId(2)),
        Some(&replatform_simulation::LotId(3))
    );
    assert_eq!(context.economy, economy_before);
    assert!(context.population.failed.is_empty());
}

#[test]
fn household_split_rejects_stale_relationship_without_partial_mutation() {
    let (mut world, mut context) = fixture();
    let mut trace = SimulationTrace::default();
    let report = advance_autonomous_household_policy(&world, &mut context, &mut trace);
    assert!(report.queued_event.is_some());

    let key = RelationshipKey::new(SimId(1), SimId(2)).unwrap();
    context.relationships.get_mut(&key).unwrap().affinity = -100;
    let world_before = world.clone();
    let relationship_before = context.relationships.clone();
    let economy_before = context.economy.clone();

    let process = process_due_events(&mut world, &mut context, &mut trace).unwrap();

    assert_eq!(process.applied, 0);
    assert_eq!(process.failed, 1);
    assert_eq!(
        context.population.failed[&PopulationEventId(0)].code,
        PopulationFailureCode::Ineligible
    );
    assert_eq!(world, world_before);
    assert_eq!(context.relationships, relationship_before);
    assert_eq!(context.economy, economy_before);
    assert!(!context.household_homes.contains_key(&HouseholdId(2)));
}

#[test]
fn cohabitation_split_rejects_extra_member_without_partial_mutation() {
    let (mut world, mut context) = fixture();
    world.sims.push(Sim {
        id: SimId(3),
        household: HouseholdId(1),
        ..world.sims[0].clone()
    });
    context.population.policy.max_households = Some(3);
    let event = PopulationEvent {
        id: PopulationEventId(0),
        due_tick: Tick(0),
        kind: PopulationEventKind::CohabitationSplit {
            source_household: HouseholdId(1),
            member_ids: vec![SimId(2), SimId(3)],
            destination_household: HouseholdId(2),
            destination_home: replatform_simulation::LotId(3),
            topology_epoch: 7,
            relationship_pair: RelationshipKey::new(SimId(1), SimId(2)).unwrap(),
            relationship_tick: Tick(0),
        },
    };
    enqueue_event(&mut context.population, event).unwrap();
    let world_before = world.clone();
    let household_homes_before = context.household_homes.clone();
    let economy_before = context.economy.clone();
    let relationship_before = context.relationships.clone();
    let mut trace = SimulationTrace::default();

    let process = process_due_events(&mut world, &mut context, &mut trace).unwrap();

    assert_eq!(process.applied, 0);
    assert_eq!(process.failed, 1);
    assert_eq!(
        context.population.failed[&PopulationEventId(0)].code,
        PopulationFailureCode::Ineligible
    );
    assert_eq!(world, world_before);
    assert_eq!(context.household_homes, household_homes_before);
    assert_eq!(context.economy, economy_before);
    assert_eq!(context.relationships, relationship_before);
    assert!(!world
        .households
        .iter()
        .any(|household| household.id == HouseholdId(2)));
}

#[test]
fn household_policy_deduplicates_pending_request_and_rejects_non_positive_pair() {
    let (world, mut context) = fixture();
    let mut trace = SimulationTrace::default();
    let first = advance_autonomous_household_policy(&world, &mut context, &mut trace);
    let second = advance_autonomous_household_policy(&world, &mut context, &mut trace);
    assert!(first.queued_event.is_some());
    assert!(second.already_present);
    assert_eq!(context.population.pending.len(), 1);

    context.relationships.clear();
    let before = context.snapshot();
    let report = advance_autonomous_household_policy(&world, &mut context, &mut trace);
    assert_eq!(report, AutonomousHouseholdPolicyReport::default());
    assert_eq!(context.snapshot(), before);
}

#[test]
fn household_policy_rejects_missing_free_home_without_mutation() {
    let (world, mut context) = fixture();
    context.population.policy.known_lots = Some(BTreeSet::from([replatform_simulation::LotId(2)]));
    let before = context.snapshot();
    let mut trace = SimulationTrace::default();

    assert_eq!(
        advance_autonomous_household_policy(&world, &mut context, &mut trace),
        AutonomousHouseholdPolicyReport::default()
    );
    assert_eq!(context.snapshot(), before);
}

#[test]
fn household_split_rejects_stale_newborn_stage_without_mutation() {
    let (mut world, mut context) = fixture();
    context.lifecycle.policy = replatform_simulation::LifeStagePolicy {
        newborn_ticks: 0,
        elder_ticks: 100,
    };
    context.lifecycle.records.insert(
        SimId(2),
        replatform_simulation::SimLifecycle {
            birth_tick: Tick(0),
            stage: replatform_simulation::LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    let mut trace = SimulationTrace::default();
    let report = advance_autonomous_household_policy(&world, &mut context, &mut trace);
    assert!(report.queued_event.is_some());

    context.lifecycle.policy.newborn_ticks = 10;
    world.time = replatform_simulation::GameTime::new(Tick(1));
    let world_before = world.clone();
    let context_before = context.snapshot();
    let process = process_due_events(&mut world, &mut context, &mut trace).unwrap();

    assert_eq!(process.applied, 0);
    assert_eq!(process.failed, 1);
    assert_eq!(
        context.population.failed[&PopulationEventId(0)].code,
        PopulationFailureCode::Ineligible
    );
    assert_eq!(world, world_before);
    assert_ne!(context.snapshot(), context_before);
    assert!(context.population.pending.is_empty());
}

#[test]
fn household_policy_save_load_continuation_matches_continuous_commit() {
    let (world, mut context) = fixture();
    let mut trace = SimulationTrace::default();
    let report = advance_autonomous_household_policy(&world, &mut context, &mut trace);
    assert!(report.queued_event.is_some());

    let restored =
        restore(decode(&encode(snapshot(&world, &context, None, None)).unwrap()).unwrap()).unwrap();
    let mut continuous_world = world;
    let mut continuous_context = context;
    let mut continuous_trace = SimulationTrace::default();
    let mut restored_world = restored.world;
    let mut restored_context = restored.context;
    let mut restored_trace = SimulationTrace::default();

    process_due_events(
        &mut continuous_world,
        &mut continuous_context,
        &mut continuous_trace,
    )
    .unwrap();
    process_due_events(
        &mut restored_world,
        &mut restored_context,
        &mut restored_trace,
    )
    .unwrap();

    assert_eq!(continuous_world, restored_world);
    assert_eq!(continuous_context.snapshot(), restored_context.snapshot());
}

#[test]
fn household_risk_opt_in_fixture_executes_the_runtime_path() {
    let (world, context, report) = run_autonomous_household_scenario(42).unwrap();

    assert!(report.relationship_interaction.is_some());
    assert_eq!(
        relationship_disposition(&context, SimId(1), SimId(2)),
        RelationshipDisposition::Positive
    );
    assert_eq!(report.queued_event.map(|id| id.0), Some(0));
    assert_eq!(world.households.len(), 2);
    assert_eq!(
        replatform_simulation::household_members(&world, HouseholdId(2)),
        vec![SimId(2)]
    );
    assert_eq!(
        context.household_homes.get(&HouseholdId(2)),
        Some(&replatform_simulation::LotId(3))
    );
    assert!(context.population.failed.is_empty());
}

#[test]
fn split_commit_rejects_duplicate_destination_home_without_partial_mutation() {
    let (mut world, mut context) = fixture();
    world.sims.push(Sim {
        id: SimId(3),
        household: HouseholdId(1),
        ..world.sims[0].clone()
    });
    context.population.policy.max_households = Some(3);
    context.population.next_event_id = 2;
    let first = PopulationEvent {
        id: PopulationEventId(1),
        due_tick: Tick(0),
        kind: PopulationEventKind::SplitHousehold {
            source_household: HouseholdId(1),
            member_ids: vec![SimId(2)],
            destination_household: HouseholdId(2),
            destination_home: replatform_simulation::LotId(3),
            topology_epoch: Some(7),
        },
    };
    let second = PopulationEvent {
        id: PopulationEventId(2),
        kind: PopulationEventKind::SplitHousehold {
            source_household: HouseholdId(1),
            member_ids: vec![SimId(3)],
            destination_household: HouseholdId(3),
            destination_home: replatform_simulation::LotId(3),
            topology_epoch: Some(7),
        },
        ..first.clone()
    };
    enqueue_event(&mut context.population, first).unwrap();
    enqueue_event(&mut context.population, second).unwrap();
    let before = world.clone();
    let mut trace = SimulationTrace::default();

    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(report.applied, 1);
    assert_eq!(report.failed, 1);
    assert_eq!(
        context.population.failed[&PopulationEventId(2)].code,
        PopulationFailureCode::OccupiedHomeLot
    );
    assert_eq!(
        replatform_simulation::household_members(&world, HouseholdId(2)),
        vec![SimId(2)]
    );
    assert!(!world
        .households
        .iter()
        .any(|household| household.id == HouseholdId(3)));
    assert_eq!(context.household_homes.get(&HouseholdId(3)), None);
    assert_ne!(world, before);
}

#[test]
fn family_formation_uses_runtime_relationships_and_existing_destination_household() {
    let (world, context, report) = run_autonomous_family_formation_scenario(42).unwrap();

    assert!(report.relationship_steps >= 2);
    assert!(report.relationship_interactions >= 2);
    assert_eq!(report.family_decisions, 1);
    assert_eq!(report.transition_attempts, 1);
    assert!(report.applied);
    assert_eq!(report.pair, Some((SimId(1), SimId(2))));
    assert_eq!(world.households.len(), 2);
    assert_eq!(
        replatform_simulation::household_members(&world, HouseholdId(1)),
        vec![SimId(1), SimId(2)]
    );
    assert_eq!(
        replatform_simulation::household_members(&world, HouseholdId(2)),
        Vec::<SimId>::new()
    );
    assert!(context.population.failed.is_empty());
    assert_eq!(report.typed_bottleneck, None);
    let relationship_evidence_count = report.relationship_interactions;
    let mut expected_stages = vec![
        AutonomousFamilyFormationProvenanceStage::RelationshipEvidence;
        relationship_evidence_count
    ];
    expected_stages.extend([
        AutonomousFamilyFormationProvenanceStage::FamilyDecision,
        AutonomousFamilyFormationProvenanceStage::TransitionAttempt,
        AutonomousFamilyFormationProvenanceStage::OwnerOutcome,
    ]);
    assert_eq!(
        report
            .provenance
            .iter()
            .map(|event| event.typed_stage)
            .collect::<Vec<_>>(),
        expected_stages
    );
    assert!(report
        .provenance
        .iter()
        .take(relationship_evidence_count)
        .all(|event| event.interaction_id.is_some() && event.population_event_id.is_none()));
    let mut expected_typed_outcomes =
        vec![AutonomousFamilyFormationProvenanceOutcome::Completed; relationship_evidence_count];
    expected_typed_outcomes.extend([
        AutonomousFamilyFormationProvenanceOutcome::Qualified,
        AutonomousFamilyFormationProvenanceOutcome::Queued,
        AutonomousFamilyFormationProvenanceOutcome::OwnerApplied,
    ]);
    assert_eq!(
        report
            .provenance
            .iter()
            .map(|event| event.typed_outcome)
            .collect::<Vec<_>>(),
        expected_typed_outcomes
    );
    assert_eq!(
        report.provenance[relationship_evidence_count + 1].population_event_id,
        Some(PopulationEventId(0))
    );
    assert_eq!(
        report.provenance[relationship_evidence_count + 2].population_event_id,
        Some(PopulationEventId(0))
    );
    let mut expected_outcomes = vec!["completed"; relationship_evidence_count];
    expected_outcomes.extend(["qualified", "queued", "owner_applied"]);
    assert_eq!(
        report
            .provenance
            .iter()
            .map(|event| event.outcome)
            .collect::<Vec<_>>(),
        expected_outcomes
    );
}

#[test]
fn family_formation_reports_typed_bottleneck_without_mutation() {
    let (world, mut context) = fixture();
    context.relationships.clear();
    let before = context.snapshot();
    let mut trace = SimulationTrace::default();

    let report = advance_autonomous_family_formation_policy(&world, &mut context, &mut trace);

    assert_eq!(report.bottleneck, Some("NoQualifiedCrossHouseholdPair"));
    assert_eq!(
        report.typed_bottleneck,
        Some(AutonomousFamilyFormationBottleneck::NoQualifiedCrossHouseholdPair)
    );
    assert_eq!(report.family_decisions, 0);
    assert_eq!(report.transition_attempts, 0);
    assert_eq!(context.snapshot(), before);
}

#[test]
fn family_formation_runtime_scenario_is_equal_seed_deterministic() {
    let (world_a, context_a, report_a) = run_autonomous_family_formation_scenario(42).unwrap();
    let (world_b, context_b, report_b) = run_autonomous_family_formation_scenario(42).unwrap();

    assert_eq!(world_a, world_b);
    assert_eq!(context_a.snapshot(), context_b.snapshot());
    assert_eq!(report_a, report_b);
}

#[test]
fn family_formation_rejects_stale_relationship_without_mutation() {
    let (world, mut context) = family_fixture();
    let mut trace = SimulationTrace::default();
    let request = build_autonomous_family_formation_request(&world, &context).unwrap();
    let report = advance_autonomous_family_formation_policy(&world, &mut context, &mut trace);
    assert!(report.queued_event.is_some());
    context
        .relationships
        .get_mut(&RelationshipKey::new(SimId(1), SimId(2)).unwrap())
        .unwrap()
        .affinity = -100;
    let world_before = world.clone();
    let population_before = context.population.clone();
    let mut world = world;
    process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(context.population.failed.len(), 1);
    assert_eq!(world, world_before);
    assert_ne!(context.population, population_before);
    assert!(matches!(
        request.kind,
        PopulationEventKind::HouseholdJoin { .. }
    ));
}

#[test]
fn family_formation_rejects_stale_membership_without_mutation() {
    let (mut world, mut context) = family_fixture();
    let mut trace = SimulationTrace::default();
    let report = advance_autonomous_family_formation_policy(&world, &mut context, &mut trace);
    assert!(report.queued_event.is_some());
    world.sims[1].household = HouseholdId(1);
    let world_before = world.clone();
    process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(
        context.population.failed[&PopulationEventId(0)].code,
        PopulationFailureCode::InvalidMembership
    );
    assert_eq!(world, world_before);
}

#[test]
fn family_formation_duplicate_delivery_is_idempotent() {
    let (world, mut context) = family_fixture();
    let mut trace = SimulationTrace::default();
    let first = advance_autonomous_family_formation_policy(&world, &mut context, &mut trace);
    let second = advance_autonomous_family_formation_policy(&world, &mut context, &mut trace);
    assert_eq!(first.queued_event.map(|id| id.0), Some(0));
    assert!(second.already_present);
    assert_eq!(context.population.pending.len(), 1);
}

fn set_positive_relationship(
    context: &mut SimulationContext,
    first: SimId,
    second: SimId,
    last_interaction: Option<Tick>,
) {
    context.relationships.insert(
        RelationshipKey::new(first, second).unwrap(),
        RelationshipState {
            affinity: replatform_simulation::SOCIAL_POSITIVE_THRESHOLD,
            interaction_count: 1,
            last_interaction,
            ..RelationshipState::default()
        },
    );
}

#[test]
fn family_formation_scan_continues_past_missing_last_interaction() {
    // M-APP-03: the (1, 2) pair is positive but has no tick; the scan must
    // continue to (1, 3) instead of aborting with None.
    let (mut world, mut context) = family_fixture();
    world.sims.push(Sim {
        id: SimId(3),
        household: HouseholdId(2),
        ..world.sims[0].clone()
    });
    set_positive_relationship(&mut context, SimId(1), SimId(2), None);
    set_positive_relationship(&mut context, SimId(1), SimId(3), Some(Tick(5)));

    let (request, outcome) =
        build_autonomous_family_formation_request_with_outcome(&world, &context);

    assert_eq!(outcome, AutonomousHouseholdScanOutcome::NoPair);
    let request = request.expect("later pair must still be found");
    assert!(matches!(
        request.kind,
        PopulationEventKind::HouseholdJoin {
            member_id: SimId(3),
            relationship_pair,
            relationship_tick: Tick(5),
            ..
        } if relationship_pair == RelationshipKey::new(SimId(1), SimId(3)).unwrap()
    ));

    // Negative control: with only the tick-less pair present the completed
    // scan reports NoPair, distinct from budget exhaustion below.
    let (mut world, mut context) = family_fixture();
    set_positive_relationship(&mut context, SimId(1), SimId(2), None);
    let (request, outcome) =
        build_autonomous_family_formation_request_with_outcome(&world, &context);
    assert!(request.is_none());
    assert_eq!(outcome, AutonomousHouseholdScanOutcome::NoPair);
    let _ = &mut world;
}

#[test]
fn household_split_scan_continues_past_missing_last_interaction() {
    let (mut world, mut context) = fixture();
    world.sims.push(Sim {
        id: SimId(3),
        household: HouseholdId(1),
        ..world.sims[0].clone()
    });
    set_positive_relationship(&mut context, SimId(1), SimId(2), None);
    set_positive_relationship(&mut context, SimId(1), SimId(3), Some(Tick(3)));

    let (built, outcome) = build_autonomous_household_split_request_with_outcome(&world, &context);

    assert_eq!(outcome, AutonomousHouseholdScanOutcome::NoPair);
    let (candidate, _) = built.expect("later pair must still be found");
    assert_eq!(candidate.pair, (SimId(1), SimId(3)));
    assert_eq!(candidate.selected_member, SimId(3));
}

#[test]
fn household_pair_budget_exhaustion_is_distinct_from_no_pair() {
    // 13 cross-household Sims make 78 pairs; the only qualifying pair is
    // last, beyond HOUSEHOLD_POLICY_MAX_PAIRS.
    let (mut world, mut context) = family_fixture();
    context.relationships.clear();
    for id in 3..=13u64 {
        world.sims.push(Sim {
            id: SimId(id),
            household: HouseholdId(2),
            ..world.sims[0].clone()
        });
    }
    context.autonomous_policy.max_candidates_per_stage = 16;
    set_positive_relationship(&mut context, SimId(12), SimId(13), Some(Tick(1)));

    let (request, outcome) =
        build_autonomous_family_formation_request_with_outcome(&world, &context);
    assert!(request.is_none());
    assert_eq!(outcome, AutonomousHouseholdScanOutcome::PairBudgetExhausted);

    let before = context.snapshot();
    let mut trace = SimulationTrace::default();
    let report = advance_autonomous_family_formation_policy(&world, &mut context, &mut trace);
    assert_eq!(
        report.typed_bottleneck,
        Some(AutonomousFamilyFormationBottleneck::RelationshipQualificationBudget)
    );
    assert_eq!(report.bottleneck, Some("RelationshipQualificationBudget"));
    assert_eq!(context.snapshot(), before);

    // The split scan reports the same distinction through its report field.
    let (mut world, mut context) = fixture();
    context.relationships.clear();
    for id in 3..=13u64 {
        world.sims.push(Sim {
            id: SimId(id),
            household: HouseholdId(1),
            ..world.sims[0].clone()
        });
    }
    context.autonomous_policy.max_candidates_per_stage = 16;
    set_positive_relationship(&mut context, SimId(12), SimId(13), Some(Tick(1)));
    let before = context.snapshot();
    let report = advance_autonomous_household_policy(&world, &mut context, &mut trace);
    assert!(report.candidate.is_none());
    assert_eq!(
        report.scan_outcome,
        AutonomousHouseholdScanOutcome::PairBudgetExhausted
    );
    assert_eq!(context.snapshot(), before);
}
