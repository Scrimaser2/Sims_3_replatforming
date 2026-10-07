use super::{
    has_valid_final_locations, install_public_route, streaming_lease_counts_match_baseline,
};
use crate::{build_alpha_neighborhood, AlphaNeighborhoodManifest};
use replatform_world::{CellId, LotId};

fn fixture_with_routes() -> crate::AlphaNeighborhoodFixture {
    let mut fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest::default())
        .expect("default neighborhood fixture should build");
    install_public_route(&mut fixture.district, &fixture.context)
        .expect("public routes should be installed for every household");
    fixture
}

#[test]
fn final_location_validation_rejects_missing_lot_mapping_and_unassigned_cell() {
    let mut fixture = fixture_with_routes();
    assert!(has_valid_final_locations(
        &fixture.world,
        &fixture.context,
        &fixture.district
    ));

    let sim_id = fixture.world.sims[0].id;
    let home = fixture.context.sim_lots[&sim_id];
    fixture.context.sim_lots.remove(&sim_id);
    assert!(!has_valid_final_locations(
        &fixture.world,
        &fixture.context,
        &fixture.district
    ));

    fixture.context.sim_lots.insert(sim_id, LotId(u32::MAX));
    assert!(!has_valid_final_locations(
        &fixture.world,
        &fixture.context,
        &fixture.district
    ));

    fixture.context.sim_lots.insert(sim_id, home);
    fixture.world.sim_positions.insert(sim_id, CellId(u32::MAX));
    assert!(!has_valid_final_locations(
        &fixture.world,
        &fixture.context,
        &fixture.district
    ));
}

#[test]
fn streaming_lease_validation_rejects_counts_above_fixture_baseline() {
    let mut fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest::default())
        .expect("default neighborhood fixture should build");
    let expected = fixture
        .streaming
        .regions
        .iter()
        .map(|(region, lease)| (*region, lease.lease_count))
        .collect();
    assert!(streaming_lease_counts_match_baseline(
        &fixture.streaming,
        &expected
    ));

    let region = *fixture
        .streaming
        .regions
        .keys()
        .next()
        .expect("fixture should retain a loaded Sim region");
    let lease = fixture
        .streaming
        .regions
        .get_mut(&region)
        .expect("selected region should remain present");
    lease.lease_count = lease.lease_count.saturating_add(1);
    assert!(!streaming_lease_counts_match_baseline(
        &fixture.streaming,
        &expected
    ));

    fixture.streaming.regions.remove(&region);
    assert!(!streaming_lease_counts_match_baseline(
        &fixture.streaming,
        &expected
    ));
}
