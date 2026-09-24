use super::demographic_characterization::{
    run_demographic_characterization, run_demographic_characterization_with_diagnostics,
    DemographicCharacterizationManifest, DEMOGRAPHIC_CHARACTERIZATION_SCHEMA_VERSION,
};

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
            && profile.family_decisions <= profile.family_formation_attempts
            && profile.relationship_rate_bps
                == (profile.social_eligibility_candidates > 0).then(|| {
                    profile.relationship_qualified.saturating_mul(10_000)
                        / profile.social_eligibility_candidates
                })
            && profile.family_formation_rate_bps
                == (profile.family_formation_attempts > 0).then(|| {
                    profile.family_formation_applied.saturating_mul(10_000)
                        / profile.family_formation_attempts
                })
            && ((profile.relationship_edges > 0 && profile.relationship_status == "Verified")
                || (profile.relationship_edges == 0 && profile.relationship_status == "Deferred"))
            && ((profile.family_formation_attempts > 0 && profile.family_status == "Verified")
                || (profile.family_formation_attempts == 0 && profile.family_status == "Deferred"))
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
            && profile.genealogy_depth.g2_plus <= profile.births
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
    let report = run_demographic_characterization_with_diagnostics(Default::default()).unwrap();

    assert_eq!(report.selection_profiles.len(), 9);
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
    let first = run_demographic_characterization(Default::default()).unwrap();
    let second = run_demographic_characterization(Default::default()).unwrap();

    assert_eq!(first.profiles, second.profiles);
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
}
