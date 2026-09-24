use super::*;
use replatform_simulation::{
    Household, HouseholdId, PopulationEvent, PopulationEventId, PopulationEventKind,
    RelationshipKey, RelationshipState, Sim, SimId,
};

fn with_join_state() -> (WorldState, SimulationContext) {
    let (mut world, mut context) = fixture();
    world.households.push(Household { id: HouseholdId(2) });
    let template = world.sims[0].clone();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(2),
        ..template
    });
    context.relationships.insert(
        RelationshipKey::new(SimId(1), SimId(2)).unwrap(),
        RelationshipState {
            affinity: replatform_simulation::SOCIAL_POSITIVE_THRESHOLD,
            interaction_count: 1,
            last_interaction: Some(Tick(0)),
            ..RelationshipState::default()
        },
    );
    context.population.pending.insert(
        PopulationEventId(1),
        PopulationEvent {
            id: PopulationEventId(1),
            due_tick: Tick(0),
            kind: PopulationEventKind::HouseholdJoin {
                source_household: HouseholdId(2),
                destination_household: HouseholdId(1),
                member_id: SimId(2),
                relationship_pair: RelationshipKey::new(SimId(1), SimId(2)).unwrap(),
                relationship_tick: Tick(0),
            },
        },
    );
    context.population.next_event_id = 2;
    (world, context)
}

#[test]
fn save_roundtrip_preserves_pending_household_join_event() {
    let (world, context) = with_join_state();
    let payload = snapshot(&world, &context, None, None);
    let restored = restore(decode(&encode(payload).unwrap()).unwrap()).unwrap();

    assert_eq!(
        restored.context.population.pending,
        context.population.pending
    );
    assert_eq!(restored.context.relationships, context.relationships);
}

#[test]
fn compacted_roundtrip_preserves_pending_household_join_event() {
    let (world, context) = with_join_state();
    let payload = snapshot(&world, &context, None, None);
    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let restored = materialize_compacted(&compacted).unwrap();

    assert_eq!(
        restored.context.population.pending,
        context.population.pending
    );
    assert_eq!(restored.context.relationships, context.relationships);
}

#[test]
fn save_rejects_malformed_household_join_qualification() {
    let (world, mut context) = with_join_state();
    let event = context
        .population
        .pending
        .get_mut(&PopulationEventId(1))
        .unwrap();
    if let PopulationEventKind::HouseholdJoin {
        relationship_tick, ..
    } = &mut event.kind
    {
        *relationship_tick = Tick(1);
    }

    assert!(encode(snapshot(&world, &context, None, None)).is_err());
}
