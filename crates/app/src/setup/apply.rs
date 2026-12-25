//! All-or-nothing setup transaction over canonical owners.
//!
//! Every owner call runs on a staged clone. Only a fully validated candidate
//! is returned to the session for commit, so a rejection can never leave a
//! partially created household or Sim behind.

use replatform_simulation::{
    allocate_household_id, assign_career, assign_career_definition, career_definition,
    current_life_stage, has_canonical_sim_order, next_sim_id, next_work_window_start, open_account,
    register_birth, register_household, register_initial_ownership, set_activity_level,
    set_sim_position, ActionQueue, ActivityLevel, ActivityTransitionReason, CareerId, HouseholdId,
    HouseholdRegistration, LifeStage, Money, Needs, Scheduler, Sim, SimId, SimulationPhase,
    SimulationTrace, Tick, Traits,
};
use replatform_world::{validate_district_layout, LotId};

use crate::session::{playable_external, GameSession, SessionState, SetupFlow};

use super::request::{
    HouseholdChoice, NewGameRequest, SetupError, SetupOutcome, MAX_SETUP_MEMBERS,
};
use super::starter::{
    build_starter_world, install_shop_objects, install_starter_home_objects,
    StarterNeighborhoodManifest, StarterWorldError,
};

/// Canonical known-lot set for a shell.
fn known_lots(state: &SessionState) -> std::collections::BTreeSet<LotId> {
    state.district.lots.keys().copied().collect()
}

/// Free residential lots: no household home and a building with Sim cells.
pub(crate) fn free_residential_lots(state: &SessionState) -> Vec<LotId> {
    state
        .district
        .lots
        .values()
        .filter(|lot| lot.building_id.is_some())
        .filter(|lot| {
            !state
                .context
                .household_homes
                .values()
                .any(|home| *home == lot.id)
        })
        .map(|lot| lot.id)
        .collect()
}

/// Builds and validates a new-game state without committing it.
pub(crate) fn prepare_new_game(
    state: &SessionState,
    request: &NewGameRequest,
) -> Result<(SessionState, SetupOutcome), SetupError> {
    validate_request(state, request)?;

    let known = known_lots(state);
    let mut staged = SessionState {
        world: state.world.clone(),
        // The context has no `Clone`; its canonical snapshot roundtrip
        // preserves every owner (including RNG position from rng_draws).
        context: replatform_simulation::SimulationContext::from_snapshot(state.context.snapshot()),
        district: state.district.clone(),
        streaming: state.streaming.clone(),
    };
    let household = match request.household {
        HouseholdChoice::New => {
            let household = allocate_household_id(&staged.world).ok_or(SetupError::IdExhausted)?;
            let home_lot = request.home_lot.ok_or(SetupError::HomeLotRequired)?;
            let topology_epoch = staged
                .context
                .population
                .policy
                .topology_epoch
                .ok_or(SetupError::StaleTopology)?;
            register_household(
                &mut staged.world,
                &mut staged.context,
                &HouseholdRegistration {
                    household,
                    home_lot,
                    topology_epoch,
                },
                Some(&known),
            )
            .map_err(SetupError::Household)?;
            household
        }
        HouseholdChoice::Existing(household) => household,
    };
    let home_lot = staged
        .context
        .household_homes
        .get(&household)
        .copied()
        .ok_or(SetupError::HouseholdWithoutHome(household))?;
    // Objects enter a home only through the canonical helper, keeping world
    // objects, building object cells and district locations consistent.
    let starter_objects =
        install_starter_home_objects(&mut staged.world, &mut staged.district, home_lot).map_err(
            |error| match error {
                StarterWorldError::InvalidState(reason)
                | StarterWorldError::InvalidManifest(reason) => SetupError::InvalidState(reason),
                StarterWorldError::Streaming(_) => {
                    SetupError::InvalidState("starter home streaming is invalid")
                }
            },
        )?;
    // Shop objects are unowned so the player can buy them atomically; the
    // existing starter contents are initial household ownership, not purchases.
    let shop_objects = install_shop_objects(&mut staged.world, &mut staged.district, home_lot)
        .map_err(|_| SetupError::InvalidState("shop home installation failed"))?;
    let _ = shop_objects;
    let _ = shop_objects;
    register_initial_ownership(
        &staged.world,
        &mut staged.context,
        household,
        &starter_objects,
    )
    .map_err(SetupError::Economy)?;
    let available_cells = available_cells(&staged, home_lot);
    if available_cells.len() < request.members.len() {
        return Err(SetupError::LotCapacityExceeded {
            lot: home_lot,
            requested: request.members.len(),
            available: available_cells.len(),
        });
    }

    let mut created = Vec::with_capacity(request.members.len());
    for (index, draft) in request.members.iter().enumerate() {
        let sim_id = next_sim_id(&staged.world, &staged.context).ok_or(SetupError::IdExhausted)?;
        let sim = founder_sim(sim_id, household, staged.world.time);
        register_birth(&mut staged.world, &mut staged.context, sim, Tick(0))
            .map_err(SetupError::Lifecycle)?;
        staged.context.population.next_sim_id = sim_id.0.saturating_add(1);
        staged.context.identities.insert(
            sim_id,
            replatform_simulation::SimIdentity {
                display_name: draft.display_name.trim().to_owned(),
            },
        );
        staged.context.traits.insert(
            sim_id,
            Traits::new(
                draft.traits.empathy,
                draft.traits.assertiveness,
                draft.traits.sociability,
                draft.traits.honesty,
                draft.traits.temper,
            ),
        );
        staged.context.sim_lots.insert(sim_id, home_lot);
        let cell = available_cells[index];
        if !set_sim_position(&mut staged.world, sim_id, cell) {
            return Err(SetupError::InvalidState(
                "founder position references an unknown Sim",
            ));
        }
        let mut trace = SimulationTrace::default();
        if !set_activity_level(
            &staged.world,
            &mut staged.context,
            &mut trace,
            sim_id,
            ActivityLevel::Active,
            ActivityTransitionReason::Scenario,
        ) {
            return Err(SetupError::CapacityExceeded);
        }
        if let Some(career) = draft.career {
            if let Some(definition) = career_definition(career) {
                // Catalog careers get a real work definition/wage and a
                // 09:00–17:00 block; legacy non-catalog ids keep the old
                // assignment-only path.
                let start = next_work_window_start(staged.world.time.tick, 9);
                let completion = Tick(start.0.saturating_add(8 * 60 * 60 * 20));
                assign_career_definition(
                    &staged.world,
                    &mut staged.context,
                    sim_id,
                    definition,
                    start,
                    completion,
                )
                .map_err(SetupError::Career)?;
            } else {
                assign_career(&staged.world, &mut staged.context, sim_id, career)
                    .map_err(SetupError::Work)?;
            }
        }
        if current_life_stage(&staged.world, &staged.context, sim_id) != Some(LifeStage::Adult) {
            return Err(SetupError::FounderNotAdult(sim_id));
        }
        created.push(sim_id);
    }

    if request.household == HouseholdChoice::New {
        replatform_simulation::open_account(
            &staged.world,
            &mut staged.context,
            household,
            request.starting_money,
        )
        .map_err(SetupError::Economy)?;
    }
    let mut background_members = Vec::new();
    for index in 0..usize::from(request.background_households) {
        let (_, members) = register_background_household(&mut staged, index)?;
        background_members.extend(members);
    }
    let region = staged
        .district
        .lots
        .get(&home_lot)
        .map(|lot| lot.region_id)
        .ok_or(SetupError::UnknownHomeLot(home_lot))?;
    if !staged.streaming.is_loaded(region) {
        staged
            .streaming
            .acquire_interest(&staged.district, region, staged.world.time.tick.0)
            .map_err(SetupError::Streaming)?;
    }
    validate_staged(&staged, &known)?;
    let controlled = created[request.controlled_index()];
    Ok((
        staged,
        SetupOutcome {
            household,
            controlled,
            members: created,
            background_members,
        },
    ))
}

/// Applies setup to a session, committing only on success.
pub(crate) fn apply_new_game(
    session: &mut GameSession,
    request: NewGameRequest,
) -> Result<SetupOutcome, SetupError> {
    let (state, outcome) = prepare_new_game(session.state(), &request)?;
    session.commit_setup(state, outcome.household, outcome.controlled);
    Ok(outcome)
}

/// Builds the playable GUI session: authored starter shell plus an empty
/// setup draft. The alpha fixture remains available for headless harnesses.
pub fn build_new_game_session(
    manifest: StarterNeighborhoodManifest,
) -> Result<GameSession, SetupError> {
    let starter = build_starter_world(manifest).map_err(|error| match error {
        StarterWorldError::InvalidManifest(reason) | StarterWorldError::InvalidState(reason) => {
            SetupError::InvalidState(reason)
        }
        StarterWorldError::Streaming(failure) => SetupError::Streaming(failure),
    })?;
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Time, replatform_simulation::trace_tick)
        .with_phase_system(
            SimulationPhase::Motives,
            replatform_simulation::advance_needs_system,
        )
        .with_phase_system(
            SimulationPhase::Autonomy,
            replatform_simulation::advance_autonomous_career_system,
        )
        .with_phase_system(
            SimulationPhase::Actions,
            replatform_simulation::advance_action_queues,
        );
    let mut session = GameSession::new(
        SessionState {
            world: starter.world,
            context: starter.context,
            district: starter.district,
            streaming: starter.streaming,
        },
        scheduler,
        playable_external(),
    );
    // The playable new-game session owns the bounded catalog career policy:
    // Adult/Elder Sims without a work block today are assigned at most two per
    // tick, one 09:00–17:00 block per Sim per day.
    session.state_mut().context.autonomous_career = replatform_simulation::AutonomousCareerConfig {
        enabled: true,
        max_candidates_per_step: 64,
        max_assignments_per_step: 2,
        schedule_duration_ticks: 8 * 60 * 60 * 20,
        use_catalog: true,
        day_start_hour: 9,
    };
    let flow = SetupFlow::new(session.state());
    session.begin_setup(flow);
    Ok(session)
}

fn validate_request(state: &SessionState, request: &NewGameRequest) -> Result<(), SetupError> {
    if request.members.is_empty() {
        return Err(SetupError::NoMembers);
    }
    if request.members.len() > MAX_SETUP_MEMBERS {
        return Err(SetupError::TooManyMembers {
            requested: request.members.len(),
            max: MAX_SETUP_MEMBERS,
        });
    }
    if request.controlled_index() >= request.members.len() {
        return Err(SetupError::InvalidControlledMember(
            request.controlled_index(),
        ));
    }
    for (index, member) in request.members.iter().enumerate() {
        match replatform_simulation::validate_display_name(&member.display_name) {
            Ok(()) => {}
            Err(replatform_simulation::DisplayNameError::Empty) => {
                return Err(SetupError::EmptyDisplayName { member: index });
            }
            Err(replatform_simulation::DisplayNameError::TooLong { max }) => {
                return Err(SetupError::DisplayNameTooLong { member: index, max });
            }
            Err(replatform_simulation::DisplayNameError::ControlCharacter) => {
                return Err(SetupError::DisplayNameControlCharacter { member: index });
            }
        }
    }
    match request.household {
        HouseholdChoice::New => {
            let home_lot = request.home_lot.ok_or(SetupError::HomeLotRequired)?;
            let Some(lot) = state.district.lots.get(&home_lot) else {
                return Err(SetupError::UnknownHomeLot(home_lot));
            };
            if lot.building_id.is_none() {
                return Err(SetupError::UnsupportedHomeLot(home_lot));
            }
            if state
                .context
                .household_homes
                .values()
                .any(|home| *home == home_lot)
            {
                return Err(SetupError::OccupiedHomeLot(home_lot));
            }
        }
        HouseholdChoice::Existing(household) => {
            if !state
                .world
                .households
                .iter()
                .any(|candidate| candidate.id == household)
            {
                return Err(SetupError::UnknownHousehold(household));
            }
            if request.home_lot.is_some() {
                return Err(SetupError::HomeLotRequiresNewHousehold);
            }
            if request.starting_money.0 > 0 {
                return Err(SetupError::StartingMoneyRequiresNewHousehold);
            }
        }
    }
    if state
        .context
        .population
        .policy
        .max_active_sims
        .is_some_and(|limit| {
            let background_members = usize::from(request.background_households) * 2;
            state
                .world
                .sims
                .len()
                .saturating_add(request.members.len() + background_members)
                > limit
        })
    {
        return Err(SetupError::CapacityExceeded);
    }
    let residential_lots = state
        .district
        .lots
        .values()
        .filter(|lot| lot.building_id.is_some())
        .count();
    if usize::from(request.background_households) + 1 > residential_lots {
        return Err(SetupError::CapacityExceeded);
    }
    Ok(())
}

fn founder_sim(id: SimId, household: HouseholdId, time: replatform_simulation::GameTime) -> Sim {
    // Needs start satisfied at the session epoch; `Needs::full_at` anchors
    // every motive there, so a nonzero epoch does not start already decayed.
    Sim {
        id,
        household,
        needs: Needs::full_at(time),
        actions: ActionQueue::new(),
        next_action_id: 1,
    }
}

/// Building cells of the home lot that no resident Sim occupies.
fn available_cells(state: &SessionState, home_lot: LotId) -> Vec<replatform_world::CellId> {
    let Some(building_id) = state
        .district
        .lots
        .get(&home_lot)
        .and_then(|lot| lot.building_id)
    else {
        return Vec::new();
    };
    let Some(building) = state.district.buildings.get(&building_id) else {
        return Vec::new();
    };
    let cells = building
        .layout
        .portals
        .iter()
        .flat_map(|portal| [portal.from, portal.to])
        .collect::<std::collections::BTreeSet<_>>();
    let used = state
        .world
        .sim_positions
        .iter()
        .filter(|(sim_id, _)| {
            state
                .context
                .sim_lots
                .get(sim_id)
                .is_some_and(|lot| *lot == home_lot)
        })
        .map(|(_, cell)| *cell)
        .collect::<std::collections::BTreeSet<_>>();
    cells.difference(&used).copied().collect()
}

/// Registers one extra autonomous household with two adult, career-bearing
/// Sims on a free residential lot. Background/NearBackground levels alternate
/// so exercise and acceptance cover both batched levels.
fn register_background_household(
    staged: &mut SessionState,
    household_index: usize,
) -> Result<(HouseholdId, Vec<SimId>), SetupError> {
    let household = allocate_household_id(&staged.world).ok_or(SetupError::IdExhausted)?;
    let home_lot = free_residential_lots(staged)
        .into_iter()
        .next()
        .ok_or(SetupError::CapacityExceeded)?;
    let topology_epoch = staged
        .context
        .population
        .policy
        .topology_epoch
        .ok_or(SetupError::StaleTopology)?;
    let known = known_lots(staged);
    register_household(
        &mut staged.world,
        &mut staged.context,
        &HouseholdRegistration {
            household,
            home_lot,
            topology_epoch,
        },
        Some(&known),
    )
    .map_err(SetupError::Household)?;
    open_account(&staged.world, &mut staged.context, household, Money(1_000))
        .map_err(SetupError::Economy)?;

    let mut members = Vec::with_capacity(2);
    for slot in 0..2 {
        let sim_id = next_sim_id(&staged.world, &staged.context).ok_or(SetupError::IdExhausted)?;
        let sim = founder_sim(sim_id, household, staged.world.time);
        register_birth(&mut staged.world, &mut staged.context, sim, Tick(0))
            .map_err(SetupError::Lifecycle)?;
        staged.context.population.next_sim_id = sim_id.0.saturating_add(1);
        staged
            .context
            .traits
            .insert(sim_id, Traits::new(10, 10, 80, 10, 5));
        staged.context.sim_lots.insert(sim_id, home_lot);
        let cells = available_cells(staged, home_lot);
        let cell = *cells.get(slot).ok_or(SetupError::LotCapacityExceeded {
            lot: home_lot,
            requested: slot + 1,
            available: cells.len(),
        })?;
        if !set_sim_position(&mut staged.world, sim_id, cell) {
            return Err(SetupError::InvalidState(
                "background position references an unknown Sim",
            ));
        }
        let definition = career_definition(CareerId(1))
            .ok_or(SetupError::InvalidState("worker career definition missing"))?;
        let start = next_work_window_start(staged.world.time.tick, 9);
        let completion = Tick(start.0.saturating_add(8 * 60 * 60 * 20));
        assign_career_definition(
            &staged.world,
            &mut staged.context,
            sim_id,
            definition,
            start,
            completion,
        )
        .map_err(SetupError::Career)?;
        let level = if household_index.is_multiple_of(2) {
            ActivityLevel::Background
        } else {
            ActivityLevel::NearBackground
        };
        let mut trace = SimulationTrace::default();
        if !set_activity_level(
            &staged.world,
            &mut staged.context,
            &mut trace,
            sim_id,
            level,
            ActivityTransitionReason::Scenario,
        ) {
            return Err(SetupError::CapacityExceeded);
        }
        members.push(sim_id);
    }
    Ok((household, members))
}

fn validate_staged(
    staged: &SessionState,
    known: &std::collections::BTreeSet<LotId>,
) -> Result<(), SetupError> {
    validate_district_layout(&staged.district)
        .map_err(|_| SetupError::InvalidState("district topology is invalid"))?;
    if !has_canonical_sim_order(&staged.world) {
        return Err(SetupError::InvalidState(
            "Sims are not in canonical SimId order",
        ));
    }
    replatform_simulation::validate_population_with_known_lots(
        &staged.world,
        &staged.context,
        Some(known),
    )
    .map_err(SetupError::Population)?;
    replatform_simulation::validate_households(
        &staged.world,
        &staged.context.household_homes,
        Some(known),
    )
    .map_err(|_| SetupError::InvalidState("household state is invalid"))?;
    replatform_simulation::validate_lifecycle_state(&staged.world, &staged.context)
        .map_err(SetupError::InvalidState)?;
    replatform_simulation::validate_genealogy_state(&staged.world, &staged.context)
        .map_err(SetupError::InvalidState)?;
    replatform_simulation::validate_work_state(&staged.world, &staged.context)
        .map_err(SetupError::InvalidState)?;
    replatform_simulation::validate_economy_state(&staged.world, &staged.context)
        .map_err(SetupError::InvalidState)?;
    replatform_simulation::validate_identity_state(&staged.world, &staged.context)
        .map_err(SetupError::InvalidState)?;
    Ok(())
}
