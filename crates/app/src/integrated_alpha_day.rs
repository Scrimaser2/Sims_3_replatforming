//! Shared-state, deterministic one-day alpha scenario.

use crate::{build_alpha_neighborhood, AlphaNeighborhoodManifest, DailyRuntime};
use replatform_navigation::{
    advance_macro_route_progress, find_macro_route, start_macro_route_progress,
    MacroLinkReservations, MacroRouteProgress, MacroRouteRequest, ReservationTable,
};
use replatform_persistence::{decode, encode, restore, snapshot};
use replatform_simulation::{
    advance_action_queues, advance_autonomous_career_system, advance_lifecycle,
    advance_work_system, apply_social_interaction, open_account, register_birth,
    register_work_definition, register_work_income, set_sim_position, validate_economy_state,
    validate_households, validate_lifecycle_state, validate_work_state, ActionId, ActionStatus,
    AutonomousCareerConfig, CareerId, GameTime, InteractionId, LifeStage, Money, Motive, Scheduler,
    SimId, SimulationContext, SimulationPhase, SimulationTrace, SocialContext,
    SocialInteractionKind, SocialInteractionRequest, Tick, WorkDefinition, WorkStatus, WorkUnitId,
    WorldState, TICKS_PER_DAY,
};
use replatform_world::{
    CellId, DistrictLayout, MacroLink, MacroLinkId, ObjectId, PortalId, RegionId, StreamingState,
    WorldObject, WorldObjectKind, ZoneKind,
};
use serde::{Deserialize, Serialize};

pub const INTEGRATED_ALPHA_DAY_SCHEMA_VERSION: u16 = 1;
const WORK_CAREER: CareerId = CareerId(1);
const WORK_UNIT: WorkUnitId = WorkUnitId(1);
const WORK_INCOME: Money = Money(250);
const STORY_SIM: SimId = SimId(10);
const MAX_OWNER_EVENTS: usize = 64;
const MAX_OWNER_EVENT_SAMPLES_PER_KIND: usize = 8;

/// Split-checkpoint tick: TASK-087 day-7 for long horizons, half-target for
/// short ones, so the classic one-day golden (half day) is preserved.
fn checkpoint_tick_for(target_ticks: u64) -> u64 {
    (7 * TICKS_PER_DAY).min(target_ticks / 2)
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct IntegratedAlphaDayManifest {
    pub schema_version: u16,
    pub seed: u64,
    pub household_count: u8,
    /// Number of in-game days to run (1 = classic one-day fixture).
    #[serde(default = "default_alpha_days")]
    pub days: u64,
}

const fn default_alpha_days() -> u64 {
    1
}

impl Default for IntegratedAlphaDayManifest {
    fn default() -> Self {
        Self {
            schema_version: INTEGRATED_ALPHA_DAY_SCHEMA_VERSION,
            seed: 42,
            household_count: 3,
            days: 1,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum IntegratedAlphaDayError {
    InvalidManifest,
    Setup(&'static str),
    Persistence(String),
    Route(replatform_navigation::MacroTripFailure),
    Social(replatform_simulation::SocialInteractionFailure),
    Validation(&'static str),
    FinalValidation(Box<IntegratedAlphaDayReport>),
    EventMissing(&'static str),
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub enum IntegratedAlphaDayEventKind {
    ActionEffectApplied,
    WorkCompleted,
    IncomeSettled,
    MultiLotTravelCompleted,
    SocialOutcomeApplied,
    AgingTransitionApplied,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct IntegratedAlphaDayEvent {
    pub tick: Tick,
    pub kind: IntegratedAlphaDayEventKind,
    pub subject: u64,
    pub value: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IntegratedAlphaDayReport {
    pub schema_version: u16,
    pub seed: u64,
    pub initial_sims: usize,
    pub final_sims: usize,
    pub ticks: u64,
    pub autonomy_decisions: u64,
    pub work_completions: usize,
    pub income: Money,
    pub completed_trips: usize,
    pub social_events: usize,
    pub aging_events: usize,
    pub checkpoint_tick: Tick,
    pub restore_equal: bool,
    pub replay_equal: bool,
    pub repeated_equal: bool,
    pub valid: bool,
    pub stuck_sims: usize,
    pub stale_reservations: bool,
    pub leaked_transient_state: bool,
    pub final_digest: u64,
    pub event_evidence_equal: bool,
    pub owner_events: Vec<IntegratedAlphaDayEvent>,
    pub owner_event_count: u64,
    pub owner_event_counts: std::collections::BTreeMap<IntegratedAlphaDayEventKind, u64>,
    pub owner_event_digest: u64,
    pub owner_events_truncated: bool,
    pub daily_failures: u64,
    pub daily_failure_kinds: std::collections::BTreeMap<crate::DailyFailureKind, u64>,
    pub trace_failures: u64,
    pub replay_digest: u64,
    pub invariant_violations: usize,
    /// Completed hunger-restoration effects per Sim (continuous branch).
    pub action_effects_by_sim: std::collections::BTreeMap<SimId, u64>,
    /// Run order: restored continuation, uninterrupted, repeated.
    pub branch_diagnostics: [IntegratedAlphaDayBranchDiagnostics; 3],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IntegratedAlphaDayBranchDiagnostics {
    pub ticks: u64,
    pub daily_failures: u64,
    pub daily_failure_kinds: std::collections::BTreeMap<crate::DailyFailureKind, u64>,
    pub trace_failures: u64,
    pub invariant_violations: usize,
    pub stuck_sims: usize,
    pub stale_reservations: bool,
    pub leaked_transient_state: bool,
}

#[derive(Clone, Copy)]
struct ActionProgress {
    action_id: ActionId,
    remaining_ticks: u32,
    status: ActionStatus,
    stalled_ticks: u8,
}

const STUCK_ACTION_TICK_LIMIT: u8 = 2;

/// Runs a complete fixed-tick day on a single app-owned fixture and its restored branch.
pub fn run_integrated_alpha_day(
    manifest: IntegratedAlphaDayManifest,
) -> Result<IntegratedAlphaDayReport, IntegratedAlphaDayError> {
    if manifest.schema_version != INTEGRATED_ALPHA_DAY_SCHEMA_VERSION
        || !(2..=4).contains(&manifest.household_count)
        || !(1..=366).contains(&manifest.days)
    {
        return Err(IntegratedAlphaDayError::InvalidManifest);
    }
    let target_ticks = manifest
        .days
        .checked_mul(TICKS_PER_DAY)
        .ok_or(IntegratedAlphaDayError::InvalidManifest)?;
    let checkpoint_tick_value = checkpoint_tick_for(target_ticks);
    let mut fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest {
        seed: manifest.seed,
        household_count: manifest.household_count,
        ..AlphaNeighborhoodManifest::default()
    })
    .map_err(|_| IntegratedAlphaDayError::Setup("alpha fixture invalid"))?;
    let initial_count = fixture.world.sims.len();
    install_work(&mut fixture.world, &mut fixture.context)?;
    install_story_sim(
        &mut fixture.world,
        &mut fixture.context,
        checkpoint_tick_value,
    )?;
    constrain_fixture_social_need(&mut fixture.world);
    install_public_route(&mut fixture.district, &fixture.context)?;

    let mut continuous = into_day_state(fixture)?;
    let mut restored = clone_fixture(&continuous)?;
    let checkpoint_counts = run_to(&mut restored, checkpoint_tick_value)?;
    ensure_checkpoint_quiescent(&restored)?;
    // Summarize the pre-checkpoint evidence window before discarding the
    // in-memory branch. The same deterministic prefix is later cut from the
    // continuous branch so only post-checkpoint events are compared.
    let checkpoint_owner_count = restored.owner_event_count;
    let checkpoint_owner_counts = restored.owner_event_counts.clone();
    let checkpoint_trip_done = restored
        .owner_event_counts
        .get(&IntegratedAlphaDayEventKind::MultiLotTravelCompleted)
        .copied()
        .unwrap_or_default()
        > 0;
    let checkpoint_daily_runtime = restored.daily_runtime.clone();
    let checkpoint_bytes = encode(snapshot(
        &restored.world,
        &restored.context,
        Some(restored.district.clone()),
        Some(restored.streaming.clone()),
    ))
    .map_err(|error| IntegratedAlphaDayError::Persistence(format!("{error:?}")))?;
    let checkpoint_restore = restore(
        decode(&checkpoint_bytes)
            .map_err(|error| IntegratedAlphaDayError::Persistence(format!("{error:?}")))?,
    )
    .map_err(|error| IntegratedAlphaDayError::Persistence(format!("{error:?}")))?;
    let restored_equal = checkpoint_restore.world == restored.world
        && checkpoint_restore.context.snapshot() == restored.context.snapshot()
        && checkpoint_restore.district.as_ref() == Some(&restored.district)
        && checkpoint_restore.streaming.as_ref() == Some(&restored.streaming);
    let public_lot = restored.public_lot;
    // Leases are runtime-only and are normalized to zero on restore (I-12),
    // so the resumed branch cannot inherit the pre-checkpoint lease baseline.
    let expected_streaming_lease_counts = std::collections::BTreeMap::new();
    // The resumed branch is rebuilt exclusively from the checkpoint. Runtime
    // owners (coordinator, reservations, route, diagnostics, owner evidence)
    // are not part of SavePayload and therefore start fresh.
    restored = DayState {
        world: checkpoint_restore.world,
        context: checkpoint_restore.context,
        district: checkpoint_restore
            .district
            .ok_or(IntegratedAlphaDayError::Setup(
                "district missing on restore",
            ))?,
        streaming: checkpoint_restore
            .streaming
            .ok_or(IntegratedAlphaDayError::Setup(
                "streaming missing on restore",
            ))?,
        expected_streaming_lease_counts,
        trace: SimulationTrace::default(),
        reservations: ReservationTable::default(),
        macro_reservations: MacroLinkReservations::default(),
        interactions: crate::InteractionCoordinator::new(),
        public_lot,
        route: None,
        trip_done: checkpoint_trip_done,
        owner_events: Vec::new(),
        owner_event_count: 0,
        owner_event_counts: std::collections::BTreeMap::new(),
        owner_event_digest: 14_695_981_039_346_656_037,
        owner_tail_digest: None,
        action_progress: std::collections::BTreeMap::new(),
        stalled_actions: std::collections::BTreeSet::new(),
        action_effects_by_sim: std::collections::BTreeMap::new(),
        daily_runtime: checkpoint_daily_runtime,
    };
    let resumed_counts = run_to(&mut restored, target_ticks)?;
    let continuous_checkpoint_run = run_to(&mut continuous, checkpoint_tick_value)?;
    ensure_checkpoint_quiescent(&continuous)?;
    continuous.owner_tail_digest = Some(14_695_981_039_346_656_037);
    let continuous_tail_run = run_to(&mut continuous, target_ticks)?;
    let continuous_counts = merge_run_counts(&continuous_checkpoint_run, &continuous_tail_run);
    let (repeated, repeated_counts) = run_full(manifest)?;

    let continuous_state = canonical_state(&continuous)?;
    let restored_state = canonical_state(&restored)?;
    let repeated_state = canonical_state(&repeated)?;
    let continuous_events = owner_evidence_bytes(&continuous);
    let repeated_events = owner_evidence_bytes(&repeated);
    let digest = stable_digest(&continuous_state);
    let continuous_tail_count = continuous
        .owner_event_count
        .saturating_sub(checkpoint_owner_count);
    let mut continuous_tail_counts = std::collections::BTreeMap::new();
    for (kind, count) in &continuous.owner_event_counts {
        let delta = count.saturating_sub(
            checkpoint_owner_counts
                .get(kind)
                .copied()
                .unwrap_or_default(),
        );
        if delta > 0 {
            continuous_tail_counts.insert(*kind, delta);
        }
    }
    let event_equal = restored.owner_event_count == continuous_tail_count
        && restored.owner_event_counts == continuous_tail_counts
        && continuous.owner_tail_digest == Some(restored.owner_event_digest);
    let final_equal = continuous_state == restored_state && event_equal;
    let replay_digest = stable_digest(&replay_bytes(&continuous_state, &continuous_events));
    let branch_diagnostics = [
        summarize_branch(
            &restored,
            checkpoint_counts.daily_failures + resumed_counts.daily_failures,
            merge_failure_kinds(
                &checkpoint_counts.daily_failure_kinds,
                &resumed_counts.daily_failure_kinds,
            ),
        ),
        summarize_branch(
            &continuous,
            continuous_counts.daily_failures,
            continuous_counts.daily_failure_kinds.clone(),
        ),
        summarize_branch(
            &repeated,
            repeated_counts.daily_failures,
            repeated_counts.daily_failure_kinds.clone(),
        ),
    ];
    let daily_failures = branch_diagnostics
        .iter()
        .map(|diagnostics| diagnostics.daily_failures)
        .sum();
    let trace_failures = branch_diagnostics
        .iter()
        .map(|diagnostics| diagnostics.trace_failures)
        .sum();
    let mut daily_failure_kinds = std::collections::BTreeMap::new();
    for diagnostics in &branch_diagnostics {
        for (kind, count) in &diagnostics.daily_failure_kinds {
            let total = daily_failure_kinds.entry(*kind).or_insert(0_u64);
            *total = total.saturating_add(*count);
        }
    }
    let stuck_sims = branch_diagnostics
        .iter()
        .map(|diagnostics| diagnostics.stuck_sims)
        .sum();
    let invariant_violations = branch_diagnostics
        .iter()
        .map(|diagnostics| diagnostics.invariant_violations)
        .sum();
    let completed_work = continuous
        .context
        .work_schedules
        .values()
        .filter(|schedule| schedule.status == WorkStatus::Completed)
        .count();
    let adult_story = continuous
        .context
        .lifecycle
        .records
        .get(&STORY_SIM)
        .is_some_and(|record| record.stage == LifeStage::Adult);
    let social_applied = !continuous.context.applied_interactions.is_empty();
    if completed_work == 0 {
        return Err(IntegratedAlphaDayError::EventMissing("work completion"));
    }
    if !continuous.trip_done {
        return Err(IntegratedAlphaDayError::EventMissing("multi-lot travel"));
    }
    if !social_applied {
        return Err(IntegratedAlphaDayError::EventMissing("social interaction"));
    }
    if !adult_story {
        return Err(IntegratedAlphaDayError::EventMissing("aging transition"));
    }
    for (kind, name) in [
        (
            IntegratedAlphaDayEventKind::ActionEffectApplied,
            "action effect",
        ),
        (
            IntegratedAlphaDayEventKind::WorkCompleted,
            "work completion provenance",
        ),
        (
            IntegratedAlphaDayEventKind::IncomeSettled,
            "income settlement provenance",
        ),
        (
            IntegratedAlphaDayEventKind::MultiLotTravelCompleted,
            "multi-lot travel provenance",
        ),
        (
            IntegratedAlphaDayEventKind::SocialOutcomeApplied,
            "social outcome provenance",
        ),
        (
            IntegratedAlphaDayEventKind::AgingTransitionApplied,
            "aging transition provenance",
        ),
    ] {
        if continuous
            .owner_event_counts
            .get(&kind)
            .copied()
            .unwrap_or_default()
            == 0
        {
            return Err(IntegratedAlphaDayError::EventMissing(name));
        }
    }
    let report = IntegratedAlphaDayReport {
        schema_version: INTEGRATED_ALPHA_DAY_SCHEMA_VERSION,
        seed: manifest.seed,
        initial_sims: initial_count,
        final_sims: continuous.world.sims.len(),
        ticks: continuous.world.time.tick.0,
        autonomy_decisions: continuous_counts.decisions,
        work_completions: completed_work,
        income: Money(
            continuous
                .context
                .economy
                .transactions
                .values()
                .map(|tx| tx.amount.0)
                .sum(),
        ),
        completed_trips: usize::from(continuous.trip_done),
        social_events: continuous.context.applied_interactions.len(),
        aging_events: usize::from(adult_story),
        checkpoint_tick: Tick(checkpoint_tick_value),
        restore_equal: restored_equal,
        replay_equal: final_equal,
        repeated_equal: continuous_state == repeated_state && continuous_events == repeated_events,
        valid: invariant_violations == 0,
        stuck_sims,
        stale_reservations: has_stale_reservations(&continuous)
            || has_stale_reservations(&restored)
            || has_stale_reservations(&repeated),
        leaked_transient_state: has_leaked_transient_state(&continuous)
            || has_leaked_transient_state(&restored)
            || has_leaked_transient_state(&repeated),
        final_digest: digest,
        event_evidence_equal: event_equal,
        owner_events: continuous.owner_events.clone(),
        owner_event_count: continuous.owner_event_count,
        owner_event_counts: continuous.owner_event_counts.clone(),
        owner_event_digest: continuous.owner_event_digest,
        owner_events_truncated: continuous.owner_event_count > continuous.owner_events.len() as u64,
        daily_failures,
        daily_failure_kinds,
        trace_failures,
        replay_digest,
        invariant_violations,
        action_effects_by_sim: continuous.action_effects_by_sim.clone(),
        branch_diagnostics,
    };
    if report.autonomy_decisions == 0 {
        return Err(IntegratedAlphaDayError::EventMissing("autonomy decision"));
    }
    if !report.valid
        || report.ticks != target_ticks
        || report
            .branch_diagnostics
            .iter()
            .any(|branch| branch.ticks != target_ticks)
        || checkpoint_counts.ticks + resumed_counts.ticks != target_ticks
        || continuous_counts.ticks != target_ticks
        || checkpoint_counts.daily_failures + resumed_counts.daily_failures
            != continuous_counts.daily_failures
        || continuous_events != repeated_events
        || report.stuck_sims != 0
        || report.stale_reservations
        || report.leaked_transient_state
        || !report.restore_equal
        || !report.replay_equal
        || !report.repeated_equal
        || !report.event_evidence_equal
        || report.daily_failures != 0
        || report.trace_failures != 0
        || report.invariant_violations != 0
    {
        return Err(IntegratedAlphaDayError::FinalValidation(Box::new(report)));
    }
    Ok(report)
}

struct DayState {
    world: WorldState,
    context: SimulationContext,
    district: DistrictLayout,
    streaming: StreamingState,
    expected_streaming_lease_counts: std::collections::BTreeMap<RegionId, u32>,
    trace: SimulationTrace,
    reservations: ReservationTable,
    macro_reservations: MacroLinkReservations,
    interactions: crate::InteractionCoordinator,
    public_lot: replatform_simulation::LotId,
    route: Option<MacroRouteProgress>,
    trip_done: bool,
    owner_events: Vec<IntegratedAlphaDayEvent>,
    owner_event_count: u64,
    owner_event_counts: std::collections::BTreeMap<IntegratedAlphaDayEventKind, u64>,
    owner_event_digest: u64,
    owner_tail_digest: Option<u64>,
    action_progress: std::collections::BTreeMap<SimId, ActionProgress>,
    stalled_actions: std::collections::BTreeSet<SimId>,
    action_effects_by_sim: std::collections::BTreeMap<SimId, u64>,
    /// Transient autonomy memory. It is not part of the save payload; the
    /// checkpoint harness carries it in memory so branch continuation keeps
    /// the same decisions (durable persistence is TASK-143).
    daily_runtime: DailyRuntime,
}

struct RunCounts {
    ticks: u64,
    decisions: u64,
    daily_failures: u64,
    daily_failure_kinds: std::collections::BTreeMap<crate::DailyFailureKind, u64>,
}

fn merge_failure_kinds(
    first: &std::collections::BTreeMap<crate::DailyFailureKind, u64>,
    second: &std::collections::BTreeMap<crate::DailyFailureKind, u64>,
) -> std::collections::BTreeMap<crate::DailyFailureKind, u64> {
    let mut merged = first.clone();
    for (kind, count) in second {
        let total = merged.entry(*kind).or_default();
        *total = total.saturating_add(*count);
    }
    merged
}

fn merge_run_counts(first: &RunCounts, second: &RunCounts) -> RunCounts {
    RunCounts {
        ticks: first.ticks.saturating_add(second.ticks),
        decisions: first.decisions.saturating_add(second.decisions),
        daily_failures: first.daily_failures.saturating_add(second.daily_failures),
        daily_failure_kinds: merge_failure_kinds(
            &first.daily_failure_kinds,
            &second.daily_failure_kinds,
        ),
    }
}

fn clone_fixture(source: &DayState) -> Result<DayState, IntegratedAlphaDayError> {
    let bytes = encode(snapshot(
        &source.world,
        &source.context,
        Some(source.district.clone()),
        Some(source.streaming.clone()),
    ))
    .map_err(|error| IntegratedAlphaDayError::Persistence(format!("{error:?}")))?;
    let restored = restore(
        decode(&bytes)
            .map_err(|error| IntegratedAlphaDayError::Persistence(format!("{error:?}")))?,
    )
    .map_err(|error| IntegratedAlphaDayError::Persistence(format!("{error:?}")))?;
    Ok(DayState {
        world: restored.world,
        context: restored.context,
        district: restored.district.ok_or(IntegratedAlphaDayError::Setup(
            "district missing from fixture snapshot",
        ))?,
        streaming: restored.streaming.ok_or(IntegratedAlphaDayError::Setup(
            "streaming missing from fixture snapshot",
        ))?,
        expected_streaming_lease_counts: source.expected_streaming_lease_counts.clone(),
        trace: SimulationTrace::default(),
        reservations: ReservationTable::default(),
        macro_reservations: MacroLinkReservations::default(),
        interactions: crate::InteractionCoordinator::new(),
        public_lot: source.public_lot,
        route: None,
        trip_done: false,
        owner_events: source.owner_events.clone(),
        owner_event_count: source.owner_event_count,
        owner_event_counts: source.owner_event_counts.clone(),
        owner_event_digest: source.owner_event_digest,
        owner_tail_digest: None,
        action_progress: source.action_progress.clone(),
        stalled_actions: source.stalled_actions.clone(),
        action_effects_by_sim: source.action_effects_by_sim.clone(),
        daily_runtime: source.daily_runtime.clone(),
    })
}

fn into_day_state(
    mut fixture: crate::AlphaNeighborhoodFixture,
) -> Result<DayState, IntegratedAlphaDayError> {
    fixture.world.layout.portals = fixture
        .district
        .buildings
        .values()
        .flat_map(|building| building.layout.portals.iter())
        .enumerate()
        .map(|(index, portal)| {
            let mut portal = *portal;
            portal.id = PortalId(index as u32);
            portal
        })
        .collect();
    let public_lot = fixture
        .district
        .lots
        .iter()
        .find_map(|(id, lot)| {
            fixture
                .district
                .zones
                .get(&lot.zone_id)
                .is_some_and(|zone| zone.kind == ZoneKind::Public)
                .then_some(*id)
        })
        .ok_or(IntegratedAlphaDayError::Setup("public lot missing"))?;
    let expected_streaming_lease_counts = fixture
        .streaming
        .regions
        .iter()
        .map(|(region, lease)| (*region, lease.lease_count))
        .collect();
    Ok(DayState {
        world: fixture.world,
        context: fixture.context,
        district: fixture.district,
        streaming: fixture.streaming,
        expected_streaming_lease_counts,
        trace: SimulationTrace::default(),
        reservations: ReservationTable::default(),
        macro_reservations: MacroLinkReservations::default(),
        interactions: crate::InteractionCoordinator::new(),
        public_lot,
        route: None,
        trip_done: false,
        owner_events: Vec::new(),
        owner_event_count: 0,
        owner_event_counts: std::collections::BTreeMap::new(),
        owner_event_digest: 14_695_981_039_346_656_037,
        owner_tail_digest: None,
        action_progress: std::collections::BTreeMap::new(),
        stalled_actions: std::collections::BTreeSet::new(),
        action_effects_by_sim: std::collections::BTreeMap::new(),
        daily_runtime: DailyRuntime::default(),
    })
}

fn install_work(
    world: &mut WorldState,
    context: &mut SimulationContext,
) -> Result<(), IntegratedAlphaDayError> {
    world.objects.push(WorldObject {
        id: ObjectId(1),
        kind: WorldObjectKind::Fridge,
    });
    if let Some(sim) = world.sims.iter_mut().find(|sim| sim.id == SimId(1)) {
        sim.needs.hunger = Motive::new(0.15, 0.0, GameTime::new(world.time.tick));
    }
    register_work_definition(
        context,
        WorkDefinition {
            career_id: WORK_CAREER,
            work_unit_id: WORK_UNIT,
        },
    )
    .map_err(|_| IntegratedAlphaDayError::Setup("work definition rejected"))?;
    for household in &world.households {
        open_account(world, context, household.id, Money(0))
            .map_err(|_| IntegratedAlphaDayError::Setup("household account rejected"))?;
    }
    register_work_income(context, WORK_UNIT, WORK_INCOME)
        .map_err(|_| IntegratedAlphaDayError::Setup("work income rejected"))?;
    context.autonomous_career = AutonomousCareerConfig {
        enabled: true,
        max_candidates_per_step: 10,
        max_assignments_per_step: 1,
        schedule_duration_ticks: 2,
        ..Default::default()
    };
    Ok(())
}

fn install_story_sim(
    world: &mut WorldState,
    context: &mut SimulationContext,
    checkpoint_tick: u64,
) -> Result<(), IntegratedAlphaDayError> {
    let mut child = world
        .sims
        .first()
        .cloned()
        .ok_or(IntegratedAlphaDayError::Setup("template Sim missing"))?;
    child.id = STORY_SIM;
    child.needs.hunger = replatform_simulation::Needs::default().hunger;
    child.needs.social = replatform_simulation::Needs::default().social;
    child.actions.clear();
    context.lifecycle.policy.newborn_ticks = checkpoint_tick;
    world.sims.retain(|sim| sim.id != STORY_SIM);
    register_birth(world, context, child, Tick(0))
        .map_err(|_| IntegratedAlphaDayError::Setup("story lifecycle registration rejected"))?;
    Ok(())
}

fn constrain_fixture_social_need(world: &mut WorldState) {
    for sim in &mut world.sims {
        sim.needs.social = Motive::new(1.0, 0.0, world.time);
    }
}

fn install_public_route(
    layout: &mut DistrictLayout,
    context: &SimulationContext,
) -> Result<(), IntegratedAlphaDayError> {
    let homes = context
        .household_homes
        .values()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    if homes.is_empty() {
        return Err(IntegratedAlphaDayError::Setup("home lot missing"));
    }
    let public = layout
        .lots
        .iter()
        .find_map(|(id, lot)| {
            layout
                .zones
                .get(&lot.zone_id)
                .is_some_and(|zone| zone.kind == ZoneKind::Public)
                .then_some(*id)
        })
        .ok_or(IntegratedAlphaDayError::Setup("public lot missing"))?;
    layout.lot_cells.insert(public, vec![CellId(10_000)]);
    let mut links_by_region = std::collections::BTreeMap::<_, Vec<_>>::new();
    for (index, home) in homes.into_iter().enumerate() {
        let home_cells = layout
            .buildings
            .values()
            .filter(|building| building.lot_id == home)
            .flat_map(|building| {
                building
                    .layout
                    .portals
                    .iter()
                    .flat_map(|portal| [portal.from, portal.to])
            })
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        if home_cells.is_empty() {
            return Err(IntegratedAlphaDayError::Setup("home cells missing"));
        }
        layout.lot_cells.insert(home, home_cells);
        let region = layout
            .lots
            .get(&home)
            .ok_or(IntegratedAlphaDayError::Setup("home missing"))?
            .region_id;
        let outbound = MacroLinkId(10_000 + index as u32 * 2);
        let inbound = MacroLinkId(outbound.0 + 1);
        layout.macro_links.extend([
            MacroLink {
                id: outbound,
                from_lot: home,
                to_lot: public,
                traversal_ticks: 1,
                open: true,
                bidirectional: false,
                region_id: region,
            },
            MacroLink {
                id: inbound,
                from_lot: public,
                to_lot: home,
                traversal_ticks: 1,
                open: true,
                bidirectional: false,
                region_id: region,
            },
        ]);
        links_by_region
            .entry(region)
            .or_default()
            .extend([outbound, inbound]);
    }
    for (region, links) in links_by_region {
        if let Some(snapshot) = layout.regions.get_mut(&region) {
            snapshot.macro_link_ids.extend(links);
            snapshot.macro_link_ids.sort_unstable();
            snapshot.macro_link_ids.dedup();
        }
    }
    Ok(())
}

fn ensure_checkpoint_quiescent(state: &DayState) -> Result<(), IntegratedAlphaDayError> {
    let quiescent = state.route.is_none()
        && state.macro_reservations.is_empty()
        && state.reservations.reservations().is_empty()
        && !state.interactions.is_active()
        && state.world.movements.is_empty();
    if quiescent {
        Ok(())
    } else {
        Err(IntegratedAlphaDayError::Setup(
            "integrated checkpoint is not quiescent",
        ))
    }
}

/// Advances the integrated trip route by one tick.
///
/// `advance_macro_route_progress` returns `Some(lot)` after every edge, but
/// region leases and macro-link reservations are released only when the
/// route finishes (I-9). The route is therefore dropped and the completion
/// event recorded solely on `is_complete()`, never on the first edge.
fn advance_trip_route(state: &mut DayState, tick: u64) -> Result<bool, IntegratedAlphaDayError> {
    let completed = {
        let Some(progress) = state.route.as_mut() else {
            return Ok(false);
        };
        advance_macro_route_progress(
            &state.district,
            &mut state.streaming,
            &mut state.macro_reservations,
            &mut state.world,
            &mut state.context,
            progress,
            tick,
        )
        .map_err(IntegratedAlphaDayError::Route)?;
        progress.is_complete()
    };
    if !completed {
        return Ok(false);
    }
    state.trip_done = true;
    state.route = None;
    push_owner_event(
        state,
        IntegratedAlphaDayEvent {
            tick: Tick(tick),
            kind: IntegratedAlphaDayEventKind::MultiLotTravelCompleted,
            subject: SimId(1).0,
            value: state.public_lot.0.into(),
        },
    )?;
    Ok(true)
}

fn run_to(state: &mut DayState, target_tick: u64) -> Result<RunCounts, IntegratedAlphaDayError> {
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Autonomy, advance_autonomous_career_system)
        .with_phase_system(SimulationPhase::Actions, advance_action_queues)
        .with_phase_system(SimulationPhase::Background, advance_work_system)
        .with_phase_system(SimulationPhase::Diagnostics, advance_lifecycle_system);
    let mut counts = RunCounts {
        ticks: 0,
        decisions: 0,
        daily_failures: 0,
        daily_failure_kinds: std::collections::BTreeMap::new(),
    };
    while state.world.time.tick.0 < target_tick {
        let tick = state.world.time.tick.0;
        if tick == 1 && !state.trip_done && state.route.is_none() {
            let origin = *state
                .context
                .sim_lots
                .get(&SimId(1))
                .ok_or(IntegratedAlphaDayError::Setup("traveler lot missing"))?;
            let plan = find_macro_route(
                &state.district,
                &state.streaming,
                MacroRouteRequest {
                    origin,
                    target: state.public_lot,
                    request_tick: Tick(tick),
                },
            )
            .map_err(|_| IntegratedAlphaDayError::Setup("public route unavailable"))?;
            state.route = Some(
                start_macro_route_progress(
                    &state.district,
                    &mut state.streaming,
                    &mut state.macro_reservations,
                    &state.world,
                    &state.context,
                    plan,
                    SimId(1),
                    tick,
                )
                .map_err(IntegratedAlphaDayError::Route)?,
            );
        }
        if tick == 2 {
            let lot = state
                .context
                .sim_lots
                .get(&SimId(1))
                .copied()
                .ok_or(IntegratedAlphaDayError::Setup("social actor lot missing"))?;
            let target = state
                .world
                .sims
                .iter()
                .find(|sim| sim.id != SimId(1) && state.context.sim_lots.get(&sim.id) == Some(&lot))
                .map(|sim| sim.id)
                .ok_or(IntegratedAlphaDayError::Setup("social target missing"))?;
            apply_social_interaction(
                &state.world,
                &mut state.context,
                &mut state.trace,
                SocialInteractionRequest {
                    interaction_id: InteractionId(1),
                    actor: SimId(1),
                    target,
                    kind: SocialInteractionKind::Greet,
                    context: SocialContext {
                        tick: state.world.time.tick,
                        lot_id: Some(lot),
                    },
                },
            )
            .map_err(IntegratedAlphaDayError::Social)?;
            push_owner_event(
                state,
                IntegratedAlphaDayEvent {
                    tick: Tick(tick),
                    kind: IntegratedAlphaDayEventKind::SocialOutcomeApplied,
                    subject: SimId(1).0,
                    value: target.0,
                },
            )?;
        }
        advance_trip_route(state, tick)?;
        let lots_before_daily_step = state.context.sim_lots.clone();
        let report = crate::advance_daily_step_with_scheduler_and_runtime(
            &scheduler,
            &mut state.world,
            &mut state.context,
            Some(&state.district),
            Some(&mut state.streaming),
            &mut state.reservations,
            &mut state.interactions,
            &mut state.trace,
            &mut state.daily_runtime,
        );
        for (&sim_id, &lot_id) in &state.context.sim_lots {
            if lots_before_daily_step.get(&sim_id) == Some(&lot_id) {
                continue;
            }
            let cell = state
                .district
                .lot_cells
                .get(&lot_id)
                .and_then(|cells| cells.iter().min().copied())
                .ok_or(IntegratedAlphaDayError::Validation(
                    "arrived lot has no canonical cell",
                ))?;
            if !set_sim_position(&mut state.world, sim_id, cell) {
                return Err(IntegratedAlphaDayError::Validation(
                    "arrived Sim is missing from world",
                ));
            }
        }
        update_action_progress(state);
        counts.decisions = counts.decisions.saturating_add(u64::from(report.decisions));
        counts.daily_failures = counts
            .daily_failures
            .saturating_add(u64::from(report.failures));
        for (kind, count) in report.failure_kinds {
            let total = counts.daily_failure_kinds.entry(kind).or_default();
            *total = total.saturating_add(u64::from(count));
        }
        let trace_events = state
            .trace
            .events()
            .filter(|event| event.tick == Tick(tick))
            .filter_map(|event| {
                let kind = match event.name {
                    "hunger_restored" => Some(IntegratedAlphaDayEventKind::ActionEffectApplied),
                    "work_completed" => Some(IntegratedAlphaDayEventKind::WorkCompleted),
                    "lifecycle_stage_changed" => {
                        Some(IntegratedAlphaDayEventKind::AgingTransitionApplied)
                    }
                    _ => None,
                };
                kind.map(|kind| IntegratedAlphaDayEvent {
                    tick: event.tick,
                    kind,
                    subject: event.value,
                    value: event.value,
                })
            })
            .collect::<Vec<_>>();
        for event in trace_events {
            if event.kind == IntegratedAlphaDayEventKind::ActionEffectApplied {
                let total = state
                    .action_effects_by_sim
                    .entry(SimId(event.subject))
                    .or_default();
                *total = total.saturating_add(1);
            }
            push_owner_event(state, event)?;
        }
        let settlement_events = state
            .context
            .economy
            .transactions
            .values()
            .filter(|transaction| transaction.tick == Tick(tick))
            .filter(|transaction| {
                !state.owner_events.iter().any(|event| {
                    event.kind == IntegratedAlphaDayEventKind::IncomeSettled
                        && event.subject == transaction.id.0
                })
            })
            .map(|transaction| IntegratedAlphaDayEvent {
                tick: transaction.tick,
                kind: IntegratedAlphaDayEventKind::IncomeSettled,
                subject: transaction.id.0,
                value: transaction.amount.0,
            })
            .collect::<Vec<_>>();
        for event in settlement_events {
            push_owner_event(state, event)?;
        }
        counts.ticks += 1;
    }
    Ok(counts)
}

fn run_full(
    manifest: IntegratedAlphaDayManifest,
) -> Result<(DayState, RunCounts), IntegratedAlphaDayError> {
    let fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest {
        seed: manifest.seed,
        household_count: manifest.household_count,
        ..AlphaNeighborhoodManifest::default()
    })
    .map_err(|_| IntegratedAlphaDayError::Setup("alpha fixture invalid"))?;
    let mut state = into_day_state(fixture)?;
    install_work(&mut state.world, &mut state.context)?;
    let target_ticks = manifest
        .days
        .checked_mul(TICKS_PER_DAY)
        .ok_or(IntegratedAlphaDayError::InvalidManifest)?;
    install_story_sim(
        &mut state.world,
        &mut state.context,
        checkpoint_tick_for(target_ticks),
    )?;
    constrain_fixture_social_need(&mut state.world);
    install_public_route(&mut state.district, &state.context)?;
    let counts = run_to(&mut state, target_ticks)?;
    Ok((state, counts))
}

fn canonical_state(state: &DayState) -> Result<Vec<u8>, IntegratedAlphaDayError> {
    // Streaming lease counts are runtime-only (I-12 policy A): restore
    // normalizes them to zero, so branch comparison must use the same
    // normalization to avoid masking a real canonical divergence behind a
    // runtime-only field.
    let mut streaming = state.streaming.clone();
    for lease in streaming.regions.values_mut() {
        lease.lease_count = 0;
    }
    encode(snapshot(
        &state.world,
        &state.context,
        Some(state.district.clone()),
        Some(streaming),
    ))
    .map_err(|error| IntegratedAlphaDayError::Persistence(format!("{error:?}")))
}

fn stable_digest(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(14_695_981_039_346_656_037_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(1_099_511_628_211)
        })
}

fn owner_events_bytes(events: &[IntegratedAlphaDayEvent]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(events.len().saturating_mul(25));
    for event in events {
        bytes.extend_from_slice(&event.tick.0.to_le_bytes());
        bytes.push(match event.kind {
            IntegratedAlphaDayEventKind::ActionEffectApplied => 1,
            IntegratedAlphaDayEventKind::WorkCompleted => 2,
            IntegratedAlphaDayEventKind::IncomeSettled => 3,
            IntegratedAlphaDayEventKind::MultiLotTravelCompleted => 4,
            IntegratedAlphaDayEventKind::SocialOutcomeApplied => 5,
            IntegratedAlphaDayEventKind::AgingTransitionApplied => 6,
        });
        bytes.extend_from_slice(&event.subject.to_le_bytes());
        bytes.extend_from_slice(&event.value.to_le_bytes());
    }
    bytes
}

fn owner_evidence_bytes(state: &DayState) -> Vec<u8> {
    let sample = owner_events_bytes(&state.owner_events);
    let mut bytes = Vec::with_capacity(sample.len().saturating_add(8 * 8 * 3));
    bytes.extend_from_slice(&state.owner_event_count.to_le_bytes());
    bytes.extend_from_slice(&state.owner_event_digest.to_le_bytes());
    bytes.extend_from_slice(&(sample.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&sample);
    for kind in [
        IntegratedAlphaDayEventKind::ActionEffectApplied,
        IntegratedAlphaDayEventKind::WorkCompleted,
        IntegratedAlphaDayEventKind::IncomeSettled,
        IntegratedAlphaDayEventKind::MultiLotTravelCompleted,
        IntegratedAlphaDayEventKind::SocialOutcomeApplied,
        IntegratedAlphaDayEventKind::AgingTransitionApplied,
    ] {
        let tag = match kind {
            IntegratedAlphaDayEventKind::ActionEffectApplied => 1,
            IntegratedAlphaDayEventKind::WorkCompleted => 2,
            IntegratedAlphaDayEventKind::IncomeSettled => 3,
            IntegratedAlphaDayEventKind::MultiLotTravelCompleted => 4,
            IntegratedAlphaDayEventKind::SocialOutcomeApplied => 5,
            IntegratedAlphaDayEventKind::AgingTransitionApplied => 6,
        };
        bytes.push(tag);
        bytes.extend_from_slice(
            &state
                .owner_event_counts
                .get(&kind)
                .copied()
                .unwrap_or_default()
                .to_le_bytes(),
        );
    }
    bytes
}

fn replay_bytes(state: &[u8], events: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(state.len().saturating_add(events.len()).saturating_add(16));
    bytes.extend_from_slice(&(state.len() as u64).to_le_bytes());
    bytes.extend_from_slice(state);
    bytes.extend_from_slice(&(events.len() as u64).to_le_bytes());
    bytes.extend_from_slice(events);
    bytes
}

fn push_owner_event(
    state: &mut DayState,
    event: IntegratedAlphaDayEvent,
) -> Result<(), IntegratedAlphaDayError> {
    state.owner_event_count =
        state
            .owner_event_count
            .checked_add(1)
            .ok_or(IntegratedAlphaDayError::Validation(
                "owner event count overflow",
            ))?;
    let event_count = state.owner_event_counts.entry(event.kind).or_default();
    *event_count = event_count
        .checked_add(1)
        .ok_or(IntegratedAlphaDayError::Validation(
            "owner event category count overflow",
        ))?;
    for byte in owner_events_bytes(std::slice::from_ref(&event)) {
        state.owner_event_digest =
            (state.owner_event_digest ^ u64::from(byte)).wrapping_mul(1_099_511_628_211);
        if let Some(tail) = state.owner_tail_digest.as_mut() {
            *tail = (*tail ^ u64::from(byte)).wrapping_mul(1_099_511_628_211);
        }
    }
    let category_samples = state
        .owner_events
        .iter()
        .filter(|sample| sample.kind == event.kind)
        .count();
    if state.owner_events.len() < MAX_OWNER_EVENTS
        && category_samples < MAX_OWNER_EVENT_SAMPLES_PER_KIND
    {
        state.owner_events.push(event);
    }
    if state.owner_events.len() > MAX_OWNER_EVENTS {
        return Err(IntegratedAlphaDayError::Validation(
            "owner event sample capacity exceeded",
        ));
    }
    Ok(())
}

fn update_action_progress(state: &mut DayState) {
    let current_actions = state
        .world
        .sims
        .iter()
        .map(|sim| (sim.id, sim.actions.front().cloned()))
        .collect::<Vec<_>>();
    for (sim_id, action) in current_actions {
        let Some(action) = action else {
            state.action_progress.remove(&sim_id);
            state.stalled_actions.remove(&sim_id);
            continue;
        };
        match action.status {
            ActionStatus::Failed | ActionStatus::Interrupted => {
                state.action_progress.remove(&sim_id);
                state.stalled_actions.insert(sim_id);
            }
            ActionStatus::Queued | ActionStatus::Running => {
                let previous = state.action_progress.get(&sim_id).copied();
                let progressed = previous.is_some_and(|previous| {
                    previous.action_id == action.id
                        && (previous.status != action.status
                            || action.remaining_ticks < previous.remaining_ticks)
                });
                let stalled_ticks = match previous {
                    Some(previous) if previous.action_id == action.id && !progressed => {
                        previous.stalled_ticks.saturating_add(1)
                    }
                    _ => 0,
                };
                if progressed || previous.is_none_or(|previous| previous.action_id != action.id) {
                    state.stalled_actions.remove(&sim_id);
                }
                if stalled_ticks >= STUCK_ACTION_TICK_LIMIT {
                    state.stalled_actions.insert(sim_id);
                }
                state.action_progress.insert(
                    sim_id,
                    ActionProgress {
                        action_id: action.id,
                        remaining_ticks: action.remaining_ticks,
                        status: action.status,
                        stalled_ticks,
                    },
                );
            }
            ActionStatus::Completed => {
                state.action_progress.remove(&sim_id);
                state.stalled_actions.remove(&sim_id);
            }
        }
    }
}

fn count_stuck_sims(state: &DayState) -> usize {
    let mut stuck_sims = state.stalled_actions.clone();
    stuck_sims.extend(state.world.movements.keys().copied());
    if state.route.is_some() {
        stuck_sims.insert(SimId(1));
    }
    stuck_sims.len()
}

fn has_stale_reservations(state: &DayState) -> bool {
    !state.macro_reservations.is_empty() || !state.reservations.reservations().is_empty()
}

fn has_leaked_transient_state(state: &DayState) -> bool {
    state.interactions.is_active()
        || has_stale_reservations(state)
        || !state.world.movements.is_empty()
        || state.route.is_some()
        || !streaming_lease_counts_match_baseline(
            &state.streaming,
            &state.expected_streaming_lease_counts,
        )
}

fn streaming_lease_counts_match_baseline(
    streaming: &StreamingState,
    expected_lease_counts: &std::collections::BTreeMap<RegionId, u32>,
) -> bool {
    streaming.regions.iter().all(|(region, lease)| {
        expected_lease_counts
            .get(region)
            .copied()
            .unwrap_or_default()
            == lease.lease_count
    }) && expected_lease_counts.iter().all(|(region, expected)| {
        streaming
            .regions
            .get(region)
            .map_or(0, |lease| lease.lease_count)
            == *expected
    })
}

fn has_valid_final_locations(
    world: &WorldState,
    context: &SimulationContext,
    district: &DistrictLayout,
) -> bool {
    let sim_ids = world
        .sims
        .iter()
        .map(|sim| sim.id)
        .collect::<std::collections::BTreeSet<_>>();
    if sim_ids.len() != world.sims.len()
        || context
            .sim_lots
            .keys()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
            != sim_ids
        || world
            .sim_positions
            .keys()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
            != sim_ids
    {
        return false;
    }

    world.sims.iter().all(|sim| {
        let Some(lot_id) = context.sim_lots.get(&sim.id).copied() else {
            return false;
        };
        let Some(lot) = district.lots.get(&lot_id) else {
            return false;
        };
        let Some(region) = district.regions.get(&lot.region_id) else {
            return false;
        };
        let Some(position) = world.sim_positions.get(&sim.id) else {
            return false;
        };
        lot.id == lot_id
            && region.id == lot.region_id
            && region.lot_ids.contains(&lot_id)
            && district
                .lot_cells
                .get(&lot_id)
                .is_some_and(|cells| cells.contains(position))
    })
}

#[cfg(test)]
#[path = "test_modules/integrated_alpha_day_validation.rs"]
mod validation_tests;

fn invariant_violations(state: &DayState) -> usize {
    [
        validate_households(&state.world, &state.context.household_homes, None).is_err(),
        validate_work_state(&state.world, &state.context).is_err(),
        validate_economy_state(&state.world, &state.context).is_err(),
        validate_lifecycle_state(&state.world, &state.context).is_err(),
        !has_valid_final_locations(&state.world, &state.context, &state.district),
    ]
    .into_iter()
    .filter(|failed| *failed)
    .count()
}

fn summarize_branch(
    state: &DayState,
    daily_failures: u64,
    daily_failure_kinds: std::collections::BTreeMap<crate::DailyFailureKind, u64>,
) -> IntegratedAlphaDayBranchDiagnostics {
    IntegratedAlphaDayBranchDiagnostics {
        ticks: state.world.time.tick.0,
        daily_failures,
        daily_failure_kinds,
        trace_failures: state.trace.work_counters().failures,
        invariant_violations: invariant_violations(state),
        stuck_sims: count_stuck_sims(state),
        stale_reservations: has_stale_reservations(state),
        leaked_transient_state: has_leaked_transient_state(state),
    }
}

fn advance_lifecycle_system(
    world: &mut WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
) {
    advance_lifecycle(world, context, trace);
}
