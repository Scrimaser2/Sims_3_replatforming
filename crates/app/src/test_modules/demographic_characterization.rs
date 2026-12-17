use super::demographic_characterization::{
    bottleneck_candidates, is_positive_relationship_transition, linked_birth_parents,
    linked_household_join_interaction, normalize_compacted_runtime_queues,
    parents_with_later_policy_participation, positive_interaction_for_pair_tick,
    project_family_policy_outcome, relationship_qualification_rate_bps,
    run_demographic_characterization, run_demographic_characterization_with_diagnostics,
    semantic_context_equal, BottleneckCandidateConfig, DemographicCharacterizationManifest,
    DEMOGRAPHIC_CHARACTERIZATION_SCHEMA_VERSION,
};
use crate::AutonomousFamilyFormationProvenanceOutcome;
use replatform_simulation::{
    relationship_disposition, ActivityLevel, ActivityState, HouseholdId, InteractionId,
    PopulationDomain, PopulationEvent, PopulationEventId, PopulationEventKind,
    RelationshipDisposition, RelationshipKey, SimId, SimulationContext, SimulationContextSnapshot,
    SimulationSeed, Tick,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[test]
fn demographic_funnel_uses_same_unit_rates_and_only_linked_edges() {
    assert_eq!(relationship_qualification_rate_bps(10, 4), Some(4_000));
    assert_eq!(relationship_qualification_rate_bps(0, 0), None);

    let candidates = bottleneck_candidates(BottleneckCandidateConfig {
        interactions: 10,
        qualified: 4,
        positive_interactions_with_applied_join: 2,
    });
    assert_eq!(candidates.len(), 2);
    assert_eq!(candidates[0].stage, "interaction_to_relationship");
    assert_eq!((candidates[0].input, candidates[0].output), (10, 4));
    assert_eq!(
        candidates[1].stage,
        "positive_interaction_to_household_join"
    );
    assert_eq!((candidates[1].input, candidates[1].output), (4, 2));
    assert!(candidates.iter().all(|candidate| {
        candidate.status == "Unresolved" && candidate.classification == "measurement gap"
    }));
}

#[test]
fn demographic_funnel_requires_exact_interaction_pair_and_tick() {
    let pair = (SimId(2), SimId(9));
    let interaction_id = InteractionId(4);
    let interaction_tick = Tick(14);
    let interactions = BTreeMap::from([((pair.0, pair.1, interaction_tick), interaction_id)]);

    assert_eq!(
        positive_interaction_for_pair_tick(pair, interaction_tick, &interactions),
        Some(interaction_id)
    );
    assert_eq!(
        positive_interaction_for_pair_tick(pair, Tick(15), &interactions),
        None
    );
    assert_eq!(
        positive_interaction_for_pair_tick((pair.1, pair.0), interaction_tick, &interactions),
        Some(interaction_id)
    );
}

#[test]
fn demographic_funnel_links_only_household_join_event_identity() {
    let event_id = PopulationEventId(7);
    let interaction_id = InteractionId(4);
    let links = BTreeMap::from([(event_id, interaction_id)]);
    let join = PopulationEvent {
        id: event_id,
        due_tick: Tick(20),
        kind: PopulationEventKind::HouseholdJoin {
            source_household: HouseholdId(1),
            destination_household: HouseholdId(2),
            member_id: SimId(9),
            relationship_pair: RelationshipKey::new(SimId(2), SimId(9)).unwrap(),
            relationship_tick: Tick(14),
        },
    };
    let other_event = PopulationEvent {
        id: event_id,
        due_tick: Tick(20),
        kind: PopulationEventKind::Deferred {
            subject_id: SimId(9),
            domain: PopulationDomain::Social,
        },
    };

    assert_eq!(
        linked_household_join_interaction(&join, &links),
        Some(interaction_id)
    );
    assert_eq!(
        linked_household_join_interaction(&other_event, &links),
        None
    );
}

#[test]
fn demographic_funnel_uses_birth_event_time_for_later_parent_participation() {
    let participants = BTreeMap::from([(SimId(2), Tick(10)), (SimId(9), Tick(11))]);
    let delayed_birth_tick = Tick(8);
    let observed_at_tick = Tick(20);
    assert!(observed_at_tick > delayed_birth_tick);
    assert_eq!(
        parents_with_later_policy_participation(
            &[SimId(2), SimId(9), SimId(12)],
            Tick(12),
            &participants
        ),
        [SimId(2), SimId(9)].into_iter().collect()
    );
    assert!(parents_with_later_policy_participation(
        &[SimId(2)],
        delayed_birth_tick,
        &participants
    )
    .is_empty());
}

#[test]
fn demographic_funnel_reconciles_nonzero_household_scenario_through_later_birth() {
    let (world, context, family) = crate::run_autonomous_family_formation_scenario(42).unwrap();
    let pair = family.pair.expect("scenario selects a family pair");
    let key = RelationshipKey::new(pair.0, pair.1).unwrap();
    let relationship = context.relationships.get(&key).unwrap();
    let interaction_tick = relationship.last_interaction.unwrap();
    let interaction_id = family
        .provenance
        .iter()
        .rev()
        .find(|event| event.pair == pair && event.interaction_id.is_some())
        .and_then(|event| event.interaction_id)
        .expect("scenario records a completed interaction");

    assert!(is_positive_relationship_transition(
        RelationshipDisposition::Neutral,
        relationship_disposition(&context, pair.0, pair.1)
    ));
    assert!(!is_positive_relationship_transition(
        RelationshipDisposition::Positive,
        RelationshipDisposition::Positive
    ));

    let interactions = BTreeMap::from([((pair.0, pair.1, interaction_tick), interaction_id)]);
    let policy_outcome = project_family_policy_outcome(
        &family,
        interaction_tick,
        Some(interaction_tick),
        &interactions,
    )
    .expect("scenario records a family policy outcome");
    assert_eq!(policy_outcome.interaction_id, Some(interaction_id));
    assert_eq!(
        policy_outcome.outcome,
        AutonomousFamilyFormationProvenanceOutcome::Queued
    );

    let event_id = policy_outcome
        .population_event_id
        .expect("queued policy outcome has an owner event ID");
    let applied_join = context.population.applied.get(&event_id).unwrap();
    assert_eq!(
        linked_household_join_interaction(
            applied_join,
            &BTreeMap::from([(event_id, interaction_id)])
        ),
        Some(interaction_id)
    );

    let birth_tick = Tick(interaction_tick.0 + 1);
    let birth = PopulationEvent {
        id: PopulationEventId(event_id.0 + 1),
        due_tick: birth_tick,
        kind: PopulationEventKind::Birth {
            sim: world.sims[0].clone(),
            birth_tick,
            parents: vec![pair.0, pair.1],
        },
    };
    let participant_ticks =
        BTreeMap::from([(pair.0, interaction_tick), (pair.1, interaction_tick)]);
    assert_eq!(
        linked_birth_parents(&birth, &participant_ticks),
        [pair.0, pair.1].into_iter().collect()
    );

    let delayed_birth = PopulationEvent {
        id: PopulationEventId(event_id.0 + 2),
        due_tick: Tick(birth_tick.0 + 10),
        kind: PopulationEventKind::Birth {
            sim: world.sims[0].clone(),
            birth_tick: Tick(interaction_tick.0.saturating_sub(1)),
            parents: vec![pair.0],
        },
    };
    assert!(linked_birth_parents(&delayed_birth, &participant_ticks).is_empty());
}

#[test]
fn demographic_characterization_runs_bounded_profile_matrix() {
    let report = run_demographic_characterization(Default::default()).unwrap();

    assert_eq!(report.profiles.len(), 9);
    assert!(report.repeated_equal);
    assert!(report.continuation_equal);
    assert_eq!(report.invariant_violations, 0);
    assert!(report.profiles.iter().all(|profile| {
        profile.active_sims <= 500
            && profile.households == 100
            && profile.remote_status == "Deferred"
            && profile.relationship_qualified <= profile.relationship_interactions
            && profile.relationship_interactions <= profile.social_eligibility_candidates
            && profile.relationship_rate_bps
                == (profile.relationship_interactions > 0).then(|| {
                    profile.relationship_qualified.saturating_mul(10_000)
                        / profile.relationship_interactions
                })
            && profile.family_formation_rate_bps.is_none()
            && ((profile.relationship_edges > 0 && profile.relationship_status == "Verified")
                || (profile.relationship_edges == 0 && profile.relationship_status == "Deferred"))
            && (((profile.family_policy_requests > 0 || profile.family_formation_attempts > 0)
                && profile.family_status == "Verified")
                || (profile.family_policy_requests == 0
                    && profile.family_formation_attempts == 0
                    && profile.family_status == "Deferred"))
            && profile.family_policy_requests == profile.family_policy_outcomes.len() as u64
            && profile.family_policy_requests
                == profile.family_policy_queued
                    + profile.family_policy_already_present
                    + profile.family_policy_rejected
            && profile
                .family_policy_outcomes
                .iter()
                .all(|outcome| match outcome.outcome {
                    AutonomousFamilyFormationProvenanceOutcome::Queued => {
                        outcome.population_event_id.is_some()
                    }
                    AutonomousFamilyFormationProvenanceOutcome::AlreadyPresent
                    | AutonomousFamilyFormationProvenanceOutcome::Rejected => {
                        outcome.population_event_id.is_none()
                    }
                    _ => false,
                })
            && profile
                .funnel
                .positive_interactions_with_already_present_family_policy
                <= profile.family_policy_already_present
            && profile
                .funnel
                .positive_interactions_with_rejected_family_policy
                <= profile.family_policy_rejected
            && profile.family_formation_outcomes <= profile.family_formation_attempts
            && profile.provenance_overflow == 0
            && profile.provenance_events.iter().all(|event| {
                !event.subjects.is_empty() && !event.owner.is_empty() && !event.outcome.is_empty()
            })
            && profile.genealogy_depth.g0
                + profile.genealogy_depth.g1
                + profile.genealogy_depth.g2_plus
                + profile.genealogy_depth.unresolved
                >= profile.active_sims
            && profile.genealogy_depth.g2_plus <= profile.runtime_born_sims
            && profile.household_structure.occupied_households
                + profile.household_structure.empty_households
                == profile.households
            && profile.household_structure.empty_households_with_homes
                <= profile.household_structure.empty_households
            && profile.household_structure.empty_households_with_accounts
                <= profile.household_structure.empty_households
            && profile.household_structure.empty_account_count
                <= profile.household_structure.empty_households
            && profile
                .household_structure
                .empty_households_with_owned_objects
                <= profile.household_structure.empty_households
            && profile.household_structure.empty_owned_object_count
                >= profile
                    .household_structure
                    .empty_households_with_owned_objects
            && profile.household_structure.inactive_household_identities
                == profile.household_structure.empty_households
            && profile
                .household_structure
                .household_size_distribution
                .iter()
                .map(|(_, count)| count)
                .sum::<u64>()
                == profile.household_structure.occupied_households
            && profile.bottleneck_candidates.windows(2).all(|window| {
                window[0].loss_bps > window[1].loss_bps
                    || (window[0].loss_bps == window[1].loss_bps
                        && window[0].shortfall >= window[1].shortfall)
            })
            && profile
                .bottleneck_candidates
                .iter()
                .enumerate()
                .all(|(index, candidate)| {
                    candidate.rank == index as u64 + 1
                        && candidate.input > 0
                        && candidate.output < candidate.input
                        && candidate.shortfall == candidate.input - candidate.output
                        && candidate.loss_bps
                            == candidate.shortfall.saturating_mul(10_000) / candidate.input
                        && candidate.classification == "measurement gap"
                        && candidate.status == "Unresolved"
                })
            && profile.runtime_born_adults <= profile.runtime_born_sims
            && profile.runtime_born_policy_participants <= profile.runtime_born_adults
            && profile.runtime_g2_births <= profile.runtime_born_sims
            && profile.funnel.positive_interaction_ids == profile.relationship_qualified
            && profile.funnel.positive_interactions_with_family_decision
                <= profile.funnel.positive_interaction_ids
            && profile
                .funnel
                .positive_interactions_with_queued_household_join
                <= profile.funnel.positive_interactions_with_family_decision
            && profile
                .funnel
                .positive_interactions_with_applied_household_join
                <= profile
                    .funnel
                    .positive_interactions_with_queued_household_join
            && profile
                .funnel
                .positive_interactions_with_failed_household_join
                <= profile
                    .funnel
                    .positive_interactions_with_queued_household_join
            && profile.funnel.runtime_born_policy_participant_ids
                == profile.runtime_born_policy_participants
            && profile
                .funnel
                .runtime_born_participants_with_subsequent_birth
                <= profile.funnel.runtime_born_policy_participant_ids
            && profile
                .funnel
                .subsequent_births_from_runtime_born_participants
                <= profile.runtime_born_sims
            && profile
                .funnel
                .runtime_born_participants_with_subsequent_g2_birth
                <= profile
                    .funnel
                    .runtime_born_participants_with_subsequent_birth
            && profile
                .funnel
                .subsequent_g2_births_from_runtime_born_participants
                <= profile
                    .funnel
                    .subsequent_births_from_runtime_born_participants
            && ((profile.runtime_g2_births > 0 && profile.generational_status == "Verified")
                || (profile.runtime_g2_births == 0 && profile.generational_status == "Deferred"))
            && profile
                .estate_disposition_distribution
                .iter()
                .map(|(_, count)| count)
                .sum::<u64>()
                == profile.estate_outcomes
            && profile
                .provenance_events
                .iter()
                .filter(|event| event.kind == "relationship")
                .count() as u64
                == profile.relationship_edges
            && profile
                .provenance_events
                .iter()
                .filter(|event| event.kind == "family_formation")
                .count() as u64
                == profile.family_formation_attempts
            && profile
                .provenance_events
                .iter()
                .filter(|event| event.kind == "family_formation" && event.outcome == "queued")
                .count() as u64
                == profile.family_formation_queued
            && profile
                .provenance_events
                .iter()
                .filter(|event| {
                    event.kind == "family_formation" && event.outcome == "owner_applied"
                })
                .count() as u64
                == profile.family_formation_applied
            && profile
                .provenance_events
                .iter()
                .filter(|event| event.kind == "family_formation" && event.outcome == "failed")
                .count() as u64
                == profile.family_formation_failed
    }));
}

#[test]
fn demographic_selection_diagnostics_are_bounded_and_repeatable_per_profile() {
    let manifest = DemographicCharacterizationManifest {
        seeds: vec![42],
        horizons_years: vec![10],
        checkpoints: 2,
        ..Default::default()
    };
    let report = run_demographic_characterization_with_diagnostics(manifest).unwrap();

    assert_eq!(report.selection_profiles.len(), 1);
    assert!(report.characterization.repeated_equal);
    assert!(report.characterization.continuation_equal);
    for profile in &report.selection_profiles {
        let selection = &profile.selection;
        assert_eq!(selection.policy_steps, selection.evaluated_policy_steps);
        assert!(selection.evaluated_policy_steps > 0);
        assert_eq!(
            selection.prefix_sim_visits,
            8 * selection.evaluated_policy_steps
        );
        assert_eq!(
            selection.world_population_observation_total,
            selection.prefix_sim_visits + selection.outside_prefix_population_total
        );
        assert_eq!(
            selection.prefix_sim_visits,
            selection.excluded_live_policy_visits
                + selection.excluded_inactive_visits
                + selection.excluded_social_need_satisfied_visits
                + selection.excluded_busy_visits
                + selection.actor_candidate_visits
        );
        assert_eq!(
            selection.actors_with_local_target + selection.actors_without_local_target,
            selection.actor_candidate_visits - selection.actor_candidates_unvisited_by_pair_budget
        );
        assert_eq!(
            selection.dispatch_attempted,
            selection.dispatch_policy_revalidation_failed
                + selection.dispatch_start_rejected
                + selection.interactions_started
        );
        assert_eq!(
            selection.interactions_started,
            selection.dispatch_completed
                + selection.dispatch_pending
                + selection.dispatch_advance_failed
        );
        assert_eq!(
            selection.dispatch_terminal_failed,
            selection.dispatch_policy_revalidation_failed
                + selection.dispatch_start_rejected
                + selection.dispatch_advance_failed
        );
        assert_eq!(
            selection.interactions_failed,
            selection.dispatch_terminal_failed + selection.dispatch_pending
        );
        assert_eq!(
            selection
                .dispatch_start_failures
                .values()
                .copied()
                .sum::<u64>(),
            selection.dispatch_start_rejected
        );
        assert_eq!(
            selection
                .dispatch_advance_failures
                .values()
                .copied()
                .sum::<u64>(),
            selection.dispatch_advance_failed
        );
    }
}

#[test]
fn demographic_characterization_preserves_diagnostic_repeatability() {
    let manifest = DemographicCharacterizationManifest {
        seeds: vec![42],
        horizons_years: vec![10],
        checkpoints: 2,
        ..Default::default()
    };
    let first = run_demographic_characterization(manifest.clone()).unwrap();
    let second = run_demographic_characterization(manifest).unwrap();

    assert_eq!(first, second);
    assert!(first.repeated_equal);
    assert!(first.continuation_equal);
    assert!(first.profiles.iter().all(|profile| {
        profile.genealogy_depth.max_depth >= if profile.genealogy_depth.g1 > 0 { 1 } else { 0 }
            && profile
                .bottleneck_candidates
                .iter()
                .enumerate()
                .all(|(index, candidate)| {
                    candidate.rank == index as u64 + 1 && candidate.status == "Unresolved"
                })
    }));
}

#[test]
fn demographic_characterization_rejects_unbounded_manifest() {
    let invalid_schema = DemographicCharacterizationManifest {
        schema_version: DEMOGRAPHIC_CHARACTERIZATION_SCHEMA_VERSION + 1,
        ..Default::default()
    };
    assert!(run_demographic_characterization(invalid_schema).is_err());

    let invalid_horizon = DemographicCharacterizationManifest {
        horizons_years: vec![101],
        ..Default::default()
    };
    assert!(run_demographic_characterization(invalid_horizon).is_err());

    let invalid_shape = DemographicCharacterizationManifest {
        sims: 499,
        ..Default::default()
    };
    assert!(run_demographic_characterization(invalid_shape).is_err());

    // Non-adjacent duplicate seeds must be rejected (full-set uniqueness).
    let duplicate_seeds = DemographicCharacterizationManifest {
        seeds: vec![1, 2, 1],
        ..Default::default()
    };
    assert!(run_demographic_characterization(duplicate_seeds).is_err());
}

fn semantic_context_fixture() -> SimulationContextSnapshot {
    let mut snapshot = SimulationContext::new(SimulationSeed(42)).snapshot();
    snapshot.activities.insert(
        SimId(1),
        ActivityState {
            level: ActivityLevel::Active,
            next_due_tick: Some(Tick(10)),
        },
    );
    snapshot.activities.insert(
        SimId(2),
        ActivityState {
            level: ActivityLevel::Background,
            next_due_tick: None,
        },
    );
    snapshot
        .due_activities
        .insert(Tick(10), BTreeSet::from([SimId(1)]));
    snapshot
        .background_events
        .insert(Tick(20), BTreeSet::from([SimId(2)]));
    snapshot.applied_interactions.insert(InteractionId(7));
    snapshot
        .applied_interaction_order
        .push_back((Tick(3), InteractionId(7)));
    snapshot
}

#[test]
fn semantic_context_equal_accepts_identical_canonical_state() {
    let expected = semantic_context_fixture();
    assert!(semantic_context_equal(&expected, &expected.clone()));
}

#[test]
fn semantic_context_equal_rejects_applied_interaction_divergence() {
    let expected = semantic_context_fixture();

    let mut diverged_interactions = expected.clone();
    diverged_interactions
        .applied_interactions
        .insert(InteractionId(99));
    assert!(!semantic_context_equal(&expected, &diverged_interactions));

    let mut diverged_order = expected.clone();
    diverged_order
        .applied_interaction_order
        .push_back((Tick(4), InteractionId(7)));
    assert!(!semantic_context_equal(&expected, &diverged_order));
}

#[test]
fn semantic_context_equal_rejects_persisted_canonical_divergence() {
    let expected = semantic_context_fixture();

    let mut diverged_activity = expected.clone();
    diverged_activity
        .activities
        .get_mut(&SimId(1))
        .unwrap()
        .next_due_tick = Some(Tick(11));
    assert!(!semantic_context_equal(&expected, &diverged_activity));

    let mut diverged_rng = expected.clone();
    diverged_rng.rng_draws += 1;
    assert!(!semantic_context_equal(&expected, &diverged_rng));
}

#[test]
fn semantic_context_equal_normalizes_only_compacted_runtime_queues() {
    let expected = semantic_context_fixture();
    let mut diverged_queues = expected.clone();
    diverged_queues.due_activities.clear();
    diverged_queues.background_events.clear();
    assert!(semantic_context_equal(&expected, &diverged_queues));

    // A wrong non-empty materialized queue is not masked by normalization.
    let mut wrong_queue = expected.clone();
    wrong_queue
        .due_activities
        .insert(Tick(999), BTreeSet::from([SimId(9)]));
    assert!(!semantic_context_equal(&expected, &wrong_queue));
    let mut wrong_background = expected.clone();
    wrong_background
        .background_events
        .insert(Tick(999), BTreeSet::from([SimId(9)]));
    assert!(!semantic_context_equal(&expected, &wrong_background));

    let normalized = normalize_compacted_runtime_queues(expected.clone());
    assert!(normalized.due_activities.is_empty());
    assert!(normalized.background_events.is_empty());
    assert_eq!(
        normalized.applied_interactions,
        expected.applied_interactions
    );
    assert_eq!(
        normalized.applied_interaction_order,
        VecDeque::from([(Tick(3), InteractionId(7))])
    );
    assert_eq!(normalized.activities, expected.activities);
}

#[test]
fn checkpoint_snapshot_roundtrip_preserves_queues_and_applied_ledger() {
    let expected = semantic_context_fixture();
    let restored = SimulationContext::from_snapshot(expected.clone()).snapshot();
    assert_eq!(restored, expected);
}
