//! Shared-state, deterministic one-day alpha scenario.

use crate::{build_alpha_neighborhood, AlphaNeighborhoodManifest};
use replatform_navigation::{
    advance_macro_route_progress, find_macro_route, start_macro_route_progress,
    MacroLinkReservations, MacroRouteProgress, MacroRouteRequest, ReservationTable,
};
use replatform_persistence::{decode, encode, restore, snapshot};
use replatform_simulation::{
    advance_autonomous_career_system, advance_lifecycle, advance_work_system,
    apply_social_interaction, open_account, register_birth, register_work_definition,
    register_work_income, validate_economy_state, validate_households, validate_lifecycle_state,
    validate_work_state, AutonomousCareerConfig, CareerId, InteractionId, LifeStage, Money, Motive,
    Scheduler, SimId, SimulationContext, SimulationPhase, SimulationTrace, SocialContext,
    SocialInteractionKind, SocialInteractionRequest, Tick, WorkDefinition, WorkStatus, WorkUnitId,
    WorldState, TICKS_PER_DAY,
};
use replatform_world::{CellId, DistrictLayout, MacroLink, MacroLinkId, StreamingState, ZoneKind};
use serde::{Deserialize, Serialize};

pub const INTEGRATED_ALPHA_DAY_SCHEMA_VERSION: u16 = 1;
const CHECKPOINT_TICK: u64 = TICKS_PER_DAY / 2;
const WORK_CAREER: CareerId = CareerId(1);
const WORK_UNIT: WorkUnitId = WorkUnitId(1);
const WORK_INCOME: Money = Money(250);
const STORY_SIM: SimId = SimId(10);

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct IntegratedAlphaDayManifest {
    pub schema_version: u16,
    pub seed: u64,
    pub household_count: u8,
}

impl Default for IntegratedAlphaDayManifest {
    fn default() -> Self {
        Self {
            schema_version: INTEGRATED_ALPHA_DAY_SCHEMA_VERSION,
            seed: 42,
            household_count: 3,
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
    EventMissing(&'static str),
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
}

/// Runs a complete fixed-tick day on a single app-owned fixture and its restored branch.
pub fn run_integrated_alpha_day(
    manifest: IntegratedAlphaDayManifest,
) -> Result<IntegratedAlphaDayReport, IntegratedAlphaDayError> {
    if manifest.schema_version != INTEGRATED_ALPHA_DAY_SCHEMA_VERSION
        || !(2..=4).contains(&manifest.household_count)
    {
        return Err(IntegratedAlphaDayError::InvalidManifest);
    }
    let mut fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest {
        seed: manifest.seed,
        household_count: manifest.household_count,
        ..AlphaNeighborhoodManifest::default()
    })
    .map_err(|_| IntegratedAlphaDayError::Setup("alpha fixture invalid"))?;
    let initial_count = fixture.world.sims.len();
    install_work(&mut fixture.world, &mut fixture.context)?;
    install_story_sim(&mut fixture.world, &mut fixture.context)?;
    install_public_route(&mut fixture.district)?;

    let mut continuous = into_day_state(fixture)?;
    let mut restored = clone_fixture(&continuous)?;
    let checkpoint_counts = run_to(&mut restored, CHECKPOINT_TICK)?;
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
    restored.world = checkpoint_restore.world;
    restored.context = checkpoint_restore.context;
    restored.district = checkpoint_restore
        .district
        .ok_or(IntegratedAlphaDayError::Setup(
            "district missing on restore",
        ))?;
    restored.streaming = checkpoint_restore
        .streaming
        .ok_or(IntegratedAlphaDayError::Setup(
            "streaming missing on restore",
        ))?;
    let resumed_counts = run_to(&mut restored, TICKS_PER_DAY)?;
    let continuous_counts = run_to(&mut continuous, TICKS_PER_DAY)?;
    let repeated = run_full(manifest)?;

    let continuous_state = canonical_state(&continuous)?;
    let restored_state = canonical_state(&restored)?;
    let digest = stable_digest(&continuous_state);
    let final_equal = continuous_state == restored_state;
    if continuous.world.time.tick.0 != TICKS_PER_DAY
        || !final_equal
        || checkpoint_counts.ticks + resumed_counts.ticks != TICKS_PER_DAY
        || continuous_counts.ticks != TICKS_PER_DAY
    {
        return Err(IntegratedAlphaDayError::Validation(
            "full-day branches diverged",
        ));
    }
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
        checkpoint_tick: Tick(CHECKPOINT_TICK),
        restore_equal: restored_equal,
        replay_equal: final_equal,
        repeated_equal: digest == stable_digest(&canonical_state(&repeated)?),
        valid: validate_households(&continuous.world, &continuous.context.household_homes, None)
            .is_ok()
            && validate_work_state(&continuous.world, &continuous.context).is_ok()
            && validate_economy_state(&continuous.world, &continuous.context).is_ok()
            && validate_lifecycle_state(&continuous.world, &continuous.context).is_ok(),
        stuck_sims: continuous
            .world
            .sims
            .iter()
            .filter(|sim| {
                sim.actions
                    .iter()
                    .any(|action| action.status == replatform_simulation::ActionStatus::Failed)
            })
            .count(),
        stale_reservations: !continuous.macro_reservations.is_empty()
            || !continuous.reservations.reservations().is_empty(),
        leaked_transient_state: continuous.interactions.is_active()
            || !continuous.macro_reservations.is_empty()
            || !continuous.reservations.reservations().is_empty()
            || !continuous.world.movements.is_empty()
            || continuous.route.is_some(),
        final_digest: digest,
    };
    if report.autonomy_decisions == 0 {
        return Err(IntegratedAlphaDayError::EventMissing("autonomy decision"));
    }
    if !report.valid
        || report.stuck_sims != 0
        || report.stale_reservations
        || report.leaked_transient_state
        || !report.restore_equal
        || !report.replay_equal
        || !report.repeated_equal
    {
        return Err(IntegratedAlphaDayError::Validation(
            "final invariants or transient cleanup failed",
        ));
    }
    Ok(report)
}

struct DayState {
    world: WorldState,
    context: SimulationContext,
    district: DistrictLayout,
    streaming: StreamingState,
    trace: SimulationTrace,
    reservations: ReservationTable,
    macro_reservations: MacroLinkReservations,
    interactions: crate::InteractionCoordinator,
    public_lot: replatform_simulation::LotId,
    route: Option<MacroRouteProgress>,
    trip_done: bool,
}

struct RunCounts {
    ticks: u64,
    decisions: u64,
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
        trace: SimulationTrace::default(),
        reservations: ReservationTable::default(),
        macro_reservations: MacroLinkReservations::default(),
        interactions: crate::InteractionCoordinator::new(),
        public_lot: source.public_lot,
        route: None,
        trip_done: false,
    })
}

fn into_day_state(
    fixture: crate::AlphaNeighborhoodFixture,
) -> Result<DayState, IntegratedAlphaDayError> {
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
    Ok(DayState {
        world: fixture.world,
        context: fixture.context,
        district: fixture.district,
        streaming: fixture.streaming,
        trace: SimulationTrace::default(),
        reservations: ReservationTable::default(),
        macro_reservations: MacroLinkReservations::default(),
        interactions: crate::InteractionCoordinator::new(),
        public_lot,
        route: None,
        trip_done: false,
    })
}

fn install_work(
    world: &mut WorldState,
    context: &mut SimulationContext,
) -> Result<(), IntegratedAlphaDayError> {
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
    };
    Ok(())
}

fn install_story_sim(
    world: &mut WorldState,
    context: &mut SimulationContext,
) -> Result<(), IntegratedAlphaDayError> {
    let mut child = world
        .sims
        .first()
        .cloned()
        .ok_or(IntegratedAlphaDayError::Setup("template Sim missing"))?;
    child.id = STORY_SIM;
    child.hunger = Motive::default();
    child.social_need = Motive::default();
    child.actions.clear();
    context.lifecycle.policy.newborn_ticks = CHECKPOINT_TICK;
    world.sims.retain(|sim| sim.id != STORY_SIM);
    register_birth(world, context, child, Tick(0))
        .map_err(|_| IntegratedAlphaDayError::Setup("story lifecycle registration rejected"))?;
    Ok(())
}

fn install_public_route(layout: &mut DistrictLayout) -> Result<(), IntegratedAlphaDayError> {
    let home = *layout
        .lots
        .keys()
        .next()
        .ok_or(IntegratedAlphaDayError::Setup("home lot missing"))?;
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
    let home_cells = layout
        .buildings
        .values()
        .find(|building| building.lot_id == home)
        .map(|building| {
            building
                .layout
                .portals
                .iter()
                .flat_map(|portal| [portal.from, portal.to])
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>()
        })
        .filter(|cells: &Vec<_>| !cells.is_empty())
        .ok_or(IntegratedAlphaDayError::Setup("home cells missing"))?;
    layout.lot_cells.insert(home, home_cells);
    layout.lot_cells.insert(public, vec![CellId(10_000)]);
    let region = layout
        .lots
        .get(&home)
        .ok_or(IntegratedAlphaDayError::Setup("home missing"))?
        .region_id;
    layout.macro_links.push(MacroLink {
        id: MacroLinkId(10_000),
        from_lot: home,
        to_lot: public,
        traversal_ticks: 1,
        open: true,
        bidirectional: true,
        region_id: region,
    });
    if let Some(snapshot) = layout.regions.get_mut(&region) {
        snapshot.macro_link_ids.push(MacroLinkId(10_000));
        snapshot.macro_link_ids.sort_unstable();
        snapshot.macro_link_ids.dedup();
    }
    Ok(())
}

fn run_to(state: &mut DayState, target_tick: u64) -> Result<RunCounts, IntegratedAlphaDayError> {
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Autonomy, advance_autonomous_career_system)
        .with_phase_system(SimulationPhase::Background, advance_work_system)
        .with_phase_system(SimulationPhase::Diagnostics, advance_lifecycle_system);
    let mut counts = RunCounts {
        ticks: 0,
        decisions: 0,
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
        }
        if let Some(progress) = state.route.as_mut() {
            let arrived = advance_macro_route_progress(
                &state.district,
                &mut state.streaming,
                &mut state.macro_reservations,
                &mut state.world,
                &mut state.context,
                progress,
                tick,
            )
            .map_err(IntegratedAlphaDayError::Route)?;
            if arrived.is_some() {
                state.trip_done = true;
                state.route = None;
            }
        }
        let report = crate::advance_daily_step_with_scheduler(
            &scheduler,
            &mut state.world,
            &mut state.context,
            Some(&state.district),
            Some(&mut state.streaming),
            &mut state.reservations,
            &mut state.interactions,
            &mut state.trace,
        );
        counts.decisions = counts.decisions.saturating_add(u64::from(report.decisions));
        counts.ticks += 1;
    }
    Ok(counts)
}

fn run_full(manifest: IntegratedAlphaDayManifest) -> Result<DayState, IntegratedAlphaDayError> {
    let fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest {
        seed: manifest.seed,
        household_count: manifest.household_count,
        ..AlphaNeighborhoodManifest::default()
    })
    .map_err(|_| IntegratedAlphaDayError::Setup("alpha fixture invalid"))?;
    let mut state = into_day_state(fixture)?;
    install_work(&mut state.world, &mut state.context)?;
    install_story_sim(&mut state.world, &mut state.context)?;
    install_public_route(&mut state.district)?;
    run_to(&mut state, TICKS_PER_DAY)?;
    Ok(state)
}

fn canonical_state(state: &DayState) -> Result<Vec<u8>, IntegratedAlphaDayError> {
    encode(snapshot(
        &state.world,
        &state.context,
        Some(state.district.clone()),
        Some(state.streaming.clone()),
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

fn advance_lifecycle_system(
    world: &mut WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
) {
    advance_lifecycle(world, context, trace);
}
