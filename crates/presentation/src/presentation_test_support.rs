//! Test-only `SessionDriver` implementation.
//!
//! Production presentation owns no domain state. These tests still need a
//! driver that behaves like the old in-process runtime, so it is defined
//! here under `cfg(test)` and shared through `Arc<Mutex<..>>` with the test
//! body. It never ships in the library.
#![allow(dead_code)]

use super::*;
use replatform_simulation::{CareerError, PurchaseError};
use std::sync::{Arc, Mutex};

use replatform_simulation::{
    advance_action_queues, trace_tick, Scheduler, SimulationContext, SimulationPhase,
    SimulationTrace, Tick, WorldState,
};
use replatform_world::{DistrictLayout, StreamingState};

pub(crate) struct TestDriverState {
    pub world: WorldState,
    pub context: SimulationContext,
    pub trace: SimulationTrace,
    pub scheduler: Scheduler,
    pub district: DistrictLayout,
    pub streaming: StreamingState,
    pub time_control: TimeControl,
    pub resume_control: TimeControl,
    pub controlled_sim: Option<SimId>,
    pub controlled_household: Option<HouseholdId>,
    pub intents: Vec<UiIntent>,
    pub advance_calls: Vec<u64>,
    pub frame_version: u64,
}

#[derive(Clone)]
pub(crate) struct TestDriverHandle {
    state: Arc<Mutex<TestDriverState>>,
}

impl TestDriverHandle {
    fn with<R>(&self, function: impl FnOnce(&TestDriverState) -> R) -> R {
        function(&self.state.lock().expect("test driver lock"))
    }

    pub(crate) fn world(&self) -> WorldState {
        self.with(|state| state.world.clone())
    }

    pub(crate) fn tick(&self) -> Tick {
        self.with(|state| state.world.time.tick)
    }

    pub(crate) fn time_control(&self) -> TimeControl {
        self.with(|state| state.time_control)
    }

    pub(crate) fn controlled_sim(&self) -> Option<SimId> {
        self.with(|state| state.controlled_sim)
    }

    pub(crate) fn controlled_household(&self) -> Option<HouseholdId> {
        self.with(|state| state.controlled_household)
    }

    pub(crate) fn intents(&self) -> Vec<UiIntent> {
        self.with(|state| state.intents.clone())
    }

    pub(crate) fn advance_calls(&self) -> Vec<u64> {
        self.with(|state| state.advance_calls.clone())
    }

    pub(crate) fn queue_len(&self, sim: SimId) -> usize {
        self.with(|state| {
            state
                .world
                .sims
                .iter()
                .find(|candidate| candidate.id == sim)
                .map_or(0, |candidate| candidate.actions.len())
        })
    }

    pub(crate) fn set_controlled_sim(&self, sim: Option<SimId>) {
        let mut state = self.state.lock().expect("test driver lock");
        state.controlled_sim = sim;
        state.controlled_household = sim.and_then(|sim| {
            state
                .world
                .sims
                .iter()
                .find(|candidate| candidate.id == sim)
                .map(|candidate| candidate.household)
        });
    }

    pub(crate) fn set_time_control(&self, control: TimeControl) {
        let mut state = self.state.lock().expect("test driver lock");
        state.time_control = control;
        if !control.is_paused() {
            state.resume_control = control;
        }
    }

    /// Changes the underlying world without bumping the frame version, to
    /// prove consumers are gated on the version/dirty flag.
    pub(crate) fn set_world_tick(&self, tick: Tick) {
        self.state.lock().expect("test driver lock").world.time.tick = tick;
    }
}

/// Builds a cached presentation frame for tests that exercise consumers
/// directly.
pub(crate) fn frame_with(
    snapshot: PresentationSnapshot,
    sims: Vec<SimInspectionProjection>,
    time_control: TimeControl,
    controlled_sim: Option<SimId>,
) -> PresentationFrame {
    PresentationFrame {
        snapshot,
        sims,
        overview: OverviewProjection::default(),
        notifications: Vec::new(),
        time_control,
        controlled_sim,
        controlled_household: None,
        finances: BTreeMap::new(),
        story_summary: None,
        setup: None,
    }
}

/// Wraps a frame in the cache resource.
pub(crate) fn current_with(frame: PresentationFrame, version: u64) -> CurrentPresentation {
    CurrentPresentation {
        frame: Some(frame),
        version,
    }
}

pub(crate) struct TestDriver {
    state: Arc<Mutex<TestDriverState>>,
}

impl TestDriver {
    pub(crate) fn new(world: WorldState, context: SimulationContext) -> (Self, TestDriverHandle) {
        let scheduler = Scheduler::default()
            .with_phase_system(SimulationPhase::Time, trace_tick)
            .with_phase_system(SimulationPhase::Actions, advance_action_queues);
        let controlled_sim = world.sims.first().map(|sim| sim.id);
        let controlled_household = world.sims.first().map(|sim| sim.household);
        let state = Arc::new(Mutex::new(TestDriverState {
            world,
            context,
            trace: SimulationTrace::default(),
            scheduler,
            district: DistrictLayout::default(),
            streaming: StreamingState::default(),
            time_control: TimeControl::X1,
            resume_control: TimeControl::X1,
            controlled_sim,
            controlled_household,
            intents: Vec::new(),
            advance_calls: Vec::new(),
            frame_version: 1,
        }));
        (
            Self {
                state: Arc::clone(&state),
            },
            TestDriverHandle { state },
        )
    }

    fn with_mut<R>(&mut self, function: impl FnOnce(&mut TestDriverState) -> R) -> R {
        let mut state = self.state.lock().expect("test driver lock");
        let result = function(&mut state);
        state.frame_version = state.frame_version.wrapping_add(1);
        result
    }
}

impl SessionDriver for TestDriver {
    fn frame_version(&self) -> u64 {
        self.state.lock().expect("test driver lock").frame_version
    }

    fn frame(&self) -> PresentationFrame {
        let state = self.state.lock().expect("test driver lock");
        let notifications =
            bounded_notifications(project_story_events(&state.world, &state.context));
        let story_summary = notifications
            .iter()
            .find(|event| event.status == StoryEventStatus::Completed)
            .map(|event| event.summary.clone());
        PresentationFrame {
            snapshot: project(
                &state.world,
                &state.context,
                &state.trace,
                Some(&state.district),
                Some(&state.streaming),
            ),
            sims: project_sim_inspection(
                &state.world,
                &state.context,
                &state.district,
                &state.streaming,
                &state.trace,
            ),
            overview: project_overview(&state.world, &state.context, &state.district),
            notifications,
            time_control: state.time_control,
            controlled_sim: state.controlled_sim,
            controlled_household: state.controlled_household,
            finances: state
                .world
                .households
                .iter()
                .filter_map(|household| {
                    project_household_finances(&state.world, &state.context, household.id)
                        .map(|projection| (household.id, projection))
                })
                .collect(),
            story_summary,
            setup: None,
        }
    }

    fn time_control(&self) -> TimeControl {
        self.state.lock().expect("test driver lock").time_control
    }

    fn set_time_control(&mut self, control: TimeControl) -> Result<TimeControl, TimeControlError> {
        let applied = self.with_mut(|state| {
            state.time_control = control;
            if !control.is_paused() {
                state.resume_control = control;
            }
            control
        });
        Ok(applied)
    }

    fn advance_ticks(&mut self, ticks: u64) -> Result<AdvanceOutcome, AdvanceError> {
        let outcome = self.with_mut(|state| {
            state.advance_calls.push(ticks);
            for _ in 0..ticks {
                let TestDriverState {
                    world,
                    context,
                    trace,
                    scheduler,
                    ..
                } = state;
                scheduler.step(world, context, trace);
            }
            AdvanceOutcome {
                ticks_advanced: ticks,
                final_tick: state.world.time.tick,
            }
        });
        Ok(outcome)
    }

    fn advance_to_next_event(&mut self, max_ticks: u64) -> Result<NextEventOutcome, AdvanceError> {
        let advance = self.advance_ticks(max_ticks)?;
        Ok(NextEventOutcome {
            advance,
            reason: NextEventReason::BudgetReached,
        })
    }

    fn apply_intent(&mut self, intent: UiIntent) -> IntentOutcome {
        self.with_mut(|state| {
            state.intents.push(intent);
            match intent {
                UiIntent::TogglePause => {
                    state.time_control = if state.time_control.is_paused() {
                        state.resume_control
                    } else {
                        let current = state.time_control;
                        state.resume_control = current;
                        TimeControl::Paused
                    };
                    IntentOutcome::TimeControlChanged(state.time_control)
                }
                UiIntent::SetSpeed(speed) => {
                    let control = match speed {
                        1 => TimeControl::X1,
                        2 => TimeControl::X2,
                        4 => TimeControl::X4,
                        other => {
                            return IntentOutcome::TimeControlRejected(
                                TimeControlError::UnsupportedSpeed(other),
                            )
                        }
                    };
                    state.resume_control = control;
                    if !state.time_control.is_paused() {
                        state.time_control = control;
                    }
                    IntentOutcome::TimeControlChanged(state.time_control)
                }
                UiIntent::Select(id) => {
                    state.controlled_sim = state
                        .world
                        .sims
                        .iter()
                        .any(|sim| sim.id == id)
                        .then_some(id);
                    state.controlled_household = state.controlled_sim.and_then(|id| {
                        state
                            .world
                            .sims
                            .iter()
                            .find(|sim| sim.id == id)
                            .map(|sim| sim.household)
                    });
                    IntentOutcome::SelectionChanged(state.controlled_sim)
                }
                UiIntent::SetFastForward(ticks_per_step) => {
                    if ticks_per_step == 0 || ticks_per_step > 1_000 {
                        IntentOutcome::TimeControlRejected(
                            TimeControlError::FastForwardOutOfBounds {
                                requested: ticks_per_step,
                                max: 1_000,
                            },
                        )
                    } else {
                        let control = TimeControl::FastForward { ticks_per_step };
                        state.time_control = control;
                        state.resume_control = control;
                        IntentOutcome::TimeControlChanged(control)
                    }
                }
                UiIntent::SwitchHousehold(household) => {
                    if let Some(sim_id) = state.controlled_sim {
                        let Some(expected) = state
                            .world
                            .sims
                            .iter()
                            .find(|sim| sim.id == sim_id)
                            .map(|sim| sim.household)
                        else {
                            return IntentOutcome::HouseholdRejected(
                                HouseholdControlRejection::UnknownSim(sim_id),
                            );
                        };
                        if expected != household {
                            return IntentOutcome::HouseholdRejected(
                                HouseholdControlRejection::HouseholdMismatch {
                                    sim: sim_id,
                                    expected,
                                    actual: household,
                                },
                            );
                        }
                        state.controlled_household = Some(household);
                        IntentOutcome::HouseholdChanged(Some(household))
                    } else if state
                        .world
                        .households
                        .iter()
                        .any(|candidate| candidate.id == household)
                    {
                        state.controlled_household = Some(household);
                        IntentOutcome::HouseholdChanged(Some(household))
                    } else {
                        IntentOutcome::HouseholdRejected(
                            HouseholdControlRejection::UnknownHousehold(household),
                        )
                    }
                }
                UiIntent::Save => IntentOutcome::SaveRejected(SaveLoadRejection::NotYetAvailable),
                UiIntent::Load => IntentOutcome::LoadRejected(SaveLoadRejection::NotYetAvailable),
                UiIntent::Setup(_) => IntentOutcome::SetupChanged,
                UiIntent::OpenPanel(_) => IntentOutcome::PresentationOnly,
                UiIntent::AssignCareer(career) => {
                    IntentOutcome::CareerRejected(CareerError::UnknownCareer(career))
                }
                UiIntent::PurchaseObject(object) => {
                    IntentOutcome::PurchaseRejected(PurchaseError::UnknownObject(object))
                }
                UiIntent::Queue(_) => match state.controlled_sim {
                    Some(_) => IntentOutcome::QueueApplied(PlayerQueueOutcome::QueuedFront(0)),
                    None => IntentOutcome::QueueRejected(PlayerQueueRejection::MissingSim),
                },
                UiIntent::CancelFrontQueued => match state.controlled_sim {
                    Some(_) => IntentOutcome::CancelApplied(0),
                    None => IntentOutcome::CancelRejected(PlayerCancelRejection::MissingSim),
                },
            }
        })
    }
}
