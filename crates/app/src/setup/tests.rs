use super::apply::prepare_new_game;
use super::*;
use crate::session::SessionState;
use replatform_simulation::{
    current_life_stage, has_canonical_sim_order, HouseholdId, LifeStage, LotId, Tick, Traits,
    MAX_DISPLAY_NAME_CHARS,
};

fn starter() -> SessionState {
    let starter = build_starter_world(StarterNeighborhoodManifest::default()).unwrap();
    SessionState {
        world: starter.world,
        context: starter.context,
        district: starter.district,
        streaming: starter.streaming,
    }
}

fn member(name: &str) -> SimDraft {
    SimDraft {
        display_name: name.to_owned(),
        traits: Traits::default(),
        career: None,
    }
}

fn request(home: LotId, members: Vec<SimDraft>) -> NewGameRequest {
    NewGameRequest {
        household: HouseholdChoice::New,
        home_lot: Some(home),
        members,
        starting_money: STARTER_HOUSEHOLD_FUNDS,
        controlled: Some(0),
        background_households: 0,
    }
}

#[test]
fn starter_shell_is_empty_loaded_and_topology_valid() {
    let state = starter();
    assert!(state.world.sims.is_empty());
    assert!(state.world.households.is_empty());
    assert!(state.world.objects.is_empty());
    assert!(state.context.household_homes.is_empty());
    replatform_world::validate_district_layout(&state.district).unwrap();
    assert!(state.streaming.is_loaded(super::starter::STARTER_REGION));
    assert_eq!(
        state.world.time.tick,
        Tick(
            state.context.lifecycle.policy.newborn_ticks
                + 8 * 60 * 60 * replatform_simulation::TICKS_PER_SECOND
        )
    );
    assert_eq!(
        free_residential_lots(&state).len(),
        usize::from(DEFAULT_STARTER_RESIDENTIAL_LOTS)
    );
    assert_eq!(
        state.district.lots.len(),
        usize::from(DEFAULT_STARTER_RESIDENTIAL_LOTS) + 1
    );
}

#[test]
fn new_household_setup_creates_founders_through_owners() {
    let state = starter();
    let (staged, outcome) =
        prepare_new_game(&state, &request(LotId(1), vec![member("Ada")])).unwrap();

    assert_eq!(outcome.household, HouseholdId(1));
    assert_eq!(outcome.members, vec![outcome.controlled]);
    let sim = staged
        .world
        .sims
        .iter()
        .find(|sim| sim.id == outcome.controlled)
        .unwrap();
    assert_eq!(sim.household, outcome.household);
    assert_eq!(
        staged.context.identities[&sim.id].display_name,
        "Ada".to_owned()
    );
    assert!(staged.context.lifecycle.records.contains_key(&sim.id));
    assert_eq!(staged.context.sim_lots[&sim.id], LotId(1));
    assert!(staged.world.sim_positions.contains_key(&sim.id));
    assert!(staged.context.activities.contains_key(&sim.id));
    assert!(staged
        .context
        .economy
        .accounts
        .contains_key(&outcome.household));
    assert_eq!(staged.context.household_homes[&outcome.household], LotId(1));
    assert!(has_canonical_sim_order(&staged.world));
    assert_eq!(
        current_life_stage(&staged.world, &staged.context, sim.id),
        Some(LifeStage::Adult)
    );
    assert_eq!(sim.needs.hunger.value_at(staged.world.time), 1.0);
    assert_eq!(staged.context.population.next_sim_id, sim.id.0 + 1);

    // The source shell is untouched: setup stages before committing.
    assert!(state.world.sims.is_empty());
    assert!(state.context.household_homes.is_empty());
}

#[test]
fn new_household_setup_installs_m1_starter_objects() {
    let state = starter();
    let (staged, outcome) =
        prepare_new_game(&state, &request(LotId(1), vec![member("Ada")])).unwrap();
    let home = staged.context.household_homes[&outcome.household];
    let kinds = staged
        .world
        .objects
        .iter()
        .map(|object| object.kind)
        .collect::<Vec<_>>();
    for kind in replatform_world::WorldObjectKind::ALL {
        assert!(kinds.contains(&kind), "starter home is missing {kind:?}");
    }
    replatform_world::validate_district_layout(&staged.district).unwrap();
    let building_id = staged.district.lots[&home].building_id.unwrap();
    for object in &staged.world.objects {
        assert!(staged.district.buildings[&building_id]
            .layout
            .object_cells
            .contains_key(&object.id));
        assert!(staged.district.object_locations.contains_key(&object.id));
    }

    // Installing again for the same home is idempotent, never duplicating.
    let mut world = staged.world.clone();
    let mut district = staged.district.clone();
    super::starter::install_starter_home_objects(&mut world, &mut district, home).unwrap();
    assert_eq!(world.objects, staged.world.objects);
}

#[test]
fn setup_rejects_invalid_requests_without_mutation() {
    let state = starter();
    let home = LotId(1);
    assert_eq!(
        prepare_new_game(&state, &request(home, Vec::new())).unwrap_err(),
        SetupError::NoMembers
    );
    assert_eq!(
        prepare_new_game(
            &state,
            &request(
                home,
                (0..=MAX_SETUP_MEMBERS).map(|_| member("Ada")).collect()
            )
        )
        .unwrap_err(),
        SetupError::TooManyMembers {
            requested: MAX_SETUP_MEMBERS + 1,
            max: MAX_SETUP_MEMBERS
        }
    );
    assert_eq!(
        prepare_new_game(&state, &request(home, vec![member("")])).unwrap_err(),
        SetupError::EmptyDisplayName { member: 0 }
    );
    assert_eq!(
        prepare_new_game(&state, &request(home, vec![member("bad\nname")])).unwrap_err(),
        SetupError::DisplayNameControlCharacter { member: 0 }
    );
    assert_eq!(
        prepare_new_game(
            &state,
            &request(home, vec![member(&"x".repeat(MAX_DISPLAY_NAME_CHARS + 1))])
        )
        .unwrap_err(),
        SetupError::DisplayNameTooLong {
            member: 0,
            max: MAX_DISPLAY_NAME_CHARS
        }
    );
    assert_eq!(
        prepare_new_game(&state, &request(LotId(99), vec![member("Ada")])).unwrap_err(),
        SetupError::UnknownHomeLot(LotId(99))
    );
    let public_lot = LotId(u32::from(DEFAULT_STARTER_RESIDENTIAL_LOTS) + 1);
    assert_eq!(
        prepare_new_game(&state, &request(public_lot, vec![member("Ada")])).unwrap_err(),
        SetupError::UnsupportedHomeLot(public_lot)
    );

    let mut occupied = starter();
    occupied
        .context
        .household_homes
        .insert(HouseholdId(9), home);
    assert_eq!(
        prepare_new_game(&occupied, &request(home, vec![member("Ada")])).unwrap_err(),
        SetupError::OccupiedHomeLot(home)
    );

    let mut capacity = starter();
    capacity.context.population.policy.max_active_sims = Some(0);
    assert_eq!(
        prepare_new_game(&capacity, &request(home, vec![member("Ada")])).unwrap_err(),
        SetupError::CapacityExceeded
    );

    let mut no_topology = starter();
    no_topology.context.population.policy.topology_epoch = None;
    assert_eq!(
        prepare_new_game(&no_topology, &request(home, vec![member("Ada")])).unwrap_err(),
        SetupError::StaleTopology
    );

    let mut wrong_controlled = request(home, vec![member("Ada")]);
    wrong_controlled.controlled = Some(1);
    assert_eq!(
        prepare_new_game(&state, &wrong_controlled).unwrap_err(),
        SetupError::InvalidControlledMember(1)
    );
}

#[test]
fn multi_member_setup_allocates_unique_ids_cells_and_traits() {
    let state = starter();
    let traits = Traits::new(20, -30, 40, 10, -10);
    let members = (0..MAX_SETUP_MEMBERS)
        .map(|index| SimDraft {
            display_name: format!("Member {index}"),
            traits,
            career: None,
        })
        .collect();
    let (staged, outcome) = prepare_new_game(&state, &request(LotId(2), members)).unwrap();

    assert_eq!(outcome.members.len(), MAX_SETUP_MEMBERS);
    let ids = outcome
        .members
        .iter()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(ids.len(), MAX_SETUP_MEMBERS);
    let cells = outcome
        .members
        .iter()
        .map(|id| staged.world.sim_positions[id])
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(cells.len(), MAX_SETUP_MEMBERS);
    assert!(outcome
        .members
        .iter()
        .all(|id| staged.context.traits[id] == traits));
    assert_eq!(
        staged.context.population.next_sim_id,
        outcome.members.last().unwrap().0 + 1
    );
}

#[test]
fn existing_household_setup_joins_its_home_without_money_transfer() {
    let state = starter();
    let (created, outcome) =
        prepare_new_game(&state, &request(LotId(1), vec![member("Ada")])).unwrap();
    let balance = replatform_simulation::account_balance(&created.context, outcome.household);
    let mut join = request(LotId(1), vec![member("Bea")]);
    join.household = HouseholdChoice::Existing(outcome.household);
    join.home_lot = None;
    join.starting_money = replatform_simulation::Money(0);
    join.controlled = Some(0);

    let (staged, joined) = prepare_new_game(&created, &join).unwrap();
    assert_eq!(joined.household, outcome.household);
    assert_eq!(staged.context.household_homes[&outcome.household], LotId(1));
    assert_eq!(
        replatform_simulation::account_balance(&staged.context, outcome.household),
        balance
    );
    assert_eq!(staged.world.sims.len(), 2);
    assert_eq!(
        staged.context.identities[&joined.controlled].display_name,
        "Bea".to_owned()
    );

    join.home_lot = Some(LotId(2));
    assert_eq!(
        prepare_new_game(&created, &join).unwrap_err(),
        SetupError::HomeLotRequiresNewHousehold
    );
    join.home_lot = None;
    join.starting_money = replatform_simulation::Money(1);
    assert_eq!(
        prepare_new_game(&created, &join).unwrap_err(),
        SetupError::StartingMoneyRequiresNewHousehold
    );
    join.household = HouseholdChoice::Existing(HouseholdId(99));
    join.starting_money = replatform_simulation::Money(0);
    assert_eq!(
        prepare_new_game(&created, &join).unwrap_err(),
        SetupError::UnknownHousehold(HouseholdId(99))
    );
}

#[test]
fn lot_capacity_is_rejected_before_any_mutation() {
    let mut state = starter();
    let building_id = state.district.lots[&LotId(1)].building_id.unwrap();
    state
        .district
        .buildings
        .get_mut(&building_id)
        .unwrap()
        .layout
        .portals
        .clear();
    assert_eq!(
        prepare_new_game(&state, &request(LotId(1), vec![member("Ada")])).unwrap_err(),
        SetupError::LotCapacityExceeded {
            lot: LotId(1),
            requested: 1,
            available: 0
        }
    );
}
