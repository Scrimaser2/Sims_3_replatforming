//! Starter neighborhood shell for a new playable game.
//!
//! The shell is authored setup: empty population, a bounded residential
//! district and loaded residency. It deliberately does not reuse the alpha
//! fixture, whose 10-Sim/2-4-household contract belongs to headless harnesses.

use replatform_simulation::{
    GameTime, PopulationPolicy, SimulationContext, SimulationSeed, Tick, WorldState,
    TICKS_PER_SECOND,
};
use replatform_world::{
    validate_district_layout, Building, BuildingId, CellId, DistrictId, DistrictLayout,
    HouseLayout, Lot, LotId, ObjectId, Portal, PortalId, PublicPlaceId, RegionId, RegionSnapshot,
    StreamFailure, StreamingState, WorldLocation, WorldObject, WorldObjectKind, Zone, ZoneId,
    ZoneKind,
};
use std::collections::BTreeSet;

use super::request::MAX_SETUP_MEMBERS;

pub const STARTER_NEIGHBORHOOD_SCHEMA_VERSION: u16 = 1;
pub const DEFAULT_STARTER_RESIDENTIAL_LOTS: u8 = 4;
pub const MIN_STARTER_RESIDENTIAL_LOTS: u8 = 2;
pub const MAX_STARTER_RESIDENTIAL_LOTS: u8 = 8;
/// One region and one topology generation for the authored shell.
pub const STARTER_REGION: RegionId = RegionId(1);
pub const STARTER_TOPOLOGY_EPOCH: u64 = 1;

/// Authored bounds of the new-game shell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StarterNeighborhoodManifest {
    pub schema_version: u16,
    pub seed: u64,
    pub residential_lots: u8,
    /// Overrides the derived session epoch. `None` starts the playable clock at
    /// `newborn_ticks + 08:00`, so founders registered at tick 0 are Adult.
    pub start_tick: Option<Tick>,
}

impl Default for StarterNeighborhoodManifest {
    fn default() -> Self {
        Self {
            schema_version: STARTER_NEIGHBORHOOD_SCHEMA_VERSION,
            seed: 42,
            residential_lots: DEFAULT_STARTER_RESIDENTIAL_LOTS,
            start_tick: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StarterWorldError {
    InvalidManifest(&'static str),
    Streaming(StreamFailure),
    InvalidState(&'static str),
}

/// Validated empty playable world.
pub struct StarterWorld {
    pub world: WorldState,
    pub context: SimulationContext,
    pub district: DistrictLayout,
    pub streaming: StreamingState,
}

/// Builds the empty starter shell and loads its single region.
pub fn build_starter_world(
    manifest: StarterNeighborhoodManifest,
) -> Result<StarterWorld, StarterWorldError> {
    if manifest.schema_version != STARTER_NEIGHBORHOOD_SCHEMA_VERSION {
        return Err(StarterWorldError::InvalidManifest(
            "unsupported starter neighborhood schema version",
        ));
    }
    if !(MIN_STARTER_RESIDENTIAL_LOTS..=MAX_STARTER_RESIDENTIAL_LOTS)
        .contains(&manifest.residential_lots)
    {
        return Err(StarterWorldError::InvalidManifest(
            "residential lot count is outside its bound",
        ));
    }

    let lot_count = u32::from(manifest.residential_lots);
    let residential_zone = ZoneId(1);
    let public_zone = ZoneId(2);
    let public_lot_id = LotId(lot_count + 1);
    let cells_per_lot = MAX_SETUP_MEMBERS as u32;
    let mut lots = std::collections::BTreeMap::new();
    let mut buildings = std::collections::BTreeMap::new();
    let mut lot_cells = std::collections::BTreeMap::new();
    for index in 0..lot_count {
        let lot_id = LotId(index + 1);
        let building_id = BuildingId(index + 1);
        let first_cell = index * cells_per_lot;
        let cells = (0..cells_per_lot)
            .map(|offset| CellId(first_cell + offset))
            .collect::<Vec<_>>();
        let portals = cells
            .windows(2)
            .enumerate()
            .map(|(portal_index, pair)| Portal {
                id: PortalId(portal_index as u32),
                from: pair[0],
                to: pair[1],
                traversal_ticks: 1,
                open: true,
                bidirectional: true,
            })
            .collect();
        buildings.insert(
            building_id,
            Building {
                id: building_id,
                lot_id,
                layout: HouseLayout {
                    portals,
                    object_cells: std::collections::BTreeMap::new(),
                },
            },
        );
        lots.insert(
            lot_id,
            Lot {
                id: lot_id,
                region_id: STARTER_REGION,
                building_id: Some(building_id),
                public_place_id: None,
                zone_id: residential_zone,
            },
        );
        lot_cells.insert(lot_id, cells);
    }
    lots.insert(
        public_lot_id,
        Lot {
            id: public_lot_id,
            region_id: STARTER_REGION,
            building_id: None,
            public_place_id: Some(PublicPlaceId(1)),
            zone_id: public_zone,
        },
    );
    let lot_ids = lots.keys().copied().collect::<Vec<_>>();
    let district = DistrictLayout {
        id: Some(DistrictId(1)),
        regions: [(
            STARTER_REGION,
            RegionSnapshot {
                id: STARTER_REGION,
                lot_ids,
                macro_link_ids: Vec::new(),
            },
        )]
        .into_iter()
        .collect(),
        lots,
        buildings,
        zones: [
            (
                residential_zone,
                Zone {
                    id: residential_zone,
                    kind: ZoneKind::Residential,
                },
            ),
            (
                public_zone,
                Zone {
                    id: public_zone,
                    kind: ZoneKind::Public,
                },
            ),
        ]
        .into_iter()
        .collect(),
        lot_cells,
        ..DistrictLayout::default()
    };
    validate_district_layout(&district)
        .map_err(|_| StarterWorldError::InvalidState("starter topology is invalid"))?;

    let mut context = SimulationContext::new(SimulationSeed(manifest.seed));
    let start_tick = manifest.start_tick.unwrap_or_else(|| {
        Tick(
            context
                .lifecycle
                .policy
                .newborn_ticks
                .saturating_add(8 * 60 * 60 * TICKS_PER_SECOND),
        )
    });
    context.population.policy = PopulationPolicy {
        max_active_sims: Some(usize::from(manifest.residential_lots) * MAX_SETUP_MEMBERS),
        max_households: Some(usize::from(manifest.residential_lots)),
        // Known lots for population events are residential lots with a
        // building; the public lot is not a valid household destination and
        // must not be proposed by household policy (TASK-128 failure storm).
        known_lots: Some(
            district
                .lots
                .values()
                .filter(|lot| lot.building_id.is_some())
                .map(|lot| lot.id)
                .collect::<BTreeSet<_>>(),
        ),
        topology_epoch: Some(STARTER_TOPOLOGY_EPOCH),
        ..PopulationPolicy::default()
    };
    let mut streaming = StreamingState {
        budget: 1,
        ..StreamingState::default()
    };
    streaming
        .acquire_interest(&district, STARTER_REGION, start_tick.0)
        .map_err(StarterWorldError::Streaming)?;
    let world = WorldState {
        time: GameTime::new(start_tick),
        ..WorldState::default()
    };
    if !world.sims.is_empty()
        || !world.households.is_empty()
        || !world.objects.is_empty()
        || !context.household_homes.is_empty()
        || !streaming.is_loaded(STARTER_REGION)
    {
        return Err(StarterWorldError::InvalidState(
            "starter shell is not empty and loaded",
        ));
    }
    Ok(StarterWorld {
        world,
        context,
        district,
        streaming,
    })
}

/// Deterministic object id base for starter-home content.
pub const STARTER_HOME_OBJECT_BASE_ID: u64 = 10_000;

/// Installs the three purchasable shop objects into a home lot through the
/// canonical district/object topology. They remain unowned so the player can
/// buy them atomically; repeated installation is a no-op for the same kinds.
pub fn install_shop_objects(
    world: &mut WorldState,
    district: &mut DistrictLayout,
    home_lot: LotId,
) -> Result<Vec<ObjectId>, StarterWorldError> {
    let lot = district
        .lots
        .get(&home_lot)
        .ok_or(StarterWorldError::InvalidState("home lot is unknown"))?;
    let building_id = lot
        .building_id
        .ok_or(StarterWorldError::InvalidState("home lot has no building"))?;
    let region_id = lot.region_id;
    let cells = district
        .lot_cells
        .get(&home_lot)
        .cloned()
        .unwrap_or_default();
    if cells.is_empty() {
        return Err(StarterWorldError::InvalidState("home lot has no cells"));
    }
    let mut installed = Vec::new();
    for (index, item) in replatform_simulation::shop_items_for_home(home_lot)
        .iter()
        .enumerate()
    {
        if let Some(existing) = world
            .objects
            .iter()
            .find(|object| object.id == item.object_id)
        {
            if existing.kind != item.kind {
                return Err(StarterWorldError::InvalidState(
                    "shop object id is already used by another kind",
                ));
            }
            installed.push(item.object_id);
            continue;
        }
        let building = district
            .buildings
            .get_mut(&building_id)
            .ok_or(StarterWorldError::InvalidState("home building is unknown"))?;
        let cell = cells[index % cells.len()];
        building.layout.object_cells.insert(item.object_id, cell);
        district.object_locations.insert(
            item.object_id,
            WorldLocation {
                region_id,
                lot_id: home_lot,
                building_id: Some(building_id),
                cell_id: Some(cell),
            },
        );
        world.objects.push(WorldObject {
            id: item.object_id,
            kind: item.kind,
        });
        installed.push(item.object_id);
    }
    validate_district_layout(district)
        .map_err(|_| StarterWorldError::InvalidState("shop home topology is invalid"))?;
    Ok(installed)
}

/// Installs the M1 object catalog into one household home lot.
///
/// This is the canonical helper for starter objects: it keeps
/// `world.objects`, the district building layout and
/// `district.object_locations` in sync and revalidates topology. GUI code and
/// fixtures must call it instead of pushing `world.objects` directly. Repeated
/// installation for the same lot is a no-op when the objects already exist.
pub fn install_starter_home_objects(
    world: &mut WorldState,
    district: &mut DistrictLayout,
    home_lot: LotId,
) -> Result<Vec<ObjectId>, StarterWorldError> {
    let lot = district
        .lots
        .get(&home_lot)
        .ok_or(StarterWorldError::InvalidState("home lot is unknown"))?;
    let building_id = lot
        .building_id
        .ok_or(StarterWorldError::InvalidState("home lot has no building"))?;
    let region_id = lot.region_id;
    let cells = district
        .lot_cells
        .get(&home_lot)
        .cloned()
        .unwrap_or_default();
    if cells.is_empty() {
        return Err(StarterWorldError::InvalidState("home lot has no cells"));
    }
    let mut installed = Vec::new();
    for (index, kind) in WorldObjectKind::ALL.into_iter().enumerate() {
        let id = ObjectId(STARTER_HOME_OBJECT_BASE_ID + u64::from(home_lot.0) * 100 + index as u64);
        let cell = cells[index % cells.len()];
        if let Some(existing) = world.objects.iter().find(|object| object.id == id) {
            if existing.kind != kind {
                return Err(StarterWorldError::InvalidState(
                    "starter object id is already used by another kind",
                ));
            }
            installed.push(id);
            continue;
        }
        let building = district
            .buildings
            .get_mut(&building_id)
            .ok_or(StarterWorldError::InvalidState("home building is unknown"))?;
        building.layout.object_cells.insert(id, cell);
        district.object_locations.insert(
            id,
            WorldLocation {
                region_id,
                lot_id: home_lot,
                building_id: Some(building_id),
                cell_id: Some(cell),
            },
        );
        world.objects.push(WorldObject { id, kind });
        installed.push(id);
    }
    validate_district_layout(district)
        .map_err(|_| StarterWorldError::InvalidState("starter home topology is invalid"))?;
    Ok(installed)
}
