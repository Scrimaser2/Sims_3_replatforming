use super::*;

#[test]
fn reachability_compares_unique_prefix_and_population_pairs_without_mutation() {
    let manifest = DistrictMilestoneManifest {
        schema_version: crate::MILESTONE_SCHEMA_VERSION,
        seed: 42,
        sims: 10,
        households: 2,
        years: 1,
        checkpoint_count: 1,
    };
    let (mut world, context, _, _) = crate::build_milestone_fixture(manifest).unwrap();
    for sim in &mut world.sims {
        sim.social_need = Motive::new(0.2, 0.0, world.time);
        world
            .sim_positions
            .insert(sim.id, replatform_simulation::CellId(0));
    }
    let world_before = world.clone();
    let context_before = context.snapshot();

    let report = crate::relationship_policy::relationship_selection_reachability(
        &world,
        &context,
        RELATIONSHIP_CHARACTERIZATION_PREFIX,
    );

    assert_eq!(report.prefix_actor_ids.len(), 8);
    assert_eq!(report.population_actor_ids.len(), 10);
    assert_eq!(
        report
            .population_actor_ids
            .difference(&report.prefix_actor_ids)
            .count(),
        2
    );
    assert_eq!(report.prefix_actors_with_local_target.len(), 8);
    assert_eq!(report.population_actors_with_local_target.len(), 10);
    assert_eq!(report.prefix_selected_target_ids.len(), 2);
    assert_eq!(report.population_selected_target_ids.len(), 2);
    assert!(report.prefix_eligible_target_ids.len() >= report.prefix_selected_target_ids.len());
    assert!(
        report.population_eligible_target_ids.len() >= report.population_selected_target_ids.len()
    );
    assert_eq!(report.prefix_pairs.len(), 7);
    assert_eq!(report.population_pairs.len(), 9);
    assert_eq!(report.prefix_sim_ids.len(), 8);
    assert_eq!(
        report
            .population_actors_with_local_target
            .difference(&report.prefix_sim_ids)
            .count(),
        2
    );
    assert_eq!(
        report
            .population_pairs
            .iter()
            .filter(|(left, right)| {
                !report.prefix_sim_ids.contains(left) || !report.prefix_sim_ids.contains(right)
            })
            .count(),
        2
    );
    assert!(report.prefix_pairs.is_subset(&report.population_pairs));
    assert_eq!(world, world_before);
    assert_eq!(context.snapshot(), context_before);
}

#[test]
fn reachability_counts_all_eligible_targets_when_selector_prefers_prefix_target() {
    let manifest = DistrictMilestoneManifest {
        schema_version: crate::MILESTONE_SCHEMA_VERSION,
        seed: 42,
        sims: 10,
        households: 2,
        years: 1,
        checkpoint_count: 1,
    };
    let (mut world, mut context, _, _) = crate::build_milestone_fixture(manifest).unwrap();
    for sim in &mut world.sims {
        sim.social_need = Motive::new(0.2, 0.0, world.time);
        world
            .sim_positions
            .insert(sim.id, replatform_simulation::CellId(0));
    }
    let outside_id = world
        .sims
        .iter()
        .skip(RELATIONSHIP_CHARACTERIZATION_PREFIX)
        .map(|sim| sim.id)
        .find(|outside| {
            let outside_lot = context.sim_lots.get(outside);
            world
                .sims
                .iter()
                .take(RELATIONSHIP_CHARACTERIZATION_PREFIX)
                .any(|prefix| context.sim_lots.get(&prefix.id) == outside_lot)
        })
        .expect("fixture has a prefix and outside Sim on a shared lot");
    let outside_lot = context.sim_lots[&outside_id];
    let same_lot_prefix_ids = world
        .sims
        .iter()
        .take(RELATIONSHIP_CHARACTERIZATION_PREFIX)
        .map(|sim| sim.id)
        .filter(|sim_id| context.sim_lots.get(sim_id) == Some(&outside_lot))
        .collect::<Vec<_>>();
    let [actor_id, prefix_target_id, ..] = same_lot_prefix_ids.as_slice() else {
        panic!("fixture has at least two prefix Sims sharing the outside Sim's lot");
    };
    assert!(*prefix_target_id < outside_id);

    let isolated_group = [*actor_id, *prefix_target_id, outside_id];
    for sim in &world.sims {
        if !isolated_group.contains(&sim.id) {
            context.sim_lots.remove(&sim.id);
        }
    }

    let report = crate::relationship_policy::relationship_selection_reachability(
        &world,
        &context,
        RELATIONSHIP_CHARACTERIZATION_PREFIX,
    );

    assert!(report
        .population_actors_with_local_target
        .contains(actor_id));
    assert!(report.population_eligible_target_ids.contains(&outside_id));
    assert!(!report.population_selected_target_ids.contains(&outside_id));
    assert!(report
        .population_selected_target_ids
        .contains(prefix_target_id));
    assert_eq!(report.population_eligible_target_ids.len(), 3);
    assert_eq!(report.population_selected_target_ids.len(), 2);
    assert!(report.prefix_eligible_target_ids.contains(prefix_target_id));
    assert_eq!(report.prefix_eligible_target_ids.len(), 2);
    assert!(report.population_pairs.contains(&(
        (*actor_id).min(*prefix_target_id),
        (*actor_id).max(*prefix_target_id)
    )));
}

#[test]
fn characterization_report_keeps_reachability_repeatable_and_continuable() {
    let manifest = DemographicCharacterizationManifest {
        seeds: vec![42],
        horizons_years: vec![1],
        checkpoints: 1,
        ..DemographicCharacterizationManifest::default()
    };

    let diagnostics = run_demographic_characterization_with_diagnostics(manifest).unwrap();

    assert!(diagnostics.characterization.repeated_equal);
    assert!(diagnostics.characterization.continuation_equal);
    assert_eq!(diagnostics.selection_reachability_profiles.len(), 1);
    let profile = &diagnostics.selection_reachability_profiles[0];
    assert_eq!(
        profile.ordinary_prefix_limit,
        RELATIONSHIP_CHARACTERIZATION_PREFIX
    );
    assert_eq!(profile.seed, 42);
    assert_eq!(profile.years, 1);
    assert!(
        profile.unique_eligible_actors_in_population >= profile.unique_eligible_actors_in_prefix
    );
    assert_eq!(
        profile.unique_eligible_actors_outside_prefix,
        profile.unique_eligible_actors_in_population - profile.unique_eligible_actors_in_prefix
    );
    assert!(
        profile.unique_actors_with_local_target_outside_prefix
            <= profile.unique_eligible_actors_outside_prefix
    );
    assert!(
        profile.unique_eligible_targets_outside_prefix
            <= profile.unique_eligible_targets_in_population
    );
    assert!(
        profile.unique_local_pairs_with_outside_prefix_endpoint
            <= profile.unique_local_pairs_in_population
    );

    let expanded = &diagnostics.expanded_prefix_profiles[0];
    assert_eq!(expanded.candidate_scope, "full_current_population");
    assert_eq!(expanded.seed, 42);
    assert_eq!(expanded.years, 1);
    assert_eq!(expanded.profile.invariant_violations, 0);
    assert!(
        expanded.selection.prefix_sim_visits
            > diagnostics.selection_profiles[0]
                .selection
                .prefix_sim_visits
    );
    assert!(expanded.selection.dispatch_completed <= expanded.selection.interactions_started);
    assert_eq!(
        expanded.profile.family_policy_requests,
        expanded.profile.family_policy_outcomes.len() as u64
    );
}
