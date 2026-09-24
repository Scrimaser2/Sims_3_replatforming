use super::*;
use std::collections::BTreeMap;

fn fixture() -> (WorldState, SimulationContext) {
    let mut world = demo_world();
    world.households.push(Household { id: HouseholdId(2) });
    let template = world.sims[0].clone();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(2),
        ..template
    });
    let mut context = SimulationContext::new(SimulationSeed(59));
    context.household_homes.insert(HouseholdId(1), LotId(1));
    context.household_homes.insert(HouseholdId(2), LotId(2));
    context.relationships.insert(
        RelationshipKey::new(SimId(1), SimId(2)).unwrap(),
        RelationshipState {
            affinity: SOCIAL_POSITIVE_THRESHOLD,
            interaction_count: 1,
            last_interaction: Some(Tick(0)),
            ..RelationshipState::default()
        },
    );
    (world, context)
}

fn join_event(id: u64) -> PopulationEvent {
    PopulationEvent {
        id: PopulationEventId(id),
        due_tick: Tick(0),
        kind: PopulationEventKind::HouseholdJoin {
            source_household: HouseholdId(2),
            destination_household: HouseholdId(1),
            member_id: SimId(2),
            relationship_pair: RelationshipKey::new(SimId(1), SimId(2)).unwrap(),
            relationship_tick: Tick(0),
        },
    }
}

fn assert_join_failure(event: PopulationEvent, expected: PopulationFailureCode) {
    let (mut world, mut context) = fixture();
    enqueue_event(&mut context.population, event).unwrap();
    let world_before = world.clone();
    let homes_before = context.household_homes.clone();
    let economy_before = context.economy.clone();
    let mut trace = SimulationTrace::default();

    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();

    assert_eq!(report.failed, 1);
    assert_eq!(world, world_before);
    assert_eq!(context.household_homes, homes_before);
    assert_eq!(context.economy, economy_before);
    assert_eq!(
        context.population.failed[&PopulationEventId(1)].code,
        expected
    );
}

#[test]
fn household_join_moves_one_member_and_preserves_structural_and_economic_state() {
    let (mut world, mut context) = fixture();
    let homes_before = context.household_homes.clone();
    let economy_before = context.economy.clone();
    let event = join_event(1);
    enqueue_event(&mut context.population, event).unwrap();

    let mut trace = SimulationTrace::default();
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();

    assert_eq!(report.applied, 1);
    assert_eq!(
        household_members(&world, HouseholdId(1)),
        vec![SimId(1), SimId(2)]
    );
    assert!(household_members(&world, HouseholdId(2)).is_empty());
    assert_eq!(context.household_homes, homes_before);
    assert_eq!(context.economy, economy_before);
    assert!(context.population.failed.is_empty());
}

#[test]
fn household_join_rejects_stale_relationship_without_canonical_mutation() {
    let (mut world, mut context) = fixture();
    let event = join_event(1);
    enqueue_event(&mut context.population, event).unwrap();
    let key = RelationshipKey::new(SimId(1), SimId(2)).unwrap();
    context.relationships.get_mut(&key).unwrap().affinity = -100;
    let world_before = world.clone();
    let homes_before = context.household_homes.clone();
    let economy_before = context.economy.clone();

    let mut trace = SimulationTrace::default();
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();

    assert_eq!(report.failed, 1);
    assert_eq!(world, world_before);
    assert_eq!(context.household_homes, homes_before);
    assert_eq!(context.economy, economy_before);
    assert_eq!(
        context.population.failed[&PopulationEventId(1)].code,
        PopulationFailureCode::Ineligible
    );
}

#[test]
fn household_join_rejects_conflicting_reuse_and_accepts_identical_queue_replay() {
    let (_, mut context) = fixture();
    let event = join_event(1);
    assert_eq!(
        enqueue_event(&mut context.population, event.clone()),
        Ok(PopulationEnqueueResult::Queued)
    );
    assert_eq!(
        enqueue_event(&mut context.population, event),
        Ok(PopulationEnqueueResult::AlreadyQueued)
    );
    let mut conflicting = join_event(1);
    if let PopulationEventKind::HouseholdJoin {
        destination_household,
        ..
    } = &mut conflicting.kind
    {
        *destination_household = HouseholdId(2);
    }
    assert_eq!(
        enqueue_event(&mut context.population, conflicting),
        Err(PopulationEnqueueError::ConflictingEvent(PopulationEventId(
            1
        )))
    );
}

#[test]
fn household_join_keeps_legacy_household_home_map_shape() {
    let (world, context) = fixture();
    assert_eq!(
        context.household_homes,
        BTreeMap::from([(HouseholdId(1), LotId(1)), (HouseholdId(2), LotId(2))])
    );
    assert_eq!(world.households.len(), 2);
}

#[test]
fn household_join_preserves_typed_structural_failures_without_mutation() {
    let mut unknown_source = join_event(1);
    if let PopulationEventKind::HouseholdJoin {
        source_household, ..
    } = &mut unknown_source.kind
    {
        *source_household = HouseholdId(99);
    }
    assert_join_failure(unknown_source, PopulationFailureCode::UnknownHousehold);

    let mut unknown_destination = join_event(1);
    if let PopulationEventKind::HouseholdJoin {
        destination_household,
        ..
    } = &mut unknown_destination.kind
    {
        *destination_household = HouseholdId(99);
    }
    assert_join_failure(unknown_destination, PopulationFailureCode::UnknownHousehold);

    let mut unknown_member = join_event(1);
    if let PopulationEventKind::HouseholdJoin {
        member_id,
        relationship_pair,
        ..
    } = &mut unknown_member.kind
    {
        *member_id = SimId(99);
        *relationship_pair = RelationshipKey::new(SimId(1), SimId(99)).unwrap();
    }
    assert_join_failure(unknown_member, PopulationFailureCode::UnknownSim);

    let mut misbound_member = join_event(1);
    if let PopulationEventKind::HouseholdJoin {
        source_household,
        destination_household,
        ..
    } = &mut misbound_member.kind
    {
        *source_household = HouseholdId(1);
        *destination_household = HouseholdId(2);
    }
    assert_join_failure(misbound_member, PopulationFailureCode::InvalidMembership);
}
