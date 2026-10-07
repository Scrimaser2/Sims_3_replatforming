use replatform_app::{
    build_alpha_neighborhood, run_playable_save_load_alpha, AlphaNeighborhoodManifest,
};
use replatform_persistence::{
    decode_replay_fixture, encode_replay_fixture, restore_into_full, snapshot, CandidateFailure,
    DurableSaveStore, ReplayFixture, SaveError, StorageError, CURRENT_REPLAY_FIXTURE_VERSION,
    CURRENT_SCHEMA_VERSION,
};
use replatform_simulation::{
    ReplayDigest, ReplayExternalEvent, ReplayNavigationOutcome, ReplayRecord, SimId, Tick,
    SIMULATION_VERSION,
};
use replatform_world::RegionId;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TEMP_ROOT: AtomicU64 = AtomicU64::new(0);

struct TempRoot(PathBuf);

impl TempRoot {
    fn new() -> Self {
        let sequence = NEXT_TEMP_ROOT.fetch_add(1, Ordering::Relaxed);
        Self(std::env::temp_dir().join(format!(
            "replatform-playable-save-load-{}-{sequence}",
            std::process::id()
        )))
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn headless_alpha_command_saves_restores_and_compares_replay_continuation() {
    let root = TempRoot::new();
    let root_arg = root.0.to_str().expect("temporary path should be UTF-8");
    let output = Command::new(env!("CARGO_BIN_EXE_replatform-headless"))
        .args(["--save-load-alpha", root_arg])
        .output()
        .expect("headless alpha command should start");

    assert!(
        output.status.success(),
        "command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("uninterrupted_equal=true"), "{stdout}");
    assert!(stdout.contains("replay_equal=true"), "{stdout}");
    assert!(stdout.contains("equal_seed_equal=true"), "{stdout}");
    assert!(stdout.contains("transcript_events=2"), "{stdout}");
    let request_index = stdout
        .find("NavigationRequest {")
        .expect("report should contain the request event");
    let outcome_index = stdout
        .find("NavigationOutcome {")
        .expect("report should contain the outcome event");
    assert!(
        request_index < outcome_index,
        "request must precede outcome"
    );
    assert!(root.0.join("alpha-primary/current.save").is_file());
    assert!(root.0.join("alpha-repeat/current.save").is_file());
}

#[test]
fn replay_digest_uses_pre_request_state_and_excludes_streaming_leases() {
    let root = TempRoot::new();
    let report =
        run_playable_save_load_alpha(&root.0, 42).expect("alpha checkpoint flow should complete");
    let fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest {
        seed: 42,
        household_count: 3,
        ..AlphaNeighborhoodManifest::default()
    })
    .expect("expected replay fixture should build");
    assert!(fixture.streaming.regions[&RegionId(1)].lease_count > 0);
    let sim_id = fixture.world.sims[0].id;
    let origin = fixture.world.sim_positions[&sim_id];
    assert!(fixture.world.movements.is_empty());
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
        .expect("initial position should have an adjacent portal")
        .to;
    let events = vec![
        ReplayExternalEvent::NavigationRequest {
            tick: fixture.world.time.tick,
            sim_id,
            origin,
            target,
            request_tick: fixture.world.time.tick,
            request_sequence: 1,
            action_id: None,
        },
        ReplayExternalEvent::NavigationOutcome {
            tick: Tick(fixture.world.time.tick.0 + 1),
            sim_id,
            outcome: ReplayNavigationOutcome::Completed,
        },
    ];
    assert_eq!(report.transcript, events);

    let replay = ReplayFixture {
        schema_version: CURRENT_REPLAY_FIXTURE_VERSION,
        simulation_version: SIMULATION_VERSION.to_owned(),
        world: fixture.world,
        context: fixture.context.snapshot(),
        district: Some(fixture.district),
        streaming: None,
        events,
    };
    let encoded = encode_replay_fixture(&replay).expect("canonical replay fixture should encode");
    let replay = decode_replay_fixture(&encoded).expect("canonical replay fixture should decode");
    let mut digest = ReplayDigest::new();
    digest
        .record(&ReplayRecord::InitialState {
            schema_version: replay.schema_version,
            simulation_version: replay.simulation_version,
            world: replay.world,
            context: replay.context,
            district: replay.district,
            streaming: replay.streaming,
        })
        .expect("initial replay record should be accepted");
    for event in &replay.events {
        digest
            .record(&ReplayRecord::External(event.clone()))
            .expect("ordered transcript event should be accepted");
    }
    assert_eq!(
        report.digest,
        digest.value().expect("digest should initialize")
    );
}

#[test]
fn corrupt_and_unsupported_checkpoint_errors_are_typed_without_caller_mutation() {
    let root = TempRoot::new();
    let store = DurableSaveStore::new(&root.0).expect("save store should initialize");
    let fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest::default())
        .expect("alpha neighborhood should build");
    let original_world = fixture.world.clone();
    let original_context = fixture.context.snapshot();
    let original_district = fixture.district.clone();
    let original_streaming = fixture.streaming.clone();
    store
        .save(
            "slot",
            snapshot(
                &fixture.world,
                &fixture.context,
                Some(fixture.district.clone()),
                Some(fixture.streaming.clone()),
            ),
        )
        .expect("checkpoint should save");
    let current_path = root.0.join("slot/current.save");
    let valid_bytes = fs::read(&current_path).expect("checkpoint should be readable");

    let valid_text = String::from_utf8(valid_bytes.clone()).expect("save envelope should be UTF-8");
    let checksum_marker = "\"checksum\":";
    let checksum_start = valid_text
        .find(checksum_marker)
        .map(|index| index + checksum_marker.len())
        .expect("save envelope should contain a checksum");
    let checksum_end = valid_text[checksum_start..]
        .find(|character: char| !character.is_ascii_digit())
        .map(|offset| checksum_start + offset)
        .expect("checksum should be followed by a delimiter");
    let checksum = valid_text[checksum_start..checksum_end]
        .parse::<u64>()
        .expect("checksum should be an unsigned integer");
    let mut corrupt_text = valid_text.clone();
    corrupt_text.replace_range(
        checksum_start..checksum_end,
        &(checksum.wrapping_add(1)).to_string(),
    );
    fs::write(&current_path, corrupt_text).expect("corrupt checksum should replace fixture save");
    let error = store.load("slot").expect_err("corrupt save must fail");
    assert!(matches!(
        error,
        StorageError::NoValidGeneration {
            current: CandidateFailure::Save(SaveError::IntegrityFailure),
            previous: CandidateFailure::Missing,
        }
    ));
    assert_eq!(fixture.world, original_world);
    assert_eq!(fixture.context.snapshot(), original_context);
    assert_eq!(fixture.district, original_district);
    assert_eq!(fixture.streaming, original_streaming);

    let unsupported_text = valid_text.replace(
        &format!("\"schema_version\":{CURRENT_SCHEMA_VERSION}"),
        &format!(
            "\"schema_version\":{}",
            u64::from(CURRENT_SCHEMA_VERSION) + 1
        ),
    );
    assert_ne!(
        unsupported_text, valid_text,
        "schema version should be present"
    );
    fs::write(&current_path, unsupported_text)
        .expect("unsupported version should replace fixture save");
    let error = store.load("slot").expect_err("unsupported save must fail");
    assert!(matches!(
        error,
        StorageError::NoValidGeneration {
            current: CandidateFailure::Save(SaveError::UnsupportedVersion(version)),
            previous: CandidateFailure::Missing,
        } if version == u64::from(CURRENT_SCHEMA_VERSION) + 1
    ));
    assert_eq!(fixture.world, original_world);
    assert_eq!(fixture.context.snapshot(), original_context);
    assert_eq!(fixture.district, original_district);
    assert_eq!(fixture.streaming, original_streaming);
}

#[test]
fn invalid_full_restore_preserves_world_context_district_and_streaming() {
    let mut fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest::default())
        .expect("alpha neighborhood should build");
    let mut payload = snapshot(
        &fixture.world,
        &fixture.context,
        Some(fixture.district.clone()),
        Some(fixture.streaming.clone()),
    );
    payload
        .context
        .traits
        .insert(SimId(999), Default::default());
    let original_world = fixture.world.clone();
    let original_context = fixture.context.snapshot();
    let original_district = fixture.district.clone();
    let original_streaming = fixture.streaming.clone();
    let mut district = Some(fixture.district.clone());
    let mut streaming = Some(fixture.streaming.clone());

    let result = restore_into_full(
        &mut fixture.world,
        &mut fixture.context,
        &mut district,
        &mut streaming,
        payload,
    );
    assert!(matches!(result, Err(SaveError::InvalidPayload(_))));
    assert_eq!(fixture.world, original_world);
    assert_eq!(fixture.context.snapshot(), original_context);
    assert_eq!(fixture.district, original_district);
    assert_eq!(fixture.streaming, original_streaming);
    assert_eq!(district, Some(original_district));
    assert_eq!(streaming, Some(original_streaming));
}
