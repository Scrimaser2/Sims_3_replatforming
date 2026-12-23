//! World-owned object identity, capabilities and one-house topology.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod topology;
pub use topology::*;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct ObjectId(pub u64);

/// Stable identity of one affordance offered by world objects.
///
/// `world` owns only the identity type: what an affordance means, how long it
/// takes and which needs it restores belongs to `simulation`.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct AffordanceId(pub u32);

/// Authored object catalog of one home.
///
/// The variant order is canonical and used by projections and diagnostics.
/// Object kinds carry no need semantics: static slot capacity is the only
/// behavior `world` owns.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub enum WorldObjectKind {
    Fridge,
    DiningTable,
    Bed,
    Toilet,
    Shower,
    Bath,
    Sink,
    Sofa,
    Tv,
    Desk,
    Crib,
    ToyBox,
}

impl WorldObjectKind {
    /// Every authored kind in canonical order.
    pub const ALL: [Self; 12] = [
        Self::Fridge,
        Self::DiningTable,
        Self::Bed,
        Self::Toilet,
        Self::Shower,
        Self::Bath,
        Self::Sink,
        Self::Sofa,
        Self::Tv,
        Self::Desk,
        Self::Crib,
        Self::ToyBox,
    ];

    /// Static number of Sims that can use the object at the same time.
    ///
    /// Shared objects (dining table, sofa, TV, toy box) allow a small group;
    /// everything else is single-user. Runtime slot occupancy is owned by
    /// `simulation` and never persisted separately.
    pub const fn static_slots(self) -> u16 {
        match self {
            Self::DiningTable => 4,
            Self::Sofa | Self::Tv | Self::ToyBox => 2,
            Self::Fridge
            | Self::Bed
            | Self::Toilet
            | Self::Shower
            | Self::Bath
            | Self::Sink
            | Self::Desk
            | Self::Crib => 1,
        }
    }

    /// Human-readable name used by projections and diagnostics.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fridge => "Fridge",
            Self::DiningTable => "Dining table",
            Self::Bed => "Bed",
            Self::Toilet => "Toilet",
            Self::Shower => "Shower",
            Self::Bath => "Bath",
            Self::Sink => "Sink",
            Self::Sofa => "Sofa",
            Self::Tv => "TV",
            Self::Desk => "Desk",
            Self::Crib => "Crib",
            Self::ToyBox => "Toy box",
        }
    }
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

/// Residency and runtime interest for one region.
///
/// `status` is the persisted residency picture and survives a save/restore.
/// `lease_count` counts live runtime interests: it has no persisted owner, so
/// it is not authoritative across a process boundary and restore normalizes it
/// to zero (TASK-098 I-12). Owners re-acquire interest after restore.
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
    /// A release was attempted for a region with no live interest to give
    /// back. The failed release does not mutate the region: a double or
    /// foreign release cannot silently steal another owner's lease by
    /// driving the count below the leases that are actually outstanding.
    LeaseUnderflow,
}

/// Move-only capability proving one live interest in a region.
///
/// Tokens are minted only by [`StreamingState::acquire_interest_token`],
/// cannot be constructed or copied by callers, and are bound to the region
/// they were acquired for: releasing a token can only ever decrement that
/// region. Consuming the token on release makes a second release of the
/// same interest a compile-time impossibility rather than a runtime
/// double-free.
///
/// A token must be released with
/// [`StreamingState::release_interest_token`] before the lease is dropped
/// by other means. Mixing the anonymous
/// [`StreamingState::release_interest`] path with an outstanding token for
/// the same region can drain the count underneath the token; the token
/// release then fails with [`StreamFailure::LeaseUnderflow`] instead of
/// stealing a later lease. Forgetting/leaking a token leaves its lease
/// count in place, which blocks eviction of the region.
#[derive(Debug)]
pub struct InterestToken {
    region_id: RegionId,
    acquired_tick: u64,
    lease_count_at_acquire: u32,
}

impl InterestToken {
    /// Region this interest was acquired for.
    pub fn region_id(&self) -> RegionId {
        self.region_id
    }

    /// Tick at which the interest was acquired.
    pub fn acquired_tick(&self) -> u64 {
        self.acquired_tick
    }

    /// Live lease count of the region immediately after this acquisition.
    pub fn lease_count_at_acquire(&self) -> u32 {
        self.lease_count_at_acquire
    }
}

/// Persisted streaming residency over a [`DistrictLayout`].
///
/// Residency (`RegionLease::status`) is saved and restored, but leases are
/// runtime ownership: restore resets every `lease_count` to zero so a new
/// process does not inherit interests whose owners no longer exist.
///
/// A restored transient residency (`Loading`/`Evicting`) never strands a
/// region: [`StreamingState::normalize_after_restore`] resolves every
/// transient status deterministically, and [`StreamingState::acquire_interest`]
/// completes a zero-lease `Evicting` region and a `Loading` region on its
/// own. Completed evictions remove the region entry entirely, so the map
/// stays bounded by the regions of the layout (plus in-flight requests).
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
        // Do not insert an entry for a region that never began loading: a
        // stray Unloaded entry would linger in the map forever.
        let Some(lease) = self.regions.get_mut(&region_id) else {
            return Err(StreamFailure::InvalidTransition);
        };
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

    /// Acquires one interest in a region, loading it synchronously if needed.
    ///
    /// Restored transient states are resolved instead of stranding the
    /// region: a `Loading` region is completed by this call, and a
    /// zero-lease `Evicting` region first completes its eviction and then
    /// loads again. An `Evicting` region that still carries leases is
    /// rejected with [`StreamFailure::InvalidTransition`] without mutating
    /// it. When the budget is full, the oldest unleased loaded region is
    /// evicted to make room; if no region can be evicted the call fails
    /// with [`StreamFailure::BudgetExceeded`] and the target is left in
    /// `Requested`, ready to retry.
    pub fn acquire_interest(
        &mut self,
        layout: &DistrictLayout,
        region_id: RegionId,
        tick: u64,
    ) -> Result<(), StreamFailure> {
        if !layout.regions.contains_key(&region_id) {
            return Err(StreamFailure::UnknownRegion);
        }
        if let Some(lease) = self.regions.get(&region_id) {
            if lease.status == RegionResidency::Evicting {
                if lease.lease_count != 0 {
                    return Err(StreamFailure::InvalidTransition);
                }
                self.complete_eviction(region_id, tick)?;
            }
        }
        if !self.is_loaded(region_id) {
            let is_loading = matches!(
                self.regions.get(&region_id).map(|lease| lease.status),
                Some(RegionResidency::Loading)
            );
            if !is_loading {
                self.request_region(layout, region_id, tick)?;
                self.begin_load(region_id)?;
            }
            if let Err(error) = self.complete_load_with_room(layout, region_id, tick) {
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
        lease.lease_count = lease
            .lease_count
            .checked_add(1)
            .ok_or(StreamFailure::InvalidTransition)?;
        lease.last_interest_tick = tick;
        Ok(())
    }

    fn complete_load_with_room(
        &mut self,
        layout: &DistrictLayout,
        region_id: RegionId,
        tick: u64,
    ) -> Result<(), StreamFailure> {
        match self.complete_load(layout, region_id, tick) {
            Err(StreamFailure::BudgetExceeded) => {
                self.evict_oldest_unused_region(tick, Some(region_id));
                self.complete_load(layout, region_id, tick)
            }
            result => result,
        }
    }

    /// Acquires an interest and returns the [`InterestToken`] that owns it.
    ///
    /// The token is the owner-aware release handle: pass it to
    /// [`StreamingState::release_interest_token`] to give the interest back.
    pub fn acquire_interest_token(
        &mut self,
        layout: &DistrictLayout,
        region_id: RegionId,
        tick: u64,
    ) -> Result<InterestToken, StreamFailure> {
        self.acquire_interest(layout, region_id, tick)?;
        let lease_count_at_acquire = self
            .regions
            .get(&region_id)
            .map(|lease| lease.lease_count)
            .ok_or(StreamFailure::InvalidTransition)?;
        Ok(InterestToken {
            region_id,
            acquired_tick: tick,
            lease_count_at_acquire,
        })
    }

    /// Releases the interest owned by `token`, consuming it.
    ///
    /// The token is bound to its region, so it can never decrement a
    /// different region's leases. If the region's live count has already
    /// been drained to zero the release fails with
    /// [`StreamFailure::LeaseUnderflow`] and changes nothing.
    pub fn release_interest_token(
        &mut self,
        token: InterestToken,
        tick: u64,
    ) -> Result<(), StreamFailure> {
        self.release_interest(token.region_id, tick)
    }

    /// Anonymous release of one interest in a region (legacy path).
    ///
    /// Returns [`StreamFailure::UnknownRegion`] when the region has no
    /// entry and [`StreamFailure::LeaseUnderflow`] when its live count is
    /// already zero; in both cases nothing is mutated, so a double or
    /// foreign release is diagnosed instead of silently saturating.
    ///
    /// Remaining surface: this path carries no owner identity, so a caller
    /// that never acquired the region can still decrement a live lease of
    /// that same region. Owner-bound holders must use
    /// [`StreamingState::acquire_interest_token`] /
    /// [`StreamingState::release_interest_token`] instead; only the token
    /// path proves ownership.
    pub fn release_interest(
        &mut self,
        region_id: RegionId,
        tick: u64,
    ) -> Result<(), StreamFailure> {
        let Some(lease) = self.regions.get_mut(&region_id) else {
            return Err(StreamFailure::UnknownRegion);
        };
        lease.lease_count = lease
            .lease_count
            .checked_sub(1)
            .ok_or(StreamFailure::LeaseUnderflow)?;
        lease.last_interest_tick = tick;
        Ok(())
    }

    /// Cancels an in-progress load: `Loading -> Requested`.
    ///
    /// Gives a restored or abandoned `Loading` region a deterministic way
    /// back to a retryable state without completing the load.
    pub fn cancel_load(&mut self, region_id: RegionId, tick: u64) -> Result<(), StreamFailure> {
        let Some(lease) = self.regions.get_mut(&region_id) else {
            return Err(StreamFailure::UnknownRegion);
        };
        if lease.status != RegionResidency::Loading {
            return Err(StreamFailure::InvalidTransition);
        }
        lease.status = RegionResidency::Requested;
        lease.last_interest_tick = tick;
        Ok(())
    }

    /// Cancels an in-progress eviction: `Evicting -> Loaded`.
    ///
    /// Gives a restored or abandoned `Evicting` region a deterministic way
    /// back to `Loaded`; its leases (if any) are retained.
    pub fn cancel_eviction(&mut self, region_id: RegionId, tick: u64) -> Result<(), StreamFailure> {
        let Some(lease) = self.regions.get_mut(&region_id) else {
            return Err(StreamFailure::UnknownRegion);
        };
        if lease.status != RegionResidency::Evicting {
            return Err(StreamFailure::InvalidTransition);
        }
        lease.status = RegionResidency::Loaded;
        lease.last_interest_tick = tick;
        Ok(())
    }

    /// Resolves restored transient residencies deterministically.
    ///
    /// Call immediately after restore (persistence already resets every
    /// `lease_count` to zero) and before resuming explicit load/eviction
    /// drivers: `Loading` rolls back to `Requested`, a zero-lease
    /// `Evicting` entry is dropped as a completed eviction, a leased
    /// `Evicting` entry returns to `Loaded`, and zero-lease `Unloaded`
    /// entries are dropped. `Loaded`/`Requested` entries are kept as-is.
    /// Idempotent for already-resolved states. [`StreamingState::acquire_interest`]
    /// resolves the same states lazily, so skipping this call cannot strand
    /// a region either.
    pub fn normalize_after_restore(&mut self) {
        self.regions.retain(|_, lease| match lease.status {
            RegionResidency::Loading => {
                lease.status = RegionResidency::Requested;
                true
            }
            RegionResidency::Evicting if lease.lease_count == 0 => false,
            RegionResidency::Evicting => {
                lease.status = RegionResidency::Loaded;
                true
            }
            RegionResidency::Unloaded if lease.lease_count == 0 => false,
            _ => true,
        });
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
        _tick: u64,
    ) -> Result<(), StreamFailure> {
        let Some(lease) = self.regions.get_mut(&region_id) else {
            return Err(StreamFailure::UnknownRegion);
        };
        if lease.status != RegionResidency::Evicting || lease.lease_count != 0 {
            return Err(StreamFailure::InvalidTransition);
        }
        // A completed eviction drops the entry entirely: absent means
        // Unloaded, and the map stays bounded by in-flight regions.
        self.regions.remove(&region_id);
        Ok(())
    }

    /// Evicts the oldest unleased loaded region, if any.
    ///
    /// Unlike [`StreamingState::evict_unused`] this works when
    /// `loaded_count() == budget`: it frees exactly one slot so a new
    /// region can load. Returns the evicted region, or `None` when every
    /// loaded region still carries a lease.
    pub fn make_room(&mut self, tick: u64) -> Option<RegionId> {
        self.evict_oldest_unused_region(tick, None)
    }

    fn evict_oldest_unused_region(
        &mut self,
        tick: u64,
        exclude: Option<RegionId>,
    ) -> Option<RegionId> {
        let candidate = self
            .regions
            .iter()
            .filter(|(region_id, lease)| {
                Some(**region_id) != exclude
                    && lease.status == RegionResidency::Loaded
                    && lease.lease_count == 0
            })
            .min_by_key(|(region_id, lease)| (lease.last_interest_tick, **region_id))
            .map(|(region_id, _)| *region_id)?;
        self.begin_eviction(candidate).ok()?;
        self.complete_eviction(candidate, tick).ok()?;
        Some(candidate)
    }

    /// Evicts unused regions oldest-first until a slot is free.
    ///
    /// Postcondition when candidates exist: `loaded_count() < budget`, so
    /// the next acquisition can load even when the cache was exactly at
    /// budget (`loaded_count() == budget`) or over it. Costs one sort of
    /// the candidates plus one eviction per freed slot — no repeated
    /// front-removals or recounts.
    pub fn evict_unused(&mut self, tick: u64) -> Vec<RegionId> {
        let target_loaded = self.budget.saturating_sub(1);
        let mut candidates = self
            .regions
            .iter()
            .filter(|(_, lease)| lease.status == RegionResidency::Loaded && lease.lease_count == 0)
            .map(|(region_id, lease)| (lease.last_interest_tick, *region_id))
            .collect::<Vec<_>>();
        candidates.sort();
        let mut loaded = self.loaded_count();
        let mut evicted = Vec::new();
        for (_, region_id) in candidates {
            if loaded <= target_loaded {
                break;
            }
            if self.begin_eviction(region_id).is_ok()
                && self.complete_eviction(region_id, tick).is_ok()
            {
                loaded -= 1;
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
    fn object_catalog_is_canonical_and_carries_static_slots() {
        let mut seen = std::collections::BTreeSet::new();
        for kind in WorldObjectKind::ALL {
            assert!(seen.insert(kind), "duplicate kind in catalog");
            assert!(kind.static_slots() >= 1);
            assert!(!kind.label().is_empty());
        }
        assert_eq!(seen.len(), WorldObjectKind::ALL.len());
        // Shared objects admit a group; private ones stay single-user.
        assert!(WorldObjectKind::DiningTable.static_slots() > 1);
        assert_eq!(WorldObjectKind::Toilet.static_slots(), 1);

        let affordance = AffordanceId(7);
        assert_eq!(affordance, AffordanceId(7));
        assert!(AffordanceId(1) < affordance);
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
        streaming.release_interest(RegionId(1), 2).unwrap();
        streaming.release_interest(RegionId(1), 2).unwrap();
        streaming.acquire_interest(&layout, RegionId(2), 3).unwrap();

        // Region 1 is the oldest unleased region; region 2 stays leased and
        // must survive eviction even though evict_unused also frees a slot.
        streaming.budget = 1;
        assert_eq!(streaming.evict_unused(4), vec![RegionId(1)]);
        assert!(!streaming.is_loaded(RegionId(1)));
        assert!(streaming.is_loaded(RegionId(2)));
        assert!(!streaming.regions.contains_key(&RegionId(1)));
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

        streaming.release_interest(RegionId(1), 3).unwrap();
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
        // A completed eviction removes the entry: absent means Unloaded.
        assert!(!streaming.regions.contains_key(&RegionId(1)));
        assert!(!streaming.is_loaded(RegionId(1)));
    }
}
