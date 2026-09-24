use super::*;

#[test]
fn scheduler_advances_fixed_twenty_hz_day() {
    let (world, trace) = run_day(42);

    assert_eq!(world.time.tick, Tick(TICKS_PER_DAY));
    assert_eq!(trace.events().count(), 4_096);
}

#[test]
fn same_seed_produces_same_random_sequence_and_replay_hash() {
    let mut first = SimulationContext::new(SimulationSeed(42));
    let mut second = SimulationContext::new(SimulationSeed(42));

    let first_values = (0..8).map(|_| first.next_u64()).collect::<Vec<_>>();
    let second_values = (0..8).map(|_| second.next_u64()).collect::<Vec<_>>();

    assert_eq!(first_values, second_values);
    assert_eq!(run_day(42).1.replay_hash(), run_day(42).1.replay_hash());
}

#[test]
fn replay_digest_is_deterministic_and_sensitive_to_canonical_records() {
    let world = demo_world();
    let context = SimulationContext::new(SimulationSeed(42));
    let initial = ReplayRecord::InitialState {
        schema_version: 1,
        simulation_version: SIMULATION_VERSION.to_owned(),
        world: world.clone(),
        context: context.snapshot(),
        district: None,
        streaming: None,
    };
    let event = ReplayRecord::External(ReplayExternalEvent::NavigationRequest {
        tick: Tick(0),
        sim_id: SimId(1),
        origin: CellId(1),
        target: CellId(2),
        request_tick: Tick(0),
        request_sequence: 0,
        action_id: None,
    });

    let mut first = ReplayDigest::new();
    first
        .record(&initial)
        .expect("initial state is serializable");
    first.record(&event).expect("input event is serializable");
    let mut second = ReplayDigest::new();
    second
        .record(&initial)
        .expect("initial state is serializable");
    second.record(&event).expect("input event is serializable");
    assert_eq!(
        first.value().expect("digest is initialized"),
        second.value().expect("digest is initialized")
    );
    assert_eq!(first.record_count(), 2);

    let changed_event = ReplayRecord::External(ReplayExternalEvent::NavigationRequest {
        tick: Tick(0),
        sim_id: SimId(1),
        origin: CellId(1),
        target: CellId(3),
        request_tick: Tick(0),
        request_sequence: 0,
        action_id: None,
    });
    let mut changed = ReplayDigest::new();
    changed
        .record(&initial)
        .expect("initial state is serializable");
    changed
        .record(&changed_event)
        .expect("input event is serializable");
    assert_ne!(
        first.value().expect("digest is initialized"),
        changed.value().expect("digest is initialized")
    );

    let second_event = ReplayRecord::External(ReplayExternalEvent::TerminalOutcome {
        tick: Tick(10),
        sim_id: SimId(1),
        outcome: ReplayTerminalOutcome::Success,
    });
    let mut ordered = ReplayDigest::new();
    ordered
        .record(&initial)
        .expect("initial state is serializable");
    ordered.record(&event).expect("input event is serializable");
    ordered
        .record(&second_event)
        .expect("terminal event is serializable");
    let mut reordered = ReplayDigest::new();
    reordered
        .record(&initial)
        .expect("initial state is serializable");
    reordered
        .record(&second_event)
        .expect("terminal event is serializable");
    reordered
        .record(&event)
        .expect("input event is serializable");
    assert_ne!(
        ordered.value().expect("digest is initialized"),
        reordered.value().expect("digest is initialized")
    );

    let mut changed_world = world;
    changed_world.sims[0].hunger.value = 0.5;
    let changed_initial = ReplayRecord::InitialState {
        schema_version: 1,
        simulation_version: SIMULATION_VERSION.to_owned(),
        world: changed_world,
        context: context.snapshot(),
        district: None,
        streaming: None,
    };
    let mut changed_initial_digest = ReplayDigest::new();
    changed_initial_digest
        .record(&changed_initial)
        .expect("initial state is serializable");
    let mut original_initial_digest = ReplayDigest::new();
    original_initial_digest
        .record(&initial)
        .expect("initial state is serializable");
    assert_ne!(
        original_initial_digest
            .value()
            .expect("digest is initialized"),
        changed_initial_digest
            .value()
            .expect("digest is initialized")
    );
}

#[test]
fn interaction_lifecycle_events_roundtrip_and_change_digest() {
    let initial = ReplayRecord::InitialState {
        schema_version: 1,
        simulation_version: SIMULATION_VERSION.to_owned(),
        world: demo_world(),
        context: SimulationContext::new(SimulationSeed(42)).snapshot(),
        district: None,
        streaming: None,
    };
    let intent = ReplayExternalEvent::InteractionIntent {
        tick: Tick(0),
        interaction_id: InteractionId(1),
        actor: SimId(1),
        target: SimId(2),
        kind: SocialInteractionKind::Greet,
    };
    let reservation = ReplayExternalEvent::InteractionReservation {
        tick: Tick(0),
        interaction_id: InteractionId(1),
        actor: SimId(1),
        target: SimId(2),
    };
    let outcome = ReplayExternalEvent::InteractionOutcome {
        tick: Tick(2),
        interaction_id: InteractionId(1),
        actor: SimId(1),
        target: SimId(2),
        outcome: ReplayInteractionOutcome::Completed,
    };
    let cleanup = ReplayExternalEvent::InteractionCleanup {
        tick: Tick(2),
        interaction_id: InteractionId(1),
        actor: SimId(1),
        target: SimId(2),
        reason: ReplayInteractionCleanup::Completed,
    };
    for event in [
        intent.clone(),
        reservation.clone(),
        outcome.clone(),
        cleanup.clone(),
    ] {
        let encoded = serde_json::to_vec(&event).expect("interaction event should serialize");
        let decoded: ReplayExternalEvent =
            serde_json::from_slice(&encoded).expect("interaction event should deserialize");
        assert_eq!(decoded, event);
    }

    let mut completed = ReplayDigest::new();
    completed.record(&initial).unwrap();
    for event in [intent, reservation, outcome, cleanup] {
        completed.record(&ReplayRecord::External(event)).unwrap();
    }

    let changed_outcome = ReplayExternalEvent::InteractionOutcome {
        tick: Tick(2),
        interaction_id: InteractionId(1),
        actor: SimId(1),
        target: SimId(2),
        outcome: ReplayInteractionOutcome::Interrupted,
    };
    let mut interrupted = ReplayDigest::new();
    interrupted.record(&initial).unwrap();
    interrupted
        .record(&ReplayRecord::External(
            ReplayExternalEvent::InteractionIntent {
                tick: Tick(0),
                interaction_id: InteractionId(1),
                actor: SimId(1),
                target: SimId(2),
                kind: SocialInteractionKind::Greet,
            },
        ))
        .unwrap();
    interrupted
        .record(&ReplayRecord::External(
            ReplayExternalEvent::InteractionReservation {
                tick: Tick(0),
                interaction_id: InteractionId(1),
                actor: SimId(1),
                target: SimId(2),
            },
        ))
        .unwrap();
    interrupted
        .record(&ReplayRecord::External(changed_outcome))
        .unwrap();
    interrupted
        .record(&ReplayRecord::External(
            ReplayExternalEvent::InteractionCleanup {
                tick: Tick(2),
                interaction_id: InteractionId(1),
                actor: SimId(1),
                target: SimId(2),
                reason: ReplayInteractionCleanup::Interrupted,
            },
        ))
        .unwrap();

    assert_ne!(completed.value().unwrap(), interrupted.value().unwrap());
}

#[test]
fn replay_digest_binds_fixture_schema_version() {
    let world = demo_world();
    let context = SimulationContext::new(SimulationSeed(42));
    let initial_v1 = ReplayRecord::InitialState {
        schema_version: 1,
        simulation_version: SIMULATION_VERSION.to_owned(),
        world: world.clone(),
        context: context.snapshot(),
        district: None,
        streaming: None,
    };
    let initial_v2 = ReplayRecord::InitialState {
        schema_version: 2,
        simulation_version: SIMULATION_VERSION.to_owned(),
        world,
        context: context.snapshot(),
        district: None,
        streaming: None,
    };
    let mut digest_v1 = ReplayDigest::new();
    digest_v1.record(&initial_v1).unwrap();
    let mut digest_v2 = ReplayDigest::new();
    digest_v2.record(&initial_v2).unwrap();

    assert_ne!(digest_v1.value().unwrap(), digest_v2.value().unwrap());
}

#[test]
fn replay_digest_is_independent_from_bounded_trace_eviction() {
    let initial = ReplayRecord::InitialState {
        schema_version: 1,
        simulation_version: SIMULATION_VERSION.to_owned(),
        world: demo_world(),
        context: SimulationContext::new(SimulationSeed(42)).snapshot(),
        district: None,
        streaming: None,
    };
    let record = ReplayRecord::External(ReplayExternalEvent::TerminalOutcome {
        tick: Tick(10),
        sim_id: SimId(1),
        outcome: ReplayTerminalOutcome::Success,
    });
    let mut first = ReplayDigest::new();
    first
        .record(&initial)
        .expect("initial state is serializable");
    first.record(&record).expect("record is serializable");
    let mut second = ReplayDigest::new();
    second
        .record(&initial)
        .expect("initial state is serializable");
    second.record(&record).expect("record is serializable");

    let mut trace = SimulationTrace::new(1);
    trace.push(TraceEvent {
        tick: Tick(1),
        name: "old",
        value: 1,
    });
    trace.push(TraceEvent {
        tick: Tick(2),
        name: "new",
        value: 2,
    });

    assert_eq!(
        first.value().expect("digest is initialized"),
        second.value().expect("digest is initialized")
    );
    assert_eq!(trace.events().count(), 1);
    assert_eq!(trace.events().next().map(|event| event.name), Some("new"));
}

#[test]
fn replay_digest_requires_one_initial_state_before_external_records() {
    let initial = ReplayRecord::InitialState {
        schema_version: 1,
        simulation_version: SIMULATION_VERSION.to_owned(),
        world: demo_world(),
        context: SimulationContext::new(SimulationSeed(42)).snapshot(),
        district: None,
        streaming: None,
    };
    let event = ReplayRecord::External(ReplayExternalEvent::TerminalOutcome {
        tick: Tick(10),
        sim_id: SimId(1),
        outcome: ReplayTerminalOutcome::Success,
    });
    let mut digest = ReplayDigest::new();
    assert_eq!(digest.value(), Err(ReplayDigestError::NotInitialized));
    assert_eq!(
        digest.record(&event),
        Err(ReplayDigestError::InitialStateRequired)
    );
    digest.record(&initial).expect("initial state is required");
    assert_eq!(
        digest.record(&initial),
        Err(ReplayDigestError::InitialStateAlreadyRecorded)
    );
    digest.record(&event).expect("external event follows state");
    assert!(digest.is_initialized());
}
