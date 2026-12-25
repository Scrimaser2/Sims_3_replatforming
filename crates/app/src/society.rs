//! Society activation composition root: milestone scheduler, full background
//! systems and a new game with autonomous background households.
//!
//! The default GUI/new-game path is unchanged (M2 career only, no background
//! households). Society/milestone harnesses use [`build_society_session`] so
//! the acceptance runs through the same `GameSession`, scheduler, external
//! seam and daily loop as the player.

use replatform_autonomy::AutonomyManifest;
use replatform_simulation::{
    advance_action_queues, advance_autonomous_career_system, advance_autonomous_policy_system,
    advance_needs_system, advance_population_system, trace_tick, Money, Scheduler, SimulationPhase,
};
use replatform_world::LotId;

use crate::{
    daily::DailyRuntime,
    household_policy::advance_autonomous_household_policy_system,
    session::{
        playable_external, GameSession, SessionPolicyConfig, SessionState, SocietyPolicyPreset,
    },
    setup::{
        apply_new_game, build_starter_world, HouseholdChoice, NewGameRequest, SimDraft,
        StarterNeighborhoodManifest, StarterWorldError,
    },
};

/// Setup parameters for a society session.
#[derive(Clone, Debug, PartialEq)]
pub struct SocietySetup {
    pub seed: u64,
    pub background_households: u8,
    pub preset: SocietyPolicyPreset,
    pub autonomy: AutonomyManifest,
    pub starting_money: Money,
    pub residential_lots: u8,
}

impl Default for SocietySetup {
    fn default() -> Self {
        Self {
            seed: 42,
            background_households: 3,
            preset: SocietyPolicyPreset::M3,
            autonomy: Default::default(),
            starting_money: Money(1_000),
            residential_lots: 4,
        }
    }
}

/// Typed failure of society session construction.
#[derive(Debug)]
pub enum SocietyError {
    Setup(crate::setup::SetupError),
    Autonomy(replatform_autonomy::AutonomyManifestError),
    Starter(String),
    NoHomeLot,
    TooManyBackgroundHouseholds,
}

/// Builds the scheduler for a society session: canonical policy/career stages,
/// activity/population background systems and action gating. Relationship
/// policy and the background social/topology pass run in the session external
/// seam because they own the live coordinator/reservations and district.
pub fn build_society_scheduler(policy: &SessionPolicyConfig) -> Scheduler {
    let mut scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Time, trace_tick)
        .with_phase_system(SimulationPhase::Motives, advance_needs_system)
        .with_phase_system(SimulationPhase::Autonomy, advance_autonomous_policy_system)
        .with_phase_system(SimulationPhase::Autonomy, advance_autonomous_career_system);
    if policy.household_enabled() {
        scheduler = scheduler.with_phase_system(
            SimulationPhase::Autonomy,
            advance_autonomous_household_policy_system,
        );
    }
    scheduler
        .with_phase_system(SimulationPhase::Background, advance_population_system)
        .with_phase_system(SimulationPhase::Actions, advance_action_queues)
}

/// Builds a playable society session: starter shell, new game with extra
/// background households, policy preset and daily runtime.
pub fn build_society_session(setup: &SocietySetup) -> Result<GameSession, SocietyError> {
    let required_lots = 1_u8
        .checked_add(setup.background_households)
        .ok_or(SocietyError::TooManyBackgroundHouseholds)?;
    if setup.residential_lots < required_lots {
        return Err(SocietyError::TooManyBackgroundHouseholds);
    }
    let starter = build_starter_world(StarterNeighborhoodManifest {
        seed: setup.seed,
        residential_lots: setup.residential_lots,
        ..Default::default()
    })
    .map_err(|error: StarterWorldError| match error {
        StarterWorldError::InvalidManifest(reason) | StarterWorldError::InvalidState(reason) => {
            SocietyError::Starter(reason.to_owned())
        }
        StarterWorldError::Streaming(failure) => {
            SocietyError::Starter(format!("streaming: {failure:?}"))
        }
    })?;
    let policy = SessionPolicyConfig::for_preset(setup.preset);
    let scheduler = build_society_scheduler(&policy);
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
    policy.apply_to(&mut session.state_mut().context);
    session.transients_mut().policy = policy;
    session.transients_mut().daily =
        DailyRuntime::new(setup.autonomy.clone()).map_err(SocietyError::Autonomy)?;

    let home_lot = free_residential_lot(session.state()).ok_or(SocietyError::NoHomeLot)?;
    let request = NewGameRequest {
        household: HouseholdChoice::New,
        home_lot: Some(home_lot),
        members: vec![SimDraft {
            display_name: "Society Founder".to_owned(),
            traits: Default::default(),
            career: None,
        }],
        starting_money: setup.starting_money,
        controlled: Some(0),
        background_households: setup.background_households,
    };
    let outcome = apply_new_game(&mut session, request).map_err(SocietyError::Setup)?;
    session.select_sim(outcome.controlled);
    Ok(session)
}

fn free_residential_lot(session: &SessionState) -> Option<LotId> {
    session
        .district
        .lots
        .values()
        .filter(|lot| lot.building_id.is_some())
        .find(|lot| {
            !session
                .context
                .household_homes
                .values()
                .any(|home| *home == lot.id)
        })
        .map(|lot| lot.id)
}
