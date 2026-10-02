use crate::{
    build_alpha_neighborhood, validate_alpha_neighborhood, AlphaNeighborhoodError,
    AlphaNeighborhoodManifest,
};
use replatform_simulation::SimId;
use replatform_world::{
    BuildingId, CellId, LotId, MacroLink, MacroLinkId, ObjectId, RegionId, RoadSegment,
    RoadSegmentId, WorldLocation, WorldObject, WorldObjectKind,
};

#[test]
fn neighborhood_validator_rejects_dangling_and_inconsistent_macro_links() {
    let mut unknown_region_reference =
        build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    unknown_region_reference
        .district
        .regions
        .get_mut(&RegionId(1))
        .unwrap()
        .macro_link_ids
        .push(MacroLinkId(99));
    assert!(matches!(
        validate_alpha_neighborhood(&unknown_region_reference),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));

    let mut unknown_endpoint =
        build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    unknown_endpoint
        .district
        .regions
        .get_mut(&RegionId(1))
        .unwrap()
        .macro_link_ids
        .push(MacroLinkId(1));
    unknown_endpoint.district.macro_links.push(MacroLink {
        id: MacroLinkId(1),
        from_lot: LotId(99),
        to_lot: LotId(4),
        traversal_ticks: 1,
        open: true,
        bidirectional: true,
        region_id: RegionId(1),
    });
    assert!(matches!(
        validate_alpha_neighborhood(&unknown_endpoint),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));

    let mut unknown_link_region =
        build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    unknown_link_region
        .district
        .regions
        .get_mut(&RegionId(1))
        .unwrap()
        .macro_link_ids
        .push(MacroLinkId(1));
    unknown_link_region.district.macro_links.push(MacroLink {
        id: MacroLinkId(1),
        from_lot: LotId(1),
        to_lot: LotId(4),
        traversal_ticks: 1,
        open: true,
        bidirectional: true,
        region_id: RegionId(99),
    });
    assert!(matches!(
        validate_alpha_neighborhood(&unknown_link_region),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));

    let mut missing_reciprocal_region_reference =
        build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    missing_reciprocal_region_reference
        .district
        .macro_links
        .push(MacroLink {
            id: MacroLinkId(1),
            from_lot: LotId(1),
            to_lot: LotId(4),
            traversal_ticks: 1,
            open: true,
            bidirectional: true,
            region_id: RegionId(1),
        });
    assert!(matches!(
        validate_alpha_neighborhood(&missing_reciprocal_region_reference),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));
}

#[test]
fn neighborhood_validator_rejects_duplicate_or_dangling_road_segments() {
    let mut unknown_endpoint =
        build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    unknown_endpoint.district.road_segments.push(RoadSegment {
        id: RoadSegmentId(1),
        from_lot: LotId(1),
        to_lot: LotId(99),
        traversal_ticks: 1,
        open: true,
        bidirectional: true,
    });
    assert!(matches!(
        validate_alpha_neighborhood(&unknown_endpoint),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));

    let mut duplicate_id = build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    duplicate_id.district.road_segments = vec![
        RoadSegment {
            id: RoadSegmentId(1),
            from_lot: LotId(1),
            to_lot: LotId(4),
            traversal_ticks: 1,
            open: true,
            bidirectional: true,
        },
        RoadSegment {
            id: RoadSegmentId(1),
            from_lot: LotId(2),
            to_lot: LotId(4),
            traversal_ticks: 1,
            open: true,
            bidirectional: true,
        },
    ];
    assert!(matches!(
        validate_alpha_neighborhood(&duplicate_id),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));
}

#[test]
fn neighborhood_validator_checks_object_location_identity_and_topology() {
    let valid_object_location = valid_object_location_fixture();
    validate_alpha_neighborhood(&valid_object_location).unwrap();

    let mut unknown_object =
        build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    unknown_object.world.objects.push(WorldObject {
        id: ObjectId(1),
        kind: WorldObjectKind::Fridge,
    });
    unknown_object.district.object_locations.insert(
        ObjectId(99),
        WorldLocation {
            region_id: RegionId(1),
            lot_id: LotId(1),
            building_id: Some(BuildingId(1)),
            cell_id: Some(unknown_object.world.sim_positions[&SimId(1)]),
        },
    );
    assert!(matches!(
        validate_alpha_neighborhood(&unknown_object),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));

    let mut mismatched_location = valid_object_location;
    mismatched_location
        .district
        .object_locations
        .get_mut(&ObjectId(1))
        .unwrap()
        .region_id = RegionId(99);
    assert!(matches!(
        validate_alpha_neighborhood(&mismatched_location),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));

    let mut unknown_lot = valid_object_location_fixture();
    unknown_lot
        .district
        .object_locations
        .get_mut(&ObjectId(1))
        .unwrap()
        .lot_id = LotId(99);
    assert!(matches!(
        validate_alpha_neighborhood(&unknown_lot),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));

    let mut unknown_building = valid_object_location_fixture();
    unknown_building
        .district
        .object_locations
        .get_mut(&ObjectId(1))
        .unwrap()
        .building_id = Some(BuildingId(99));
    assert!(matches!(
        validate_alpha_neighborhood(&unknown_building),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));

    let mut unknown_cell = valid_object_location_fixture();
    unknown_cell
        .district
        .object_locations
        .get_mut(&ObjectId(1))
        .unwrap()
        .cell_id = Some(CellId(999));
    assert!(matches!(
        validate_alpha_neighborhood(&unknown_cell),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));
}

#[test]
fn neighborhood_validator_rejects_duplicate_world_object_ids_with_locations() {
    let mut fixture = valid_object_location_fixture();
    fixture.world.objects.push(WorldObject {
        id: ObjectId(1),
        kind: WorldObjectKind::Fridge,
    });

    assert!(matches!(
        validate_alpha_neighborhood(&fixture),
        Err(AlphaNeighborhoodError::InvalidState(_))
    ));
}

fn valid_object_location_fixture() -> crate::AlphaNeighborhoodFixture {
    let mut fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest::default()).unwrap();
    fixture.world.objects.push(WorldObject {
        id: ObjectId(1),
        kind: WorldObjectKind::Fridge,
    });
    fixture.district.object_locations.insert(
        ObjectId(1),
        WorldLocation {
            region_id: RegionId(1),
            lot_id: LotId(1),
            building_id: Some(BuildingId(1)),
            cell_id: Some(fixture.world.sim_positions[&SimId(1)]),
        },
    );
    fixture
}
