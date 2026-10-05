//! World-owned object identity, capabilities and one-house topology.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct ObjectId(pub u64);

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum WorldObjectKind {
    Fridge,
    Bed,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct WorldObject {
    pub id: ObjectId,
    pub kind: WorldObjectKind,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct CellId(pub u32);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct PortalId(pub u32);

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Portal {
    pub id: PortalId,
    pub from: CellId,
    pub to: CellId,
    pub traversal_ticks: u32,
    pub open: bool,
    pub bidirectional: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct HouseLayout {
    pub portals: Vec<Portal>,
    pub object_cells: BTreeMap<ObjectId, CellId>,
}

impl HouseLayout {
    pub fn cell_neighbors(&self, cell: CellId) -> impl Iterator<Item = Portal> + '_ {
        self.portals.iter().copied().filter(move |portal| {
            portal.open && (portal.from == cell || (portal.bidirectional && portal.to == cell))
        })
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct DistrictId(pub u32);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct RegionId(pub u32);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct LotId(pub u32);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct BuildingId(pub u32);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct ZoneId(pub u32);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct RoadSegmentId(pub u32);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct PublicPlaceId(pub u32);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct MacroLinkId(pub u32);

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ZoneKind {
    Residential,
    Road,
    Public,
    Service,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Lot {
    pub id: LotId,
    pub region_id: RegionId,
    pub building_id: Option<BuildingId>,
    pub public_place_id: Option<PublicPlaceId>,
    pub zone_id: ZoneId,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Building {
    pub id: BuildingId,
    pub lot_id: LotId,
    pub layout: HouseLayout,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Zone {
    pub id: ZoneId,
    pub kind: ZoneKind,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RoadSegment {
    pub id: RoadSegmentId,
    pub from_lot: LotId,
    pub to_lot: LotId,
    pub traversal_ticks: u32,
    pub open: bool,
    pub bidirectional: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct MacroLink {
    pub id: MacroLinkId,
    pub from_lot: LotId,
    pub to_lot: LotId,
    pub traversal_ticks: u32,
    pub open: bool,
    pub bidirectional: bool,
    pub region_id: RegionId,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RegionSnapshot {
    pub id: RegionId,
    pub lot_ids: Vec<LotId>,
    pub macro_link_ids: Vec<MacroLinkId>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct WorldLocation {
    pub region_id: RegionId,
    pub lot_id: LotId,
    pub building_id: Option<BuildingId>,
    pub cell_id: Option<CellId>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct DistrictLayout {
    pub id: Option<DistrictId>,
    pub regions: BTreeMap<RegionId, RegionSnapshot>,
    pub lots: BTreeMap<LotId, Lot>,
    pub buildings: BTreeMap<BuildingId, Building>,
    pub zones: BTreeMap<ZoneId, Zone>,
    pub macro_links: Vec<MacroLink>,
    /// Canonical cells assigned to each lot for cross-lot location validation.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lot_cells: BTreeMap<LotId, Vec<CellId>>,
    pub road_segments: Vec<RoadSegment>,
    pub object_locations: BTreeMap<ObjectId, WorldLocation>,
}

impl DistrictLayout {
    pub fn macro_neighbors(&self, lot_id: LotId) -> impl Iterator<Item = MacroLink> + '_ {
        self.macro_links.iter().copied().filter(move |link| {
            link.open && (link.from_lot == lot_id || (link.bidirectional && link.to_lot == lot_id))
        })
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum RegionResidency {
    Unloaded,
    Requested,
    Loading,
    Loaded,
    Evicting,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RegionLease {
    pub status: RegionResidency,
    pub lease_count: u32,
    pub last_interest_tick: u64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum StreamFailure {
    UnknownRegion,
    BudgetExceeded,
    InvalidTransition,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StreamingState {
    pub budget: usize,
    pub regions: BTreeMap<RegionId, RegionLease>,
}

impl Default for StreamingState {
    fn default() -> Self {
        Self {
            budget: 1,
            regions: BTreeMap::new(),
        }
    }
}

impl StreamingState {
    pub fn loaded_count(&self) -> usize {
        self.regions
            .values()
            .filter(|lease| lease.status == RegionResidency::Loaded)
            .count()
    }

    pub fn is_loaded(&self, region_id: RegionId) -> bool {
        self.regions
            .get(&region_id)
            .is_some_and(|lease| lease.status == RegionResidency::Loaded)
    }

    pub fn request_region(
        &mut self,
        layout: &DistrictLayout,
        region_id: RegionId,
        tick: u64,
    ) -> Result<(), StreamFailure> {
        if !layout.regions.contains_key(&region_id) {
            return Err(StreamFailure::UnknownRegion);
        }
        let lease = self.regions.entry(region_id).or_insert(RegionLease {
            status: RegionResidency::Unloaded,
            lease_count: 0,
            last_interest_tick: tick,
        });
        lease.last_interest_tick = tick;
        match lease.status {
            RegionResidency::Loaded | RegionResidency::Requested | RegionResidency::Loading => {
                return Ok(())
            }
            RegionResidency::Evicting => return Err(StreamFailure::InvalidTransition),
            RegionResidency::Unloaded => {}
        }
        lease.status = RegionResidency::Requested;
        Ok(())
    }

    pub fn complete_load(
        &mut self,
        layout: &DistrictLayout,
        region_id: RegionId,
        tick: u64,
    ) -> Result<(), StreamFailure> {
        if !layout.regions.contains_key(&region_id) {
            return Err(StreamFailure::UnknownRegion);
        }
        if self.loaded_count() >= self.budget && !self.is_loaded(region_id) {
            return Err(StreamFailure::BudgetExceeded);
        }
        let lease = self.regions.entry(region_id).or_insert(RegionLease {
            status: RegionResidency::Unloaded,
            lease_count: 0,
            last_interest_tick: tick,
        });
        if !matches!(lease.status, RegionResidency::Loading) {
            return Err(StreamFailure::InvalidTransition);
        }
        lease.status = RegionResidency::Loaded;
        lease.last_interest_tick = tick;
        Ok(())
    }

    pub fn begin_load(&mut self, region_id: RegionId) -> Result<(), StreamFailure> {
        let Some(lease) = self.regions.get_mut(&region_id) else {
            return Err(StreamFailure::UnknownRegion);
        };
        if lease.status != RegionResidency::Requested {
            return Err(StreamFailure::InvalidTransition);
        }
        lease.status = RegionResidency::Loading;
        Ok(())
    }

    pub fn acquire_interest(
        &mut self,
        layout: &DistrictLayout,
        region_id: RegionId,
        tick: u64,
    ) -> Result<(), StreamFailure> {
        self.request_region(layout, region_id, tick)?;
        if !self.is_loaded(region_id) {
            self.begin_load(region_id)?;
            if let Err(error) = self.complete_load(layout, region_id, tick) {
                // This synchronous acquisition owns the Loading transition. If
                // completion fails, return it to a state that can be retried.
                if let Some(lease) = self.regions.get_mut(&region_id) {
                    if lease.status == RegionResidency::Loading {
                        lease.status = RegionResidency::Requested;
                    }
                }
                return Err(error);
            }
        }
        let Some(lease) = self.regions.get_mut(&region_id) else {
            return Err(StreamFailure::InvalidTransition);
        };
        lease.lease_count = lease.lease_count.saturating_add(1);
        lease.last_interest_tick = tick;
        Ok(())
    }

    pub fn release_interest(&mut self, region_id: RegionId, tick: u64) {
        if let Some(lease) = self.regions.get_mut(&region_id) {
            lease.lease_count = lease.lease_count.saturating_sub(1);
            lease.last_interest_tick = tick;
        }
    }

    pub fn begin_eviction(&mut self, region_id: RegionId) -> Result<(), StreamFailure> {
        let Some(lease) = self.regions.get_mut(&region_id) else {
            return Err(StreamFailure::UnknownRegion);
        };
        if lease.status != RegionResidency::Loaded || lease.lease_count != 0 {
            return Err(StreamFailure::InvalidTransition);
        }
        lease.status = RegionResidency::Evicting;
        Ok(())
    }

    pub fn complete_eviction(
        &mut self,
        region_id: RegionId,
        tick: u64,
    ) -> Result<(), StreamFailure> {
        let Some(lease) = self.regions.get_mut(&region_id) else {
            return Err(StreamFailure::UnknownRegion);
        };
        if lease.status != RegionResidency::Evicting || lease.lease_count != 0 {
            return Err(StreamFailure::InvalidTransition);
        }
        lease.status = RegionResidency::Unloaded;
        lease.last_interest_tick = tick;
        Ok(())
    }

    pub fn evict_unused(&mut self, tick: u64) -> Vec<RegionId> {
        let mut candidates = self
            .regions
            .iter()
            .filter(|(_, lease)| lease.status == RegionResidency::Loaded && lease.lease_count == 0)
            .map(|(id, lease)| (*id, lease.last_interest_tick))
            .collect::<Vec<_>>();
        candidates.sort_by_key(|(region_id, last_tick)| (*last_tick, *region_id));
        let mut evicted = Vec::new();
        while self.loaded_count() > self.budget {
            let Some((region_id, _)) = candidates.first().copied() else {
                break;
            };
            candidates.remove(0);
            if self.begin_eviction(region_id).is_ok()
                && self.complete_eviction(region_id, tick).is_ok()
            {
                evicted.push(region_id);
            }
        }
        evicted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_identity_and_capability_types_are_world_owned() {
        let object = WorldObject {
            id: ObjectId(1),
            kind: WorldObjectKind::Bed,
        };

        assert_eq!(object.id, ObjectId(1));
        assert_eq!(object.kind, WorldObjectKind::Bed);
    }

    #[test]
    fn streaming_is_idempotent_and_evicts_oldest_unleased_region() {
        let layout = DistrictLayout {
            regions: BTreeMap::from([
                (
                    RegionId(1),
                    RegionSnapshot {
                        id: RegionId(1),
                        lot_ids: vec![LotId(1)],
                        macro_link_ids: Vec::new(),
                    },
                ),
                (
                    RegionId(2),
                    RegionSnapshot {
                        id: RegionId(2),
                        lot_ids: vec![LotId(2)],
                        macro_link_ids: Vec::new(),
                    },
                ),
            ]),
            ..DistrictLayout::default()
        };
        let mut streaming = StreamingState {
            budget: 2,
            ..StreamingState::default()
        };

        streaming.acquire_interest(&layout, RegionId(1), 1).unwrap();
        streaming.acquire_interest(&layout, RegionId(1), 2).unwrap();
        streaming.release_interest(RegionId(1), 2);
        streaming.release_interest(RegionId(1), 2);
        streaming.acquire_interest(&layout, RegionId(2), 3).unwrap();
        streaming.release_interest(RegionId(2), 3);

        streaming.budget = 1;
        assert_eq!(streaming.evict_unused(4), vec![RegionId(1)]);
        assert!(!streaming.is_loaded(RegionId(1)));
        assert!(streaming.is_loaded(RegionId(2)));
    }

    #[test]
    fn failed_budgeted_acquisition_can_be_retried_after_capacity_is_freed() {
        let layout = DistrictLayout {
            regions: BTreeMap::from([
                (
                    RegionId(1),
                    RegionSnapshot {
                        id: RegionId(1),
                        lot_ids: vec![LotId(1)],
                        macro_link_ids: Vec::new(),
                    },
                ),
                (
                    RegionId(2),
                    RegionSnapshot {
                        id: RegionId(2),
                        lot_ids: vec![LotId(2)],
                        macro_link_ids: Vec::new(),
                    },
                ),
            ]),
            ..DistrictLayout::default()
        };
        let mut streaming = StreamingState {
            budget: 1,
            ..StreamingState::default()
        };

        streaming.acquire_interest(&layout, RegionId(1), 1).unwrap();
        assert_eq!(
            streaming.acquire_interest(&layout, RegionId(2), 2),
            Err(StreamFailure::BudgetExceeded)
        );
        assert_eq!(
            streaming.regions[&RegionId(2)].status,
            RegionResidency::Requested
        );
        assert_eq!(streaming.regions[&RegionId(2)].lease_count, 0);

        streaming.release_interest(RegionId(1), 3);
        streaming.begin_eviction(RegionId(1)).unwrap();
        streaming.complete_eviction(RegionId(1), 3).unwrap();

        streaming.acquire_interest(&layout, RegionId(2), 4).unwrap();
        assert_eq!(
            streaming.regions[&RegionId(2)].status,
            RegionResidency::Loaded
        );
        assert_eq!(streaming.regions[&RegionId(2)].lease_count, 1);
    }

    #[test]
    fn streaming_exposes_explicit_load_and_eviction_transitions() {
        let layout = DistrictLayout {
            regions: BTreeMap::from([(
                RegionId(1),
                RegionSnapshot {
                    id: RegionId(1),
                    lot_ids: Vec::new(),
                    macro_link_ids: Vec::new(),
                },
            )]),
            ..DistrictLayout::default()
        };
        let mut streaming = StreamingState::default();

        streaming.request_region(&layout, RegionId(1), 1).unwrap();
        assert_eq!(
            streaming.regions[&RegionId(1)].status,
            RegionResidency::Requested
        );
        streaming.begin_load(RegionId(1)).unwrap();
        assert_eq!(
            streaming.regions[&RegionId(1)].status,
            RegionResidency::Loading
        );
        streaming.complete_load(&layout, RegionId(1), 2).unwrap();
        streaming.begin_eviction(RegionId(1)).unwrap();
        assert_eq!(
            streaming.regions[&RegionId(1)].status,
            RegionResidency::Evicting
        );
        streaming.complete_eviction(RegionId(1), 3).unwrap();
        assert_eq!(
            streaming.regions[&RegionId(1)].status,
            RegionResidency::Unloaded
        );
    }
}
