use super::milestone::*;

#[test]
fn default_milestone_fixture_has_declared_population_shape() {
    let manifest = DistrictMilestoneManifest::default();
    let (world, context, district, streaming) = build_milestone_fixture(manifest).unwrap();
    assert_eq!(world.sims.len(), 500);
    assert_eq!(world.households.len(), 100);
    assert_eq!(context.population.policy.max_active_sims, Some(500));
    assert_eq!(context.population.policy.max_households, Some(100));
    assert_eq!(district.regions.len(), 1);
    // One distinct home lot per household (I-7 uniqueness invariant).
    assert_eq!(district.lots.len(), world.households.len());
    assert_eq!(streaming.loaded_count(), 1);
}

#[test]
fn milestone_manifest_rejects_invalid_shape_and_schema() {
    let invalid = DistrictMilestoneManifest {
        sims: 0,
        ..DistrictMilestoneManifest::default()
    };
    assert!(build_milestone_fixture(invalid).is_err());
    let invalid_schema = DistrictMilestoneManifest {
        schema_version: MILESTONE_SCHEMA_VERSION + 1,
        ..DistrictMilestoneManifest::default()
    };
    assert!(build_milestone_fixture(invalid_schema).is_err());
    let unbounded = DistrictMilestoneManifest {
        checkpoint_count: MAX_MILESTONE_CHECKPOINTS + 1,
        ..DistrictMilestoneManifest::default()
    };
    assert!(build_milestone_fixture(unbounded).is_err());
}

#[test]
fn milestone_runs_checkpoint_continuation_and_is_deterministic() {
    let manifest = DistrictMilestoneManifest {
        seed: 99,
        sims: 8,
        households: 2,
        years: 1,
        checkpoint_count: 3,
        ..DistrictMilestoneManifest::default()
    };
    let first = run_district_milestone(manifest).unwrap();
    let second = run_district_milestone(manifest).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.sim_count, 8);
    assert_eq!(first.household_count, 2);
    assert_eq!(first.checkpoint_count, 3);
    assert_eq!(first.population_applied, 2);
    assert_eq!(first.population_failed, 2);
    assert_eq!(first.deferred_population_domains, 1);
    assert_eq!(first.streaming_transitions, 12);
    assert_eq!(first.streaming_failures, 0);
    assert_eq!(
        first.household_one_home,
        Some(replatform_simulation::LotId(1))
    );
    assert!(first.save_bytes > 0);
    assert!(first.peak_save_bytes >= first.save_bytes);
    assert!(first.domain_transitions >= 4);
    assert_eq!(first.invariant_violations, 0);
}
