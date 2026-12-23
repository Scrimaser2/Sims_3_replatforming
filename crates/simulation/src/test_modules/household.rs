use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn daily_phase_uses_stable_day_boundaries() {
    assert_eq!(DailyPhase::at(GameTime::new(Tick(0))), DailyPhase::Night);
    assert_eq!(
        DailyPhase::at(GameTime::new(Tick(6 * 60 * 60 * TICKS_PER_SECOND))),
        DailyPhase::Morning
    );
    assert_eq!(
        DailyPhase::at(GameTime::new(Tick(9 * 60 * 60 * TICKS_PER_SECOND))),
        DailyPhase::Day
    );
    assert_eq!(
        DailyPhase::at(GameTime::new(Tick(18 * 60 * 60 * TICKS_PER_SECOND))),
        DailyPhase::Evening
    );
    assert_eq!(
        DailyPhase::at(GameTime::new(Tick(22 * 60 * 60 * TICKS_PER_SECOND))),
        DailyPhase::Night
    );
}

#[test]
fn household_members_are_derived_in_sim_id_order() {
    let mut world = demo_world();
    world.sims.push(Sim {
        id: SimId(3),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });

    assert_eq!(
        household_members(&world, HouseholdId(1)),
        vec![SimId(1), SimId(2), SimId(3)]
    );
}

#[test]
fn household_validation_rejects_unknown_home_lot_and_household() {
    let world = demo_world();
    let mut homes = BTreeMap::new();
    homes.insert(HouseholdId(1), LotId(99));
    let known_lots = BTreeSet::from([LotId(1)]);

    assert_eq!(
        validate_households(&world, &homes, Some(&known_lots)),
        Err(HouseholdValidationError::UnknownHomeLot {
            household: HouseholdId(1),
            lot: LotId(99),
        })
    );

    homes.clear();
    homes.insert(HouseholdId(99), LotId(1));
    assert_eq!(
        validate_households(&world, &homes, Some(&known_lots)),
        Err(HouseholdValidationError::UnknownHomeHousehold(HouseholdId(
            99
        )))
    );
}

#[test]
fn household_split_moves_selected_members_and_preserves_source_home() {
    let mut world = demo_world();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(9));
    context.population.policy.topology_epoch = Some(4);
    context.household_homes.insert(HouseholdId(1), LotId(1));
    let request = HouseholdSplitRequest {
        source_household: HouseholdId(1),
        member_ids: vec![SimId(2)],
        destination_household: HouseholdId(2),
        destination_home: LotId(2),
        topology_epoch: 4,
    };

    split_household(
        &mut world,
        &mut context,
        &request,
        Some(&BTreeSet::from([LotId(1), LotId(2)])),
    )
    .unwrap();

    assert_eq!(household_members(&world, HouseholdId(1)), vec![SimId(1)]);
    assert_eq!(household_members(&world, HouseholdId(2)), vec![SimId(2)]);
    assert_eq!(household_home(&context, HouseholdId(1)), Some(LotId(1)));
    assert_eq!(household_home(&context, HouseholdId(2)), Some(LotId(2)));
    assert!(!context.economy.accounts.contains_key(&HouseholdId(2)));
}

#[test]
fn household_split_rejects_stale_topology_without_mutation() {
    let mut world = demo_world();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(9));
    context.population.policy.topology_epoch = Some(4);
    let before_world = world.clone();
    let before_context = context.snapshot();
    let request = HouseholdSplitRequest {
        source_household: HouseholdId(1),
        member_ids: vec![SimId(2)],
        destination_household: HouseholdId(2),
        destination_home: LotId(2),
        topology_epoch: 3,
    };

    assert_eq!(
        split_household(
            &mut world,
            &mut context,
            &request,
            Some(&BTreeSet::from([LotId(2)])),
        ),
        Err(HouseholdTransitionError::StaleTopology)
    );
    assert_eq!(world, before_world);
    assert_eq!(context.snapshot(), before_context);
}

fn two_household_setup() -> (WorldState, SimulationContext) {
    let mut world = demo_world();
    world.households.push(Household { id: HouseholdId(2) });
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(2),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(9));
    context.population.policy.topology_epoch = Some(4);
    context.household_homes.insert(HouseholdId(1), LotId(1));
    context.household_homes.insert(HouseholdId(2), LotId(2));
    (world, context)
}

#[test]
fn move_household_home_rejects_occupied_lot_without_mutation() {
    let (world, mut context) = two_household_setup();
    let before_world = world.clone();
    let before_context = context.snapshot();
    let known_lots = BTreeSet::from([LotId(1), LotId(2), LotId(3)]);

    assert_eq!(
        move_household_home(
            &world,
            &mut context,
            HouseholdId(1),
            LotId(2),
            Some(4),
            Some(&known_lots),
        ),
        Err(HouseholdTransitionError::OccupiedHomeLot(LotId(2)))
    );
    assert_eq!(world, before_world);
    assert_eq!(context.snapshot(), before_context);

    // Positive controls: a free lot succeeds, and moving to the household's
    // own current lot is not treated as occupied by another household.
    move_household_home(
        &world,
        &mut context,
        HouseholdId(1),
        LotId(3),
        Some(4),
        Some(&known_lots),
    )
    .unwrap();
    assert_eq!(household_home(&context, HouseholdId(1)), Some(LotId(3)));
    assert_eq!(household_home(&context, HouseholdId(2)), Some(LotId(2)));
    move_household_home(
        &world,
        &mut context,
        HouseholdId(1),
        LotId(3),
        Some(4),
        Some(&known_lots),
    )
    .unwrap();
    assert_eq!(household_home(&context, HouseholdId(1)), Some(LotId(3)));
    assert!(validate_households(&world, &context.household_homes, Some(&known_lots)).is_ok());
}

#[test]
fn household_validation_rejects_duplicate_home_lots() {
    let (world, mut context) = two_household_setup();
    let known_lots = BTreeSet::from([LotId(1), LotId(2)]);
    assert!(validate_households(&world, &context.household_homes, Some(&known_lots)).is_ok());

    context.household_homes.insert(HouseholdId(2), LotId(1));
    assert_eq!(
        validate_households(&world, &context.household_homes, Some(&known_lots)),
        Err(HouseholdValidationError::DuplicateHomeLot(LotId(1)))
    );
    assert_eq!(
        validate_households(&world, &context.household_homes, None),
        Err(HouseholdValidationError::DuplicateHomeLot(LotId(1)))
    );
}

#[test]
fn register_household_creates_home_and_rejects_invalid_requests() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(3));
    context.population.policy.topology_epoch = Some(7);
    context.population.policy.max_households = Some(2);
    context.household_homes.insert(HouseholdId(1), LotId(1));
    let known = BTreeSet::from([LotId(1), LotId(2), LotId(3)]);
    let request = HouseholdRegistration {
        household: HouseholdId(2),
        home_lot: LotId(2),
        topology_epoch: 7,
    };
    let before_world = world.clone();
    let before_context = context.snapshot();

    assert_eq!(
        register_household(&mut world, &mut context, &request, None),
        Err(HouseholdTransitionError::MissingKnownLots)
    );
    assert_eq!(
        register_household(
            &mut world,
            &mut context,
            &HouseholdRegistration {
                home_lot: LotId(99),
                ..request
            },
            Some(&known)
        ),
        Err(HouseholdTransitionError::UnknownHomeLot(LotId(99)))
    );
    assert_eq!(
        register_household(
            &mut world,
            &mut context,
            &HouseholdRegistration {
                home_lot: LotId(1),
                ..request
            },
            Some(&known)
        ),
        Err(HouseholdTransitionError::OccupiedHomeLot(LotId(1)))
    );
    assert_eq!(
        register_household(
            &mut world,
            &mut context,
            &HouseholdRegistration {
                topology_epoch: 6,
                ..request
            },
            Some(&known)
        ),
        Err(HouseholdTransitionError::StaleTopology)
    );
    assert_eq!(
        register_household(
            &mut world,
            &mut context,
            &HouseholdRegistration {
                household: HouseholdId(1),
                ..request
            },
            Some(&known)
        ),
        Err(HouseholdTransitionError::DuplicateDestinationHousehold(
            HouseholdId(1)
        ))
    );
    assert_eq!(world, before_world);
    assert_eq!(context.snapshot(), before_context);

    register_household(&mut world, &mut context, &request, Some(&known)).unwrap();
    assert_eq!(household_home(&context, HouseholdId(2)), Some(LotId(2)));
    assert_eq!(
        register_household(
            &mut world,
            &mut context,
            &HouseholdRegistration {
                household: HouseholdId(3),
                home_lot: LotId(3),
                topology_epoch: 7,
            },
            Some(&known)
        ),
        Err(HouseholdTransitionError::HouseholdCapacityExceeded)
    );
}

#[test]
fn allocate_household_id_is_monotonic_and_exhausts() {
    let mut world = demo_world();
    assert_eq!(allocate_household_id(&world), Some(HouseholdId(2)));
    world.households.push(Household { id: HouseholdId(7) });
    assert_eq!(allocate_household_id(&world), Some(HouseholdId(8)));
    world.households.push(Household {
        id: HouseholdId(u64::MAX),
    });
    assert_eq!(allocate_household_id(&world), None);
}
