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
use replatform_world::DistrictLayout;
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
    pub transcript: Vec<ReplayExternalEvent>,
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
    let uninterrupted_equal = primary.checkpoint_equal
        && primary.world == primary.restored_world
        && primary.context == primary.restored_context;
    let replay_equal = primary.branch_digest == primary.restored_branch_digest;
    let equal_seed_equal = primary.world == repeated.world
        && primary.context == repeated.context
        && primary.digest == repeated.digest
        && primary.transcript == repeated.transcript;
    Ok(PlayableSaveLoadReport {
        seed,
        uninterrupted_equal,
        replay_equal,
        equal_seed_equal,
        recovered_from_previous: primary.recovered_from_previous,
        digest: primary.digest,
        transcript_events: primary.transcript.len(),
        transcript: primary.transcript,
    })
}

struct CheckpointComparison {
    world: WorldState,
    context: SimulationContextSnapshot,
    restored_world: WorldState,
    restored_context: SimulationContextSnapshot,
    digest: u64,
    branch_digest: u64,
    restored_branch_digest: u64,
    checkpoint_equal: bool,
    transcript: Vec<ReplayExternalEvent>,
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
    // The transcript starts from this state, before the request is applied.
    let initial_world = fixture.world.clone();
    let initial_context = fixture.context.snapshot();
    let initial_district = fixture.district.clone();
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
        events.clone(),
    );
    if !begin_movement(&mut fixture.world, sim_id, vec![origin, target]) {
        return Err(PlayableSaveLoadError::InvalidMovement);
    }
    let expected_checkpoint_world = fixture.world.clone();
    let expected_checkpoint_context = fixture.context.snapshot();
    let expected_checkpoint_district = fixture.district.clone();
    // Leases are runtime-only (I-12): restore normalizes counts to zero.
    let expected_checkpoint_streaming = {
        let mut normalized = fixture.streaming.clone();
        for lease in normalized.regions.values_mut() {
            lease.lease_count = 0;
        }
        normalized
    };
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
    let checkpoint_equal = loaded.state.world == expected_checkpoint_world
        && loaded.state.context.snapshot() == expected_checkpoint_context
        && loaded.state.district == Some(expected_checkpoint_district)
        && loaded.state.streaming == Some(expected_checkpoint_streaming);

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
    let uninterrupted_transcript = events.clone();
    let restored_transcript = events;
    // Transcript digest from the pre-request state (existing public contract).
    let final_digest = digest_fixture(&ReplayFixture {
        events: uninterrupted_transcript.clone(),
        ..replay.clone()
    })?;
    // Branch digests fingerprint each branch's own final state, so
    // replay_equal cannot hold by construction when the branches diverge.
    let branch_digest = digest_fixture(&ReplayFixture {
        world: uninterrupted_world.clone(),
        context: uninterrupted_context.snapshot(),
        events: uninterrupted_transcript.clone(),
        ..replay.clone()
    })?;
    let restored_branch_digest = digest_fixture(&ReplayFixture {
        world: restored_world.clone(),
        context: restored_context.snapshot(),
        events: restored_transcript.clone(),
        ..replay
    })?;
    Ok(CheckpointComparison {
        world: uninterrupted_world.clone(),
        context: uninterrupted_context.snapshot(),
        restored_world,
        restored_context: restored_context.snapshot(),
        digest: final_digest,
        branch_digest,
        restored_branch_digest,
        checkpoint_equal,
        transcript: uninterrupted_transcript,
        recovered_from_previous,
    })
}

fn replay_fixture(
    world: WorldState,
    context: SimulationContextSnapshot,
    district: DistrictLayout,
    events: Vec<ReplayExternalEvent>,
) -> ReplayFixture {
    ReplayFixture {
        schema_version: CURRENT_REPLAY_FIXTURE_VERSION,
        simulation_version: SIMULATION_VERSION.to_owned(),
        world,
        context,
        district: Some(district),
        // Region leases are runtime residency state, not canonical replay input.
        streaming: None,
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

#[cfg(test)]
mod tests {
    use super::*;
    use replatform_simulation::SimId;

    fn fixture(world: WorldState, events: Vec<ReplayExternalEvent>) -> ReplayFixture {
        ReplayFixture {
            schema_version: CURRENT_REPLAY_FIXTURE_VERSION,
            simulation_version: SIMULATION_VERSION.to_owned(),
            context: replatform_simulation::SimulationContext::new(
                replatform_simulation::SimulationSeed(1),
            )
            .snapshot(),
            world,
            district: Some(DistrictLayout::default()),
            streaming: None,
            events,
        }
    }

    #[test]
    fn replay_digest_detects_world_or_transcript_divergence() {
        let world = replatform_simulation::demo_world();
        let base = digest_fixture(&fixture(world.clone(), Vec::new())).unwrap();

        let mut diverged_world = world;
        diverged_world.time = GameTime::new(Tick(diverged_world.time.tick.0.saturating_add(1)));
        assert_ne!(
            base,
            digest_fixture(&fixture(diverged_world, Vec::new())).unwrap(),
            "a world divergence must change the replay digest"
        );

        let diverged_events = vec![ReplayExternalEvent::NavigationOutcome {
            tick: Tick(1),
            sim_id: SimId(1),
            outcome: ReplayNavigationOutcome::Completed,
        }];
        assert_ne!(
            base,
            digest_fixture(&fixture(
                replatform_simulation::demo_world(),
                diverged_events
            ))
            .unwrap(),
            "a transcript divergence must change the replay digest"
        );
    }
}
