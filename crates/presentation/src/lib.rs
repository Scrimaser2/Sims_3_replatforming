#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

/// Fixed-tick rate of the canonical simulation, in hertz (TASK-102 / I-13).
const FIXED_TICK_HZ: f64 = TICKS_PER_SECOND as f64;

/// Maximum canonical ticks executed per rendered frame.
///
/// Catch-up debt policy (explicit, not silent): `Time<Virtual>` first bounds
/// how much time one frame may add (`VIRTUAL_MAX_DELTA`, so a long stall
/// contributes at most that much virtual time). `FixedUpdate` then runs at
/// most this many steps per frame; any further whole steps still pending in
/// `Time<Fixed>` overstep are discarded and counted in
/// `ClampedSimulationDebt`, and the sub-tick remainder is carried over.
/// Canonical tick numbers never skip: discarded time simply never becomes
/// ticks, so under sustained overload the simulation runs in slow motion
/// relative to the wall clock instead of spiralling. The discarded count is
/// observable (resource + HUD label), never silent.
pub const MAX_FIXED_STEPS_PER_FRAME: u64 = 4;

/// Maximum real time `Time<Virtual>` may turn into virtual time in one frame.
/// A longer stall is clamped to this duration (before the speed multiplier),
/// mirroring Bevy's virtual-clock stall protection.
pub const VIRTUAL_MAX_DELTA: Duration = Duration::from_millis(250);

const CONTROL_PANEL_MARGIN_PX: f32 = 12.0;
const CONTROL_PANEL_WIDTH_PX: f32 = 340.0;
const CONTROL_PANEL_HEIGHT_FRACTION: f32 = 0.96;
const CONTROL_PANEL_TOTAL_WIDTH_PX: f32 = CONTROL_PANEL_MARGIN_PX + CONTROL_PANEL_WIDTH_PX;
const CAMERA_VIEWPORT_MARGIN_PX: f32 = 48.0;
const CAMERA_MIN_AVAILABLE_WIDTH_PX: f32 = 320.0;
const CAMERA_MIN_AVAILABLE_HEIGHT_PX: f32 = 240.0;

fn pointer_over_control_panel(cursor: Vec2, viewport: Vec2) -> bool {
    cursor.x >= viewport.x - CONTROL_PANEL_TOTAL_WIDTH_PX
        && cursor.y >= CONTROL_PANEL_MARGIN_PX
        && cursor.y <= viewport.y * CONTROL_PANEL_HEIGHT_FRACTION + CONTROL_PANEL_MARGIN_PX
}
use replatform_simulation::{
    advance_action_queues, demo_world, enqueue_actions, trace_tick, Action, ActionId, ActionKind,
    ActionStatus, EconomicSource, EmotionState, GameTime, HouseholdId, PopulationEventKind,
    Scheduler, SimId, SimulationContext, SimulationPhase, SimulationSeed, SimulationTrace, Tick,
    Traits, WorldState, TICKS_PER_SECOND,
};
use replatform_world::{
    CellId, DistrictLayout, ObjectId, RegionId, RegionResidency, StreamingState, WorldLocation,
    WorldObjectKind,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActionProjection {
    pub id: u64,
    pub status: ActionStatus,
    pub remaining_ticks: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SimProjection {
    pub id: SimId,
    pub hunger: f32,
    pub position: Option<CellId>,
    pub action: Option<ActionProjection>,
}

#[derive(Clone, Debug, PartialEq)]
struct SimInspectionProjection {
    id: SimId,
    social_need: f32,
    household: HouseholdId,
    traits: Traits,
    emotions: Vec<EmotionState>,
    actions: Vec<ActionProjection>,
    location: Option<WorldLocation>,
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
    trace: &SimulationTrace,
    district: Option<&DistrictLayout>,
    streaming: Option<&StreamingState>,
) -> PresentationSnapshot {
    let sims = world
        .sims
        .iter()
        .map(|sim| SimProjection {
            id: sim.id,
            hunger: sim.hunger.value_at(GameTime::new(world.time.tick)),
            position: world.sim_positions.get(&sim.id).copied(),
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

fn project_sim_inspection(
    world: &WorldState,
    context: &SimulationContext,
    district: &DistrictLayout,
) -> Vec<SimInspectionProjection> {
    world
        .sims
        .iter()
        .map(|sim| SimInspectionProjection {
            id: sim.id,
            social_need: sim.social_need.value_at(GameTime::new(world.time.tick)),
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
            location: context
                .sim_lots
                .get(&sim.id)
                .and_then(|lot_id| district.lots.get(lot_id))
                .map(|lot| WorldLocation {
                    region_id: lot.region_id,
                    lot_id: lot.id,
                    building_id: lot.building_id,
                    cell_id: world.sim_positions.get(&sim.id).copied(),
                }),
        })
        .collect()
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

#[derive(Resource)]
struct PresentationSimulation {
    world: WorldState,
    context: SimulationContext,
    trace: SimulationTrace,
    scheduler: Scheduler,
    district: DistrictLayout,
    streaming: StreamingState,
}

#[derive(Resource, Default)]
struct SelectedSim(Option<SimId>);

/// Cache key for camera fitting: refit when either the viewport or the
/// scene bounds change (M-PR-05), not only on resize.
#[derive(Clone, Copy, Debug, PartialEq)]
struct CameraFitKey {
    viewport: Vec2,
    minimum: Vec2,
    maximum: Vec2,
}

#[derive(Resource, Default)]
struct CameraFraming(Option<CameraFitKey>);

#[derive(Clone, Copy, Component)]
enum UiCommand {
    TogglePause,
    SetSpeed(u8),
    Select(SimId),
    Queue(ActionKind),
    CancelFrontQueued,
}

/// Typed outcome of a player queue command (TASK-091).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlayerQueueOutcome {
    QueuedFront(u64),
    QueuedBehindRunning(u64),
}

/// Typed rejection of a player queue command; never mutates canonical state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlayerQueueRejection {
    MissingSim,
    MissingFoodObject,
    MissingBedObject,
    QueueFull,
    UnsupportedKind,
}

/// Queues a player Eat/Sleep action for `sim_id` (TASK-091 contract).
///
/// Revalidates the required world object at command time. The action jumps
/// ahead of queued autonomy actions but never preempts a Running front
/// action (then it appends). Canonical queue cap and ID allocation mirror
/// `enqueue_actions` (bounded, checked, never wraps).
pub fn apply_player_queue(
    world: &mut WorldState,
    sim_id: SimId,
    kind: ActionKind,
) -> Result<PlayerQueueOutcome, PlayerQueueRejection> {
    match kind {
        ActionKind::Eat => {
            let has_food = world
                .objects
                .iter()
                .any(|object| object.kind == replatform_world::WorldObjectKind::Fridge);
            if !has_food {
                return Err(PlayerQueueRejection::MissingFoodObject);
            }
        }
        ActionKind::Sleep => {
            let has_bed = world
                .objects
                .iter()
                .any(|object| object.kind == replatform_world::WorldObjectKind::Bed);
            if !has_bed {
                return Err(PlayerQueueRejection::MissingBedObject);
            }
        }
        _ => return Err(PlayerQueueRejection::UnsupportedKind),
    }
    let sim = world
        .sims
        .iter_mut()
        .find(|candidate| candidate.id == sim_id)
        .ok_or(PlayerQueueRejection::MissingSim)?;
    if sim.actions.len() >= replatform_simulation::MAX_SIM_ACTION_QUEUE_LENGTH
        || sim.next_action_id == u64::MAX
    {
        return Err(PlayerQueueRejection::QueueFull);
    }
    let action_id = sim.next_action_id;
    sim.next_action_id += 1;
    let action = Action::new(replatform_simulation::ActionId(action_id), kind, 200);
    let front_running = sim
        .actions
        .front()
        .is_some_and(|front| front.status == ActionStatus::Running);
    let outcome = if front_running {
        sim.actions.push_back(action);
        PlayerQueueOutcome::QueuedBehindRunning(action_id)
    } else {
        sim.actions.push_front(action);
        PlayerQueueOutcome::QueuedFront(action_id)
    };
    Ok(outcome)
}

/// Typed rejection of a player cancel command.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlayerCancelRejection {
    MissingSim,
    NoQueuedAction,
}

/// Cancels the first Queued (never Running) action of `sim_id`.
pub fn apply_player_cancel_front_queued(
    world: &mut WorldState,
    sim_id: SimId,
) -> Result<u64, PlayerCancelRejection> {
    let sim = world
        .sims
        .iter_mut()
        .find(|candidate| candidate.id == sim_id)
        .ok_or(PlayerCancelRejection::MissingSim)?;
    let Some(position) = sim
        .actions
        .iter()
        .position(|action| action.status == ActionStatus::Queued)
    else {
        return Err(PlayerCancelRejection::NoQueuedAction);
    };
    let removed = sim
        .actions
        .remove(position)
        .expect("queued position just located");
    Ok(removed.id.0)
}

/// Latest typed player-command outcome shown in the HUD. Presentation-only
/// feedback state; never persisted and never a second canonical authority.
#[derive(Debug, Default, Resource)]
struct CommandFeedback(Option<String>);

#[derive(Resource, Default)]
struct PendingCommands(Vec<UiCommand>);

#[derive(Resource, Clone)]
struct CurrentPresentation {
    snapshot: PresentationSnapshot,
    sims: Vec<SimInspectionProjection>,
    /// Bumped on every (re)projection; gates entity reconciliation,
    /// position sync and HUD formatting so a paused frame does no
    /// clone/format work (M-PR-02).
    version: u64,
}

/// Set when a UI command mutated canonical state outside a tick (e.g.
/// queueing an action while paused); the next `Update` reprojects once.
#[derive(Resource, Default)]
struct ProjectionDirty(bool);

/// Observable count of whole fixed steps discarded by the catch-up clamp.
/// See the debt policy on `MAX_FIXED_STEPS_PER_FRAME`.
#[derive(Resource, Default)]
struct ClampedSimulationDebt(u64);

#[derive(Component)]
struct PresentationSim(SimId);

#[derive(Component)]
struct PresentationObject(ObjectId);

#[derive(Component)]
struct SimDetails;

type SimDetailsTextQuery<'world, 'state> = Query<
    'world,
    'state,
    &'static mut Text,
    (
        With<SimDetails>,
        Without<ClockLabel>,
        Without<NavigationLabel>,
    ),
>;

#[derive(Component)]
struct ClockLabel;

type ClockLabelTextQuery<'world, 'state> = Query<
    'world,
    'state,
    &'static mut Text,
    (
        With<ClockLabel>,
        Without<SimDetails>,
        Without<NavigationLabel>,
    ),
>;

#[derive(Component)]
struct NavigationLabel;

type NavigationLabelTextQuery<'world, 'state> = Query<
    'world,
    'state,
    &'static mut Text,
    (
        With<NavigationLabel>,
        Without<SimDetails>,
        Without<ClockLabel>,
    ),
>;

type UiCommandButtonQuery<'world, 'state> = Query<
    'world,
    'state,
    (&'static Interaction, &'static UiCommand),
    (Changed<Interaction>, With<Button>),
>;

#[derive(Component)]
struct ControlPanel;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum NavigationFeedback {
    AtLocation { lot: u32, cell: Option<u32> },
    Loading(RegionId),
    Unavailable,
}

pub struct PresentationStartup {
    pub world: WorldState,
    pub context: SimulationContext,
    pub district: DistrictLayout,
    pub streaming: StreamingState,
}

/// Applies the built-in demo tuning to `world`. An empty world is a valid
/// presentation state (M-PR-01): tuning that needs a Sim is skipped, the
/// demo object is still added.
fn prepare_demo_world(world: &mut WorldState) {
    if let Some(sim) = world.sims.first_mut() {
        sim.hunger.value = 0.35;
        enqueue_actions(sim, [Action::new(ActionId(0), ActionKind::Eat, 20)]);
    }
    world.objects.push(replatform_simulation::WorldObject {
        id: ObjectId(1),
        kind: WorldObjectKind::Fridge,
    });
}

/// Launches the small built-in presentation scene for callers without an app-owned fixture.
pub fn run() {
    let mut world = demo_world();
    prepare_demo_world(&mut world);
    run_with_startup(PresentationStartup {
        world,
        context: SimulationContext::new(SimulationSeed(42)),
        district: DistrictLayout::default(),
        streaming: StreamingState::default(),
    });
}

/// Starts the GUI with canonical state assembled by the application composition root.
pub fn run_with_startup(startup: PresentationStartup) {
    let PresentationStartup {
        world,
        context,
        district,
        streaming,
    } = startup;
    let trace = SimulationTrace::default();
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Time, trace_tick)
        .with_phase_system(SimulationPhase::Actions, advance_action_queues);
    let initial = CurrentPresentation {
        snapshot: project(&world, &trace, Some(&district), Some(&streaming)),
        sims: project_sim_inspection(&world, &context, &district),
        version: 1,
    };

    let mut app = App::new();
    app.insert_resource(PresentationSimulation {
        world,
        context,
        trace,
        scheduler,
        district,
        streaming,
    });
    app.insert_resource(initial);
    app.insert_resource(ProjectionDirty::default());
    app.insert_resource(ClampedSimulationDebt::default());
    app.insert_resource(SelectedSim(None));
    app.insert_resource(CameraFraming::default());
    app.insert_resource(PendingCommands::default());
    app.insert_resource(CommandFeedback::default());
    app.add_plugins(DefaultPlugins);
    configure_presentation_time(&mut app);
    app.add_systems(Startup, setup);
    configure_presentation_schedule(&mut app).run();
}

/// Pins simulation time to the canonical fixed tick: `Time<Fixed>` steps at
/// `TICKS_PER_SECOND` Hz, and `Time<Virtual>` (pause/speed) clamps one
/// frame's contribution to `VIRTUAL_MAX_DELTA` real time. Must be called
/// after `TimePlugin`/`DefaultPlugins` inserted the time resources.
///
/// Pause/speed semantics: handlers in `Update` call
/// `Time<Virtual>::pause`/`unpause`/`set_relative_speed_f64`; per Bevy, such
/// a change applies from the next frame's virtual advance (the frame already
/// being processed is unaffected). `FixedUpdate` does not run at all while
/// the virtual clock is paused.
fn configure_presentation_time(app: &mut App) {
    app.world_mut()
        .resource_mut::<Time<Fixed>>()
        .set_timestep_hz(FIXED_TICK_HZ);
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(VIRTUAL_MAX_DELTA);
}

fn configure_presentation_schedule(app: &mut App) -> &mut App {
    app.add_systems(Startup, setup_ui)
        // Simulation advance + projection live in FixedUpdate (I-13): each
        // run is exactly one canonical tick at TICKS_PER_SECOND Hz, driven
        // by Time<Virtual>, never by render time.
        .add_systems(
            FixedUpdate,
            (
                clamp_fixed_catch_up,
                advance_presentation_simulation,
                refresh_projection,
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                handle_keyboard_controls,
                handle_ui_commands,
                apply_pending_commands,
                refresh_projection_if_dirty,
                refresh_hud,
                reconcile_projection_entities,
                sync_entity_positions,
                fit_camera_to_scene,
                scroll_control_panel,
                update_camera_controls,
            )
                .chain(),
        )
}

fn setup(
    mut commands: Commands,
    current: Res<CurrentPresentation>,
    mut selected: ResMut<SelectedSim>,
) {
    commands.spawn(Camera2d);
    let (minimum, maximum) = scene_bounds(&current.snapshot);
    let center = (minimum + maximum) / 2.0;
    let background_size = Vec2::new((maximum.x - minimum.x + 128.0).max(900.0), 520.0);
    commands.spawn((
        Sprite::from_color(Color::srgb(0.08, 0.10, 0.15), background_size),
        Transform::from_xyz(center.x, center.y, -1.0),
    ));
    selected.0 = current.snapshot.sims.first().map(|sim| sim.id);
    spawn_projection_entities(&mut commands, &current.snapshot);
}

fn setup_ui(mut commands: Commands, current: Res<CurrentPresentation>) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(CONTROL_PANEL_MARGIN_PX),
                top: Val::Px(CONTROL_PANEL_MARGIN_PX),
                width: Val::Px(CONTROL_PANEL_WIDTH_PX),
                height: Val::Percent(96.0),
                padding: UiRect::all(Val::Px(14.0)),
                row_gap: Val::Px(8.0),
                flex_direction: FlexDirection::Column,
                overflow: Overflow::scroll_y(),
                ..default()
            },
            BackgroundColor(Color::srgba(0.035, 0.055, 0.09, 0.94)),
            ScrollPosition::default(),
            ControlPanel,
        ))
        .with_children(|panel| {
            panel.spawn((Text::new("REPLATFORM  •  ALPHA"), text_style(19.0)));
            panel.spawn((Text::new("Tick 0 | 1x"), text_style(15.0), ClockLabel));
            button(panel, "Pause / Resume  [Space]", UiCommand::TogglePause);
            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|row| {
                    button(row, "1x", UiCommand::SetSpeed(1));
                    button(row, "2x", UiCommand::SetSpeed(2));
                    button(row, "4x", UiCommand::SetSpeed(4));
                });
            panel.spawn((Text::new("Sims"), text_style(17.0)));
            for sim in &current.sims {
                button(
                    panel,
                    &format!("Sim {}  •  Household {}", sim.id.0, sim.household.0),
                    UiCommand::Select(sim.id),
                );
            }
            panel.spawn((Text::new("Selected Sim"), text_style(17.0)));
            panel.spawn((Text::new("Loading…"), text_style(14.0), SimDetails));
            panel.spawn((Text::new("Actions"), text_style(17.0)));
            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|row| {
                    button(row, "Queue Eat", UiCommand::Queue(ActionKind::Eat));
                    button(row, "Queue Sleep", UiCommand::Queue(ActionKind::Sleep));
                    button(row, "Cancel queued", UiCommand::CancelFrontQueued);
                });
            panel.spawn((Text::new("Camera: WASD pan, wheel zoom"), text_style(12.0)));
            panel.spawn((
                Text::new("Navigation: unavailable"),
                text_style(12.0),
                NavigationLabel,
            ));
        });
}

fn text_style(font_size: f32) -> TextFont {
    TextFont {
        font_size,
        ..default()
    }
}

fn button(parent: &mut ChildBuilder, label: &str, command: UiCommand) {
    parent
        .spawn((
            Button,
            Node {
                min_height: Val::Px(28.0),
                padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.12, 0.22, 0.34)),
            command,
        ))
        .with_children(|button| {
            button.spawn((
                Text::new(label.to_owned()),
                text_style(13.0),
                TextColor(Color::WHITE),
            ));
        });
}

fn set_virtual_paused(virtual_time: &mut Time<Virtual>, paused: bool) {
    if paused {
        virtual_time.pause();
    } else {
        virtual_time.unpause();
    }
}

fn set_virtual_speed(virtual_time: &mut Time<Virtual>, speed: u8) {
    if speed > 0 {
        virtual_time.set_relative_speed_f64(f64::from(speed));
    }
}

/// Tab cycles the selection. With no (or a stale) selection it selects the
/// first Sim — not the second (M-PR-04).
fn next_tab_selection(selected: Option<SimId>, sim_ids: &[SimId]) -> Option<SimId> {
    match selected {
        Some(current) => match sim_ids.iter().position(|id| *id == current) {
            Some(index) => sim_ids
                .get(index + 1)
                .copied()
                .or_else(|| sim_ids.first().copied()),
            None => sim_ids.first().copied(),
        },
        None => sim_ids.first().copied(),
    }
}

fn handle_keyboard_controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut selected: ResMut<SelectedSim>,
    current: Res<CurrentPresentation>,
) {
    if keys.just_pressed(KeyCode::Space) {
        let paused = virtual_time.is_paused();
        set_virtual_paused(&mut virtual_time, !paused);
    }
    for (key, speed) in [
        (KeyCode::Digit1, 1),
        (KeyCode::Digit2, 2),
        (KeyCode::Digit3, 4),
    ] {
        if keys.just_pressed(key) {
            set_virtual_speed(&mut virtual_time, speed);
        }
    }
    if keys.just_pressed(KeyCode::Tab) {
        let sim_ids: Vec<SimId> = current.sims.iter().map(|sim| sim.id).collect();
        selected.0 = next_tab_selection(selected.0, &sim_ids);
    }
}

fn handle_ui_commands(
    mut buttons: UiCommandButtonQuery<'_, '_>,
    mut pending: ResMut<PendingCommands>,
) {
    for (interaction, command) in &mut buttons {
        if *interaction == Interaction::Pressed {
            pending.0.push(*command);
        }
    }
}

fn set_feedback(feedback: &mut Option<ResMut<CommandFeedback>>, value: String) {
    if let Some(feedback) = feedback.as_mut() {
        feedback.0 = Some(value);
    }
}

fn apply_pending_commands(
    mut pending: ResMut<PendingCommands>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut selected: ResMut<SelectedSim>,
    current: Res<CurrentPresentation>,
    mut simulation: ResMut<PresentationSimulation>,
    mut dirty: ResMut<ProjectionDirty>,
    mut feedback: Option<ResMut<CommandFeedback>>,
) {
    for command in pending.0.drain(..) {
        match command {
            UiCommand::TogglePause => {
                let paused = virtual_time.is_paused();
                set_virtual_paused(&mut virtual_time, !paused);
            }
            UiCommand::SetSpeed(speed) => set_virtual_speed(&mut virtual_time, speed),
            UiCommand::Select(id) => {
                selected.0 = current.sims.iter().any(|sim| sim.id == id).then_some(id);
            }
            UiCommand::Queue(kind) => {
                let outcome = selected
                    .0
                    .map_or(Err(PlayerQueueRejection::MissingSim), |id| {
                        apply_player_queue(&mut simulation.world, id, kind)
                    });
                set_feedback(
                    &mut feedback,
                    match outcome {
                        Ok(PlayerQueueOutcome::QueuedFront(action_id)) => {
                            format!("Queued action {action_id} (front)")
                        }
                        Ok(PlayerQueueOutcome::QueuedBehindRunning(action_id)) => {
                            format!("Queued action {action_id} behind running")
                        }
                        Err(rejection) => format!("Queue rejected: {rejection:?}"),
                    },
                );
                // Reproject once this frame so the outcome/feedback is visible
                // even when the command was rejected without mutation.
                dirty.0 = true;
            }
            UiCommand::CancelFrontQueued => {
                let outcome = selected
                    .0
                    .map_or(Err(PlayerCancelRejection::MissingSim), |id| {
                        apply_player_cancel_front_queued(&mut simulation.world, id)
                    });
                set_feedback(
                    &mut feedback,
                    match outcome {
                        Ok(action_id) => format!("Cancelled queued action {action_id}"),
                        Err(rejection) => format!("Cancel rejected: {rejection:?}"),
                    },
                );
                dirty.0 = true;
            }
        }
    }
}

/// Bounds catch-up for this frame (I-13). Runs at the start of every
/// `FixedUpdate` iteration; only the first iteration of a heavily debted
/// frame discards anything (later ones have at most
/// `MAX_FIXED_STEPS_PER_FRAME - 1` steps pending, which is kept).
fn clamp_fixed_catch_up(
    mut fixed_time: ResMut<Time<Fixed>>,
    mut debt: ResMut<ClampedSimulationDebt>,
) {
    debt.0 = debt.0.saturating_add(clamp_fixed_overstep(&mut fixed_time));
}

/// Discards whole pending fixed steps beyond the per-frame cap, preserving
/// the sub-tick remainder as carried debt. Returns the discarded step count.
fn clamp_fixed_overstep(fixed_time: &mut Time<Fixed>) -> u64 {
    let timestep = fixed_time.timestep();
    let overstep = fixed_time.overstep();
    let pending_steps = (overstep.as_nanos() / timestep.as_nanos()) as u64;
    let keep_steps = MAX_FIXED_STEPS_PER_FRAME.saturating_sub(1);
    if pending_steps <= keep_steps {
        return 0;
    }
    let discarded_steps = pending_steps - keep_steps;
    let remainder_nanos = overstep.as_nanos() % timestep.as_nanos();
    let remainder = Duration::from_nanos(remainder_nanos as u64);
    let keep = timestep
        .checked_mul(keep_steps as u32)
        .and_then(|keep| keep.checked_add(remainder))
        .unwrap_or(remainder);
    fixed_time.discard_overstep(overstep - keep);
    discarded_steps
}

/// Advances the canonical simulation by exactly one fixed tick. Runs only
/// in `FixedUpdate`, where `Time<Fixed>::delta()` is always the configured
/// timestep (`1 / TICKS_PER_SECOND`); pause/speed live in `Time<Virtual>`.
fn advance_presentation_simulation(
    fixed_time: Res<Time<Fixed>>,
    mut simulation: ResMut<PresentationSimulation>,
) {
    debug_assert_eq!(fixed_time.delta(), fixed_time.timestep());
    let PresentationSimulation {
        world,
        context,
        trace,
        scheduler,
        ..
    } = &mut *simulation;
    scheduler.step(world, context, trace);
}

fn reproject(
    simulation: &PresentationSimulation,
    current: &mut CurrentPresentation,
    dirty: &mut ProjectionDirty,
) {
    current.snapshot = project(
        &simulation.world,
        &simulation.trace,
        Some(&simulation.district),
        Some(&simulation.streaming),
    );
    current.sims =
        project_sim_inspection(&simulation.world, &simulation.context, &simulation.district);
    current.version = current.version.wrapping_add(1);
    dirty.0 = false;
}

/// Per-tick projection refresh (in `FixedUpdate`, after the advance).
fn refresh_projection(
    simulation: Res<PresentationSimulation>,
    mut current: ResMut<CurrentPresentation>,
    mut dirty: ResMut<ProjectionDirty>,
) {
    reproject(&simulation, &mut current, &mut dirty);
}

/// Reprojects once when a UI command mutated canonical state outside a
/// tick. On a paused frame with no mutation this is a flag check only —
/// no cloning or formatting (M-PR-02).
fn refresh_projection_if_dirty(
    simulation: Res<PresentationSimulation>,
    mut current: ResMut<CurrentPresentation>,
    mut dirty: ResMut<ProjectionDirty>,
) {
    if dirty.0 {
        reproject(&simulation, &mut current, &mut dirty);
    }
}

/// Everything the HUD renders, reduced to a copyable key. When the key is
/// unchanged since the last refresh, `refresh_hud` returns without cloning
/// or formatting anything — including on paused frames (M-PR-02).
#[derive(Clone, Copy, PartialEq)]
struct HudKey {
    version: u64,
    selected: Option<SimId>,
    paused: bool,
    speed_bits: u64,
    dropped_ticks: u64,
    navigation: NavigationFeedback,
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters are one per resource/query.
fn refresh_hud(
    current: Res<CurrentPresentation>,
    simulation: Res<PresentationSimulation>,
    selected: Res<SelectedSim>,
    virtual_time: Res<Time<Virtual>>,
    debt: Res<ClampedSimulationDebt>,
    feedback: Option<Res<CommandFeedback>>,
    mut details: SimDetailsTextQuery<'_, '_>,
    mut labels: ClockLabelTextQuery<'_, '_>,
    mut navigation_labels: NavigationLabelTextQuery<'_, '_>,
    mut hud_cache: Local<Option<HudKey>>,
) {
    let sim = current.sims.iter().find(|sim| Some(sim.id) == selected.0);
    let navigation =
        sim.and_then(|sim| sim.location)
            .map_or(NavigationFeedback::Unavailable, |location| match simulation
                .streaming
                .regions
                .get(&location.region_id)
                .map(|lease| lease.status)
            {
                Some(RegionResidency::Loaded) => NavigationFeedback::AtLocation {
                    lot: location.lot_id.0,
                    cell: location.cell_id.map(|cell| cell.0),
                },
                Some(RegionResidency::Requested | RegionResidency::Loading) => {
                    NavigationFeedback::Loading(location.region_id)
                }
                Some(RegionResidency::Unloaded | RegionResidency::Evicting) | None => {
                    NavigationFeedback::Unavailable
                }
            });
    let key = HudKey {
        version: current.version,
        selected: selected.0,
        paused: virtual_time.is_paused(),
        speed_bits: virtual_time.relative_speed_f64().to_bits(),
        dropped_ticks: debt.0,
        navigation,
    };
    if *hud_cache == Some(key) {
        return;
    }
    *hud_cache = Some(key);
    for mut text in &mut details {
        text.0 = sim.map_or_else(|| "No Sim selected".to_owned(), |sim| {
            let hunger = current.snapshot.sims.iter().find(|candidate| candidate.id == sim.id).map_or(0.0, |candidate| candidate.hunger);
            let traits = sim.traits;
            let emotions = sim.emotions.iter().map(|e| format!("{:?} {}", e.kind, e.intensity)).collect::<Vec<_>>().join(", ");
            let actions = sim.actions.iter().map(|a| format!("{:?}#{} {:?}", a.status, a.id, a.remaining_ticks)).collect::<Vec<_>>().join(" → ");
            let location = sim.location.map_or_else(|| "unknown".to_owned(), |loc| format!("lot {} / cell {:?}", loc.lot_id.0, loc.cell_id));
            format!("Sim {}\nHousehold {}\nHunger {:.2}  Social {:.2}\nTraits E{} A{} S{} H{} T{}\nEmotions {}\nQueue {}\nLocation {}", sim.id.0, sim.household.0, hunger, sim.social_need, traits.empathy, traits.assertiveness, traits.sociability, traits.honesty, traits.temper, if emotions.is_empty() { "none" } else { &emotions }, if actions.is_empty() { "empty" } else { &actions }, location)
        });
    }
    let latest_story_summary = project_story_events(&simulation.world, &simulation.context)
        .into_iter()
        .rev()
        .find(|event| event.status == StoryEventStatus::Completed)
        .map(|event| event.summary);
    for mut text in &mut labels {
        let mut label = format!(
            "Tick {} | {}{}",
            current.snapshot.tick.0,
            virtual_time.relative_speed(),
            if virtual_time.is_paused() {
                "x  •  PAUSED"
            } else {
                "x"
            }
        );
        if debt.0 > 0 {
            label.push_str(&format!(" • debt clamped {}", debt.0));
        }
        if let Some(summary) = &latest_story_summary {
            label.push_str(&format!(" • {summary}"));
        }
        if let Some(outcome) = feedback.as_ref().and_then(|feedback| feedback.0.as_ref()) {
            label.push_str(&format!(" • {outcome}"));
        }
        text.0 = label;
    }
    for mut text in &mut navigation_labels {
        text.0 = match navigation {
            NavigationFeedback::AtLocation { lot, cell } => {
                format!("Navigation: at lot {lot}, cell {cell:?} (no player route command wired)")
            }
            NavigationFeedback::Loading(region) => {
                format!("Navigation: region {} is loading", region.0)
            }
            NavigationFeedback::Unavailable => "Navigation: location unavailable".to_owned(),
        };
    }
}

fn update_camera_controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut wheel: EventReader<MouseWheel>,
    mut cameras: Query<(&mut Transform, &mut OrthographicProjection), With<Camera2d>>,
    real_time: Res<Time<Real>>,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    let wheel_events: Vec<_> = wheel.read().copied().collect();
    let Ok((mut transform, mut projection)) = cameras.get_single_mut() else {
        return;
    };
    let mut direction = Vec2::ZERO;
    if keys.pressed(KeyCode::KeyA) {
        direction.x -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) {
        direction.x += 1.0;
    }
    if keys.pressed(KeyCode::KeyW) {
        direction.y += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) {
        direction.y -= 1.0;
    }
    transform.translation += (direction * 420.0 * real_time.delta_secs()).extend(0.0);
    let window = windows.get_single().ok();
    let scale_factor = window.map_or(1.0, Window::scale_factor);
    let pointer_over_panel = window.is_some_and(|window| {
        window.cursor_position().is_some_and(|cursor| {
            pointer_over_control_panel(cursor, Vec2::new(window.width(), window.height()))
        })
    });
    if !pointer_over_panel {
        for event in wheel_events {
            let delta_lines = wheel_delta_lines(event, scale_factor);
            projection.scale = (projection.scale * (1.0 - delta_lines * 0.08)).clamp(0.35, 3.0);
        }
    }
}

fn scroll_control_panel(
    mut wheel: EventReader<MouseWheel>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut panels: Query<&mut ScrollPosition, With<ControlPanel>>,
) {
    let wheel_events: Vec<_> = wheel.read().copied().collect();
    let Ok(window) = windows.get_single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    if !pointer_over_control_panel(cursor, Vec2::new(window.width(), window.height())) {
        return;
    }
    let Ok(mut scroll) = panels.get_single_mut() else {
        return;
    };
    let scale_factor = window.scale_factor();
    for event in wheel_events {
        let delta_pixels = wheel_delta_lines(event, scale_factor) * 32.0;
        scroll.offset_y = (scroll.offset_y - delta_pixels).max(0.0);
    }
}

fn wheel_delta_lines(event: MouseWheel, scale_factor: f32) -> f32 {
    match event.unit {
        MouseScrollUnit::Line => event.y,
        MouseScrollUnit::Pixel => event.y / scale_factor / 32.0,
    }
}

fn fit_camera_to_scene(
    current: Res<CurrentPresentation>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut cameras: Query<(&mut Transform, &mut OrthographicProjection), With<Camera2d>>,
    mut framing: ResMut<CameraFraming>,
) {
    let Ok(window) = windows.get_single() else {
        return;
    };
    let viewport = Vec2::new(window.width(), window.height());
    let (minimum, maximum) = scene_bounds(&current.snapshot);
    let sprite_half_extent = Vec2::new(21.0, 32.0);
    let minimum = minimum - sprite_half_extent;
    let maximum = maximum + sprite_half_extent;
    // Refit when the scene bounds change, not only when the viewport does
    // (M-PR-05); manual pan/zoom between refits is left alone.
    let key = CameraFitKey {
        viewport,
        minimum,
        maximum,
    };
    if framing.0 == Some(key) {
        return;
    }
    let Ok((mut transform, mut projection)) = cameras.get_single_mut() else {
        return;
    };
    let bounds = maximum - minimum;
    let available_width = (viewport.x - CONTROL_PANEL_TOTAL_WIDTH_PX - CAMERA_VIEWPORT_MARGIN_PX)
        .max(CAMERA_MIN_AVAILABLE_WIDTH_PX);
    let available_height =
        (viewport.y - CAMERA_VIEWPORT_MARGIN_PX).max(CAMERA_MIN_AVAILABLE_HEIGHT_PX);
    let scale = (bounds.x / available_width)
        .max(bounds.y / available_height)
        .max(1.0);
    let center = (minimum + maximum) / 2.0;
    transform.translation.x = center.x + ((viewport.x - available_width) / 2.0) * scale;
    transform.translation.y = center.y;
    projection.scale = scale;
    framing.0 = Some(key);
}

fn scene_bounds(snapshot: &PresentationSnapshot) -> (Vec2, Vec2) {
    let positions = snapshot
        .sims
        .iter()
        .map(|sim| scene_position(sim.position, 0.0).truncate())
        .chain(
            snapshot
                .objects
                .iter()
                .map(|object| object_scene_position(object.location, 0.0).truncate()),
        );
    positions
        .fold(None::<(Vec2, Vec2)>, |bounds, position| {
            Some(match bounds {
                Some((minimum, maximum)) => (minimum.min(position), maximum.max(position)),
                None => (position, position),
            })
        })
        .unwrap_or((Vec2::new(-450.0, -260.0), Vec2::new(450.0, 260.0)))
}

/// Deterministic per-Sim in-world cue color (TASK-093 readability):
/// Sims are distinguishable by color alone, keyed by stable SimId.
/// Ids wrap with period 10 (`SimId(11)` reuses `SimId(1)`'s color).
pub fn sim_cue_color(sim_id: SimId) -> Color {
    const PALETTE: [(f32, f32, f32); 10] = [
        (0.95, 0.65, 0.25),
        (0.90, 0.30, 0.25),
        (0.95, 0.85, 0.25),
        (0.35, 0.80, 0.35),
        (0.25, 0.75, 0.70),
        (0.30, 0.50, 0.95),
        (0.65, 0.40, 0.90),
        (0.95, 0.45, 0.75),
        (0.65, 0.45, 0.25),
        (0.92, 0.92, 0.92),
    ];
    let (red, green, blue) = PALETTE[(sim_id.0 % 10) as usize];
    Color::srgb(red, green, blue)
}

fn spawn_sim_entity(commands: &mut Commands, sim: &SimProjection) {
    commands.spawn((
        Sprite::from_color(sim_cue_color(sim.id), Vec2::new(32.0, 54.0)),
        Transform::from_translation(scene_position(sim.position, 2.0)),
        PresentationSim(sim.id),
    ));
}

fn spawn_object_entity(commands: &mut Commands, object: &ObjectProjection) {
    commands.spawn((
        Sprite::from_color(Color::srgb(0.2, 0.7, 0.9), Vec2::new(42.0, 64.0)),
        Transform::from_translation(object_scene_position(object.location, 1.0)),
        PresentationObject(object.id),
    ));
}

/// Reconciles scene entities with the snapshot by stable ID (M-PR-03):
/// spawns entities for new Sims/objects, despawns entities whose canonical
/// counterpart disappeared, leaves surviving entities untouched across
/// reordering. Runs only when the projection version changed.
fn reconcile_projection_entities(
    mut commands: Commands,
    current: Res<CurrentPresentation>,
    sims: Query<(Entity, &PresentationSim)>,
    objects: Query<(Entity, &PresentationObject)>,
    mut reconciled_version: Local<Option<u64>>,
) {
    if *reconciled_version == Some(current.version) {
        return;
    }
    *reconciled_version = Some(current.version);

    let desired_sims: HashSet<SimId> = current.snapshot.sims.iter().map(|sim| sim.id).collect();
    let existing_sims: HashMap<SimId, Entity> =
        sims.iter().map(|(entity, sim)| (sim.0, entity)).collect();
    for (entity, sim) in &sims {
        if !desired_sims.contains(&sim.0) {
            commands.entity(entity).despawn();
        }
    }
    for sim in &current.snapshot.sims {
        if !existing_sims.contains_key(&sim.id) {
            spawn_sim_entity(&mut commands, sim);
        }
    }

    let desired_objects: HashSet<ObjectId> = current
        .snapshot
        .objects
        .iter()
        .map(|object| object.id)
        .collect();
    let existing_objects: HashMap<ObjectId, Entity> = objects
        .iter()
        .map(|(entity, object)| (object.0, entity))
        .collect();
    for (entity, object) in &objects {
        if !desired_objects.contains(&object.0) {
            commands.entity(entity).despawn();
        }
    }
    for object in &current.snapshot.objects {
        if !existing_objects.contains_key(&object.id) {
            spawn_object_entity(&mut commands, object);
        }
    }
}

/// Applies canonical positions to scene entities. Runs only when the
/// projection version changed; position lookup is O(entities) via maps
/// built once per version instead of per frame (M-PR-02).
fn sync_entity_positions(
    current: Res<CurrentPresentation>,
    selected: Option<Res<SelectedSim>>,
    mut sims: Query<(&PresentationSim, &mut Transform), Without<PresentationObject>>,
    mut objects: Query<(&PresentationObject, &mut Transform), Without<PresentationSim>>,
    mut synced_key: Local<Option<(u64, Option<SimId>)>>,
) {
    let selection_key = (
        current.version,
        selected.as_ref().and_then(|selected| selected.0),
    );
    if *synced_key == Some(selection_key) {
        return;
    }
    *synced_key = Some(selection_key);
    let sim_positions: HashMap<SimId, Vec3> = current
        .snapshot
        .sims
        .iter()
        .map(|sim| (sim.id, scene_position(sim.position, 2.0)))
        .collect();
    let selected_id = selected.and_then(|selected| selected.0);
    for (entity, mut transform) in &mut sims {
        if let Some(position) = sim_positions.get(&entity.0) {
            transform.translation = *position;
        }
        // Selection cue (TASK-093): the selected Sim is scaled up.
        let scale = if selected_id == Some(entity.0) {
            1.4
        } else {
            1.0
        };
        transform.scale = Vec3::splat(scale);
    }
    let object_positions: HashMap<ObjectId, Vec3> = current
        .snapshot
        .objects
        .iter()
        .map(|object| (object.id, object_scene_position(object.location, 1.0)))
        .collect();
    for (entity, mut transform) in &mut objects {
        if let Some(position) = object_positions.get(&entity.0) {
            transform.translation = *position;
        }
    }
}

fn scene_position(cell: Option<CellId>, z: f32) -> Vec3 {
    let cell = cell.unwrap_or(CellId(0));
    Vec3::new(-260.0 + cell.0 as f32 * 24.0, -20.0, z)
}

fn object_scene_position(location: Option<WorldLocation>, z: f32) -> Vec3 {
    if let Some(cell) = location.and_then(|location| location.cell_id) {
        return scene_position(Some(cell), z);
    }
    if let Some(location) = location {
        return Vec3::new(-260.0 + location.lot_id.0 as f32 * 36.0, -20.0, z);
    }
    scene_position(None, z)
}

fn spawn_projection_entities(commands: &mut Commands, snapshot: &PresentationSnapshot) {
    for object in &snapshot.objects {
        spawn_object_entity(commands, object);
    }
    for sim in &snapshot.sims {
        spawn_sim_entity(commands, sim);
    }
}

#[cfg(test)]
#[path = "presentation_tests.rs"]
mod tests;
