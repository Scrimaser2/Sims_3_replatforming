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
