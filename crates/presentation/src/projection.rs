//! Read-only projections over canonical state.
//!
//! Presentation owns no domain state: these functions only borrow the
//! canonical owners and return owned view data for the HUD and panels. The
//! application session driver calls them when building a frame.

use std::collections::BTreeMap;

use replatform_simulation::{
    ActionStatus, EconomicSource, EmotionState, GameTime, HouseholdId, NeedKind, Needs,
    PopulationEventKind, SimId, SimulationContext, SimulationTrace, Tick, Traits, WorldState,
};
use replatform_world::{
    BuildingId, DistrictLayout, LotId, ObjectId, RegionId, RegionResidency, StreamingState,
    WorldLocation, WorldObjectKind,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActionProjection {
    pub id: u64,
    pub status: ActionStatus,
    pub remaining_ticks: u32,
}

/// Effective satisfaction of every need kind.
///
/// Presentation-owned read-only view: it never writes back to the canonical
/// `Needs` owner and keeps the underlying map private.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NeedValues(BTreeMap<NeedKind, f32>);

impl NeedValues {
    /// Every kind set to the same satisfaction.
    pub fn full(value: f32) -> Self {
        NeedKind::ALL
            .into_iter()
            .map(|kind| (kind, value))
            .collect()
    }

    pub fn get(&self, kind: NeedKind) -> Option<f32> {
        self.0.get(&kind).copied()
    }
}

impl FromIterator<(NeedKind, f32)> for NeedValues {
    fn from_iter<T: IntoIterator<Item = (NeedKind, f32)>>(iter: T) -> Self {
        Self(iter.into_iter().collect())
    }
}

/// Read-only need values of one Sim without materializing them.
fn need_values(needs: &Needs, time: GameTime) -> NeedValues {
    NeedKind::ALL
        .into_iter()
        .map(|kind| (kind, needs.value(kind, time)))
        .collect()
}

/// Latest trace event that explains a need change, attributed to its Sim.
///
/// Only events already emitted by the runtime are used, so the projection adds
/// no new provenance owner and does not change replay hashes.
fn need_reasons(trace: &SimulationTrace) -> BTreeMap<SimId, BTreeMap<NeedKind, &'static str>> {
    let mut reasons: BTreeMap<SimId, BTreeMap<NeedKind, &'static str>> = BTreeMap::new();
    for event in trace.events() {
        // `decision_need_*` names are the stable trace contract emitted by
        // the autonomy reason tracing; presentation only labels them.
        let kind = match event.name {
            "hunger_restored" => NeedKind::Hunger,
            "relationship_changed" => NeedKind::Social,
            "sleep_completed" => NeedKind::Energy,
            "decision_need_hunger" => NeedKind::Hunger,
            "decision_need_social" => NeedKind::Social,
            "decision_need_energy" => NeedKind::Energy,
            "decision_need_hygiene" => NeedKind::Hygiene,
            "decision_need_bladder" => NeedKind::Bladder,
            "decision_need_fun" => NeedKind::Fun,
            _ => continue,
        };
        reasons
            .entry(SimId(event.value))
            .or_default()
            .insert(kind, event.name);
    }
    reasons
}

#[derive(Clone, Debug, PartialEq)]
pub struct SimProjection {
    pub id: SimId,
    pub needs: NeedValues,
    /// Canonical lot-local location; `None` when the Sim has no known lot.
    ///
    /// `CellId` is lot-local, so a bare cell is never a complete location.
    pub location: Option<WorldLocation>,
    pub action: Option<ActionProjection>,
}

/// Read-only inspection data for one Sim, owned by the presentation frame.
#[derive(Clone, Debug, PartialEq)]
pub struct SimInspectionProjection {
    pub id: SimId,
    /// Authored name; `None` keeps the legacy "Sim N" label.
    pub display_name: Option<String>,
    pub needs: NeedValues,
    /// Latest known reason per need, derived from the bounded trace.
    pub need_reasons: BTreeMap<NeedKind, &'static str>,
    pub household: HouseholdId,
    pub traits: Traits,
    pub emotions: Vec<EmotionState>,
    pub actions: Vec<ActionProjection>,
    pub location: Option<WorldLocation>,
    /// Residency of the region containing the Sim's location, when known.
    pub region_residency: Option<RegionResidency>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObjectProjection {
    pub id: ObjectId,
    pub kind: WorldObjectKind,
    pub location: Option<WorldLocation>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DistrictProjection {
    pub region_count: usize,
    pub loaded_region_count: usize,
}

/// One canonical lot in the city/household overview list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LotOverviewProjection {
    pub id: LotId,
    pub region_id: RegionId,
    pub building_id: Option<BuildingId>,
    /// Household whose home lot this is, if any.
    pub household: Option<HouseholdId>,
    /// Sims currently assigned to this lot, in canonical Sim order.
    pub residents: Vec<SimId>,
}

/// One household in the overview list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HouseholdOverviewProjection {
    pub id: HouseholdId,
    pub home_lot: Option<LotId>,
    /// Members in canonical Sim order.
    pub members: Vec<SimId>,
}

/// Read-only city/household overview derived from canonical lots and homes.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct OverviewProjection {
    pub lots: Vec<LotOverviewProjection>,
    pub households: Vec<HouseholdOverviewProjection>,
}

/// Upper bound of story events shown in the notification panel.
///
/// The panel is a bounded HUD surface, not a history owner: older events stay
/// in the canonical ledgers and can be re-derived from them.
pub const MAX_NOTIFICATIONS: usize = 8;

/// Bounds derived story events to the newest-first notification window.
pub fn bounded_notifications(mut events: Vec<StoryEvent>) -> Vec<StoryEvent> {
    events.reverse();
    events.truncate(MAX_NOTIFICATIONS);
    events
}

#[derive(Clone, Debug, PartialEq)]
pub struct PresentationSnapshot {
    pub tick: Tick,
    pub replay_hash: u64,
    pub sims: Vec<SimProjection>,
    pub objects: Vec<ObjectProjection>,
    pub district: Option<DistrictProjection>,
}

/// Versioned outcome for the generational presentation boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GenerationalGuiBoundaryDisposition {
    /// The current presentation model cannot safely expose the required state yet.
    Deferred,
    /// The boundary is intentionally not supported by the current runtime.
    Unsupported,
}

/// Provenance-bearing report for the opt-in generational GUI capability check.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GenerationalGuiBoundaryReport {
    pub schema_version: &'static str,
    pub source_task: &'static str,
    pub fixture_id: &'static str,
    pub disposition: GenerationalGuiBoundaryDisposition,
    pub reason: &'static str,
    pub missing_capabilities: &'static [&'static str],
    pub fixed_tick_authority: bool,
    pub renderer_authority: bool,
}

/// Returns the explicit current generational GUI boundary without mutating runtime state.
pub const fn generational_gui_boundary_report() -> GenerationalGuiBoundaryReport {
    GenerationalGuiBoundaryReport {
        schema_version: "generational-gui-boundary-v1",
        source_task: "TASK-049",
        fixture_id: "replatform-presentation-generational-gui-boundary-v1",
        disposition: GenerationalGuiBoundaryDisposition::Deferred,
        reason: "PresentationSnapshot does not yet represent generational lifecycle/provenance or reconcile lifecycle membership",
        missing_capabilities: &[
            "generational_lifecycle_projection",
            "stable_generation_and_provenance_fields",
            "lifecycle_entity_reconciliation",
        ],
        fixed_tick_authority: true,
        renderer_authority: false,
    }
}

pub fn project(
    world: &WorldState,
    context: &SimulationContext,
    trace: &SimulationTrace,
    district: Option<&DistrictLayout>,
    streaming: Option<&StreamingState>,
) -> PresentationSnapshot {
    let sims = world
        .sims
        .iter()
        .map(|sim| SimProjection {
            id: sim.id,
            needs: need_values(&sim.needs, GameTime::new(world.time.tick)),
            location: district.and_then(|district| sim_location(world, context, district, sim.id)),
            action: sim.actions.front().map(|action| ActionProjection {
                id: action.id.0,
                status: action.status,
                remaining_ticks: action.remaining_ticks,
            }),
        })
        .collect();
    let objects = world
        .objects
        .iter()
        .map(|object| ObjectProjection {
            id: object.id,
            kind: object.kind,
            location: district
                .and_then(|district| district.object_locations.get(&object.id).copied()),
        })
        .collect();
    let district = district.map(|district| DistrictProjection {
        region_count: district.regions.len(),
        loaded_region_count: streaming.map_or(0, StreamingState::loaded_count),
    });
    PresentationSnapshot {
        tick: world.time.tick,
        replay_hash: trace.replay_hash(),
        sims,
        objects,
        district,
    }
}

/// Builds a complete lot-local location for one Sim.
///
/// The lot comes from the simulated household assignment; the cell comes from
/// world movement state. A missing lot means the location is unknown rather
/// than lot 0.
fn sim_location(
    world: &WorldState,
    context: &SimulationContext,
    district: &DistrictLayout,
    sim_id: SimId,
) -> Option<WorldLocation> {
    let lot = context
        .sim_lots
        .get(&sim_id)
        .and_then(|lot_id| district.lots.get(lot_id))?;
    Some(WorldLocation {
        region_id: lot.region_id,
        lot_id: lot.id,
        building_id: lot.building_id,
        cell_id: world.sim_positions.get(&sim_id).copied(),
    })
}

/// Projects canonical Sim inspection data for HUD/panels. Read-only: the
/// session driver calls it when building a frame.
pub fn project_sim_inspection(
    world: &WorldState,
    context: &SimulationContext,
    district: &DistrictLayout,
    streaming: &StreamingState,
    trace: &SimulationTrace,
) -> Vec<SimInspectionProjection> {
    let mut reasons = need_reasons(trace);
    world
        .sims
        .iter()
        .map(|sim| {
            let location = sim_location(world, context, district, sim.id);
            let region_residency = location.and_then(|location| {
                streaming
                    .regions
                    .get(&location.region_id)
                    .map(|lease| lease.status)
            });
            SimInspectionProjection {
                id: sim.id,
                display_name: context
                    .identities
                    .get(&sim.id)
                    .map(|identity| identity.display_name.clone())
                    .filter(|name| !name.is_empty()),
                needs: need_values(&sim.needs, GameTime::new(world.time.tick)),
                need_reasons: reasons.remove(&sim.id).unwrap_or_default(),
                household: sim.household,
                traits: context.traits.get(&sim.id).copied().unwrap_or_default(),
                emotions: context.emotions.get(&sim.id).cloned().unwrap_or_default(),
                actions: sim
                    .actions
                    .iter()
                    .map(|action| ActionProjection {
                        id: action.id.0,
                        status: action.status,
                        remaining_ticks: action.remaining_ticks,
                    })
                    .collect(),
                location,
                region_residency,
            }
        })
        .collect()
}

/// Projects the read-only city/household overview list.
///
/// Lots and households come from their canonical owners; the inverse maps
/// only join them for display and never become a second source of truth.
pub fn project_overview(
    world: &WorldState,
    context: &SimulationContext,
    district: &DistrictLayout,
) -> OverviewProjection {
    let household_by_lot: BTreeMap<LotId, HouseholdId> = context
        .household_homes
        .iter()
        .map(|(household, lot)| (*lot, *household))
        .collect();
    let mut residents_by_lot: BTreeMap<LotId, Vec<SimId>> = BTreeMap::new();
    let mut members_by_household: BTreeMap<HouseholdId, Vec<SimId>> = BTreeMap::new();
    for sim in &world.sims {
        members_by_household
            .entry(sim.household)
            .or_default()
            .push(sim.id);
        if let Some(lot) = context.sim_lots.get(&sim.id) {
            residents_by_lot.entry(*lot).or_default().push(sim.id);
        }
    }
    let lots = district
        .lots
        .values()
        .map(|lot| LotOverviewProjection {
            id: lot.id,
            region_id: lot.region_id,
            building_id: lot.building_id,
            household: household_by_lot.get(&lot.id).copied(),
            residents: residents_by_lot.remove(&lot.id).unwrap_or_default(),
        })
        .collect();
    let households = world
        .households
        .iter()
        .map(|household| HouseholdOverviewProjection {
            id: household.id,
            home_lot: context.household_homes.get(&household.id).copied(),
            members: members_by_household
                .remove(&household.id)
                .unwrap_or_default(),
        })
        .collect();
    OverviewProjection { lots, households }
}

/// Beta-significant story event kind (TASK-090 MVP set).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoryEventKind {
    Birth,
    DeathEstate,
    WorkCompleted,
    IncomeSettled,
    AgingTransition,
    HouseholdTransition,
}

/// Confirmed outcome status; pending/failed are never shown as completed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StoryEventStatus {
    Completed,
    Pending,
    Failed(String),
    Unsupported(String),
}

/// Derived story projection over canonical state. Presentation owns no
/// separate history authority: after save/load the same events are rebuilt
/// from the same persisted ledgers with identical keys (TASK-090).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoryEvent {
    pub key: String,
    pub tick: Tick,
    pub kind: StoryEventKind,
    pub status: StoryEventStatus,
    pub participants: Vec<SimId>,
    pub summary: String,
}

fn story_event(
    key: String,
    tick: Tick,
    kind: StoryEventKind,
    status: StoryEventStatus,
    participants: Vec<SimId>,
    summary: String,
) -> StoryEvent {
    StoryEvent {
        key,
        tick,
        kind,
        status,
        participants,
        summary,
    }
}

fn household_members(kind: &PopulationEventKind) -> Vec<SimId> {
    match kind {
        PopulationEventKind::SplitHousehold { member_ids, .. }
        | PopulationEventKind::CohabitationSplit { member_ids, .. } => member_ids.clone(),
        PopulationEventKind::HouseholdJoin { member_id, .. } => vec![*member_id],
        _ => Vec::new(),
    }
}

/// Derives the MVP story-event set from canonical world/context ledgers.
/// Social interactions are deliberately excluded: canonical state stores
/// only interaction IDs, so participants cannot be reconstructed honestly
/// after restore (deferred in TASK-090 spec).
pub fn project_story_events(world: &WorldState, context: &SimulationContext) -> Vec<StoryEvent> {
    let mut events = Vec::new();
    let completed = StoryEventStatus::Completed;
    let pending = StoryEventStatus::Pending;

    for event in context.population.pending.values() {
        match &event.kind {
            PopulationEventKind::Birth { sim, parents, .. } => events.push(story_event(
                format!("birth:{}", event.id.0),
                event.due_tick,
                StoryEventKind::Birth,
                pending.clone(),
                parents.iter().copied().chain(Some(sim.id)).collect(),
                format!("birth pending for {:?}", sim.id),
            )),
            PopulationEventKind::BirthRequest { parents, .. } => events.push(story_event(
                format!("birth:{}", event.id.0),
                event.due_tick,
                StoryEventKind::Birth,
                pending.clone(),
                parents.clone(),
                "birth request pending".to_owned(),
            )),
            PopulationEventKind::Death { sim_id, .. } => events.push(story_event(
                format!("death:{}", event.id.0),
                event.due_tick,
                StoryEventKind::DeathEstate,
                pending.clone(),
                vec![*sim_id],
                format!("death pending for {sim_id:?}"),
            )),
            kind @ (PopulationEventKind::SplitHousehold { .. }
            | PopulationEventKind::CohabitationSplit { .. }
            | PopulationEventKind::HouseholdJoin { .. }) => events.push(story_event(
                format!("household:{}", event.id.0),
                event.due_tick,
                StoryEventKind::HouseholdTransition,
                pending.clone(),
                household_members(kind),
                "household transition pending".to_owned(),
            )),
            PopulationEventKind::MoveHomeAtEpoch { household_id, .. } => events.push(story_event(
                format!("household:{}", event.id.0),
                event.due_tick,
                StoryEventKind::HouseholdTransition,
                pending.clone(),
                Vec::new(),
                format!("household {household_id:?} move pending"),
            )),
            PopulationEventKind::MoveHome { household_id, .. } => events.push(story_event(
                format!("household:{}", event.id.0),
                event.due_tick,
                StoryEventKind::HouseholdTransition,
                StoryEventStatus::Unsupported("legacy MoveHome unsupported".to_owned()),
                Vec::new(),
                format!("household {household_id:?} legacy move unsupported"),
            )),
            PopulationEventKind::Deferred { subject_id, .. } => events.push(story_event(
                format!("deferred:{}", event.id.0),
                event.due_tick,
                StoryEventKind::HouseholdTransition,
                StoryEventStatus::Unsupported("Deferred unsupported".to_owned()),
                vec![*subject_id],
                "deferred event unsupported".to_owned(),
            )),
        }
    }
    for failure in context.population.failed.values() {
        let event = &failure.event;
        let status = StoryEventStatus::Failed(format!("{:?}", failure.code));
        match &event.kind {
            PopulationEventKind::Birth { sim, parents, .. } => events.push(story_event(
                format!("birth:{}", event.id.0),
                event.due_tick,
                StoryEventKind::Birth,
                status,
                parents.iter().copied().chain(Some(sim.id)).collect(),
                format!("birth failed for {:?}", sim.id),
            )),
            PopulationEventKind::BirthRequest { parents, .. } => events.push(story_event(
                format!("birth:{}", event.id.0),
                event.due_tick,
                StoryEventKind::Birth,
                status,
                parents.clone(),
                "birth request failed".to_owned(),
            )),
            PopulationEventKind::Death { sim_id, .. } => events.push(story_event(
                format!("death:{}", event.id.0),
                event.due_tick,
                StoryEventKind::DeathEstate,
                status,
                vec![*sim_id],
                format!("death failed for {sim_id:?}"),
            )),
            kind @ (PopulationEventKind::SplitHousehold { .. }
            | PopulationEventKind::CohabitationSplit { .. }
            | PopulationEventKind::HouseholdJoin { .. }) => events.push(story_event(
                format!("household:{}", event.id.0),
                event.due_tick,
                StoryEventKind::HouseholdTransition,
                status,
                household_members(kind),
                "household transition failed".to_owned(),
            )),
            PopulationEventKind::MoveHome { household_id, .. } => events.push(story_event(
                format!("household:{}", event.id.0),
                event.due_tick,
                StoryEventKind::HouseholdTransition,
                StoryEventStatus::Unsupported(format!("{:?}", failure.code)),
                Vec::new(),
                format!("household {household_id:?} legacy move unsupported"),
            )),
            PopulationEventKind::MoveHomeAtEpoch { household_id, .. } => events.push(story_event(
                format!("household:{}", event.id.0),
                event.due_tick,
                StoryEventKind::HouseholdTransition,
                status,
                Vec::new(),
                format!("household {household_id:?} move failed"),
            )),
            PopulationEventKind::Deferred { subject_id, .. } => events.push(story_event(
                format!("deferred:{}", event.id.0),
                event.due_tick,
                StoryEventKind::HouseholdTransition,
                StoryEventStatus::Unsupported(format!("{:?}", failure.code)),
                vec![*subject_id],
                "deferred event unsupported".to_owned(),
            )),
        }
    }
    for event in context.population.applied.values() {
        match &event.kind {
            PopulationEventKind::Birth {
                sim,
                parents,
                birth_tick,
            } => events.push(story_event(
                format!("birth:{}", event.id.0),
                *birth_tick,
                StoryEventKind::Birth,
                completed.clone(),
                parents.iter().copied().chain(Some(sim.id)).collect(),
                format!("{:?} born", sim.id),
            )),
            PopulationEventKind::BirthRequest {
                parents,
                birth_tick,
                ..
            } => events.push(story_event(
                format!("birth:{}", event.id.0),
                *birth_tick,
                StoryEventKind::Birth,
                completed.clone(),
                parents.clone(),
                "birth applied".to_owned(),
            )),
            kind @ (PopulationEventKind::SplitHousehold { .. }
            | PopulationEventKind::CohabitationSplit { .. }
            | PopulationEventKind::HouseholdJoin { .. }) => events.push(story_event(
                format!("household:{}", event.id.0),
                event.due_tick,
                StoryEventKind::HouseholdTransition,
                completed.clone(),
                household_members(kind),
                "household transition applied".to_owned(),
            )),
            PopulationEventKind::MoveHomeAtEpoch { household_id, .. } => events.push(story_event(
                format!("household:{}", event.id.0),
                event.due_tick,
                StoryEventKind::HouseholdTransition,
                completed.clone(),
                Vec::new(),
                format!("household {household_id:?} moved"),
            )),
            PopulationEventKind::MoveHome { household_id, .. } => events.push(story_event(
                format!("household:{}", event.id.0),
                event.due_tick,
                StoryEventKind::HouseholdTransition,
                StoryEventStatus::Unsupported("legacy MoveHome unsupported".to_owned()),
                Vec::new(),
                format!("household {household_id:?} legacy move unsupported"),
            )),
            PopulationEventKind::Deferred { subject_id, .. } => events.push(story_event(
                format!("deferred:{}", event.id.0),
                event.due_tick,
                StoryEventKind::HouseholdTransition,
                StoryEventStatus::Unsupported("Deferred unsupported".to_owned()),
                vec![*subject_id],
                "deferred event unsupported".to_owned(),
            )),
            PopulationEventKind::Death { .. } => {}
        }
    }
    for (deceased, decision) in &context.estate_decisions {
        let record_tick = context
            .lifecycle
            .records
            .get(deceased)
            .and_then(|record| record.death_tick)
            .or_else(|| {
                context
                    .lifecycle
                    .events
                    .get(&replatform_simulation::LifecycleEventKey::Death(*deceased))
                    .copied()
            })
            .unwrap_or(Tick(0));
        let mut participants = vec![*deceased];
        if let Some(beneficiary) = decision.beneficiary {
            participants.push(beneficiary);
        }
        events.push(story_event(
            format!("estate:{deceased:?}"),
            record_tick,
            StoryEventKind::DeathEstate,
            completed.clone(),
            participants,
            format!("{deceased:?} died; disposition {:?}", decision.disposition),
        ));
    }
    for (sim_id, record) in &context.lifecycle.records {
        if record.death_tick.is_some() && !context.estate_decisions.contains_key(sim_id) {
            events.push(story_event(
                format!("estate:{sim_id:?}"),
                record.death_tick.unwrap_or(world.time.tick),
                StoryEventKind::DeathEstate,
                completed.clone(),
                vec![*sim_id],
                format!("{sim_id:?} died"),
            ));
        }
        let adult_tick = record
            .birth_tick
            .0
            .saturating_add(context.lifecycle.policy.newborn_ticks);
        if adult_tick <= world.time.tick.0
            && matches!(
                record.stage,
                replatform_simulation::LifeStage::Adult | replatform_simulation::LifeStage::Elder
            )
        {
            events.push(story_event(
                format!("aging:{sim_id:?}"),
                Tick(adult_tick),
                StoryEventKind::AgingTransition,
                completed.clone(),
                vec![*sim_id],
                format!("{sim_id:?} reached adulthood"),
            ));
        }
    }
    for transaction in context.economy.transactions.values() {
        if let EconomicSource::WorkCompletion { schedule_id } = transaction.source {
            let participants = context
                .work_schedules
                .get(&schedule_id)
                .map(|schedule| schedule.sim_id)
                .into_iter()
                .collect::<Vec<_>>();
            events.push(story_event(
                format!("work:{}", transaction.id.0),
                transaction.tick,
                StoryEventKind::WorkCompleted,
                completed.clone(),
                participants.clone(),
                format!("work completed, income {}", transaction.amount.0),
            ));
            events.push(story_event(
                format!("income:{}", transaction.id.0),
                transaction.tick,
                StoryEventKind::IncomeSettled,
                completed.clone(),
                participants,
                format!("income settled: {}", transaction.amount.0),
            ));
        }
    }
    events.sort_by(|left, right| left.key.cmp(&right.key));
    events.dedup_by(|left, right| left.key == right.key);
    events.sort_by(|left, right| (left.tick, &left.key).cmp(&(right.tick, &right.key)));
    events
}
