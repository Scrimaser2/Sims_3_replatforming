use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn relationship_key_is_canonical_and_rejects_self_interaction() {
    assert_eq!(
        RelationshipKey::new(SimId(1), SimId(2)),
        RelationshipKey::new(SimId(2), SimId(1))
    );
    assert_eq!(RelationshipKey::new(SimId(1), SimId(1)), None);
}

#[test]
fn relationship_disposition_is_symmetric_and_thresholded() {
    let key = RelationshipKey::new(SimId(1), SimId(2)).unwrap();
    let mut context = SimulationContext::new(SimulationSeed(42));
    assert_eq!(
        relationship_disposition(&context, SimId(1), SimId(2)),
        RelationshipDisposition::Unknown
    );

    context
        .relationships
        .insert(key, RelationshipState::default());
    assert_eq!(
        relationship_disposition(&context, SimId(2), SimId(1)),
        RelationshipDisposition::Neutral
    );

    context.relationships.insert(
        key,
        RelationshipState {
            affinity: SOCIAL_POSITIVE_THRESHOLD,
            ..RelationshipState::default()
        },
    );
    assert_eq!(
        relationship_disposition(&context, SimId(1), SimId(2)),
        RelationshipDisposition::Positive
    );

    context.relationships.insert(
        key,
        RelationshipState {
            tension: SOCIAL_STRAINED_TENSION_THRESHOLD,
            ..RelationshipState::default()
        },
    );
    assert_eq!(
        relationship_disposition(&context, SimId(1), SimId(2)),
        RelationshipDisposition::Strained
    );

    context.relationships.insert(
        key,
        RelationshipState {
            tension: SOCIAL_HOSTILE_TENSION_THRESHOLD,
            ..RelationshipState::default()
        },
    );
    assert_eq!(
        relationship_disposition(&context, SimId(1), SimId(2)),
        RelationshipDisposition::Hostile
    );
}

#[test]
fn prune_social_state_removes_only_inactive_relationship_and_emotion_references() {
    let mut context = SimulationContext::new(SimulationSeed(42));
    let retained_key = RelationshipKey::new(SimId(1), SimId(2)).unwrap();
    let removed_key = RelationshipKey::new(SimId(2), SimId(3)).unwrap();
    context
        .relationships
        .insert(retained_key, RelationshipState::default());
    context
        .relationships
        .insert(removed_key, RelationshipState::default());
    add_emotion(&mut context, SimId(1), EmotionKind::Joy, 10, Tick(0));
    add_emotion(&mut context, SimId(3), EmotionKind::Anger, 10, Tick(0));
    context.applied_interactions.insert(InteractionId(77));

    let report = prune_social_state(&mut context, &BTreeSet::from([SimId(1), SimId(2)]));
    assert_eq!(report.relationships_removed, 1);
    assert_eq!(report.emotions_removed, 1);
    assert!(context.relationships.contains_key(&retained_key));
    assert!(!context.relationships.contains_key(&removed_key));
    assert!(context.emotions.contains_key(&SimId(1)));
    assert!(!context.emotions.contains_key(&SimId(3)));
    assert!(context.applied_interactions.contains(&InteractionId(77)));
}

#[test]
fn traits_change_social_outcome_and_conflict_has_observable_effects() {
    let world = social_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    context
        .traits
        .insert(SimId(1), Traits::new(80, 10, 80, 50, 0));
    context
        .traits
        .insert(SimId(2), Traits::new(10, 20, 10, 50, 80));
    let mut trace = SimulationTrace::default();

    let help = apply_social_interaction(
        &world,
        &mut context,
        &mut trace,
        social_request(1, SimId(1), SimId(2), SocialInteractionKind::Help),
    )
    .unwrap();
    assert!(!help.conflict);
    assert!(help.relationship.trust > 0);

    let conflict = apply_social_interaction(
        &world,
        &mut context,
        &mut trace,
        social_request(2, SimId(2), SimId(1), SocialInteractionKind::Insult),
    )
    .unwrap();
    assert!(conflict.conflict);
    assert!(conflict.relationship.tension > 0);
    assert!(context.emotions[&SimId(2)]
        .iter()
        .any(|emotion| emotion.kind == EmotionKind::Anger));
    assert!(trace.events().any(|event| event.name == "social_conflict"));
}

#[test]
fn invalid_social_request_has_no_state_mutation_and_replay_is_equal() {
    let world = social_world();
    let mut invalid_context = SimulationContext::new(SimulationSeed(42));
    let mut invalid_trace = SimulationTrace::default();
    assert_eq!(
        apply_social_interaction(
            &world,
            &mut invalid_context,
            &mut invalid_trace,
            social_request(1, SimId(1), SimId(1), SocialInteractionKind::Greet),
        ),
        Err(SocialInteractionFailure::SelfInteraction)
    );
    assert!(invalid_context.relationships.is_empty());
    assert!(invalid_trace.events().next().is_none());

    let run = || {
        let mut context = SimulationContext::new(SimulationSeed(42));
        context
            .traits
            .insert(SimId(1), Traits::new(70, 20, 60, 50, 10));
        context
            .traits
            .insert(SimId(2), Traits::new(20, 70, 30, 40, 80));
        let mut trace = SimulationTrace::default();
        for (id, kind) in [
            (1, SocialInteractionKind::Greet),
            (2, SocialInteractionKind::Insult),
        ] {
            apply_social_interaction(
                &world,
                &mut context,
                &mut trace,
                social_request(id, SimId(1), SimId(2), kind),
            )
            .unwrap();
        }
        (context.relationships, context.emotions, trace.replay_hash())
    };
    assert_eq!(run(), run());
}

#[test]
fn social_interaction_dedup_is_bounded_and_expires() {
    let world = social_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();
    for id in 0..(SOCIAL_INTERACTION_WINDOW_CAPACITY as u64 + 32) {
        apply_social_interaction(
            &world,
            &mut context,
            &mut trace,
            social_request(id, SimId(1), SimId(2), SocialInteractionKind::Greet),
        )
        .unwrap();
    }
    assert!(context.applied_interactions.len() <= SOCIAL_INTERACTION_WINDOW_CAPACITY);
    expire_social_state(&mut context, Tick(SOCIAL_INTERACTION_WINDOW_TICKS + 1));
    assert!(context.applied_interactions.is_empty());
}

#[test]
fn social_interaction_rejects_participants_outside_context_lot() {
    let world = social_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    set_sim_lot(&mut context, SimId(1), LotId(1));
    set_sim_lot(&mut context, SimId(2), LotId(2));
    let mut trace = SimulationTrace::default();
    let result = apply_social_interaction(
        &world,
        &mut context,
        &mut trace,
        SocialInteractionRequest {
            context: SocialContext {
                tick: Tick(0),
                lot_id: Some(LotId(1)),
            },
            ..social_request(1, SimId(1), SimId(2), SocialInteractionKind::Greet)
        },
    );
    assert_eq!(
        result,
        Err(SocialInteractionFailure::UnavailableParticipant)
    );
    assert!(context.relationships.is_empty());
    assert!(context.emotions.is_empty());
    assert!(trace.events().next().is_none());
}

#[test]
fn expired_emotions_are_removed_by_social_state_maintenance() {
    let mut context = SimulationContext::new(SimulationSeed(42));
    add_emotion(&mut context, SimId(1), EmotionKind::Joy, 20, Tick(0));
    assert!(context.emotions.contains_key(&SimId(1)));
    expire_social_state(&mut context, Tick(20));
    assert!(!context.emotions.contains_key(&SimId(1)));
}

#[test]
fn relationship_decay_is_tick_bounded_and_idempotent_at_one_tick() {
    let key = RelationshipKey::new(SimId(1), SimId(2)).unwrap();
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.relationships.insert(
        key,
        RelationshipState {
            affinity: 10,
            trust: -5,
            respect: 0,
            tension: 3,
            interaction_count: 1,
            last_interaction: Some(Tick(0)),
        },
    );

    let first = decay_social_state(&mut context, Tick(20), 10, 2);
    assert_eq!(first.relationships_changed, 1);
    assert_eq!(context.relationships[&key].affinity, 6);
    assert_eq!(context.relationships[&key].trust, -1);
    assert_eq!(context.relationships[&key].tension, 0);
    assert_eq!(context.relationships[&key].last_interaction, Some(Tick(0)));
    assert_eq!(context.social_decay_last[&key], Tick(20));

    let second = decay_social_state(&mut context, Tick(20), 10, 2);
    assert_eq!(second, SocialDecayReport::default());
    assert_eq!(context.relationships[&key].affinity, 6);
}

#[test]
fn relationship_decay_preserves_cooldown_history_for_immediate_interaction() {
    let mut world = social_world();
    world.time = GameTime::new(Tick(20));
    let key = RelationshipKey::new(SimId(1), SimId(2)).unwrap();
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.relationships.insert(
        key,
        RelationshipState {
            affinity: 10,
            interaction_count: 1,
            last_interaction: Some(Tick(0)),
            ..RelationshipState::default()
        },
    );
    decay_social_state(&mut context, Tick(20), 10, 1);

    let mut trace = SimulationTrace::default();
    let mut request = social_request(1, SimId(1), SimId(2), SocialInteractionKind::Greet);
    request.context.tick = Tick(20);
    apply_social_interaction(&world, &mut context, &mut trace, request).unwrap();

    assert_eq!(context.relationships[&key].last_interaction, Some(Tick(20)));
    assert!(!context.social_decay_last.contains_key(&key));
}

#[test]
fn applied_social_history_requires_canonical_unique_fifo_entries() {
    let active_ids = BTreeSet::from([SimId(1), SimId(2)]);
    let relationships = BTreeMap::new();
    let cases = [
        (
            BTreeSet::from([InteractionId(1)]),
            VecDeque::from([(Tick(1), InteractionId(1)), (Tick(2), InteractionId(1))]),
        ),
        (
            BTreeSet::from([InteractionId(1), InteractionId(2)]),
            VecDeque::from([(Tick(1), InteractionId(1))]),
        ),
        (
            BTreeSet::from([InteractionId(1), InteractionId(2)]),
            VecDeque::from([(Tick(2), InteractionId(1)), (Tick(1), InteractionId(2))]),
        ),
    ];

    for (applied, order) in cases {
        assert!(validate_social_components(
            Tick(10),
            &active_ids,
            &relationships,
            &BTreeMap::new(),
            &applied,
            &order,
        )
        .is_err());
    }
}

#[test]
fn traits_are_normalized_to_the_signed_intensity_range() {
    let traits = Traits::new(127, -128, 101, -101, 50);
    assert_eq!(traits, Traits::new(100, -100, 100, -100, 50));
}

#[test]
fn relationship_store_evicts_old_pairs_at_capacity() {
    let world = social_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    for index in 0..SOCIAL_RELATIONSHIP_CAPACITY {
        context.relationships.insert(
            RelationshipKey(SimId(index as u64 + 10), SimId(index as u64 + 10_000)),
            RelationshipState::default(),
        );
    }
    let mut trace = SimulationTrace::default();
    apply_social_interaction(
        &world,
        &mut context,
        &mut trace,
        social_request(1, SimId(1), SimId(2), SocialInteractionKind::Greet),
    )
    .unwrap();
    assert_eq!(context.relationships.len(), SOCIAL_RELATIONSHIP_CAPACITY);
    assert!(!context
        .relationships
        .contains_key(&RelationshipKey(SimId(10), SimId(10_000))));
    assert!(context
        .relationships
        .contains_key(&RelationshipKey(SimId(1), SimId(2))));
}

#[test]
fn social_outcome_uses_existing_state_and_location_context() {
    let world = social_world();
    let mut first = SimulationContext::new(SimulationSeed(42));
    let mut second = SimulationContext::new(SimulationSeed(42));
    set_sim_lot(&mut first, SimId(1), LotId(1));
    set_sim_lot(&mut first, SimId(2), LotId(1));
    set_sim_lot(&mut second, SimId(1), LotId(2));
    set_sim_lot(&mut second, SimId(2), LotId(2));
    let key = RelationshipKey::new(SimId(1), SimId(2)).unwrap();
    first.relationships.insert(
        key,
        RelationshipState {
            affinity: 80,
            ..RelationshipState::default()
        },
    );
    let mut first_trace = SimulationTrace::default();
    let mut second_trace = SimulationTrace::default();
    let first_outcome = apply_social_interaction(
        &world,
        &mut first,
        &mut first_trace,
        SocialInteractionRequest {
            context: SocialContext {
                tick: Tick(0),
                lot_id: Some(LotId(1)),
            },
            ..social_request(1, SimId(1), SimId(2), SocialInteractionKind::Greet)
        },
    )
    .unwrap();
    let second_outcome = apply_social_interaction(
        &world,
        &mut second,
        &mut second_trace,
        SocialInteractionRequest {
            context: SocialContext {
                tick: Tick(0),
                lot_id: Some(LotId(2)),
            },
            ..social_request(1, SimId(1), SimId(2), SocialInteractionKind::Greet)
        },
    )
    .unwrap();
    assert_ne!(
        first_outcome.relationship.affinity,
        second_outcome.relationship.affinity
    );
}

#[test]
fn duplicate_social_interaction_does_not_expire_or_mutate_state() {
    let mut world = social_world();
    let duplicate_tick = Tick(SOCIAL_INTERACTION_WINDOW_TICKS + 1);
    world.time = GameTime::new(duplicate_tick);
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.emotions.insert(
        SimId(1),
        vec![EmotionState {
            kind: EmotionKind::Joy,
            intensity: 10,
            updated_at: Tick(0),
            expires_at: Some(Tick(20)),
        }],
    );
    context.applied_interactions.insert(InteractionId(1));
    context
        .applied_interaction_order
        .push_back((Tick(0), InteractionId(1)));
    let before = context.snapshot();
    let mut trace = SimulationTrace::default();
    let mut duplicate = social_request(1, SimId(1), SimId(2), SocialInteractionKind::Greet);
    duplicate.context.tick = duplicate_tick;

    assert_eq!(
        apply_social_interaction(&world, &mut context, &mut trace, duplicate),
        Err(SocialInteractionFailure::DuplicateInteraction)
    );
    assert_eq!(context.snapshot(), before);
    assert!(trace.events().next().is_none());

    // Positive control: a fresh interaction at the same tick still expires
    // the stale emotion window and applied-interaction history.
    let mut fresh = social_request(2, SimId(1), SimId(2), SocialInteractionKind::Greet);
    fresh.context.tick = duplicate_tick;
    apply_social_interaction(&world, &mut context, &mut trace, fresh).unwrap();
    assert_ne!(context.snapshot(), before);
    assert!(!context.applied_interactions.contains(&InteractionId(1)));
    assert!(context.applied_interactions.contains(&InteractionId(2)));
}

#[test]
fn social_eviction_with_decay_records_keeps_state_valid_and_restorable() {
    let mut world = social_world();
    for index in 0..SOCIAL_RELATIONSHIP_CAPACITY as u64 {
        for sim_id in [SimId(index + 10), SimId(index + 10_000)] {
            world.sims.push(Sim {
                id: sim_id,
                household: HouseholdId(1),
                needs: Needs::default(),
                actions: ActionQueue::new(),
                next_action_id: 1,
            });
        }
    }
    let mut context = SimulationContext::new(SimulationSeed(42));
    for index in 0..SOCIAL_RELATIONSHIP_CAPACITY as u64 {
        let key = RelationshipKey::new(SimId(index + 10), SimId(index + 10_000)).unwrap();
        context
            .relationships
            .insert(key, RelationshipState::default());
        context.social_decay_last.insert(key, Tick(0));
    }
    let orphan_key = RelationshipKey::new(SimId(20_000), SimId(20_001)).unwrap();
    context.social_decay_last.insert(orphan_key, Tick(0));
    // Negative control: the pre-eviction fixture (orphan decay entry over
    // capacity) is rejected by the validator.
    assert!(validate_social_state(&world, &context).is_err());

    let mut trace = SimulationTrace::default();
    apply_social_interaction(
        &world,
        &mut context,
        &mut trace,
        social_request(1, SimId(1), SimId(2), SocialInteractionKind::Greet),
    )
    .unwrap();

    let evicted_key = RelationshipKey::new(SimId(10), SimId(10_000)).unwrap();
    let new_key = RelationshipKey::new(SimId(1), SimId(2)).unwrap();
    assert_eq!(context.relationships.len(), SOCIAL_RELATIONSHIP_CAPACITY);
    assert!(context.social_decay_last.len() <= SOCIAL_RELATIONSHIP_CAPACITY);
    assert!(!context.relationships.contains_key(&evicted_key));
    assert!(!context.social_decay_last.contains_key(&evicted_key));
    assert!(!context.social_decay_last.contains_key(&orphan_key));
    assert!(context.relationships.contains_key(&new_key));
    assert!(!context.social_decay_last.contains_key(&new_key));
    assert!(validate_social_state(&world, &context).is_ok());

    let snapshot = context.snapshot();
    let restored = SimulationContext::from_snapshot(snapshot.clone());
    assert_eq!(restored.snapshot(), snapshot);
    assert_eq!(restored.relationships.len(), SOCIAL_RELATIONSHIP_CAPACITY);
    assert!(restored.social_decay_last.len() <= SOCIAL_RELATIONSHIP_CAPACITY);
    assert!(!restored.social_decay_last.contains_key(&evicted_key));
    assert!(!restored.social_decay_last.contains_key(&orphan_key));
    assert!(validate_social_state(&world, &restored).is_ok());
}

#[test]
fn social_validation_rejects_invalid_emotions_and_accepts_live_ones() {
    fn emotion(
        kind: EmotionKind,
        intensity: i16,
        updated_at: u64,
        expires_at: Option<u64>,
    ) -> EmotionState {
        EmotionState {
            kind,
            intensity,
            updated_at: Tick(updated_at),
            expires_at: expires_at.map(Tick),
        }
    }

    let world = social_world();
    let valid = |emotions: Vec<EmotionState>| {
        let mut context = SimulationContext::new(SimulationSeed(42));
        context.emotions.insert(SimId(1), emotions);
        validate_social_state(&world, &context)
    };

    // Positive controls: clamp boundaries, a persistent (no-expiry) emotion,
    // exactly capacity-many distinct kinds, and add_emotion output all pass.
    assert_eq!(
        valid(vec![emotion(EmotionKind::Joy, 100, 0, Some(20))]),
        Ok(())
    );
    assert_eq!(
        valid(vec![emotion(EmotionKind::Anger, -100, 0, None)]),
        Ok(())
    );
    assert_eq!(
        valid(vec![
            emotion(EmotionKind::Joy, 10, 0, Some(20)),
            emotion(EmotionKind::Anger, 10, 0, Some(20)),
            emotion(EmotionKind::Sadness, 10, 0, Some(20)),
            emotion(EmotionKind::Fear, 10, 0, Some(20)),
        ]),
        Ok(())
    );
    let mut produced = SimulationContext::new(SimulationSeed(42));
    add_emotion(&mut produced, SimId(1), EmotionKind::Joy, 10, Tick(0));
    assert_eq!(validate_social_state(&world, &produced), Ok(()));

    let invalid_cases: Vec<Vec<EmotionState>> = vec![
        // Intensity outside the clamped range.
        vec![emotion(EmotionKind::Joy, 101, 0, Some(20))],
        vec![emotion(EmotionKind::Joy, -101, 0, Some(20))],
        // Expiry not after the update, and expiry already reached at now.
        vec![emotion(EmotionKind::Joy, 10, 0, Some(0))],
        // Updated in the future.
        vec![emotion(EmotionKind::Joy, 10, 5, Some(25))],
        // Duplicate kind for one Sim.
        vec![
            emotion(EmotionKind::Joy, 10, 0, Some(20)),
            emotion(EmotionKind::Joy, 20, 0, Some(20)),
        ],
        // Five distinct kinds exceed the per-Sim capacity of four.
        vec![
            emotion(EmotionKind::Joy, 10, 0, Some(20)),
            emotion(EmotionKind::Anger, 10, 0, Some(20)),
            emotion(EmotionKind::Sadness, 10, 0, Some(20)),
            emotion(EmotionKind::Fear, 10, 0, Some(20)),
            emotion(EmotionKind::Embarrassment, 10, 0, Some(20)),
        ],
        // Empty stored list.
        vec![],
    ];
    for emotions in invalid_cases {
        assert_eq!(valid(emotions), Err("invalid social emotion state"));
    }

    // Unknown Sim key.
    let mut unknown = SimulationContext::new(SimulationSeed(42));
    unknown
        .emotions
        .insert(SimId(999), vec![emotion(EmotionKind::Joy, 10, 0, Some(20))]);
    assert_eq!(
        validate_social_state(&world, &unknown),
        Err("invalid social emotion state")
    );

    // Expired-but-coherent emotion at a later validation tick is inert and
    // tolerated (maintenance removes it); incoherent expiry stays rejected.
    let mut later_world = social_world();
    later_world.time = GameTime::new(Tick(30));
    let mut expired = SimulationContext::new(SimulationSeed(42));
    expired
        .emotions
        .insert(SimId(1), vec![emotion(EmotionKind::Joy, 10, 0, Some(20))]);
    assert_eq!(validate_social_state(&later_world, &expired), Ok(()));
    // Positive control at the same later tick: still-live emotion passes.
    let mut live = SimulationContext::new(SimulationSeed(42));
    live.emotions
        .insert(SimId(1), vec![emotion(EmotionKind::Joy, 10, 25, Some(45))]);
    assert_eq!(validate_social_state(&later_world, &live), Ok(()));
}

#[test]
fn background_social_is_independent_of_global_rng_order() {
    let (mut world, mut first, mut first_trace) = background_social_fixture();
    let first_report = advance_background_social(&mut world, &mut first, &mut first_trace);
    let key = RelationshipKey::new(SimId(1), SimId(2)).expect("pair");
    let first_state = first.relationships.get(&key).copied();

    let (mut world_second, mut second, mut second_trace) = background_social_fixture();
    // Consume the global stream heavily before the contact: with a shared
    // context RNG this would change the outcome; per-event streams must not.
    for _ in 0..64 {
        second.next_u64();
    }
    let second_report =
        advance_background_social(&mut world_second, &mut second, &mut second_trace);
    let second_state = second.relationships.get(&key).copied();

    assert_eq!(first_report.interactions, 1);
    assert_eq!(second_report.interactions, 1);
    assert_eq!(first_state, second_state);
    assert_eq!(first_trace.replay_hash(), second_trace.replay_hash());
}

#[test]
fn background_social_contact_is_canonical_and_provenanced() {
    let (mut world, mut context, mut trace) = background_social_fixture();
    let report = advance_background_social(&mut world, &mut context, &mut trace);
    assert_eq!(report.interactions, 1);

    let provenance = trace
        .events()
        .find(|event| event.name == "background_social_contact")
        .expect("background social provenance");
    let interaction_id = InteractionId(provenance.value);
    assert!(
        context.applied_interactions.contains(&interaction_id),
        "contact must be recorded through the canonical applied-interaction ledger"
    );
    let key = RelationshipKey::new(SimId(1), SimId(2)).expect("pair");
    let relationship = *context
        .relationships
        .get(&key)
        .expect("canonical relationship transition");
    assert_eq!(relationship.interaction_count, 1);
    assert_eq!(relationship.last_interaction, Some(Tick(0)));

    // Replaying the same event key is idempotent: the canonical duplicate
    // guard rejects it without a second relationship mutation.
    let replay = advance_background_social(&mut world, &mut context, &mut trace);
    assert_eq!(replay.interactions, 0);
    assert_eq!(replay.skipped, 1);
    assert_eq!(
        context.relationships.get(&key).unwrap().interaction_count,
        1
    );
}

#[test]
fn background_social_outcome_depends_on_context_seed() {
    let states: std::collections::BTreeSet<(i16, i16, i16, i16)> = (0..24u64)
        .map(|seed| {
            let (mut world, mut context, mut trace) = background_social_fixture_with_seed(seed);
            advance_background_social(&mut world, &mut context, &mut trace);
            let relationship = context
                .relationships
                .get(&RelationshipKey::new(SimId(1), SimId(2)).expect("pair"))
                .copied()
                .expect("relationship");
            (
                relationship.affinity,
                relationship.trust,
                relationship.respect,
                relationship.tension,
            )
        })
        .collect();
    assert!(
        states.len() > 1,
        "per-event streams must make background outcomes seed-dependent: {states:?}"
    );
}

fn background_social_fixture() -> (WorldState, SimulationContext, SimulationTrace) {
    background_social_fixture_with_seed(42)
}

fn background_social_fixture_with_seed(
    seed: u64,
) -> (WorldState, SimulationContext, SimulationTrace) {
    let mut world = social_world();
    let mut context = SimulationContext::new(SimulationSeed(seed));
    let trace = SimulationTrace::default();
    for sim in &mut world.sims {
        context.sim_lots.insert(sim.id, LotId(1));
        context.activities.insert(
            sim.id,
            ActivityState {
                level: ActivityLevel::Background,
                next_due_tick: None,
            },
        );
    }
    schedule_background_event(&world, &mut context, SimId(1), Tick(0));
    (world, context, trace)
}
