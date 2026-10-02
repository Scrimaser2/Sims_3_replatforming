//! Deterministic, renderer-independent authored neighborhood for the playable alpha.

use replatform_persistence::CURRENT_REPLAY_FIXTURE_VERSION;
use replatform_simulation::{
    demo_world, set_activity_level, set_sim_position, ActivityLevel, ActivityTransitionReason,
    Household, HouseholdId, ReplayDigest, ReplayDigestError, ReplayRecord, SimId,
    SimulationContext, SimulationSeed, SimulationTrace, Traits,
};
use replatform_world::{
    Building, BuildingId, CellId, DistrictId, DistrictLayout, HouseLayout, Lot, LotId, MacroLinkId,
    ObjectId, Portal, PortalId, PublicPlaceId, RegionId, RegionSnapshot, RoadSegmentId,
    StreamFailure, StreamingState, Zone, ZoneId, ZoneKind,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const ALPHA_NEIGHBORHOOD_SCHEMA_VERSION: u16 = 1;
pub const ALPHA_NEIGHBORHOOD_SIM_COUNT: usize = 10;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AlphaNeighborhoodManifest {
    pub schema_version: u16,
    pub seed: u64,
    pub household_count: u8,
}

impl Default for AlphaNeighborhoodManifest {
    fn default() -> Self {
        Self {
            schema_version: ALPHA_NEIGHBORHOOD_SCHEMA_VERSION,
            seed: 42,
            household_count: 3,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AlphaNeighborhoodError {
    InvalidManifest(&'static str),
    InvalidState(&'static str),
    Streaming(StreamFailure),
    ReplayDigest(ReplayDigestError),
}

#[derive(Debug)]
pub struct AlphaNeighborhoodFixture {
    pub manifest: AlphaNeighborhoodManifest,
    pub world: replatform_simulation::WorldState,
    pub context: SimulationContext,
    pub district: DistrictLayout,
    pub streaming: StreamingState,
}

pub fn build_alpha_neighborhood(
    manifest: AlphaNeighborhoodManifest,
) -> Result<AlphaNeighborhoodFixture, AlphaNeighborhoodError> {
    validate_manifest(manifest)?;

    let region_id = RegionId(1);
    let residential_zone = ZoneId(1);
    let public_zone = ZoneId(2);
    let household_count = usize::from(manifest.household_count);
    let public_lot_id = LotId(household_count as u32 + 1);
    let household_lots = (1..=household_count as u32).map(LotId).collect::<Vec<_>>();
    let mut lots = BTreeMap::new();
    let mut buildings = BTreeMap::new();
    let mut households = Vec::with_capacity(household_count);
    let mut world = demo_world();
    world.sims.clear();
    world.households.clear();
    world.objects.clear();
    world.layout = HouseLayout::default();
    world.sim_positions.clear();
    world.movements.clear();

    for (index, lot_id) in household_lots.iter().copied().enumerate() {
        let building_id = BuildingId(index as u32 + 1);
        let member_count = ALPHA_NEIGHBORHOOD_SIM_COUNT / household_count
            + usize::from(index < ALPHA_NEIGHBORHOOD_SIM_COUNT % household_count);
        let first_cell = index * 32;
        let cells = (0..member_count)
            .map(|offset| CellId((first_cell + offset) as u32))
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
                    object_cells: BTreeMap::new(),
                },
            },
        );
        lots.insert(
            lot_id,
            Lot {
                id: lot_id,
                region_id,
                building_id: Some(building_id),
                public_place_id: None,
                zone_id: residential_zone,
            },
        );
        let household_id = HouseholdId(index as u64 + 1);
        households.push(Household { id: household_id });
    }
    lots.insert(
        public_lot_id,
        Lot {
            id: public_lot_id,
            region_id,
            building_id: None,
            public_place_id: Some(PublicPlaceId(1)),
            zone_id: public_zone,
        },
    );

    let all_lots = lots.keys().copied().collect::<Vec<_>>();
    let district = DistrictLayout {
        id: Some(DistrictId(1)),
        regions: [(
            region_id,
            RegionSnapshot {
                id: region_id,
                lot_ids: all_lots,
                macro_link_ids: Vec::<MacroLinkId>::new(),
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
        ..DistrictLayout::default()
    };

    world.households = households;
    let template = demo_world().sims[0].clone();
    let mut context = SimulationContext::new(SimulationSeed(manifest.seed));
    let mut trace = SimulationTrace::default();
    let mut sim_id = 1_u64;
    let mut cell_index = 0_usize;
    for (household_index, lot_id) in household_lots.iter().copied().enumerate() {
        let household_id = HouseholdId(household_index as u64 + 1);
        context.household_homes.insert(household_id, lot_id);
        context
            .population
            .policy
            .known_lots
            .get_or_insert_with(BTreeSet::new)
            .insert(lot_id);
        let building = &district.buildings[&BuildingId(household_index as u32 + 1)];
        let member_count = ALPHA_NEIGHBORHOOD_SIM_COUNT / household_count
            + usize::from(household_index < ALPHA_NEIGHBORHOOD_SIM_COUNT % household_count);
        for _ in 0..member_count {
            let mut sim = template.clone();
            sim.id = SimId(sim_id);
            sim.household = household_id;
            world.sims.push(sim);
            context.sim_lots.insert(SimId(sim_id), lot_id);
            context.traits.insert(SimId(sim_id), Traits::default());
            set_activity_level(
                &world,
                &mut context,
                &mut trace,
                SimId(sim_id),
                ActivityLevel::Active,
                ActivityTransitionReason::Scenario,
            );
            let cells = building
                .layout
                .portals
                .iter()
                .flat_map(|portal| [portal.from, portal.to])
                .collect::<BTreeSet<_>>();
            let position = cells.iter().nth(cell_index % cells.len()).copied().ok_or(
                AlphaNeighborhoodError::InvalidState("residential building has no canonical cell"),
            )?;
            if !set_sim_position(&mut world, SimId(sim_id), position) {
                return Err(AlphaNeighborhoodError::InvalidState(
                    "fixture position references an unknown Sim",
                ));
            }
            sim_id += 1;
            cell_index = cell_index.saturating_add(1);
        }
        cell_index = 0;
    }
    context.population.policy.max_active_sims = Some(ALPHA_NEIGHBORHOOD_SIM_COUNT);
    context.population.policy.max_households = Some(household_count);
    context.population.policy.topology_epoch = Some(1);

    let mut streaming = StreamingState {
        budget: 1,
        ..StreamingState::default()
    };
    streaming
        .acquire_interest(&district, region_id, world.time.tick.0)
        .map_err(AlphaNeighborhoodError::Streaming)?;

    let fixture = AlphaNeighborhoodFixture {
        manifest,
        world,
        context,
        district,
        streaming,
    };
    validate_alpha_neighborhood(&fixture)?;
    Ok(fixture)
}

pub fn validate_alpha_neighborhood(
    fixture: &AlphaNeighborhoodFixture,
) -> Result<(), AlphaNeighborhoodError> {
    validate_manifest(fixture.manifest)?;
    let world = &fixture.world;
    let context = &fixture.context;
    let district = &fixture.district;
    let households = world
        .households
        .iter()
        .map(|hh| hh.id)
        .collect::<BTreeSet<_>>();
    let sim_households = world
        .sims
        .iter()
        .map(|sim| sim.household)
        .collect::<BTreeSet<_>>();
    let sims = world.sims.iter().map(|sim| sim.id).collect::<BTreeSet<_>>();
    if world.sims.len() != ALPHA_NEIGHBORHOOD_SIM_COUNT
        || sims.len() != ALPHA_NEIGHBORHOOD_SIM_COUNT
        || world.households.len() != households.len()
        || households.len() != usize::from(fixture.manifest.household_count)
    {
        return Err(AlphaNeighborhoodError::InvalidState(
            "fixture population shape is not canonical",
        ));
    }
    if sim_households != households {
        return Err(AlphaNeighborhoodError::InvalidState(
            "every declared household must have members and each Sim must reference one",
        ));
    }
    if context.household_homes.len() != households.len()
        || context.sim_lots.len() != sims.len()
        || world.sim_positions.len() != sims.len()
    {
        return Err(AlphaNeighborhoodError::InvalidState(
            "fixture home, lot, or position maps are incomplete",
        ));
    }
    let home_households = context
        .household_homes
        .keys()
        .copied()
        .collect::<BTreeSet<_>>();
    if home_households != households {
        return Err(AlphaNeighborhoodError::InvalidState(
            "household home map does not match declared households",
        ));
    }
    let home_lots = context
        .household_homes
        .values()
        .copied()
        .collect::<BTreeSet<_>>();
    if home_lots.len() != households.len() {
        return Err(AlphaNeighborhoodError::InvalidState(
            "households do not have distinct home lots",
        ));
    }
    let mut cell_owners = BTreeMap::<CellId, (LotId, BuildingId)>::new();
    for (building_id, building) in &district.buildings {
        if building.id != *building_id {
            return Err(AlphaNeighborhoodError::InvalidState(
                "building map key and embedded building identity disagree",
            ));
        }
        if district
            .lots
            .get(&building.lot_id)
            .is_none_or(|lot| lot.building_id != Some(*building_id))
        {
            return Err(AlphaNeighborhoodError::InvalidState(
                "building and lot topology is not reciprocal",
            ));
        }
        for cell in building
            .layout
            .portals
            .iter()
            .flat_map(|portal| [portal.from, portal.to])
            .chain(building.layout.object_cells.values().copied())
        {
            match cell_owners.insert(cell, (building.lot_id, *building_id)) {
                Some(owner) if owner != (building.lot_id, *building_id) => {
                    return Err(AlphaNeighborhoodError::InvalidState(
                        "cell identity is shared by multiple building layouts",
                    ));
                }
                _ => {}
            }
        }
    }
    for (region_id, region) in &district.regions {
        if region.id != *region_id {
            return Err(AlphaNeighborhoodError::InvalidState(
                "region map key and embedded region identity disagree",
            ));
        }
        if region.lot_ids.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(AlphaNeighborhoodError::InvalidState(
                "region lot references are not unique and canonical",
            ));
        }
        for lot_id in &region.lot_ids {
            let Some(lot) = district.lots.get(lot_id) else {
                return Err(AlphaNeighborhoodError::InvalidState(
                    "region snapshot references an unknown lot",
                ));
            };
            if lot.id != *lot_id || lot.region_id != *region_id {
                return Err(AlphaNeighborhoodError::InvalidState(
                    "region snapshot and lot region ownership disagree",
                ));
            }
        }
        let mut region_macro_link_ids = BTreeSet::new();
        for macro_link_id in &region.macro_link_ids {
            if !region_macro_link_ids.insert(*macro_link_id) {
                return Err(AlphaNeighborhoodError::InvalidState(
                    "region snapshot contains a duplicate macro-link reference",
                ));
            }
            let Some(macro_link) = district
                .macro_links
                .iter()
                .find(|macro_link| macro_link.id == *macro_link_id)
            else {
                return Err(AlphaNeighborhoodError::InvalidState(
                    "region snapshot references an unknown macro link",
                ));
            };
            let endpoint_regions_match = [macro_link.from_lot, macro_link.to_lot]
                .into_iter()
                .filter_map(|lot_id| district.lots.get(&lot_id))
                .any(|lot| lot.region_id == *region_id);
            if !endpoint_regions_match {
                return Err(AlphaNeighborhoodError::InvalidState(
                    "region snapshot references a macro link outside its endpoints",
                ));
            }
        }
    }
    for (lot_id, lot) in &district.lots {
        if lot.id != *lot_id {
            return Err(AlphaNeighborhoodError::InvalidState(
                "lot map key and embedded lot identity disagree",
            ));
        }
        let Some(region) = district.regions.get(&lot.region_id) else {
            return Err(AlphaNeighborhoodError::InvalidState(
                "lot references a region absent from district topology",
            ));
        };
        if !region.lot_ids.contains(&lot.id) {
            return Err(AlphaNeighborhoodError::InvalidState(
                "region snapshot does not contain its lot",
            ));
        }
        let Some(zone) = district.zones.get(&lot.zone_id) else {
            return Err(AlphaNeighborhoodError::InvalidState(
                "lot references an unknown zone",
            ));
        };
        if zone.id != lot.zone_id {
            return Err(AlphaNeighborhoodError::InvalidState(
                "zone map key and embedded zone identity disagree",
            ));
        }
        if let Some(building_id) = lot.building_id {
            if lot.public_place_id.is_some()
                || district
                    .buildings
                    .get(&building_id)
                    .is_none_or(|building| building.lot_id != lot.id)
                || zone.kind != ZoneKind::Residential
            {
                return Err(AlphaNeighborhoodError::InvalidState(
                    "residential lot and building topology is inconsistent",
                ));
            }
        } else if lot.public_place_id.is_none() || zone.kind != ZoneKind::Public {
            return Err(AlphaNeighborhoodError::InvalidState(
                "non-residential lot lacks a public place and public zone",
            ));
        }
    }
    let mut macro_link_ids = BTreeSet::new();
    for macro_link in &district.macro_links {
        if !macro_link_ids.insert(macro_link.id) {
            return Err(AlphaNeighborhoodError::InvalidState(
                "district contains duplicate macro-link identities",
            ));
        }
        let Some(from_lot) = district.lots.get(&macro_link.from_lot) else {
            return Err(AlphaNeighborhoodError::InvalidState(
                "macro link references an unknown origin lot",
            ));
        };
        let Some(to_lot) = district.lots.get(&macro_link.to_lot) else {
            return Err(AlphaNeighborhoodError::InvalidState(
                "macro link references an unknown destination lot",
            ));
        };
        if !district.regions.contains_key(&macro_link.region_id)
            || !district
                .regions
                .get(&from_lot.region_id)
                .is_some_and(|region| region.macro_link_ids.contains(&macro_link.id))
            || !district
                .regions
                .get(&to_lot.region_id)
                .is_some_and(|region| region.macro_link_ids.contains(&macro_link.id))
        {
            return Err(AlphaNeighborhoodError::InvalidState(
                "macro link region references are incomplete or inconsistent",
            ));
        }
    }
    let mut road_segment_ids = BTreeSet::<RoadSegmentId>::new();
    for road_segment in &district.road_segments {
        if !road_segment_ids.insert(road_segment.id)
            || !district.lots.contains_key(&road_segment.from_lot)
            || !district.lots.contains_key(&road_segment.to_lot)
        {
            return Err(AlphaNeighborhoodError::InvalidState(
                "road segment has a duplicate identity or unknown endpoint lot",
            ));
        }
    }
    let world_object_ids = world
        .objects
        .iter()
        .map(|object| object.id)
        .collect::<BTreeSet<ObjectId>>();
    if world_object_ids.len() != world.objects.len() {
        return Err(AlphaNeighborhoodError::InvalidState(
            "world contains duplicate object identities",
        ));
    }
    for (object_id, location) in &district.object_locations {
        let Some(lot) = district.lots.get(&location.lot_id) else {
            return Err(AlphaNeighborhoodError::InvalidState(
                "object location references an unknown lot",
            ));
        };
        if !world_object_ids.contains(object_id)
            || !district.regions.contains_key(&location.region_id)
            || location.region_id != lot.region_id
            || match location.building_id {
                Some(building_id) => {
                    lot.building_id != Some(building_id)
                        || location.cell_id.is_some_and(|cell| {
                            cell_owners.get(&cell) != Some(&(location.lot_id, building_id))
                        })
                }
                None => location.cell_id.is_some(),
            }
        {
            return Err(AlphaNeighborhoodError::InvalidState(
                "object location references inconsistent region, lot, building, cell, or object identity",
            ));
        }
    }
    let mut occupied_cells = BTreeSet::new();
    for sim in &world.sims {
        let Some(home) = context.household_homes.get(&sim.household).copied() else {
            return Err(AlphaNeighborhoodError::InvalidState(
                "Sim references a household without a home lot",
            ));
        };
        if !households.contains(&sim.household) || context.sim_lots.get(&sim.id) != Some(&home) {
            return Err(AlphaNeighborhoodError::InvalidState(
                "Sim household, home, and assigned lot disagree",
            ));
        }
        let Some(lot) = district.lots.get(&home) else {
            return Err(AlphaNeighborhoodError::InvalidState(
                "household home references an unknown lot",
            ));
        };
        let Some(building_id) = lot.building_id else {
            return Err(AlphaNeighborhoodError::InvalidState(
                "household home lot has no building",
            ));
        };
        let Some(position) = world.sim_positions.get(&sim.id) else {
            return Err(AlphaNeighborhoodError::InvalidState(
                "active Sim has no initial position",
            ));
        };
        if cell_owners.get(position) != Some(&(home, building_id)) {
            return Err(AlphaNeighborhoodError::InvalidState(
                "Sim position does not belong to its assigned home building",
            ));
        }
        if !occupied_cells.insert(*position) {
            return Err(AlphaNeighborhoodError::InvalidState(
                "multiple Sims share a starting cell",
            ));
        }
        if !fixture.streaming.is_loaded(lot.region_id) {
            return Err(AlphaNeighborhoodError::InvalidState(
                "Sim home region is not loaded",
            ));
        }
    }
    let public_lots = district
        .lots
        .values()
        .filter(|lot| lot.public_place_id.is_some() && lot.building_id.is_none())
        .count();
    if public_lots == 0 {
        return Err(AlphaNeighborhoodError::InvalidState(
            "district has no distinct public lot",
        ));
    }
    Ok(())
}

/// Rebuilds runtime residency after compact materialization for regions containing Sims.
pub fn reconstruct_alpha_neighborhood_streaming(
    district: &DistrictLayout,
    context: &SimulationContext,
    budget: usize,
    tick: u64,
) -> Result<StreamingState, AlphaNeighborhoodError> {
    let regions = context
        .sim_lots
        .values()
        .map(|lot_id| {
            district.lots.get(lot_id).map(|lot| lot.region_id).ok_or(
                AlphaNeighborhoodError::InvalidState("Sim lot is absent from district topology"),
            )
        })
        .collect::<Result<BTreeSet<_>, _>>()?;
    if budget < regions.len() {
        return Err(AlphaNeighborhoodError::Streaming(
            StreamFailure::BudgetExceeded,
        ));
    }
    let mut streaming = StreamingState {
        budget,
        ..StreamingState::default()
    };
    for region in regions {
        streaming
            .acquire_interest(district, region, tick)
            .map_err(AlphaNeighborhoodError::Streaming)?;
    }
    Ok(streaming)
}

pub fn alpha_neighborhood_replay_digest(
    fixture: &AlphaNeighborhoodFixture,
) -> Result<u64, AlphaNeighborhoodError> {
    let record = ReplayRecord::InitialState {
        schema_version: CURRENT_REPLAY_FIXTURE_VERSION,
        simulation_version: replatform_simulation::SIMULATION_VERSION.to_owned(),
        world: fixture.world.clone(),
        context: fixture.context.snapshot(),
        district: Some(fixture.district.clone()),
        // Residency lease counters are runtime state, not canonical fixture state.
        streaming: None,
    };
    let mut digest = ReplayDigest::new();
    digest
        .record(&record)
        .map_err(AlphaNeighborhoodError::ReplayDigest)?;
    digest.value().map_err(AlphaNeighborhoodError::ReplayDigest)
}

fn validate_manifest(manifest: AlphaNeighborhoodManifest) -> Result<(), AlphaNeighborhoodError> {
    if manifest.schema_version != ALPHA_NEIGHBORHOOD_SCHEMA_VERSION {
        return Err(AlphaNeighborhoodError::InvalidManifest(
            "unsupported alpha neighborhood schema version",
        ));
    }
    if !(2..=4).contains(&manifest.household_count) {
        return Err(AlphaNeighborhoodError::InvalidManifest(
            "household count must be between two and four",
        ));
    }
    Ok(())
}
