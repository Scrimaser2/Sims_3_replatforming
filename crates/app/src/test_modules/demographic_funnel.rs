use super::{
    applied_birth_request_children, finalize_profile_report, first_missing_causal_stage,
    linked_birth_parents, positive_interaction_for_pair_tick, project_family_policy_outcome,
    record_runtime_born_policy_participants, run_profile, DemographicCharacterizationManifest,
    DemographicFunnelEvidence, DemographicRelationshipSelection,
};
use crate::birth_risk::BIRTH_RISK_FIXTURE_TICK;
use crate::{
    run_autonomous_birth_risk_scenario, AutonomousFamilyFormationProvenanceOutcome,
    AutonomousFamilyFormationReport,
};
use replatform_simulation::{
    GenealogyEdge, InteractionId, PopulationEventKind, SimId, SimLifecycle, Tick,
};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn demographic_funnel_does_not_infer_cohort_link_from_independent_stage_counts() {
    let mut selection = DemographicRelationshipSelection::default();
    let mut completed_interactions = 0;
    let mut funnel = DemographicFunnelEvidence::default();

    assert_eq!(
        first_missing_causal_stage(&selection, completed_interactions, &funnel),
        "eligible_actor"
    );

    selection.actor_candidate_visits = 1;
    assert_eq!(
        first_missing_causal_stage(&selection, completed_interactions, &funnel),
        "local_pair"
    );

    selection.unique_pairs_considered = 1;
    assert_eq!(
        first_missing_causal_stage(&selection, completed_interactions, &funnel),
        "dispatch_start"
    );

    selection.interactions_started = 1;
    assert_eq!(
        first_missing_causal_stage(&selection, completed_interactions, &funnel),
        "interaction_completion"
    );

    completed_interactions = 1;
    assert_eq!(
        first_missing_causal_stage(&selection, completed_interactions, &funnel),
        "positive_transition"
    );

    funnel.positive_interaction_ids = 1;
    assert_eq!(
        first_missing_causal_stage(&selection, completed_interactions, &funnel),
        "same_checkpoint_family_decision"
    );

    funnel.positive_interactions_with_family_decision = 1;
    assert_eq!(
        first_missing_causal_stage(&selection, completed_interactions, &funnel),
        "applied_household_join"
    );

    funnel.positive_interactions_with_applied_household_join = 1;
    assert_eq!(
        first_missing_causal_stage(&selection, completed_interactions, &funnel),
        "runtime_born_policy_participation"
    );

    funnel.runtime_born_policy_participant_ids = 1;
    assert_eq!(
        first_missing_causal_stage(&selection, completed_interactions, &funnel),
        "subsequent_birth"
    );

    funnel.runtime_born_participants_with_subsequent_birth = 1;
    assert_eq!(
        first_missing_causal_stage(&selection, completed_interactions, &funnel),
        "cross_stage_cohort_link_unverified"
    );
}

#[test]
fn demographic_funnel_links_canonical_pair_regardless_of_interaction_direction() {
    let pair = (SimId(1), SimId(9));
    let interaction_id = InteractionId(44);
    let tick = Tick(12);
    let interactions = BTreeMap::from([((pair.0, pair.1, tick), interaction_id)]);

    assert_eq!(
        positive_interaction_for_pair_tick(pair, tick, &interactions),
        Some(interaction_id)
    );
    assert_eq!(
        positive_interaction_for_pair_tick((pair.1, pair.0), tick, &interactions),
        Some(interaction_id)
    );
    assert_eq!(
        positive_interaction_for_pair_tick((SimId(2), SimId(9)), tick, &interactions),
        None
    );
    assert_eq!(
        positive_interaction_for_pair_tick((pair.1, pair.0), Tick(13), &interactions),
        None
    );
}

#[test]
fn demographic_funnel_projects_each_family_policy_outcome_with_interaction_identity() {
    let pair = (SimId(1), SimId(9));
    let tick = Tick(12);
    let interaction_id = InteractionId(44);
    let event_id = replatform_simulation::PopulationEventId(71);
    let interactions = BTreeMap::from([((pair.0, pair.1, tick), interaction_id)]);

    let queued = AutonomousFamilyFormationReport {
        pair: Some(pair),
        queued_event: Some(event_id),
        ..AutonomousFamilyFormationReport::default()
    };
    let already_present = AutonomousFamilyFormationReport {
        pair: Some(pair),
        already_present: true,
        ..AutonomousFamilyFormationReport::default()
    };
    let rejected = AutonomousFamilyFormationReport {
        pair: Some(pair),
        rejected: true,
        ..AutonomousFamilyFormationReport::default()
    };

    for (report, outcome, expected_event) in [
        (
            queued,
            AutonomousFamilyFormationProvenanceOutcome::Queued,
            Some(event_id),
        ),
        (
            already_present,
            AutonomousFamilyFormationProvenanceOutcome::AlreadyPresent,
            None,
        ),
        (
            rejected,
            AutonomousFamilyFormationProvenanceOutcome::Rejected,
            None,
        ),
    ] {
        let projection =
            project_family_policy_outcome(&report, tick, Some(tick), &interactions).unwrap();
        assert_eq!(projection.pair, pair);
        assert_eq!(projection.interaction_id, Some(interaction_id));
        assert_eq!(projection.population_event_id, expected_event);
        assert_eq!(projection.outcome, outcome);
    }
}

#[test]
fn demographic_funnel_links_only_a_positive_transition_from_the_current_checkpoint() {
    let pair = (SimId(1), SimId(9));
    let transition_tick = Tick(12);
    let next_checkpoint_tick = Tick(13);
    let interaction_id = InteractionId(44);
    let interactions = BTreeMap::from([((pair.0, pair.1, transition_tick), interaction_id)]);
    let family = AutonomousFamilyFormationReport {
        pair: Some(pair),
        queued_event: Some(replatform_simulation::PopulationEventId(71)),
        ..AutonomousFamilyFormationReport::default()
    };

    let same_checkpoint = project_family_policy_outcome(
        &family,
        transition_tick,
        Some(transition_tick),
        &interactions,
    )
    .unwrap();
    assert_eq!(same_checkpoint.interaction_id, Some(interaction_id));

    let carried_forward = project_family_policy_outcome(
        &family,
        next_checkpoint_tick,
        Some(transition_tick),
        &interactions,
    )
    .unwrap();
    assert_eq!(carried_forward.interaction_id, None);

    let positive_preserving_interaction = project_family_policy_outcome(
        &family,
        next_checkpoint_tick,
        Some(next_checkpoint_tick),
        &interactions,
    )
    .unwrap();
    assert_eq!(positive_preserving_interaction.interaction_id, None);
}

#[test]
fn demographic_funnel_links_owner_applied_birth_request_to_unique_child_and_event_time() {
    let (_, context, report) = run_autonomous_birth_risk_scenario(42).unwrap();
    let child_id = report.child_id.unwrap();
    let request = context
        .population
        .applied
        .values()
        .find(|event| matches!(&event.kind, PopulationEventKind::BirthRequest { .. }))
        .unwrap();
    let PopulationEventKind::BirthRequest {
        parents,
        birth_tick,
        ..
    } = &request.kind
    else {
        unreachable!()
    };
    assert_eq!(
        applied_birth_request_children(
            parents,
            *birth_tick,
            &context.lifecycle.records,
            &context.genealogy.edges,
        ),
        vec![child_id]
    );
    assert_eq!(*birth_tick, BIRTH_RISK_FIXTURE_TICK);
    let participant_ticks = BTreeMap::from([(parents[0], Tick(9)), (parents[1], Tick(9))]);
    assert_eq!(
        linked_birth_parents(request, &participant_ticks),
        parents.iter().copied().collect()
    );
    let same_tick_participants = BTreeMap::from([(*parents.first().unwrap(), *birth_tick)]);
    assert!(linked_birth_parents(request, &same_tick_participants).is_empty());
}

#[test]
fn demographic_funnel_aggregates_birth_request_child_without_counting_a_birth_event() {
    let (world, mut context, fixture_report) = run_autonomous_birth_risk_scenario(42).unwrap();
    let child_id = fixture_report.child_id.unwrap();
    let request = context
        .population
        .applied
        .values()
        .find(|event| matches!(&event.kind, PopulationEventKind::BirthRequest { .. }))
        .unwrap();
    let PopulationEventKind::BirthRequest {
        parents,
        birth_tick,
        ..
    } = &request.kind
    else {
        unreachable!()
    };
    let parents = parents.clone();
    let birth_tick = *birth_tick;
    let duplicate = request.clone();

    let mut report = run_profile(
        &DemographicCharacterizationManifest {
            seeds: vec![42],
            horizons_years: vec![1],
            checkpoints: 1,
            ..Default::default()
        },
        42,
        1,
        false,
        8,
    )
    .unwrap()
    .report;
    report.relationship_interactions = 1;
    report.funnel.positive_interaction_ids = 1;
    report.funnel.positive_interactions_with_family_decision = 1;
    report
        .funnel
        .positive_interactions_with_applied_household_join = 1;
    let relationship_selection = DemographicRelationshipSelection {
        actor_candidate_visits: 1,
        unique_pairs_considered: 1,
        interactions_started: 1,
        ..DemographicRelationshipSelection::default()
    };
    let runtime_born_adults = parents.iter().copied().collect::<BTreeSet<_>>();
    let mut participant_ticks = BTreeMap::new();
    record_runtime_born_policy_participants(
        (parents[0], parents[1]),
        &runtime_born_adults,
        Tick(9),
        &mut participant_ticks,
    );
    context.genealogy.edges.insert(GenealogyEdge {
        parent: SimId(99),
        child: parents[0],
    });

    finalize_profile_report(
        &mut report,
        &context,
        &participant_ticks,
        &relationship_selection,
    );
    assert_eq!(
        report.first_missing_causal_stage,
        "cross_stage_cohort_link_unverified"
    );
    context.population.applied.insert(
        replatform_simulation::PopulationEventId(u64::MAX - 1),
        duplicate,
    );
    finalize_profile_report(
        &mut report,
        &context,
        &participant_ticks,
        &relationship_selection,
    );

    assert!(world.sims.iter().any(|sim| sim.id == child_id));
    assert_eq!(birth_tick, BIRTH_RISK_FIXTURE_TICK);
    assert_eq!(report.births, 0);
    assert_eq!(report.birth_status, "Deferred");
    assert_eq!(report.runtime_born_sims, 1);
    assert_eq!(report.runtime_g2_births, 1);
    assert_eq!(report.generational_status, "Verified");
    assert_eq!(report.runtime_born_policy_participants, 2);
    assert_eq!(
        report
            .funnel
            .runtime_born_participants_with_subsequent_birth,
        2
    );
    assert_eq!(
        report
            .funnel
            .subsequent_births_from_runtime_born_participants,
        1
    );
    assert_eq!(
        report
            .funnel
            .runtime_born_participants_with_subsequent_g2_birth,
        1
    );
    assert_eq!(
        report
            .funnel
            .subsequent_g2_births_from_runtime_born_participants,
        1
    );
}

#[test]
fn demographic_funnel_does_not_guess_ambiguous_birth_request_children() {
    let parents = [SimId(1), SimId(2)];
    let tick = Tick(20);
    let records = BTreeMap::from([
        (
            SimId(3),
            SimLifecycle {
                birth_tick: tick,
                stage: replatform_simulation::LifeStage::Newborn,
                death_tick: None,
                death_cause: None,
            },
        ),
        (
            SimId(4),
            SimLifecycle {
                birth_tick: tick,
                stage: replatform_simulation::LifeStage::Newborn,
                death_tick: None,
                death_cause: None,
            },
        ),
    ]);
    let edges = parents
        .iter()
        .flat_map(|parent| {
            [SimId(3), SimId(4)].map(|child| GenealogyEdge {
                parent: *parent,
                child,
            })
        })
        .collect::<BTreeSet<_>>();

    assert!(applied_birth_request_children(&parents, tick, &records, &edges).is_empty());
}

#[test]
fn demographic_funnel_rejects_birth_request_match_with_extra_genealogy_parent() {
    let parents = [SimId(1), SimId(2)];
    let tick = Tick(20);
    let records = BTreeMap::from([(
        SimId(3),
        SimLifecycle {
            birth_tick: tick,
            stage: replatform_simulation::LifeStage::Newborn,
            death_tick: None,
            death_cause: None,
        },
    )]);
    let edges = [SimId(1), SimId(2), SimId(8)]
        .into_iter()
        .map(|parent| GenealogyEdge {
            parent,
            child: SimId(3),
        })
        .collect();

    assert!(applied_birth_request_children(&parents, tick, &records, &edges).is_empty());
}
