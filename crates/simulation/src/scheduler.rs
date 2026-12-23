use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

pub type System = fn(&mut WorldState, &mut SimulationContext, &mut SimulationTrace);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SimulationPhase {
    Time,
    Motives,
    Autonomy,
    FastForwardCleanup,
    Actions,
    Movement,
    Reservations,
    Background,
    Streaming,
    Diagnostics,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TimeAdvanceError {
    TargetBeforeCurrent { current: Tick, target: Tick },
}

impl SimulationPhase {
    pub(crate) const ORDER: [Self; 9] = [
        Self::Time,
        Self::Motives,
        Self::Autonomy,
        Self::Actions,
        Self::Movement,
        Self::Reservations,
        Self::Background,
        Self::Streaming,
        Self::Diagnostics,
    ];

    pub(crate) const fn index(self) -> usize {
        match self {
            Self::Time => 0,
            Self::Motives => 1,
            Self::Autonomy => 2,
            Self::FastForwardCleanup => 3,
            Self::Actions => 4,
            Self::Movement => 5,
            Self::Reservations => 6,
            Self::Background => 7,
            Self::Streaming => 8,
            Self::Diagnostics => 9,
        }
    }
}

fn cleanup_for_fast_forward(
    world: &mut WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
) {
    let sim_ids = world.sims.iter().map(|sim| sim.id).collect::<Vec<_>>();
    for sim_id in sim_ids {
        interrupt_current_action(world, sim_id, trace);
        // An interrupted action releases its group membership with its slot.
        context.group_sessions.remove_sim(sim_id);
    }

    let movement_ids = world.movements.keys().copied().collect::<Vec<_>>();
    for sim_id in movement_ids {
        interrupt_movement(world, sim_id, trace);
    }
}

pub struct Scheduler {
    execution_tick: AtomicU64,
    phase_systems: [Vec<System>; 10],
}

impl Default for Scheduler {
    fn default() -> Self {
        Self {
            execution_tick: AtomicU64::new(0),
            phase_systems: std::array::from_fn(|_| Vec::new()),
        }
    }
}

impl Scheduler {
    /// Maps the pre-phased API to the terminal phase during migration.
    /// New callers should register systems with an explicit phase.
    pub fn with_system(mut self, system: System) -> Self {
        self.phase_systems[SimulationPhase::Diagnostics.index()].push(system);
        self
    }

    pub fn with_phase_system(mut self, phase: SimulationPhase, system: System) -> Self {
        self.phase_systems[phase.index()].push(system);
        self
    }

    pub fn simulation_tick(&self) -> SimulationTick {
        SimulationTick(self.execution_tick.load(Ordering::Relaxed))
    }

    pub fn step(
        &self,
        world: &mut WorldState,
        context: &mut SimulationContext,
        trace: &mut SimulationTrace,
    ) {
        let mut no_external_system =
            |_: SimulationPhase,
             _: &mut WorldState,
             _: &mut SimulationContext,
             _: &mut SimulationTrace| {};
        self.step_with_external(world, context, trace, &mut no_external_system);
    }

    /// Advances one fixed step for an adjacent target or one bounded semantic
    /// step for a larger target. Active actions and movement are not replayed
    /// across a gap.
    pub fn advance_to(
        &self,
        world: &mut WorldState,
        context: &mut SimulationContext,
        trace: &mut SimulationTrace,
        target: GameTime,
    ) -> Result<(), TimeAdvanceError> {
        let mut no_external_system =
            |_: SimulationPhase,
             _: &mut WorldState,
             _: &mut SimulationContext,
             _: &mut SimulationTrace| {};
        self.advance_to_with_external(world, context, trace, target, &mut no_external_system)
    }

    /// Advances semantic time while exposing the same external phase seam as
    /// [`Scheduler::step_with_external`]. Adapters use the cleanup phase to
    /// release reservations or leases that cannot survive a skipped runtime
    /// interval.
    pub fn advance_to_with_external<F>(
        &self,
        world: &mut WorldState,
        context: &mut SimulationContext,
        trace: &mut SimulationTrace,
        target: GameTime,
        external_system: &mut F,
    ) -> Result<(), TimeAdvanceError>
    where
        F: FnMut(SimulationPhase, &mut WorldState, &mut SimulationContext, &mut SimulationTrace),
    {
        let current = world.time.tick;
        if target.tick < current {
            return Err(TimeAdvanceError::TargetBeforeCurrent {
                current,
                target: target.tick,
            });
        }
        if target.tick == current {
            return Ok(());
        }
        if target.tick.0 == current.0.saturating_add(1) {
            self.step_with_external(world, context, trace, external_system);
            return Ok(());
        }

        // Fast-forward advances semantic time once. Active action, movement,
        // and reservation phases are intentionally skipped until their
        // explicit background policy exists; due background work remains
        // bounded by the scheduled-work capacity.
        context.autonomous_decision_tick = Some(current);
        world.time = target;
        cleanup_for_fast_forward(world, context, trace);
        for phase in [
            SimulationPhase::Time,
            SimulationPhase::Motives,
            SimulationPhase::Autonomy,
            SimulationPhase::FastForwardCleanup,
            SimulationPhase::Background,
            SimulationPhase::Streaming,
            SimulationPhase::Diagnostics,
        ] {
            self.run_phase(phase, world, context, trace, external_system);
        }
        context.autonomous_decision_tick = None;
        self.increment_execution_tick();
        Ok(())
    }

    /// Runs one deterministic simulation step and exposes explicit seams for
    /// world-owned adapters without making simulation depend on their crates.
    pub fn step_with_external<F>(
        &self,
        world: &mut WorldState,
        context: &mut SimulationContext,
        trace: &mut SimulationTrace,
        external_system: &mut F,
    ) where
        F: FnMut(SimulationPhase, &mut WorldState, &mut SimulationContext, &mut SimulationTrace),
    {
        for phase in SimulationPhase::ORDER {
            self.run_phase(phase, world, context, trace, external_system);
        }
        self.increment_execution_tick();
        world.time.tick.0 = world.time.tick.0.saturating_add(1);
    }

    fn increment_execution_tick(&self) {
        self.execution_tick
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
                Some(current.saturating_add(1))
            })
            .ok();
    }

    fn run_phase<F>(
        &self,
        phase: SimulationPhase,
        world: &mut WorldState,
        context: &mut SimulationContext,
        trace: &mut SimulationTrace,
        external_system: &mut F,
    ) where
        F: FnMut(SimulationPhase, &mut WorldState, &mut SimulationContext, &mut SimulationTrace),
    {
        trace.record_scheduler_phase();
        for system in &self.phase_systems[phase.index()] {
            system(world, context, trace);
        }
        external_system(phase, world, context, trace);
    }
}
