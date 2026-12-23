use crate::{GameTime, HouseholdId, LotId, SimId, SimulationContext, WorldState, TICKS_PER_DAY};
use std::collections::{BTreeMap, BTreeSet};

pub const HOUSEHOLD_TRANSITION_CAPACITY: usize = 4_096;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HouseholdSplitRequest {
    pub source_household: HouseholdId,
    pub member_ids: Vec<SimId>,
    pub destination_household: HouseholdId,
    pub destination_home: LotId,
    pub topology_epoch: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HouseholdJoinRequest {
    pub source_household: HouseholdId,
    pub destination_household: HouseholdId,
    pub member_id: SimId,
}

/// Request to create one household with a home lot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HouseholdRegistration {
    pub household: HouseholdId,
    pub home_lot: LotId,
    pub topology_epoch: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HouseholdTransitionError {
    UnknownSourceHousehold(HouseholdId),
    UnknownDestinationHousehold(HouseholdId),
    SameHousehold,
    DuplicateDestinationHousehold(HouseholdId),
    UnknownSim(SimId),
    SimNotMember(SimId),
    EmptySelection,
    EmptySourceHousehold,
    HouseholdCapacityExceeded,
    TransitionCapacityExceeded,
    MissingKnownLots,
    UnknownHomeLot(LotId),
    OccupiedHomeLot(LotId),
    MissingTopologyEpoch,
    StaleTopology,
    InvalidHouseholdState,
    InvalidEconomyState,
}

/// Moves one member into an existing household without changing homes or
/// economic ownership. The source household is intentionally retained when
/// this leaves it empty; disposal is a separate domain decision.
pub fn join_household(
    world: &mut WorldState,
    context: &mut SimulationContext,
    request: &HouseholdJoinRequest,
) -> Result<(), HouseholdTransitionError> {
    if request.source_household == request.destination_household {
        return Err(HouseholdTransitionError::SameHousehold);
    }
    if !world
        .households
        .iter()
        .any(|household| household.id == request.source_household)
    {
        return Err(HouseholdTransitionError::UnknownSourceHousehold(
            request.source_household,
        ));
    }
    if !world
        .households
        .iter()
        .any(|household| household.id == request.destination_household)
    {
        return Err(HouseholdTransitionError::UnknownDestinationHousehold(
            request.destination_household,
        ));
    }
    let Some(member) = world.sims.iter().find(|sim| sim.id == request.member_id) else {
        return Err(HouseholdTransitionError::UnknownSim(request.member_id));
    };
    if member.household != request.source_household {
        return Err(HouseholdTransitionError::SimNotMember(request.member_id));
    }
    if validate_households(world, &context.household_homes, None).is_err() {
        return Err(HouseholdTransitionError::InvalidHouseholdState);
    }
    if crate::validate_economy_state(world, context).is_err() {
        return Err(HouseholdTransitionError::InvalidEconomyState);
    }

    if let Some(member) = world
        .sims
        .iter_mut()
        .find(|sim| sim.id == request.member_id)
    {
        member.household = request.destination_household;
    }
    Ok(())
}

/// Stable daily boundary derived from simulation time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DailyPhase {
    Night,
    Morning,
    Day,
    Evening,
}

impl DailyPhase {
    const MORNING_START: u64 = 6 * 60 * 60;
    const DAY_START: u64 = 9 * 60 * 60;
    const EVENING_START: u64 = 18 * 60 * 60;
    const NIGHT_START: u64 = 22 * 60 * 60;

    pub const fn at(time: GameTime) -> Self {
        let seconds = (time.tick.0 / crate::TICKS_PER_SECOND) % (24 * 60 * 60);
        if seconds < Self::MORNING_START {
            Self::Night
        } else if seconds < Self::EVENING_START {
            if seconds < Self::DAY_START {
                Self::Morning
            } else {
                Self::Day
            }
        } else if seconds < Self::NIGHT_START {
            Self::Evening
        } else {
            Self::Night
        }
    }
}

pub fn daily_phase(time: GameTime) -> DailyPhase {
    DailyPhase::at(time)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HouseholdValidationError {
    DuplicateHousehold(HouseholdId),
    DuplicateHomeLot(LotId),
    UnknownHomeLot { household: HouseholdId, lot: LotId },
    UnknownHomeHousehold(HouseholdId),
    UnknownHousehold { sim: SimId, household: HouseholdId },
}

pub fn household_members(world: &WorldState, household_id: HouseholdId) -> Vec<SimId> {
    let mut members = world
        .sims
        .iter()
        .filter(|sim| sim.household == household_id)
        .map(|sim| sim.id)
        .collect::<Vec<_>>();
    members.sort_unstable();
    members
}

pub fn household_home(context: &SimulationContext, household_id: HouseholdId) -> Option<LotId> {
    context.household_homes.get(&household_id).copied()
}

pub fn split_household(
    world: &mut WorldState,
    context: &mut SimulationContext,
    request: &HouseholdSplitRequest,
    known_lots: Option<&BTreeSet<LotId>>,
) -> Result<(), HouseholdTransitionError> {
    let source_exists = world
        .households
        .iter()
        .any(|household| household.id == request.source_household);
    if !source_exists {
        return Err(HouseholdTransitionError::UnknownSourceHousehold(
            request.source_household,
        ));
    }
    if world
        .households
        .iter()
        .any(|household| household.id == request.destination_household)
    {
        return Err(HouseholdTransitionError::DuplicateDestinationHousehold(
            request.destination_household,
        ));
    }
    if request.member_ids.is_empty() {
        return Err(HouseholdTransitionError::EmptySelection);
    }
    if request.member_ids.len() > HOUSEHOLD_TRANSITION_CAPACITY {
        return Err(HouseholdTransitionError::TransitionCapacityExceeded);
    }
    if request
        .member_ids
        .windows(2)
        .any(|members| members[0] >= members[1])
    {
        return Err(HouseholdTransitionError::InvalidHouseholdState);
    }
    let selected = request.member_ids.iter().copied().collect::<BTreeSet<_>>();
    let source_members = world
        .sims
        .iter()
        .filter(|sim| sim.household == request.source_household)
        .map(|sim| sim.id)
        .collect::<BTreeSet<_>>();
    for sim_id in &request.member_ids {
        if !source_members.contains(sim_id) {
            if world.sims.iter().any(|sim| sim.id == *sim_id) {
                return Err(HouseholdTransitionError::SimNotMember(*sim_id));
            }
            return Err(HouseholdTransitionError::UnknownSim(*sim_id));
        }
    }
    if source_members.len() <= selected.len() {
        return Err(HouseholdTransitionError::EmptySourceHousehold);
    }
    register_household(
        world,
        context,
        &HouseholdRegistration {
            household: request.destination_household,
            home_lot: request.destination_home,
            topology_epoch: request.topology_epoch,
        },
        known_lots,
    )?;
    for sim in &mut world.sims {
        if selected.contains(&sim.id) {
            sim.household = request.destination_household;
        }
    }
    Ok(())
}

/// Allocates the next unused HouseholdId without mutating any state.
///
/// Households are never removed from a world (an emptied household is kept
/// for its history and home), so `max + 1` cannot resurrect an earlier ID.
/// Returns `None` when the ID space is exhausted.
pub fn allocate_household_id(world: &WorldState) -> Option<HouseholdId> {
    let mut candidate = world
        .households
        .iter()
        .map(|household| household.id.0)
        .max()
        .unwrap_or(0)
        .checked_add(1)?;
    while world
        .households
        .iter()
        .any(|household| household.id.0 == candidate)
    {
        candidate = candidate.checked_add(1)?;
    }
    Some(HouseholdId(candidate))
}

/// Creates one household and assigns its home lot.
///
/// This is the single owner of a fresh household insert; `split_household`
/// delegates its insert here after its member-selection checks. Validation
/// before mutation mirrors the split path: known and unoccupied home, current
/// topology epoch, population bound, transition capacity and existing
/// household/economy invariants.
pub fn register_household(
    world: &mut WorldState,
    context: &mut SimulationContext,
    request: &HouseholdRegistration,
    known_lots: Option<&BTreeSet<LotId>>,
) -> Result<(), HouseholdTransitionError> {
    if world
        .households
        .iter()
        .any(|household| household.id == request.household)
    {
        return Err(HouseholdTransitionError::DuplicateDestinationHousehold(
            request.household,
        ));
    }
    let Some(known_lots) = known_lots else {
        return Err(HouseholdTransitionError::MissingKnownLots);
    };
    if !known_lots.contains(&request.home_lot) {
        return Err(HouseholdTransitionError::UnknownHomeLot(request.home_lot));
    }
    if context
        .household_homes
        .values()
        .any(|home_lot| *home_lot == request.home_lot)
    {
        return Err(HouseholdTransitionError::OccupiedHomeLot(request.home_lot));
    }
    if context.population.policy.topology_epoch != Some(request.topology_epoch) {
        return Err(HouseholdTransitionError::StaleTopology);
    }
    if context
        .population
        .policy
        .max_households
        .is_some_and(|limit| world.households.len().saturating_add(1) > limit)
    {
        return Err(HouseholdTransitionError::HouseholdCapacityExceeded);
    }
    if world.households.len() >= HOUSEHOLD_TRANSITION_CAPACITY {
        return Err(HouseholdTransitionError::TransitionCapacityExceeded);
    }
    if validate_households(world, &context.household_homes, None).is_err() {
        return Err(HouseholdTransitionError::InvalidHouseholdState);
    }
    if crate::validate_economy_state(world, context).is_err() {
        return Err(HouseholdTransitionError::InvalidEconomyState);
    }
    world.households.push(crate::Household {
        id: request.household,
    });
    context
        .household_homes
        .insert(request.household, request.home_lot);
    Ok(())
}

pub fn move_household_home(
    world: &WorldState,
    context: &mut SimulationContext,
    household_id: HouseholdId,
    lot_id: LotId,
    topology_epoch: Option<u64>,
    known_lots: Option<&BTreeSet<LotId>>,
) -> Result<(), HouseholdTransitionError> {
    if !world
        .households
        .iter()
        .any(|household| household.id == household_id)
    {
        return Err(HouseholdTransitionError::UnknownSourceHousehold(
            household_id,
        ));
    }
    let Some(known_lots) = known_lots else {
        return Err(HouseholdTransitionError::MissingKnownLots);
    };
    if !known_lots.contains(&lot_id) {
        return Err(HouseholdTransitionError::UnknownHomeLot(lot_id));
    }
    if context
        .household_homes
        .iter()
        .any(|(other_household, home_lot)| *other_household != household_id && *home_lot == lot_id)
    {
        return Err(HouseholdTransitionError::OccupiedHomeLot(lot_id));
    }
    let Some(topology_epoch) = topology_epoch else {
        return Err(HouseholdTransitionError::MissingTopologyEpoch);
    };
    if context.population.policy.topology_epoch != Some(topology_epoch) {
        return Err(HouseholdTransitionError::StaleTopology);
    }
    if validate_households(world, &context.household_homes, None).is_err() {
        return Err(HouseholdTransitionError::InvalidHouseholdState);
    }
    if crate::validate_economy_state(world, context).is_err() {
        return Err(HouseholdTransitionError::InvalidEconomyState);
    }
    context.household_homes.insert(household_id, lot_id);
    Ok(())
}

pub fn validate_households(
    world: &WorldState,
    household_homes: &BTreeMap<HouseholdId, LotId>,
    known_lots: Option<&BTreeSet<LotId>>,
) -> Result<(), HouseholdValidationError> {
    let mut household_ids = BTreeSet::new();
    for household in &world.households {
        if !household_ids.insert(household.id) {
            return Err(HouseholdValidationError::DuplicateHousehold(household.id));
        }
        if let (Some(home_lot), Some(known_lots)) =
            (household_homes.get(&household.id).copied(), known_lots)
        {
            if !known_lots.contains(&home_lot) {
                return Err(HouseholdValidationError::UnknownHomeLot {
                    household: household.id,
                    lot: home_lot,
                });
            }
        }
    }
    for sim in &world.sims {
        if !household_ids.contains(&sim.household) {
            return Err(HouseholdValidationError::UnknownHousehold {
                sim: sim.id,
                household: sim.household,
            });
        }
    }
    if let Some(household_id) = household_homes
        .keys()
        .find(|household_id| !household_ids.contains(household_id))
        .copied()
    {
        return Err(HouseholdValidationError::UnknownHomeHousehold(household_id));
    }
    let mut home_lots = BTreeSet::new();
    for home_lot in household_homes.values() {
        if !home_lots.insert(*home_lot) {
            return Err(HouseholdValidationError::DuplicateHomeLot(*home_lot));
        }
    }
    Ok(())
}

pub const fn ticks_per_day() -> u64 {
    TICKS_PER_DAY
}
