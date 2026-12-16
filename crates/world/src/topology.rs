//! World-owned district topology validation.
//!
//! [`validate_district_layout`] checks the internal consistency of a
//! [`DistrictLayout`] without depending on simulation or application state.
//! Persistence calls it before a layout from a save artifact is accepted.

use std::collections::{BTreeMap, BTreeSet};

use crate::{
    BuildingId, CellId, DistrictLayout, LotId, MacroLinkId, ObjectId, PortalId, RegionId,
    RoadSegmentId, ZoneId,
};

/// First topology inconsistency found in a [`DistrictLayout`].
///
/// Variants carry the identities that disagree so callers can diagnose the
/// artifact instead of only knowing that validation failed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TopologyError {
    /// A zone map key disagrees with the identity stored in the zone.
    ZoneIdentityMismatch { key: ZoneId, embedded: ZoneId },
    /// A building map key disagrees with the identity stored in the building.
    BuildingIdentityMismatch {
        key: BuildingId,
        embedded: BuildingId,
    },
    /// A building references a lot that is absent from the district.
    BuildingUnknownLot { building: BuildingId, lot: LotId },
    /// A lot points at a building that does not point back at that lot.
    LotBuildingOwnershipMismatch { lot: LotId, building: BuildingId },
    /// A lot claims a building that is absent from the district.
    LotUnknownBuilding { lot: LotId, building: BuildingId },
    /// One building declares the same portal identity twice.
    PortalDuplicate {
        building: BuildingId,
        portal: PortalId,
    },
    /// Two different buildings claim the same cell.
    SharedBuildingCell { cell: CellId },
    /// A region map key disagrees with the identity stored in the region.
    RegionIdentityMismatch { key: RegionId, embedded: RegionId },
    /// A region has no lots, so it cannot own anything.
    EmptyRegion { region: RegionId },
    /// A region lists lots out of order or with duplicates.
    RegionLotsNotCanonical { region: RegionId },
    /// A region references a lot that is absent from the district.
    RegionUnknownLot { region: RegionId, lot: LotId },
    /// A region lists a lot whose own region ownership disagrees.
    RegionLotOwnershipMismatch { region: RegionId, lot: LotId },
    /// A region lists the same macro link twice.
    RegionMacroLinkDuplicate { region: RegionId, link: MacroLinkId },
    /// A region references a macro link that is absent from the district.
    RegionUnknownMacroLink { region: RegionId, link: MacroLinkId },
    /// A region references a macro link that has no endpoint in it.
    RegionMacroLinkOutsideEndpoints { region: RegionId, link: MacroLinkId },
    /// A lot map key disagrees with the identity stored in the lot.
    LotIdentityMismatch { key: LotId, embedded: LotId },
    /// A lot references a region that is absent from the district.
    LotUnknownRegion { lot: LotId, region: RegionId },
    /// A lot is not listed by the region it belongs to.
    LotMissingFromRegion { lot: LotId, region: RegionId },
    /// A lot references a zone that is absent from the district.
    LotUnknownZone { lot: LotId, zone: ZoneId },
    /// Two macro links share one identity.
    MacroLinkDuplicate { link: MacroLinkId },
    /// A macro link references a lot that is absent from the district.
    MacroLinkUnknownLot { link: MacroLinkId, lot: LotId },
    /// A macro link references a region that is absent from the district.
    MacroLinkUnknownRegion { link: MacroLinkId, region: RegionId },
    /// An endpoint region does not list the macro link.
    MacroLinkMissingRegionReference { link: MacroLinkId, region: RegionId },
    /// Two road segments share one identity.
    RoadSegmentDuplicate { segment: RoadSegmentId },
    /// A road segment references a lot that is absent from the district.
    RoadSegmentUnknownLot { segment: RoadSegmentId, lot: LotId },
    /// `lot_cells` references a lot that is absent from the district.
    LotCellsUnknownLot { lot: LotId },
    /// A `lot_cells` entry is not sorted or contains duplicates.
    LotCellsNotCanonical { lot: LotId },
    /// One cell is assigned to more than one lot.
    LotCellShared {
        cell: CellId,
        lot: LotId,
        owner: LotId,
    },
    /// `lot_cells` assigns a building cell to a different lot.
    LotCellBelongsToOtherLot {
        cell: CellId,
        lot: LotId,
        owner: LotId,
    },
    /// A building cell is missing from the `lot_cells` entry of its lot.
    BuildingCellOutsideLotCells {
        building: BuildingId,
        lot: LotId,
        cell: CellId,
    },
    /// An object location references a lot that is absent from the district.
    ObjectLocationUnknownLot { object: ObjectId, lot: LotId },
    /// An object location names a region different from its lot's region.
    ObjectLocationRegionMismatch {
        object: ObjectId,
        region: RegionId,
        lot_region: RegionId,
    },
    /// An object location names a building that does not own its lot.
    ObjectLocationBuildingMismatch {
        object: ObjectId,
        building: BuildingId,
        lot: LotId,
    },
    /// An object location names a cell that does not belong to its building.
    ObjectLocationCellMismatch { object: ObjectId, cell: CellId },
    /// An object location outside a building still names a cell.
    ObjectLocationCellWithoutBuilding { object: ObjectId },
}

/// Validates one district layout and returns the first inconsistency.
///
/// The checks are purely structural: map keys must match embedded identities,
/// regions must be non-empty canonical lot owners, lots must reciprocally
/// reference their region, zone and building, macro links and road segments
/// must reference known endpoints and be registered by their endpoint regions,
/// building cells must not be shared across buildings, and `lot_cells` must be
/// canonical per lot and cover the cells of that lot's buildings.
///
/// Cross-document facts (world object existence, Sim positions, household
/// homes, streaming residency) belong to the caller and are not checked here.
pub fn validate_district_layout(layout: &DistrictLayout) -> Result<(), TopologyError> {
    validate_zones(layout)?;
    let building_cells = validate_buildings(layout)?;
    validate_regions(layout)?;
    validate_lots(layout)?;
    validate_macro_links(layout)?;
    validate_road_segments(layout)?;
    validate_lot_cells(layout, &building_cells)?;
    validate_object_locations(layout, &building_cells)?;
    Ok(())
}

fn validate_zones(layout: &DistrictLayout) -> Result<(), TopologyError> {
    for (zone_id, zone) in &layout.zones {
        if zone.id != *zone_id {
            return Err(TopologyError::ZoneIdentityMismatch {
                key: *zone_id,
                embedded: zone.id,
            });
        }
    }
    Ok(())
}

/// Checks building identity/reciprocity and returns `cell -> (lot, building)`.
fn validate_buildings(
    layout: &DistrictLayout,
) -> Result<BTreeMap<CellId, (LotId, BuildingId)>, TopologyError> {
    let mut building_cells = BTreeMap::new();
    for (building_id, building) in &layout.buildings {
        if building.id != *building_id {
            return Err(TopologyError::BuildingIdentityMismatch {
                key: *building_id,
                embedded: building.id,
            });
        }
        let Some(lot) = layout.lots.get(&building.lot_id) else {
            return Err(TopologyError::BuildingUnknownLot {
                building: *building_id,
                lot: building.lot_id,
            });
        };
        if lot.building_id != Some(*building_id) {
            return Err(TopologyError::LotBuildingOwnershipMismatch {
                lot: building.lot_id,
                building: *building_id,
            });
        }
        let mut portal_ids = BTreeSet::new();
        for portal in &building.layout.portals {
            if !portal_ids.insert(portal.id) {
                return Err(TopologyError::PortalDuplicate {
                    building: *building_id,
                    portal: portal.id,
                });
            }
            for cell in [portal.from, portal.to] {
                record_building_cell(&mut building_cells, cell, building.lot_id, *building_id)?;
            }
        }
        for cell in building.layout.object_cells.values() {
            record_building_cell(&mut building_cells, *cell, building.lot_id, *building_id)?;
        }
    }
    Ok(building_cells)
}

fn record_building_cell(
    building_cells: &mut BTreeMap<CellId, (LotId, BuildingId)>,
    cell: CellId,
    lot: LotId,
    building: BuildingId,
) -> Result<(), TopologyError> {
    match building_cells.insert(cell, (lot, building)) {
        Some(owner) if owner != (lot, building) => Err(TopologyError::SharedBuildingCell { cell }),
        _ => Ok(()),
    }
}

fn validate_regions(layout: &DistrictLayout) -> Result<(), TopologyError> {
    for (region_id, region) in &layout.regions {
        if region.id != *region_id {
            return Err(TopologyError::RegionIdentityMismatch {
                key: *region_id,
                embedded: region.id,
            });
        }
        if region.lot_ids.is_empty() {
            return Err(TopologyError::EmptyRegion { region: *region_id });
        }
        if region.lot_ids.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(TopologyError::RegionLotsNotCanonical { region: *region_id });
        }
        for lot_id in &region.lot_ids {
            let Some(lot) = layout.lots.get(lot_id) else {
                return Err(TopologyError::RegionUnknownLot {
                    region: *region_id,
                    lot: *lot_id,
                });
            };
            if lot.id != *lot_id || lot.region_id != *region_id {
                return Err(TopologyError::RegionLotOwnershipMismatch {
                    region: *region_id,
                    lot: *lot_id,
                });
            }
        }
        let mut link_ids = BTreeSet::new();
        for link_id in &region.macro_link_ids {
            if !link_ids.insert(*link_id) {
                return Err(TopologyError::RegionMacroLinkDuplicate {
                    region: *region_id,
                    link: *link_id,
                });
            }
            let Some(link) = layout.macro_links.iter().find(|link| link.id == *link_id) else {
                return Err(TopologyError::RegionUnknownMacroLink {
                    region: *region_id,
                    link: *link_id,
                });
            };
            let endpoint_regions_match = [link.from_lot, link.to_lot]
                .into_iter()
                .filter_map(|lot_id| layout.lots.get(&lot_id))
                .any(|lot| lot.region_id == *region_id);
            if !endpoint_regions_match {
                return Err(TopologyError::RegionMacroLinkOutsideEndpoints {
                    region: *region_id,
                    link: *link_id,
                });
            }
        }
    }
    Ok(())
}

fn validate_lots(layout: &DistrictLayout) -> Result<(), TopologyError> {
    for (lot_id, lot) in &layout.lots {
        if lot.id != *lot_id {
            return Err(TopologyError::LotIdentityMismatch {
                key: *lot_id,
                embedded: lot.id,
            });
        }
        let Some(region) = layout.regions.get(&lot.region_id) else {
            return Err(TopologyError::LotUnknownRegion {
                lot: *lot_id,
                region: lot.region_id,
            });
        };
        if !region.lot_ids.contains(&lot.id) {
            return Err(TopologyError::LotMissingFromRegion {
                lot: *lot_id,
                region: lot.region_id,
            });
        }
        if !layout.zones.contains_key(&lot.zone_id) {
            return Err(TopologyError::LotUnknownZone {
                lot: *lot_id,
                zone: lot.zone_id,
            });
        }
        if let Some(building_id) = lot.building_id {
            let Some(building) = layout.buildings.get(&building_id) else {
                return Err(TopologyError::LotUnknownBuilding {
                    lot: *lot_id,
                    building: building_id,
                });
            };
            if building.lot_id != *lot_id {
                return Err(TopologyError::LotBuildingOwnershipMismatch {
                    lot: *lot_id,
                    building: building_id,
                });
            }
        }
    }
    Ok(())
}

fn validate_macro_links(layout: &DistrictLayout) -> Result<(), TopologyError> {
    let mut link_ids = BTreeSet::new();
    for link in &layout.macro_links {
        if !link_ids.insert(link.id) {
            return Err(TopologyError::MacroLinkDuplicate { link: link.id });
        }
        for lot_id in [link.from_lot, link.to_lot] {
            if !layout.lots.contains_key(&lot_id) {
                return Err(TopologyError::MacroLinkUnknownLot {
                    link: link.id,
                    lot: lot_id,
                });
            }
        }
        if !layout.regions.contains_key(&link.region_id) {
            return Err(TopologyError::MacroLinkUnknownRegion {
                link: link.id,
                region: link.region_id,
            });
        }
        for lot_id in [link.from_lot, link.to_lot] {
            let region = layout.lots[&lot_id].region_id;
            if !layout.regions[&region].macro_link_ids.contains(&link.id) {
                return Err(TopologyError::MacroLinkMissingRegionReference {
                    link: link.id,
                    region,
                });
            }
        }
    }
    Ok(())
}

fn validate_road_segments(layout: &DistrictLayout) -> Result<(), TopologyError> {
    let mut segment_ids = BTreeSet::new();
    for segment in &layout.road_segments {
        if !segment_ids.insert(segment.id) {
            return Err(TopologyError::RoadSegmentDuplicate {
                segment: segment.id,
            });
        }
        for lot_id in [segment.from_lot, segment.to_lot] {
            if !layout.lots.contains_key(&lot_id) {
                return Err(TopologyError::RoadSegmentUnknownLot {
                    segment: segment.id,
                    lot: lot_id,
                });
            }
        }
    }
    Ok(())
}

fn validate_lot_cells(
    layout: &DistrictLayout,
    building_cells: &BTreeMap<CellId, (LotId, BuildingId)>,
) -> Result<(), TopologyError> {
    let mut cell_owners = BTreeMap::new();
    for (lot_id, cells) in &layout.lot_cells {
        if !layout.lots.contains_key(lot_id) {
            return Err(TopologyError::LotCellsUnknownLot { lot: *lot_id });
        }
        if cells.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(TopologyError::LotCellsNotCanonical { lot: *lot_id });
        }
        for cell in cells {
            if let Some(owner) = cell_owners.insert(*cell, *lot_id) {
                return Err(TopologyError::LotCellShared {
                    cell: *cell,
                    lot: *lot_id,
                    owner,
                });
            }
            if let Some((owner, _)) = building_cells.get(cell) {
                if owner != lot_id {
                    return Err(TopologyError::LotCellBelongsToOtherLot {
                        cell: *cell,
                        lot: *lot_id,
                        owner: *owner,
                    });
                }
            }
        }
    }
    for (building_id, building) in &layout.buildings {
        let Some(cells) = layout.lot_cells.get(&building.lot_id) else {
            continue;
        };
        let building_cells = building
            .layout
            .portals
            .iter()
            .flat_map(|portal| [portal.from, portal.to])
            .chain(building.layout.object_cells.values().copied());
        for cell in building_cells {
            if !cells.contains(&cell) {
                return Err(TopologyError::BuildingCellOutsideLotCells {
                    building: *building_id,
                    lot: building.lot_id,
                    cell,
                });
            }
        }
    }
    Ok(())
}

fn validate_object_locations(
    layout: &DistrictLayout,
    building_cells: &BTreeMap<CellId, (LotId, BuildingId)>,
) -> Result<(), TopologyError> {
    for (object_id, location) in &layout.object_locations {
        let Some(lot) = layout.lots.get(&location.lot_id) else {
            return Err(TopologyError::ObjectLocationUnknownLot {
                object: *object_id,
                lot: location.lot_id,
            });
        };
        if location.region_id != lot.region_id {
            return Err(TopologyError::ObjectLocationRegionMismatch {
                object: *object_id,
                region: location.region_id,
                lot_region: lot.region_id,
            });
        }
        match location.building_id {
            Some(building_id) => {
                if lot.building_id != Some(building_id) {
                    return Err(TopologyError::ObjectLocationBuildingMismatch {
                        object: *object_id,
                        building: building_id,
                        lot: location.lot_id,
                    });
                }
                if let Some(cell) = location.cell_id {
                    if building_cells.get(&cell) != Some(&(location.lot_id, building_id)) {
                        return Err(TopologyError::ObjectLocationCellMismatch {
                            object: *object_id,
                            cell,
                        });
                    }
                }
            }
            None => {
                if location.cell_id.is_some() {
                    return Err(TopologyError::ObjectLocationCellWithoutBuilding {
                        object: *object_id,
                    });
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Building, DistrictId, HouseLayout, Lot, MacroLink, Portal, RegionSnapshot, RoadSegment,
        WorldLocation, Zone, ZoneKind,
    };

    fn valid_layout() -> DistrictLayout {
        let region = RegionId(1);
        let zone = ZoneId(1);
        let lot = LotId(1);
        let building = BuildingId(1);
        DistrictLayout {
            id: Some(DistrictId(1)),
            regions: BTreeMap::from([(
                region,
                RegionSnapshot {
                    id: region,
                    lot_ids: vec![lot],
                    macro_link_ids: vec![MacroLinkId(1)],
                },
            )]),
            lots: BTreeMap::from([(
                lot,
                Lot {
                    id: lot,
                    region_id: region,
                    building_id: Some(building),
                    public_place_id: None,
                    zone_id: zone,
                },
            )]),
            buildings: BTreeMap::from([(
                building,
                Building {
                    id: building,
                    lot_id: lot,
                    layout: HouseLayout {
                        portals: vec![Portal {
                            id: PortalId(1),
                            from: CellId(1),
                            to: CellId(2),
                            traversal_ticks: 1,
                            open: true,
                            bidirectional: true,
                        }],
                        object_cells: BTreeMap::from([(ObjectId(1), CellId(2))]),
                    },
                },
            )]),
            zones: BTreeMap::from([(
                zone,
                Zone {
                    id: zone,
                    kind: ZoneKind::Residential,
                },
            )]),
            macro_links: vec![MacroLink {
                id: MacroLinkId(1),
                from_lot: lot,
                to_lot: lot,
                traversal_ticks: 1,
                open: true,
                bidirectional: true,
                region_id: region,
            }],
            lot_cells: BTreeMap::from([(lot, vec![CellId(1), CellId(2)])]),
            road_segments: vec![RoadSegment {
                id: RoadSegmentId(1),
                from_lot: lot,
                to_lot: lot,
                traversal_ticks: 1,
                open: true,
                bidirectional: true,
            }],
            object_locations: BTreeMap::from([(
                ObjectId(1),
                WorldLocation {
                    region_id: region,
                    lot_id: lot,
                    building_id: Some(building),
                    cell_id: Some(CellId(1)),
                },
            )]),
        }
    }

    /// Adds a second residential lot and building to the valid layout.
    fn with_second_building(mut layout: DistrictLayout) -> DistrictLayout {
        layout
            .regions
            .get_mut(&RegionId(1))
            .unwrap()
            .lot_ids
            .push(LotId(2));
        layout.lots.insert(
            LotId(2),
            Lot {
                id: LotId(2),
                region_id: RegionId(1),
                building_id: Some(BuildingId(2)),
                public_place_id: None,
                zone_id: ZoneId(1),
            },
        );
        layout.buildings.insert(
            BuildingId(2),
            Building {
                id: BuildingId(2),
                lot_id: LotId(2),
                layout: HouseLayout {
                    portals: vec![Portal {
                        id: PortalId(1),
                        from: CellId(3),
                        to: CellId(4),
                        traversal_ticks: 1,
                        open: true,
                        bidirectional: true,
                    }],
                    object_cells: BTreeMap::new(),
                },
            },
        );
        layout
    }

    #[test]
    fn validator_accepts_consistent_districts() {
        assert_eq!(validate_district_layout(&valid_layout()), Ok(()));
        assert_eq!(validate_district_layout(&DistrictLayout::default()), Ok(()));
    }

    #[test]
    fn validator_rejects_region_and_lot_inconsistencies() {
        let mut layout = valid_layout();
        layout.regions.get_mut(&RegionId(1)).unwrap().id = RegionId(2);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::RegionIdentityMismatch {
                key: RegionId(1),
                embedded: RegionId(2)
            })
        );

        let mut layout = valid_layout();
        layout
            .regions
            .get_mut(&RegionId(1))
            .unwrap()
            .lot_ids
            .clear();
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::EmptyRegion {
                region: RegionId(1)
            })
        );

        let mut layout = valid_layout();
        layout
            .regions
            .get_mut(&RegionId(1))
            .unwrap()
            .lot_ids
            .push(LotId(1));
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::RegionLotsNotCanonical {
                region: RegionId(1)
            })
        );

        let mut layout = valid_layout();
        layout.regions.get_mut(&RegionId(1)).unwrap().lot_ids = vec![LotId(9)];
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::RegionUnknownLot {
                region: RegionId(1),
                lot: LotId(9)
            })
        );

        let mut layout = valid_layout();
        layout.lots.get_mut(&LotId(1)).unwrap().region_id = RegionId(2);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::RegionLotOwnershipMismatch {
                region: RegionId(1),
                lot: LotId(1)
            })
        );

        let mut layout = valid_layout();
        layout.regions.clear();
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::LotUnknownRegion {
                lot: LotId(1),
                region: RegionId(1)
            })
        );

        let mut layout = valid_layout();
        layout.lots.insert(
            LotId(2),
            Lot {
                id: LotId(2),
                region_id: RegionId(1),
                building_id: None,
                public_place_id: None,
                zone_id: ZoneId(1),
            },
        );
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::LotMissingFromRegion {
                lot: LotId(2),
                region: RegionId(1)
            })
        );

        let mut layout = valid_layout();
        layout.lots.get_mut(&LotId(1)).unwrap().zone_id = ZoneId(9);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::LotUnknownZone {
                lot: LotId(1),
                zone: ZoneId(9)
            })
        );

        let mut layout = valid_layout();
        layout.zones.get_mut(&ZoneId(1)).unwrap().id = ZoneId(2);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::ZoneIdentityMismatch {
                key: ZoneId(1),
                embedded: ZoneId(2)
            })
        );

        let mut layout = valid_layout();
        layout.lots.insert(
            LotId(2),
            Lot {
                id: LotId(3),
                region_id: RegionId(1),
                building_id: None,
                public_place_id: None,
                zone_id: ZoneId(1),
            },
        );
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::LotIdentityMismatch {
                key: LotId(2),
                embedded: LotId(3)
            })
        );
    }

    #[test]
    fn validator_rejects_macro_link_and_road_segment_inconsistencies() {
        let mut layout = valid_layout();
        layout
            .regions
            .get_mut(&RegionId(1))
            .unwrap()
            .macro_link_ids
            .push(MacroLinkId(9));
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::RegionUnknownMacroLink {
                region: RegionId(1),
                link: MacroLinkId(9)
            })
        );

        let mut layout = valid_layout();
        layout
            .regions
            .get_mut(&RegionId(1))
            .unwrap()
            .macro_link_ids
            .push(MacroLinkId(1));
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::RegionMacroLinkDuplicate {
                region: RegionId(1),
                link: MacroLinkId(1)
            })
        );

        let mut layout = valid_layout();
        layout.regions.insert(
            RegionId(2),
            RegionSnapshot {
                id: RegionId(2),
                lot_ids: vec![LotId(2)],
                macro_link_ids: vec![MacroLinkId(1)],
            },
        );
        layout.lots.insert(
            LotId(2),
            Lot {
                id: LotId(2),
                region_id: RegionId(2),
                building_id: None,
                public_place_id: None,
                zone_id: ZoneId(1),
            },
        );
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::RegionMacroLinkOutsideEndpoints {
                region: RegionId(2),
                link: MacroLinkId(1)
            })
        );

        let mut layout = valid_layout();
        layout
            .regions
            .get_mut(&RegionId(1))
            .unwrap()
            .macro_link_ids
            .clear();
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::MacroLinkMissingRegionReference {
                link: MacroLinkId(1),
                region: RegionId(1)
            })
        );

        let mut layout = valid_layout();
        layout.macro_links.push(layout.macro_links[0]);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::MacroLinkDuplicate {
                link: MacroLinkId(1)
            })
        );

        let mut layout = valid_layout();
        layout.macro_links[0].from_lot = LotId(9);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::MacroLinkUnknownLot {
                link: MacroLinkId(1),
                lot: LotId(9)
            })
        );

        let mut layout = valid_layout();
        layout.macro_links[0].region_id = RegionId(9);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::MacroLinkUnknownRegion {
                link: MacroLinkId(1),
                region: RegionId(9)
            })
        );

        let mut layout = valid_layout();
        layout.road_segments.push(layout.road_segments[0]);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::RoadSegmentDuplicate {
                segment: RoadSegmentId(1)
            })
        );

        let mut layout = valid_layout();
        layout.road_segments[0].to_lot = LotId(9);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::RoadSegmentUnknownLot {
                segment: RoadSegmentId(1),
                lot: LotId(9)
            })
        );
    }

    #[test]
    fn validator_rejects_building_portal_and_cell_inconsistencies() {
        let mut layout = valid_layout();
        layout.buildings.get_mut(&BuildingId(1)).unwrap().id = BuildingId(2);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::BuildingIdentityMismatch {
                key: BuildingId(1),
                embedded: BuildingId(2)
            })
        );

        let mut layout = valid_layout();
        layout.buildings.get_mut(&BuildingId(1)).unwrap().lot_id = LotId(9);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::BuildingUnknownLot {
                building: BuildingId(1),
                lot: LotId(9)
            })
        );

        let mut layout = valid_layout();
        layout.lots.get_mut(&LotId(1)).unwrap().building_id = None;
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::LotBuildingOwnershipMismatch {
                lot: LotId(1),
                building: BuildingId(1)
            })
        );

        let mut layout = valid_layout();
        layout.buildings.clear();
        layout.lots.get_mut(&LotId(1)).unwrap().building_id = Some(BuildingId(9));
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::LotUnknownBuilding {
                lot: LotId(1),
                building: BuildingId(9)
            })
        );

        let mut layout = valid_layout();
        let portal = layout.buildings[&BuildingId(1)].layout.portals[0];
        layout
            .buildings
            .get_mut(&BuildingId(1))
            .unwrap()
            .layout
            .portals
            .push(portal);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::PortalDuplicate {
                building: BuildingId(1),
                portal: PortalId(1)
            })
        );

        let mut layout = with_second_building(valid_layout());
        layout
            .buildings
            .get_mut(&BuildingId(2))
            .unwrap()
            .layout
            .portals[0]
            .from = CellId(1);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::SharedBuildingCell { cell: CellId(1) })
        );

        let mut layout = valid_layout();
        layout.lot_cells.insert(LotId(9), vec![CellId(50)]);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::LotCellsUnknownLot { lot: LotId(9) })
        );

        let mut layout = valid_layout();
        layout
            .lot_cells
            .insert(LotId(1), vec![CellId(2), CellId(1)]);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::LotCellsNotCanonical { lot: LotId(1) })
        );

        let mut layout = with_second_building(valid_layout());
        layout.lot_cells.insert(LotId(2), vec![CellId(1)]);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::LotCellShared {
                cell: CellId(1),
                lot: LotId(2),
                owner: LotId(1)
            })
        );

        let mut layout = with_second_building(valid_layout());
        layout.lot_cells.clear();
        layout.lot_cells.insert(LotId(2), vec![CellId(1)]);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::LotCellBelongsToOtherLot {
                cell: CellId(1),
                lot: LotId(2),
                owner: LotId(1)
            })
        );

        let mut layout = valid_layout();
        layout.lot_cells.insert(LotId(1), vec![CellId(1)]);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::BuildingCellOutsideLotCells {
                building: BuildingId(1),
                lot: LotId(1),
                cell: CellId(2)
            })
        );
    }

    #[test]
    fn validator_rejects_object_location_inconsistencies() {
        let mut layout = valid_layout();
        layout
            .object_locations
            .get_mut(&ObjectId(1))
            .unwrap()
            .lot_id = LotId(9);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::ObjectLocationUnknownLot {
                object: ObjectId(1),
                lot: LotId(9)
            })
        );

        let mut layout = valid_layout();
        layout
            .object_locations
            .get_mut(&ObjectId(1))
            .unwrap()
            .region_id = RegionId(9);
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::ObjectLocationRegionMismatch {
                object: ObjectId(1),
                region: RegionId(9),
                lot_region: RegionId(1)
            })
        );

        let mut layout = valid_layout();
        layout
            .object_locations
            .get_mut(&ObjectId(1))
            .unwrap()
            .building_id = Some(BuildingId(9));
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::ObjectLocationBuildingMismatch {
                object: ObjectId(1),
                building: BuildingId(9),
                lot: LotId(1)
            })
        );

        let mut layout = valid_layout();
        layout
            .object_locations
            .get_mut(&ObjectId(1))
            .unwrap()
            .cell_id = Some(CellId(99));
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::ObjectLocationCellMismatch {
                object: ObjectId(1),
                cell: CellId(99)
            })
        );

        let mut layout = valid_layout();
        layout
            .object_locations
            .get_mut(&ObjectId(1))
            .unwrap()
            .building_id = None;
        assert_eq!(
            validate_district_layout(&layout),
            Err(TopologyError::ObjectLocationCellWithoutBuilding {
                object: ObjectId(1)
            })
        );

        let mut layout = valid_layout();
        let location = layout.object_locations.get_mut(&ObjectId(1)).unwrap();
        location.building_id = None;
        location.cell_id = None;
        assert_eq!(validate_district_layout(&layout), Ok(()));
    }
}
