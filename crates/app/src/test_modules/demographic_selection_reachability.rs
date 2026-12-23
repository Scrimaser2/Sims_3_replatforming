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
        sim.needs.social = Motive::new(0.2, 0.0, world.time);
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
        sim.needs.social = Motive::new(0.2, 0.0, world.time);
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

fn local_target_stage_fixture() -> (
    replatform_simulation::WorldState,
    replatform_simulation::SimulationContext,
    replatform_simulation::SimId,
    replatform_simulation::SimId,
) {
    let manifest = DistrictMilestoneManifest {
        schema_version: crate::MILESTONE_SCHEMA_VERSION,
        seed: 73,
        sims: 10,
        households: 2,
        years: 1,
        checkpoint_count: 1,
    };
    let (mut world, mut context, _, _) = crate::build_milestone_fixture(manifest).unwrap();
    for sim in &mut world.sims {
        sim.needs.social = Motive::new(0.2, 0.0, world.time);
        world
            .sim_positions
            .insert(sim.id, replatform_simulation::CellId(0));
    }
    let actor = world.sims[0].id;
    let target = world.sims[1].id;
    context.sim_lots.clear();
    context
        .sim_lots
        .insert(actor, replatform_simulation::LotId(1));
    context
        .sim_lots
        .insert(target, replatform_simulation::LotId(1));
    (world, context, actor, target)
}

fn observe_local_target_stages(
    world: &replatform_simulation::WorldState,
    context: &replatform_simulation::SimulationContext,
) -> crate::relationship_policy::RelationshipSelectionReachability {
    crate::relationship_policy::relationship_selection_reachability(
        world,
        context,
        RELATIONSHIP_CHARACTERIZATION_PREFIX,
    )
}

#[test]
fn local_target_stages_identify_the_first_missing_candidate_condition() {
    use replatform_simulation::{
        Action, ActionId, ActionKind, ActivityLevel, ActivityState, LifeStage, SimLifecycle, Tick,
    };

    let (mut world, mut context, actor, target) = local_target_stage_fixture();
    let eligible = observe_local_target_stages(&world, &context);
    assert!(eligible
        .population_actors_with_same_lot_target
        .contains(&actor));
    assert!(eligible
        .population_actors_with_positioned_target
        .contains(&actor));
    assert!(eligible
        .population_actors_with_stationary_target
        .contains(&actor));
    assert!(eligible
        .population_actors_with_live_policy_target
        .contains(&actor));
    assert!(eligible
        .population_actors_with_socially_active_target
        .contains(&actor));
    assert!(eligible
        .population_actors_with_unbusy_target
        .contains(&actor));
    assert_eq!(eligible.population_eligible_edges.len(), 2);
    assert!(eligible
        .population_eligible_edges
        .contains(&(actor, target)));
    assert!(eligible
        .population_eligible_edges
        .contains(&(target, actor)));
    assert_eq!(eligible.population_eligible_pairs.len(), 1);
    assert!(eligible
        .population_eligible_pairs
        .contains(&(actor.min(target), actor.max(target))));

    context.sim_lots.remove(&target);
    let no_shared_lot = observe_local_target_stages(&world, &context);
    assert!(!no_shared_lot
        .population_actors_with_same_lot_target
        .contains(&actor));

    context
        .sim_lots
        .insert(target, replatform_simulation::LotId(1));
    world.sim_positions.remove(&target);
    let no_position = observe_local_target_stages(&world, &context);
    assert!(no_position
        .population_actors_with_same_lot_target
        .contains(&actor));
    assert!(!no_position
        .population_actors_with_positioned_target
        .contains(&actor));

    world
        .sim_positions
        .insert(target, replatform_simulation::CellId(0));
    world.movements.insert(
        target,
        replatform_simulation::MovementState {
            route: vec![],
            next_step: 0,
        },
    );
    let moving = observe_local_target_stages(&world, &context);
    assert!(moving
        .population_actors_with_positioned_target
        .contains(&actor));
    assert!(!moving
        .population_actors_with_stationary_target
        .contains(&actor));

    world.movements.remove(&target);
    context.lifecycle.records.insert(
        target,
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Newborn,
            death_tick: None,
            death_cause: None,
        },
    );
    let not_live_policy_eligible = observe_local_target_stages(&world, &context);
    assert!(not_live_policy_eligible
        .population_actors_with_stationary_target
        .contains(&actor));
    assert!(!not_live_policy_eligible
        .population_actors_with_live_policy_target
        .contains(&actor));
    context.lifecycle.records.remove(&target);

    context.activities.insert(
        target,
        ActivityState {
            level: ActivityLevel::Background,
            next_due_tick: None,
        },
    );
    let inactive = observe_local_target_stages(&world, &context);
    assert!(inactive
        .population_actors_with_live_policy_target
        .contains(&actor));
    assert!(!inactive
        .population_actors_with_socially_active_target
        .contains(&actor));
    context.activities.remove(&target);

    world.sims[1]
        .actions
        .push_back(Action::new(ActionId(1), ActionKind::UseObject, 1));
    let busy = observe_local_target_stages(&world, &context);
    assert!(busy
        .population_actors_with_socially_active_target
        .contains(&actor));
    assert!(!busy.population_actors_with_unbusy_target.contains(&actor));
}

#[test]
fn actor_only_social_need_filter_does_not_remove_target_candidate() {
    let (mut world, context, actor, target) = local_target_stage_fixture();
    world.sims[1].needs.social = Motive::new(1.0, 0.0, world.time);

    let report = observe_local_target_stages(&world, &context);

    assert!(report.population_actor_ids.contains(&actor));
    assert!(!report.population_actor_ids.contains(&target));
    assert!(report.population_eligible_edges.contains(&(actor, target)));
    assert_eq!(report.population_eligible_edges.len(), 1);
    assert_eq!(report.population_eligible_pairs.len(), 1);
}

#[test]
fn reachability_aggregation_deduplicates_actor_and_edge_identities_across_checkpoints() {
    let (world, context, _, _) = local_target_stage_fixture();
    let observation = observe_local_target_stages(&world, &context);
    let mut evidence = DemographicSelectionReachabilityEvidence::default();

    evidence.record(observation.clone());
    let once = reachability_profile(73, 1, &evidence);
    evidence.record(observation);
    let twice = reachability_profile(73, 1, &evidence);

    assert_eq!(once.unique_actors_with_same_lot_target, 2);
    assert_eq!(once.unique_eligible_local_edges, 2);
    assert_eq!(once.unique_eligible_local_pairs, 1);
    assert_eq!(once.unique_population_sims_observed, 10);
    assert_eq!(once.unique_population_sims_with_lot_observed, 2);
    assert_eq!(once.unique_population_sims_with_position_observed, 10);
    assert_eq!(
        once.unique_population_sims_with_lot_without_position_observed,
        0
    );
    assert_eq!(once.unique_position_ids_without_population_sim_observed, 0);
    assert_eq!(
        twice.unique_actors_with_same_lot_target,
        once.unique_actors_with_same_lot_target
    );
    assert_eq!(
        twice.unique_eligible_local_edges,
        once.unique_eligible_local_edges
    );
    assert_eq!(
        twice.unique_eligible_local_pairs,
        once.unique_eligible_local_pairs
    );
    assert_eq!(
        twice.unique_population_sims_observed,
        once.unique_population_sims_observed
    );
    assert_eq!(
        twice.unique_population_sims_with_position_observed,
        once.unique_population_sims_with_position_observed
    );
}

#[test]
fn reachability_reports_lot_assigned_unpositioned_and_orphan_position_identities() {
    let (mut world, context, _, _) = local_target_stage_fixture();
    let unpositioned_id = world.sims[0].id;
    let orphan_position_id = replatform_simulation::SimId(999);
    world.sim_positions.remove(&unpositioned_id);
    world
        .sim_positions
        .insert(orphan_position_id, replatform_simulation::CellId(9));

    let observation = observe_local_target_stages(&world, &context);
    let mut evidence = DemographicSelectionReachabilityEvidence::default();
    evidence.record(observation);
    let profile = reachability_profile(73, 1, &evidence);

    assert_eq!(profile.unique_population_sims_observed, 10);
    assert_eq!(profile.unique_population_sims_with_lot_observed, 2);
    assert_eq!(profile.unique_population_sims_with_position_observed, 9);
    assert_eq!(
        profile.unique_population_sims_with_lot_without_position_observed,
        1
    );
    assert_eq!(
        profile.unique_position_ids_without_population_sim_observed,
        1
    );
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
    assert!(profile.unique_population_sims_observed >= 10);
    assert!(profile.unique_population_sims_with_lot_observed >= 10);
    assert!(
        profile.unique_population_sims_with_position_observed
            <= profile.unique_population_sims_observed
    );
    assert!(
        profile.unique_population_sims_with_lot_without_position_observed
            <= profile.unique_population_sims_with_lot_observed
    );
    assert_eq!(
        profile.unique_position_ids_without_population_sim_observed,
        0
    );
    assert!(profile.unique_eligible_local_pairs <= profile.unique_eligible_local_edges);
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
    assert!(
        profile.unique_actors_with_same_lot_target >= profile.unique_actors_with_positioned_target
    );
    assert!(
        profile.unique_actors_with_positioned_target
            >= profile.unique_actors_with_stationary_target
    );
    assert!(
        profile.unique_actors_with_stationary_target
            >= profile.unique_actors_with_live_policy_target
    );
    assert!(
        profile.unique_actors_with_live_policy_target
            >= profile.unique_actors_with_socially_active_target
    );
    assert!(
        profile.unique_actors_with_socially_active_target
            >= profile.unique_actors_with_unbusy_target
    );
    assert_eq!(
        profile.unique_actors_with_unbusy_target,
        profile.unique_actors_with_local_target_in_population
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

#[test]
fn ordinary_milestone_fixture_positions_sims_for_local_targets() {
    // TASK-089 regression: the ordinary milestone fixture must place Sims so
    // relationship selection observes positioned local targets. Before the
    // placement fix both counters were 0 in every ordinary profile.
    let manifest = crate::DistrictMilestoneManifest::default();
    let (mut world, context, _district, _streaming) =
        crate::build_milestone_fixture(manifest).expect("milestone fixture should build");
    // Ordinary profiles reach eligibility after motive decay; mirror that by
    // making the social need unsatisfied at observation time.
    for sim in &mut world.sims {
        sim.needs.social = Motive::new(0.2, 0.0, world.time);
    }
    assert_eq!(
        world.sim_positions.len(),
        world.sims.len(),
        "every fixture Sim must have a canonical position"
    );
    assert!(world
        .sims
        .iter()
        .all(|sim| world.sim_positions.contains_key(&sim.id)));
    // Downstream effect: selection now observes positioned local targets
    // and eligible edges in the ordinary fixture (both were 0 before).
    let observation = observe_local_target_stages(&world, &context);
    assert!(
        !observation
            .population_actors_with_positioned_target
            .is_empty(),
        "positioned actors must be observed in the ordinary fixture"
    );
    assert!(
        !observation.population_eligible_edges.is_empty(),
        "eligible local edges must exist in the ordinary fixture"
    );
    assert!(!observation.population_eligible_pairs.is_empty());
}
