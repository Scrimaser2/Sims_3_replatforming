//! App-owned playable session runtime.
//!
//! `GameSession` is the single long-lived owner of canonical state, the
//! scheduler and time control. Presentation talks to it through the
//! `SessionDriver` trait it defines; the dependency direction stays
//! `app -> presentation -> simulation/world`.

mod advance;
mod assembly;
mod command;
mod external;
mod intent;
mod playable;
mod policy;
mod projection;
mod setup_flow;
mod state;
mod time;

#[cfg(test)]
mod command_tests;
#[cfg(test)]
mod setup_flow_tests;
#[cfg(test)]
mod tests;

pub use assembly::build_alpha_session;
pub use command::PlayerCommand;
pub(crate) use external::playable_external;
pub use external::{SessionExternalSystem, SessionStep};
pub use intent::{cancel_front_queued, queue_action};
pub use playable::{run_playable_session_day, PlayableSessionError, PlayableSessionReport};
pub use policy::{SessionPolicyConfig, SocietyPolicyPreset, SocietyStageMatrix};
pub use projection::{SemanticProjection, TransientBoundary};
pub(crate) use setup_flow::SetupFlow;
pub use state::{ControlledScope, SessionError, SessionState, TransientRuntime};
pub use time::MAX_TICKS_PER_ADVANCE;

use replatform_presentation::{
    bounded_notifications, project, project_household_finances, project_overview,
    project_sim_inspection, project_story_events, AdvanceError, AdvanceOutcome, IntentOutcome,
    NextEventOutcome, PresentationFrame, SessionDriver, StoryEventStatus, TimeControl,
    TimeControlError, UiIntent,
};
use replatform_simulation::{HouseholdId, Scheduler, SimId, SimulationTrace};

/// Playable runtime owner.
pub struct GameSession {
    state: SessionState,
    trace: SimulationTrace,
    scheduler: Scheduler,
    time_control: TimeControl,
    /// Speed restored by the next pause toggle; `Paused` carries no speed.
    resume_control: TimeControl,
    controlled: ControlledScope,
    transients: TransientRuntime,
    external: Box<SessionExternalSystem>,
    frame_version: u64,
    /// New-game draft; present until the first character is committed.
    setup: Option<SetupFlow>,
}

impl GameSession {
    pub fn new(
        state: SessionState,
        scheduler: Scheduler,
        external: Box<SessionExternalSystem>,
    ) -> Self {
        Self {
            state,
            trace: SimulationTrace::default(),
            scheduler,
            time_control: TimeControl::X1,
            resume_control: TimeControl::X1,
            controlled: ControlledScope::default(),
            transients: TransientRuntime::default(),
            external,
            frame_version: 1,
            setup: None,
        }
    }

    pub fn state(&self) -> &SessionState {
        &self.state
    }

    /// Mutable canonical state for composition roots and owning systems.
    pub fn state_mut(&mut self) -> &mut SessionState {
        &mut self.state
    }

    pub fn trace(&self) -> &SimulationTrace {
        &self.trace
    }

    pub fn transients(&self) -> &TransientRuntime {
        &self.transients
    }

    /// Mutable access to runtime-only owners for in-crate composition
    /// (daily runtime configuration and negative-control harness setup).
    pub(crate) fn transients_mut(&mut self) -> &mut TransientRuntime {
        &mut self.transients
    }

    /// Replaces the external phase adapter.
    ///
    /// Composition roots set it once at construction; the M1 milestone
    /// harness uses it for its explicitly disabled-autonomy negative control.
    pub(crate) fn replace_external(&mut self, external: Box<SessionExternalSystem>) {
        self.external = external;
    }

    pub fn controlled_sim(&self) -> Option<SimId> {
        self.controlled.sim
    }

    pub fn controlled_household(&self) -> Option<HouseholdId> {
        self.controlled.household
    }

    /// Selects a Sim for player control. A stale ID clears the scope, which
    /// preserves the current GUI deselection behavior.
    pub fn select_sim(&mut self, sim_id: SimId) -> Option<SimId> {
        let selected = self.controlled.select_sim(&self.state.world, sim_id);
        self.bump_frame_version();
        selected
    }

    /// Switches the controlled household without changing the Sim.
    ///
    /// TASK-119 only supports the household already owning the controlled
    /// Sim; independent switching belongs to a later milestone.
    pub fn control_household(&mut self, household: HouseholdId) -> Result<(), SessionError> {
        if let Some(sim_id) = self.controlled.sim {
            let expected = self
                .state
                .world
                .sims
                .iter()
                .find(|sim| sim.id == sim_id)
                .map(|sim| sim.household)
                .ok_or(SessionError::UnknownControlledSim(sim_id))?;
            if expected != household {
                return Err(SessionError::HouseholdMismatch {
                    sim: sim_id,
                    expected,
                    actual: household,
                });
            }
            self.controlled.household = Some(household);
            self.bump_frame_version();
            return Ok(());
        }
        if !self
            .state
            .world
            .households
            .iter()
            .any(|candidate| candidate.id == household)
        {
            return Err(SessionError::UnknownControlledHousehold(household));
        }
        self.controlled.household = Some(household);
        self.bump_frame_version();
        Ok(())
    }

    pub fn time_control(&self) -> TimeControl {
        self.time_control
    }

    pub fn set_time_control(
        &mut self,
        control: TimeControl,
    ) -> Result<TimeControl, TimeControlError> {
        intent::set_time_control(self, control)
    }

    pub fn advance_ticks(&mut self, ticks: u64) -> Result<AdvanceOutcome, AdvanceError> {
        advance::advance_ticks(self, ticks)
    }

    pub fn advance_to_next_event(
        &mut self,
        max_ticks: u64,
    ) -> Result<NextEventOutcome, AdvanceError> {
        advance::advance_to_next_event(self, max_ticks)
    }

    pub fn apply_intent(&mut self, intent: UiIntent) -> IntentOutcome {
        intent::apply_intent(self, intent)
    }

    /// Applies one app-owned player command. This is the command boundary:
    /// presentation intents are normalized into commands before mutation.
    pub fn apply_command(&mut self, command: PlayerCommand) -> IntentOutcome {
        command::apply_command(self, command)
    }

    pub fn frame(&self) -> PresentationFrame {
        let notifications =
            bounded_notifications(project_story_events(&self.state.world, &self.state.context));
        let story_summary = notifications
            .iter()
            .find(|event| event.status == StoryEventStatus::Completed)
            .map(|event| event.summary.clone());
        PresentationFrame {
            snapshot: project(
                &self.state.world,
                &self.state.context,
                &self.trace,
                Some(&self.state.district),
                Some(&self.state.streaming),
            ),
            sims: project_sim_inspection(
                &self.state.world,
                &self.state.context,
                &self.state.district,
                &self.state.streaming,
                &self.trace,
            ),
            overview: project_overview(
                &self.state.world,
                &self.state.context,
                &self.state.district,
            ),
            finances: self
                .state
                .world
                .households
                .iter()
                .filter_map(|household| {
                    project_household_finances(&self.state.world, &self.state.context, household.id)
                        .map(|projection| (household.id, projection))
                })
                .collect(),
            notifications,
            time_control: self.time_control,
            controlled_sim: self.controlled.sim,
            controlled_household: self.controlled.household,
            story_summary,
            setup: self.setup.as_ref().map(|flow| flow.projection(&self.state)),
        }
    }

    pub fn frame_version(&self) -> u64 {
        self.frame_version
    }

    pub(crate) fn bump_frame_version(&mut self) {
        self.frame_version = self.frame_version.wrapping_add(1);
    }

    pub(crate) fn resume_control(&self) -> TimeControl {
        self.resume_control
    }

    pub(crate) fn remember_resume_control(&mut self) {
        if !self.time_control.is_paused() {
            self.resume_control = self.time_control;
        }
    }

    pub(crate) fn assign_control(&mut self, control: TimeControl) {
        self.time_control = control;
        if !control.is_paused() {
            self.resume_control = control;
        }
        self.bump_frame_version();
    }

    pub(crate) fn assign_speed(&mut self, control: TimeControl) {
        self.resume_control = control;
        if !self.time_control.is_paused() {
            self.time_control = control;
        }
        self.bump_frame_version();
    }
}

impl SessionDriver for GameSession {
    fn frame_version(&self) -> u64 {
        self.frame_version()
    }

    fn frame(&self) -> PresentationFrame {
        self.frame()
    }

    fn time_control(&self) -> TimeControl {
        self.time_control()
    }

    fn set_time_control(&mut self, control: TimeControl) -> Result<TimeControl, TimeControlError> {
        self.set_time_control(control)
    }

    fn advance_ticks(&mut self, ticks: u64) -> Result<AdvanceOutcome, AdvanceError> {
        self.advance_ticks(ticks)
    }

    fn advance_to_next_event(&mut self, max_ticks: u64) -> Result<NextEventOutcome, AdvanceError> {
        self.advance_to_next_event(max_ticks)
    }

    fn apply_intent(&mut self, intent: UiIntent) -> IntentOutcome {
        self.apply_intent(intent)
    }
}
