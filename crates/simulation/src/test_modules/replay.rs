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
    changed_world.sims[0].needs.hunger.value = 0.5;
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

#[test]
fn trace_event_serialize_contract_is_executable() {
    fn assert_serialize<T: serde::Serialize>() {}
    assert_serialize::<TraceEvent>();

    let event = TraceEvent {
        tick: Tick(3),
        name: "action_started",
        value: 7,
    };
    let encoded = serde_json::to_string(&event).expect("trace event serializes");
    assert!(encoded.contains("\"action_started\""), "{encoded}");
    assert!(encoded.contains("\"value\":7"), "{encoded}");
}

#[test]
fn simulation_trace_zero_capacity_clamps_to_minimum_without_panic() {
    let mut trace = SimulationTrace::new(0);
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
    assert_eq!(trace.events().count(), SimulationTrace::MIN_CAPACITY);
    assert_eq!(trace.events().next().map(|event| event.name), Some("new"));

    trace.push_content_effect(ContentTraceEvent {
        tick: Tick(1),
        sim_id: SimId(1),
        action_id: 1,
        marker: "old".to_owned(),
    });
    trace.push_content_effect(ContentTraceEvent {
        tick: Tick(2),
        sim_id: SimId(1),
        action_id: 2,
        marker: "new".to_owned(),
    });
    assert_eq!(
        trace.content_events().count(),
        SimulationTrace::MIN_CAPACITY
    );
    assert_eq!(
        trace
            .content_events()
            .next()
            .map(|event| event.marker.as_str()),
        Some("new")
    );

    // A clamped zero behaves exactly like an explicit minimum capacity.
    let mut minimum = SimulationTrace::new(SimulationTrace::MIN_CAPACITY);
    minimum.push(TraceEvent {
        tick: Tick(2),
        name: "new",
        value: 2,
    });
    minimum.push_content_effect(ContentTraceEvent {
        tick: Tick(2),
        sim_id: SimId(1),
        action_id: 2,
        marker: "new".to_owned(),
    });
    assert_eq!(trace.replay_hash(), minimum.replay_hash());
}

fn trace_with_content(marker: &str, sim_id: u64, action_id: u64, tick: u64) -> SimulationTrace {
    let mut trace = SimulationTrace::default();
    trace.push(TraceEvent {
        tick: Tick(1),
        name: "domain",
        value: 1,
    });
    trace.push_content_effect(ContentTraceEvent {
        tick: Tick(tick),
        sim_id: SimId(sim_id),
        action_id,
        marker: marker.to_owned(),
    });
    trace
}

#[test]
fn replay_hash_covers_content_events() {
    let mut domain_only = SimulationTrace::default();
    domain_only.push(TraceEvent {
        tick: Tick(1),
        name: "domain",
        value: 1,
    });
    let domain_hash = domain_only.replay_hash();

    // Historical compatibility: no content events -> unchanged value,
    // recomputed here with the pre-M-S-10 domain-only fold.
    let expected_domain_hash = "domain".bytes().fold(
        (14695981039346656037u64 ^ 1).wrapping_mul(1099511628211),
        |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(1099511628211),
    );
    let expected_domain_hash = (expected_domain_hash ^ 1).wrapping_mul(1099511628211);
    assert_eq!(domain_hash, expected_domain_hash);

    let base = trace_with_content("effect", 1, 1, 1);
    let base_hash = base.replay_hash();
    assert_ne!(base_hash, domain_hash);
    // Determinism positive control.
    assert_eq!(
        base_hash,
        trace_with_content("effect", 1, 1, 1).replay_hash()
    );

    // Every content field is sensitive: marker, sim, action and tick.
    assert_ne!(
        base_hash,
        trace_with_content("other", 1, 1, 1).replay_hash()
    );
    assert_ne!(
        base_hash,
        trace_with_content("effect", 2, 1, 1).replay_hash()
    );
    assert_ne!(
        base_hash,
        trace_with_content("effect", 1, 2, 1).replay_hash()
    );
    assert_ne!(
        base_hash,
        trace_with_content("effect", 1, 1, 2).replay_hash()
    );

    // Order matters.
    let mut forward = base.clone();
    forward.push_content_effect(ContentTraceEvent {
        tick: Tick(2),
        sim_id: SimId(1),
        action_id: 2,
        marker: "second".to_owned(),
    });
    let mut reversed = SimulationTrace::default();
    reversed.push(TraceEvent {
        tick: Tick(1),
        name: "domain",
        value: 1,
    });
    reversed.push_content_effect(ContentTraceEvent {
        tick: Tick(2),
        sim_id: SimId(1),
        action_id: 2,
        marker: "second".to_owned(),
    });
    reversed.push_content_effect(ContentTraceEvent {
        tick: Tick(1),
        sim_id: SimId(1),
        action_id: 1,
        marker: "effect".to_owned(),
    });
    assert_ne!(forward.replay_hash(), reversed.replay_hash());

    // Content-only trace differs from an empty trace.
    let mut content_only = SimulationTrace::default();
    content_only.push_content_effect(ContentTraceEvent {
        tick: Tick(1),
        sim_id: SimId(1),
        action_id: 1,
        marker: "effect".to_owned(),
    });
    assert_ne!(
        content_only.replay_hash(),
        SimulationTrace::default().replay_hash()
    );
}
