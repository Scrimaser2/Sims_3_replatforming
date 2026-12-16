use super::*;
use replatform_simulation::{HouseholdId, LotId};
use replatform_world::{DistrictLayout, Lot, RegionId, ZoneId};

#[test]
fn save_and_compaction_roundtrip_preserve_household_home_reference() {
    let (world, mut context) = fixture();
    context.household_homes.insert(HouseholdId(1), LotId(7));
    let district = DistrictLayout {
        regions: [(
            RegionId(1),
            replatform_world::RegionSnapshot {
                id: RegionId(1),
                lot_ids: vec![LotId(7)],
                macro_link_ids: Vec::new(),
            },
        )]
        .into_iter()
        .collect(),
        lots: [(
            LotId(7),
            Lot {
                id: LotId(7),
                region_id: RegionId(1),
                building_id: None,
                public_place_id: None,
                zone_id: ZoneId(1),
            },
        )]
        .into_iter()
        .collect(),
        zones: [(
            ZoneId(1),
            replatform_world::Zone {
                id: ZoneId(1),
                kind: replatform_world::ZoneKind::Residential,
            },
        )]
        .into_iter()
        .collect(),
        ..DistrictLayout::default()
    };
    let payload = snapshot(&world, &context, Some(district), None);

    let restored = restore(decode(&encode(payload.clone()).unwrap()).unwrap()).unwrap();
    assert_eq!(restored.context.household_homes, context.household_homes);

    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let materialized =
        materialize_compacted(&decode_compacted(&encode_compacted(&compacted).unwrap()).unwrap())
            .unwrap();
    assert_eq!(
        materialized.context.household_homes,
        context.household_homes
    );
}

#[test]
fn save_validation_rejects_home_lot_missing_from_district() {
    let (world, mut context) = fixture();
    context.household_homes.insert(HouseholdId(1), LotId(404));
    let payload = snapshot(&world, &context, Some(DistrictLayout::default()), None);

    assert!(matches!(
        encode(payload),
        Err(SaveError::InvalidPayload(message)) if message.contains("UnknownHomeLot")
    ));
}

#[test]
fn district_layout_defaults_missing_lot_cells_for_legacy_save_data() {
    let legacy_layout = r#"{
        "id": null,
        "regions": {},
        "lots": {},
        "buildings": {},
        "zones": {},
        "macro_links": [],
        "road_segments": [],
        "object_locations": {}
    }"#;

    let decoded: DistrictLayout = serde_json::from_str(legacy_layout).unwrap();

    assert!(decoded.lot_cells.is_empty());
    let encoded = serde_json::to_value(DistrictLayout::default()).unwrap();
    assert!(encoded.get("lot_cells").is_none());
}
