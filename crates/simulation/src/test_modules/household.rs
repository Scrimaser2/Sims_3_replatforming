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
