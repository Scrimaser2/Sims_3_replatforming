use crate::{
    alpha_neighborhood_replay_digest, build_alpha_neighborhood,
    reconstruct_alpha_neighborhood_streaming, validate_alpha_neighborhood, AlphaNeighborhoodError,
    AlphaNeighborhoodFixture, AlphaNeighborhoodManifest, ALPHA_NEIGHBORHOOD_SCHEMA_VERSION,
};
use replatform_persistence::{
    compact, decode, encode, materialize_compacted, restore, snapshot, CompactionPolicy,
};
use replatform_simulation::{HouseholdId, SimId};
use replatform_world::{BuildingId, LotId, RegionId, StreamFailure, ZoneId};

#[test]
fn neighborhood_builds_stable_two_to_four_household_layouts() {
    for household_count in 2..=4 {
        let manifest = AlphaNeighborhoodManifest {
            household_count,
            ..AlphaNeighborhoodManifest::default()
        };
        let first = build_alpha_neighborhood(manifest).unwrap();
        let second = build_alpha_neighborhood(manifest).unwrap();

        assert_eq!(first.world, second.world);
        assert_eq!(first.context.snapshot(), second.context.snapshot());
        assert_eq!(first.district, second.district);
        assert_eq!(first.streaming, second.streaming);
        assert_eq!(first.world.sims.len(), 10);
        assert_eq!(first.world.households.len(), usize::from(household_count));
        assert_eq!(first.district.lots.len(), usize::from(household_count) + 1);
        assert_eq!(first.streaming.loaded_count(), 1);
        assert_eq!(
            alpha_neighborhood_replay_digest(&first).unwrap(),
            alpha_neighborhood_replay_digest(&second).unwrap()
        );
        validate_alpha_neighborhood(&first).unwrap();
    }
}

#[test]
fn neighborhood_manifest_rejects_unsupported_schema_and_household_counts() {
    for manifest in [
        AlphaNeighborhoodManifest {
            schema_version: ALPHA_NEIGHBORHOOD_SCHEMA_VERSION + 1,
            ..AlphaNeighborhoodManifest::default()
        },
        AlphaNeighborhoodManifest {
            household_count: 1,
            ..AlphaNeighborhoodManifest::default()
        },
        AlphaNeighborhoodManifest {
            household_count: 5,
            ..AlphaNeighborhoodManifest::default()
        },
    ] {
        assert!(matches!(
            build_alpha_neighborhood(manifest),
            Err(AlphaNeighborhoodError::InvalidManifest(_))
        ));
    }
}

#[test]
fn neighborhood_validator_rejects_household_lot_and_position_mismatches() {
    let manifest = AlphaNeighborhoodManifest::default();
    let mut wrong_household = build_alpha_neighborhood(manifest).unwrap();
    wrong_household
        .context
        .household_homes
        .remove(&HouseholdId(1));
    assert!(matches!(
        validate_alpha_neighborhood(&wrong_household),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));

    let mut wrong_lot = build_alpha_neighborhood(manifest).unwrap();
    wrong_lot.context.sim_lots.insert(SimId(1), LotId(99));
    assert!(matches!(
        validate_alpha_neighborhood(&wrong_lot),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));

    let mut wrong_position = build_alpha_neighborhood(manifest).unwrap();
    wrong_position
        .world
        .sim_positions
        .insert(SimId(1), wrong_position.world.sim_positions[&SimId(2)]);
    assert!(matches!(
        validate_alpha_neighborhood(&wrong_position),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));
}

#[test]
fn neighborhood_validator_rejects_households_without_sim_members() {
    let mut fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    for sim in &mut fixture.world.sims {
        if sim.household == HouseholdId(2) {
            sim.household = HouseholdId(1);
        }
    }

    assert!(matches!(
        validate_alpha_neighborhood(&fixture),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));
}

#[test]
fn neighborhood_validator_requires_home_map_keys_to_match_households() {
    let mut fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    let lot = fixture
        .context
        .household_homes
        .remove(&HouseholdId(2))
        .unwrap();
    fixture.context.household_homes.insert(HouseholdId(99), lot);

    assert!(matches!(
        validate_alpha_neighborhood(&fixture),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));
}

#[test]
fn neighborhood_validator_rejects_households_sharing_a_home_lot() {
    let mut fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    let first_home = fixture.context.household_homes[&HouseholdId(1)];
    fixture
        .context
        .household_homes
        .insert(HouseholdId(2), first_home);

    assert!(matches!(
        validate_alpha_neighborhood(&fixture),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));
}

#[test]
fn neighborhood_validator_rejects_duplicate_household_records() {
    let mut fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    fixture.world.households[1].id = fixture.world.households[0].id;

    assert!(matches!(
        validate_alpha_neighborhood(&fixture),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));
}

#[test]
fn neighborhood_validator_rejects_orphan_and_noncanonical_region_lot_references() {
    let manifest = AlphaNeighborhoodManifest::default();

    let mut orphan_lot = build_alpha_neighborhood(manifest).unwrap();
    orphan_lot
        .district
        .regions
        .get_mut(&RegionId(1))
        .unwrap()
        .lot_ids
        .push(LotId(999));
    assert!(matches!(
        validate_alpha_neighborhood(&orphan_lot),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));

    let mut mismatched_region_id = build_alpha_neighborhood(manifest).unwrap();
    mismatched_region_id
        .district
        .regions
        .get_mut(&RegionId(1))
        .unwrap()
        .id = RegionId(2);
    assert!(matches!(
        validate_alpha_neighborhood(&mismatched_region_id),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));

    let mut wrong_lot_region = build_alpha_neighborhood(manifest).unwrap();
    wrong_lot_region
        .district
        .lots
        .get_mut(&LotId(1))
        .unwrap()
        .region_id = RegionId(2);
    assert!(matches!(
        validate_alpha_neighborhood(&wrong_lot_region),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));

    let mut duplicate_lot_reference = build_alpha_neighborhood(manifest).unwrap();
    let region_lots = &mut duplicate_lot_reference
        .district
        .regions
        .get_mut(&RegionId(1))
        .unwrap()
        .lot_ids;
    region_lots[1] = region_lots[0];
    assert!(matches!(
        validate_alpha_neighborhood(&duplicate_lot_reference),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));

    let mut unsorted_lot_references = build_alpha_neighborhood(manifest).unwrap();
    unsorted_lot_references
        .district
        .regions
        .get_mut(&RegionId(1))
        .unwrap()
        .lot_ids
        .swap(0, 1);
    assert!(matches!(
        validate_alpha_neighborhood(&unsorted_lot_references),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));

    let mut mismatched_lot_id = build_alpha_neighborhood(manifest).unwrap();
    mismatched_lot_id
        .district
        .lots
        .get_mut(&LotId(1))
        .unwrap()
        .id = LotId(99);
    assert!(matches!(
        validate_alpha_neighborhood(&mismatched_lot_id),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));
}

#[test]
fn neighborhood_validator_rejects_zone_embedded_id_mismatch() {
    let mut fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    fixture.district.zones.get_mut(&ZoneId(1)).unwrap().id = ZoneId(999);

    assert!(matches!(
        validate_alpha_neighborhood(&fixture),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));
}

#[test]
fn neighborhood_validator_rejects_building_embedded_id_mismatch() {
    let mut fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    let building = fixture.district.buildings.values_mut().next().unwrap();
    building.id = BuildingId(999);

    assert!(matches!(
        validate_alpha_neighborhood(&fixture),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));
}

#[test]
fn neighborhood_validator_rejects_building_without_reciprocal_lot_reference() {
    let mut fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    let mut orphan = fixture.district.buildings.values().next().unwrap().clone();
    orphan.id = BuildingId(999);
    fixture.district.buildings.insert(orphan.id, orphan);

    assert!(matches!(
        validate_alpha_neighborhood(&fixture),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));
}

#[test]
fn neighborhood_digest_tracks_seed_but_ignores_streaming_lease_metadata() {
    let baseline = build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    let other_seed = build_alpha_neighborhood(AlphaNeighborhoodManifest {
        seed: 43,
        ..AlphaNeighborhoodManifest::default()
    })
    .unwrap();
    let baseline_digest = alpha_neighborhood_replay_digest(&baseline).unwrap();
    assert_ne!(
        baseline_digest,
        alpha_neighborhood_replay_digest(&other_seed).unwrap()
    );

    let mut changed_residency =
        build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    let _ = changed_residency
        .streaming
        .release_interest(RegionId(1), 20);
    assert_eq!(
        baseline_digest,
        alpha_neighborhood_replay_digest(&changed_residency).unwrap()
    );
}

#[test]
fn neighborhood_save_restore_preserves_topology_placement_and_residency() {
    let fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    let payload = snapshot(
        &fixture.world,
        &fixture.context,
        Some(fixture.district.clone()),
        Some(fixture.streaming.clone()),
    );
    let decoded = decode(&encode(payload).unwrap()).unwrap();
    let restored = restore(decoded).unwrap();

    assert_eq!(restored.world, fixture.world);
    assert_eq!(restored.context.snapshot(), fixture.context.snapshot());
    assert_eq!(restored.district, Some(fixture.district.clone()));
    // Leases are runtime-only (I-12): restore normalizes counts to zero.
    let expected_streaming = {
        let mut normalized = fixture.streaming.clone();
        for lease in normalized.regions.values_mut() {
            lease.lease_count = 0;
        }
        normalized
    };
    assert_eq!(restored.streaming, Some(expected_streaming));
    let restored_fixture = AlphaNeighborhoodFixture {
        manifest: fixture.manifest,
        world: restored.world,
        context: restored.context,
        district: restored.district.unwrap(),
        streaming: restored.streaming.unwrap(),
    };
    validate_alpha_neighborhood(&restored_fixture).unwrap();
}

#[test]
fn neighborhood_compaction_preserves_canonical_placement_and_rebuilds_residency() {
    let fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    let payload = snapshot(
        &fixture.world,
        &fixture.context,
        Some(fixture.district.clone()),
        Some(fixture.streaming.clone()),
    );
    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let materialized = materialize_compacted(&compacted).unwrap();
    assert!(materialized.streaming.is_none());
    let streaming = reconstruct_alpha_neighborhood_streaming(
        materialized.district.as_ref().unwrap(),
        &replatform_simulation::SimulationContext::from_snapshot(materialized.context.clone()),
        1,
        materialized.world.time.tick.0,
    )
    .unwrap();
    let restored_context =
        replatform_simulation::SimulationContext::from_snapshot(materialized.context);
    let restored_fixture = AlphaNeighborhoodFixture {
        manifest: fixture.manifest,
        world: materialized.world,
        context: restored_context,
        district: materialized.district.unwrap(),
        streaming,
    };

    assert_eq!(
        restored_fixture.world.sim_positions,
        fixture.world.sim_positions
    );
    assert_eq!(restored_fixture.context.sim_lots, fixture.context.sim_lots);
    assert_eq!(
        restored_fixture.context.household_homes,
        fixture.context.household_homes
    );
    assert_eq!(restored_fixture.district, fixture.district);
    validate_alpha_neighborhood(&restored_fixture).unwrap();
}

#[test]
fn neighborhood_residency_reconstruction_enforces_region_budget() {
    let fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    assert_eq!(
        reconstruct_alpha_neighborhood_streaming(
            &fixture.district,
            &fixture.context,
            0,
            fixture.world.time.tick.0,
        ),
        Err(AlphaNeighborhoodError::Streaming(
            StreamFailure::BudgetExceeded
        ))
    );
}
