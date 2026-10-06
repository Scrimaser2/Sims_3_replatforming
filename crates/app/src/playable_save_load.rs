//! User-invoked headless alpha checkpoint and continuation boundary.

use crate::{build_alpha_neighborhood, AlphaNeighborhoodManifest};
use replatform_persistence::{
    decode_replay_fixture, encode_replay_fixture, snapshot, DurableSaveStore, RecoverySource,
    ReplayFixture, ReplayFixtureError, StorageError, CURRENT_REPLAY_FIXTURE_VERSION,
};
use replatform_simulation::{
    advance_movement, begin_movement, GameTime, ReplayDigest, ReplayDigestError,
    ReplayExternalEvent, ReplayNavigationOutcome, ReplayRecord, SimulationContextSnapshot,
    SimulationTrace, Tick, WorldState, SIMULATION_VERSION,
};
use replatform_world::{DistrictLayout, StreamingState};
use std::path::Path;

const CONTINUATION_STEPS: u64 = 3;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PlayableSaveLoadError {
    Setup(&'static str),
    Storage(StorageError),
    ReplayFixture(ReplayFixtureError),
    ReplayDigest(ReplayDigestError),
    InvalidMovement,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlayableSaveLoadReport {
    pub seed: u64,
    pub uninterrupted_equal: bool,
    pub replay_equal: bool,
    pub equal_seed_equal: bool,
    pub recovered_from_previous: bool,
    pub digest: u64,
    pub transcript_events: usize,
}

/// Creates a durable headless alpha checkpoint, restores it, and compares both continuations.
pub fn run_playable_save_load_alpha(
    root: impl AsRef<Path>,
    seed: u64,
) -> Result<PlayableSaveLoadReport, PlayableSaveLoadError> {
    let store = DurableSaveStore::new(root).map_err(PlayableSaveLoadError::Storage)?;
    let primary = run_checkpoint_branch(&store, "alpha-primary", seed)?;
    let repeated = run_checkpoint_branch(&store, "alpha-repeat", seed)?;
    let uninterrupted_equal =
        primary.world == primary.restored_world && primary.context == primary.restored_context;
    let replay_equal = primary.initial_replay_equal
        && primary.digest == primary.restored_digest
        && primary.event_count == primary.restored_event_count;
    let equal_seed_equal = primary.world == repeated.world
        && primary.context == repeated.context
        && primary.digest == repeated.digest
        && primary.event_count == repeated.event_count;
    Ok(PlayableSaveLoadReport {
        seed,
        uninterrupted_equal,
        replay_equal,
        equal_seed_equal,
        recovered_from_previous: primary.recovered_from_previous,
        digest: primary.digest,
        transcript_events: primary.event_count,
    })
}

struct CheckpointComparison {
    world: WorldState,
    context: SimulationContextSnapshot,
    restored_world: WorldState,
    restored_context: SimulationContextSnapshot,
    digest: u64,
    restored_digest: u64,
    initial_replay_equal: bool,
    event_count: usize,
    restored_event_count: usize,
    recovered_from_previous: bool,
}

fn run_checkpoint_branch(
    store: &DurableSaveStore,
    slot: &str,
    seed: u64,
) -> Result<CheckpointComparison, PlayableSaveLoadError> {
    let mut fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest {
        seed,
        household_count: 3,
        ..AlphaNeighborhoodManifest::default()
    })
    .map_err(|_| PlayableSaveLoadError::Setup("alpha neighborhood construction failed"))?;
    let sim_id =
        fixture
            .world
            .sims
            .first()
            .map(|sim| sim.id)
            .ok_or(PlayableSaveLoadError::Setup(
                "alpha neighborhood has no Sims",
            ))?;
    let origin = fixture
        .world
        .sim_positions
        .get(&sim_id)
        .copied()
        .ok_or(PlayableSaveLoadError::Setup("alpha Sim has no position"))?;
    let target = fixture
        .district
        .buildings
        .values()
        .next()
        .and_then(|building| {
            building
                .layout
                .portals
                .iter()
                .find(|portal| portal.from == origin)
        })
        .map(|portal| portal.to)
        .ok_or(PlayableSaveLoadError::Setup(
            "alpha Sim has no adjacent route",
        ))?;
    if !begin_movement(&mut fixture.world, sim_id, vec![origin, target]) {
        return Err(PlayableSaveLoadError::InvalidMovement);
    }

    let initial_world = fixture.world.clone();
    let initial_context = fixture.context.snapshot();
    let initial_district = fixture.district.clone();
    let initial_streaming = fixture.streaming.clone();
    let mut events = vec![ReplayExternalEvent::NavigationRequest {
        tick: fixture.world.time.tick,
        sim_id,
        origin,
        target,
        request_tick: fixture.world.time.tick,
        request_sequence: 1,
        action_id: None,
    }];
    let replay = replay_fixture(
        initial_world,
        initial_context,
        initial_district,
        initial_streaming,
        events.clone(),
    );
    let digest = digest_fixture(&replay)?;
    store
        .save(
            slot,
            snapshot(
                &fixture.world,
                &fixture.context,
                Some(fixture.district.clone()),
                Some(fixture.streaming.clone()),
            ),
        )
        .map_err(PlayableSaveLoadError::Storage)?;
    let loaded = store.load(slot).map_err(PlayableSaveLoadError::Storage)?;
    let recovered_from_previous = loaded.recovery.source == RecoverySource::Previous;
    let restored_replay = replay_fixture(
        loaded.state.world.clone(),
        loaded.state.context.snapshot(),
        loaded
            .state
            .district
            .clone()
            .ok_or(PlayableSaveLoadError::Setup("checkpoint omitted district"))?,
        loaded
            .state
            .streaming
            .clone()
            .ok_or(PlayableSaveLoadError::Setup(
                "checkpoint omitted streaming state",
            ))?,
        events.clone(),
    );
    let restored_initial_digest = digest_fixture(&restored_replay)?;

    let mut uninterrupted_world = fixture.world;
    let mut uninterrupted_context = fixture.context;
    let mut restored_world = loaded.state.world;
    let mut restored_context = loaded.state.context;
    let mut trace = SimulationTrace::default();
    let mut restored_trace = SimulationTrace::default();
    let mut movement_completed_tick = None;
    for _ in 0..CONTINUATION_STEPS {
        let tick = Tick(uninterrupted_world.time.tick.0.saturating_add(1));
        uninterrupted_world.time = GameTime::new(tick);
        restored_world.time = GameTime::new(tick);
        let left = uninterrupted_context.next_u64();
        let right = restored_context.next_u64();
        if left != right {
            return Err(PlayableSaveLoadError::Setup("RNG continuation diverged"));
        }
        let uninterrupted_movement = advance_movement(&mut uninterrupted_world, sim_id, &mut trace);
        let restored_movement = advance_movement(&mut restored_world, sim_id, &mut restored_trace);
        if uninterrupted_movement != restored_movement {
            return Err(PlayableSaveLoadError::InvalidMovement);
        }
        if uninterrupted_movement == Some(true) {
            movement_completed_tick = Some(tick);
        }
    }
    let movement_completed_tick =
        movement_completed_tick.ok_or(PlayableSaveLoadError::InvalidMovement)?;
    events.push(ReplayExternalEvent::NavigationOutcome {
        tick: movement_completed_tick,
        sim_id,
        outcome: ReplayNavigationOutcome::Completed,
    });
    let completed_replay = ReplayFixture {
        events: events.clone(),
        ..replay
    };
    let final_digest = digest_fixture(&completed_replay)?;
    let completed_restored_replay = ReplayFixture {
        events: events.clone(),
        ..restored_replay
    };
    let restored_digest = digest_fixture(&completed_restored_replay)?;
    Ok(CheckpointComparison {
        world: uninterrupted_world.clone(),
        context: uninterrupted_context.snapshot(),
        restored_world,
        restored_context: restored_context.snapshot(),
        digest: final_digest,
        restored_digest,
        initial_replay_equal: digest == restored_initial_digest,
        event_count: events.len(),
        restored_event_count: completed_restored_replay.events.len(),
        recovered_from_previous,
    })
}

fn replay_fixture(
    world: WorldState,
    context: SimulationContextSnapshot,
    district: DistrictLayout,
    streaming: StreamingState,
    events: Vec<ReplayExternalEvent>,
) -> ReplayFixture {
    ReplayFixture {
        schema_version: CURRENT_REPLAY_FIXTURE_VERSION,
        simulation_version: SIMULATION_VERSION.to_owned(),
        world,
        context,
        district: Some(district),
        streaming: Some(streaming),
        events,
    }
}

fn digest_fixture(fixture: &ReplayFixture) -> Result<u64, PlayableSaveLoadError> {
    let bytes = encode_replay_fixture(fixture).map_err(PlayableSaveLoadError::ReplayFixture)?;
    let fixture = decode_replay_fixture(&bytes).map_err(PlayableSaveLoadError::ReplayFixture)?;
    let mut digest = ReplayDigest::new();
    digest
        .record(&ReplayRecord::InitialState {
            schema_version: fixture.schema_version,
            simulation_version: fixture.simulation_version.clone(),
            world: fixture.world.clone(),
            context: fixture.context.clone(),
            district: fixture.district.clone(),
            streaming: fixture.streaming.clone(),
        })
        .map_err(PlayableSaveLoadError::ReplayDigest)?;
    for event in &fixture.events {
        digest
            .record(&ReplayRecord::External(event.clone()))
            .map_err(PlayableSaveLoadError::ReplayDigest)?;
    }
    digest.value().map_err(PlayableSaveLoadError::ReplayDigest)
}
