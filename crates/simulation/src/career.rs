use super::*;
use serde::{Deserialize, Serialize};

pub const AUTONOMOUS_CAREER_CANDIDATE_CAPACITY: usize = 64;
pub const AUTONOMOUS_CAREER_ASSIGNMENT_CAPACITY: usize = 16;
pub const AUTONOMOUS_CAREER_SCHEDULE_DURATION_CAPACITY: u64 = 1_000_000;
pub const AUTONOMOUS_CAREER_DEFAULT_DAY_START_HOUR: u64 = 9;

/// Authored catalog of playable careers.
///
/// The catalog is the single content source for setup, the player command and
/// the bounded autonomous policy. Work units and wages are canonical data:
/// settlement derives income from the schedule completion tick and the
/// registered wage, never from wall-clock time.
pub const CAREER_CATALOG: [CareerDefinition; 3] = [
    CareerDefinition {
        id: CareerId(1),
        name: "Worker",
        work_unit_id: WorkUnitId(1),
        wage: Money(80),
    },
    CareerDefinition {
        id: CareerId(2),
        name: "Service",
        work_unit_id: WorkUnitId(2),
        wage: Money(120),
    },
    CareerDefinition {
        id: CareerId(3),
        name: "Professional",
        work_unit_id: WorkUnitId(3),
        wage: Money(200),
    },
];

/// One playable career and its canonical work definition/wage.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CareerDefinition {
    pub id: CareerId,
    pub name: &'static str,
    pub work_unit_id: WorkUnitId,
    pub wage: Money,
}

impl CareerDefinition {
    pub const fn new(
        id: CareerId,
        name: &'static str,
        work_unit_id: WorkUnitId,
        wage: Money,
    ) -> Self {
        Self {
            id,
            name,
            work_unit_id,
            wage,
        }
    }
}

/// Catalog lookup in deterministic catalog order.
pub fn career_catalog() -> &'static [CareerDefinition; 3] {
    &CAREER_CATALOG
}

pub fn career_definition(id: CareerId) -> Option<CareerDefinition> {
    CAREER_CATALOG
        .iter()
        .find(|definition| definition.id == id)
        .copied()
}

/// Typed failure of an explicit or autonomous career operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CareerError {
    UnknownSim(SimId),
    NoControlledSim,
    UnknownCareer(CareerId),
    UnknownWorkUnit(WorkUnitId),
    WorkDefinitionMismatch,
    StageNotWorkable(LifeStage),
    DuplicateCareer,
    InvalidWindow,
    ScheduleCapacityExceeded,
}

/// Whether a life stage may be assigned a career explicitly.
///
/// `LifeStage` in this build has `Newborn`/`Adult`/`Elder` (there is no
/// `Teen` stage yet); TASK-134 introduces Teen work rules. Newborn is never
/// workable, Adult/Elder are.
pub fn can_work_stage(stage: LifeStage) -> bool {
    matches!(stage, LifeStage::Adult | LifeStage::Elder)
}

fn ensure_career_definition(
    context: &mut SimulationContext,
    definition: CareerDefinition,
) -> Result<(), CareerError> {
    match context.work_definitions.get(&definition.work_unit_id) {
        Some(existing)
            if *existing
                == WorkDefinition {
                    career_id: definition.id,
                    work_unit_id: definition.work_unit_id,
                } => {}
        Some(_) => return Err(CareerError::WorkDefinitionMismatch),
        None => register_work_definition(
            context,
            WorkDefinition {
                career_id: definition.id,
                work_unit_id: definition.work_unit_id,
            },
        )
        .map_err(|_| CareerError::WorkDefinitionMismatch)?,
    }
    register_work_income(context, definition.work_unit_id, definition.wage)
        .map_err(|_| CareerError::UnknownWorkUnit(definition.work_unit_id))?;
    Ok(())
}

fn require_workable_stage(
    world: &WorldState,
    context: &SimulationContext,
    sim_id: SimId,
) -> Result<(), CareerError> {
    if !world.sims.iter().any(|sim| sim.id == sim_id) {
        return Err(CareerError::UnknownSim(sim_id));
    }
    let Some(stage) = current_life_stage(world, context, sim_id) else {
        return Err(CareerError::UnknownSim(sim_id));
    };
    if can_work_stage(stage) {
        Ok(())
    } else {
        Err(CareerError::StageNotWorkable(stage))
    }
}

/// Assigns a catalog career with a schedule, registering its definition/wage.
///
/// Initial assignment only: an already assigned Sim is rejected; use
/// [`change_career_definition`] to replace a career. All checks happen before
/// the first mutation so an invalid window/definition leaves state untouched.
/// The window must start at or after the current tick; the app passes the
/// next 09:00 boundary.
pub fn assign_career_definition(
    world: &WorldState,
    context: &mut SimulationContext,
    sim_id: SimId,
    definition: CareerDefinition,
    start_tick: Tick,
    completion_tick: Tick,
) -> Result<ScheduleId, CareerError> {
    if completion_tick < start_tick {
        return Err(CareerError::InvalidWindow);
    }
    require_workable_stage(world, context, sim_id)?;
    if context.work_assignments.contains_key(&sim_id) {
        return Err(CareerError::DuplicateCareer);
    }
    ensure_career_definition(context, definition)?;
    assign_career_and_schedule(
        world,
        context,
        sim_id,
        WorkDefinition {
            career_id: definition.id,
            work_unit_id: definition.work_unit_id,
        },
        start_tick,
        completion_tick,
    )
    .map_err(|error| match error {
        WorkScheduleError::DuplicateCareer => CareerError::DuplicateCareer,
        WorkScheduleError::InvalidWindow => CareerError::InvalidWindow,
        WorkScheduleError::UnknownSim => CareerError::UnknownSim(sim_id),
        WorkScheduleError::UnknownWorkDefinition | WorkScheduleError::WorkDefinitionMismatch => {
            CareerError::WorkDefinitionMismatch
        }
        WorkScheduleError::DuplicateSchedule
        | WorkScheduleError::CapacityExceeded
        | WorkScheduleError::TerminalStatus => CareerError::WorkDefinitionMismatch,
    })
}

/// Replaces a Sim's career, interrupting active/pending schedules first.
///
/// The new definition/wage are registered and the window validated before any
/// mutation; active schedules are interrupted (typed, no income) and the old
/// assignment removed before the new one is installed. Terminal schedules
/// remain history. Capacity is pre-checked (including the due index after
/// projecting the interrupted schedules) so a rejected change returns
/// [`CareerError::ScheduleCapacityExceeded`] without mutating the old block.
/// The window must start at or after the current tick; the app passes the next
/// 09:00 boundary. Returns the new schedule id.
pub fn change_career_definition(
    world: &WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
    sim_id: SimId,
    definition: CareerDefinition,
    start_tick: Tick,
    completion_tick: Tick,
) -> Result<ScheduleId, CareerError> {
    if completion_tick < start_tick {
        return Err(CareerError::InvalidWindow);
    }
    require_workable_stage(world, context, sim_id)?;
    if !world.sims.iter().any(|sim| sim.id == sim_id) {
        return Err(CareerError::UnknownSim(sim_id));
    }

    let active: Vec<ScheduleId> = context
        .work_schedules
        .values()
        .filter(|schedule| {
            schedule.sim_id == sim_id
                && matches!(schedule.status, WorkStatus::Scheduled | WorkStatus::Running)
        })
        .map(|schedule| schedule.id)
        .collect();
    // Pre-check the new block's capacity before interrupting the old one so a
    // rejected change cannot leave the Sim without an assignment (F-2). The
    // interrupted schedules are removed from the due index, so project that
    // removal before counting the new entry.
    let interrupted_due: usize = context
        .due_work
        .values()
        .map(|ids| {
            ids.iter()
                .filter(|schedule_id| !active.contains(*schedule_id))
                .count()
        })
        .sum();
    if context.work_schedules.len() >= WORK_SCHEDULE_CAPACITY
        || interrupted_due.saturating_add(1) > WORK_SCHEDULE_CAPACITY
    {
        return Err(CareerError::ScheduleCapacityExceeded);
    }
    ensure_career_definition(context, definition)?;
    for schedule_id in active {
        interrupt_work(context, schedule_id, trace, world.time.tick);
    }
    context.work_assignments.remove(&sim_id);
    let schedule_id = assign_career_and_schedule(
        world,
        context,
        sim_id,
        WorkDefinition {
            career_id: definition.id,
            work_unit_id: definition.work_unit_id,
        },
        start_tick,
        completion_tick,
    )
    .map_err(|error| match error {
        WorkScheduleError::DuplicateCareer => CareerError::DuplicateCareer,
        WorkScheduleError::InvalidWindow => CareerError::InvalidWindow,
        WorkScheduleError::UnknownSim => CareerError::UnknownSim(sim_id),
        WorkScheduleError::UnknownWorkDefinition | WorkScheduleError::WorkDefinitionMismatch => {
            CareerError::WorkDefinitionMismatch
        }
        WorkScheduleError::DuplicateSchedule | WorkScheduleError::CapacityExceeded => {
            CareerError::WorkDefinitionMismatch
        }
        WorkScheduleError::TerminalStatus => CareerError::WorkDefinitionMismatch,
    })?;
    trace.push(TraceEvent {
        tick: world.time.tick,
        name: "career_changed",
        value: sim_id.0,
    });
    trace.push(TraceEvent {
        tick: world.time.tick,
        name: "career_new_work_unit",
        value: definition.work_unit_id.0,
    });
    Ok(schedule_id)
}

/// Next start of a daily work window at `start_hour` (0..24) at or after
/// `tick`. If the tick is exactly at the window start, it starts now.
pub fn next_work_window_start(tick: Tick, start_hour: u64) -> Tick {
    debug_assert!(start_hour < 24);
    let target = start_hour * 60 * 60 * crate::TICKS_PER_SECOND;
    let day = tick.0 / crate::TICKS_PER_DAY;
    let seconds = tick.0 % crate::TICKS_PER_DAY;
    if seconds <= target {
        Tick(day * crate::TICKS_PER_DAY + target)
    } else {
        Tick((day + 1) * crate::TICKS_PER_DAY + target)
    }
}

/// Whether the Sim already has a schedule whose work day is `day`.
///
/// Terminal schedules (completed/missed/interrupted/unavailable) still count:
/// the bounded policy assigns one work block per Sim per day.
pub fn has_work_for_day(context: &SimulationContext, sim_id: SimId, day: u64) -> bool {
    context.work_schedules.values().any(|schedule| {
        schedule.sim_id == sim_id && schedule.start_tick.0 / crate::TICKS_PER_DAY == day
    })
}

const fn default_career_candidates() -> usize {
    AUTONOMOUS_CAREER_CANDIDATE_CAPACITY
}

const fn default_career_assignments() -> usize {
    1
}

const fn default_career_duration() -> u64 {
    1
}

const fn default_career_day_start_hour() -> u64 {
    AUTONOMOUS_CAREER_DEFAULT_DAY_START_HOUR
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AutonomousCareerConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_career_candidates")]
    pub max_candidates_per_step: usize,
    #[serde(default = "default_career_assignments")]
    pub max_assignments_per_step: usize,
    #[serde(default = "default_career_duration")]
    pub schedule_duration_ticks: u64,
    /// Use the authored catalog instead of the first configured work
    /// definition. Default preserves the legacy TASK-077/single-definition
    /// behaviour for existing configs and fixtures.
    #[serde(default)]
    pub use_catalog: bool,
    /// Hour (0..24) at which a catalog work block starts each day.
    #[serde(default = "default_career_day_start_hour")]
    pub day_start_hour: u64,
}

impl Default for AutonomousCareerConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            max_candidates_per_step: default_career_candidates(),
            max_assignments_per_step: default_career_assignments(),
            schedule_duration_ticks: default_career_duration(),
            use_catalog: false,
            day_start_hour: default_career_day_start_hour(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutonomousCareerError {
    InvalidConfiguration,
    NoWorkDefinition,
    Work(WorkScheduleError),
    Career(CareerError),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutonomousCareerOutcome {
    Assigned {
        sim_id: SimId,
        career_id: CareerId,
        work_unit_id: WorkUnitId,
        schedule_id: ScheduleId,
    },
    AlreadyAssigned,
    Rejected(AutonomousCareerError),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AutonomousCareerReport {
    pub candidates_considered: usize,
    pub assignment_attempts: usize,
    pub assigned: usize,
    pub rejected: usize,
    pub outcomes: Vec<AutonomousCareerOutcome>,
}

/// Bounded catalog policy: one work block per eligible Sim per local day,
/// starting at `day_start_hour`, with the catalog's own definition/wage.
/// Sims with an active schedule or any schedule already started today are
/// skipped; an old assignment from a previous day is replaced before the new
/// block. Candidate and assignment budgets are enforced in canonical order.
fn advance_autonomous_career_catalog(
    world: &WorldState,
    context: &mut SimulationContext,
    config: &AutonomousCareerConfig,
    report: &mut AutonomousCareerReport,
) {
    let decision_tick = context.autonomous_decision_tick.unwrap_or(world.time.tick);
    let day = decision_tick.0 / crate::TICKS_PER_DAY;
    let start = next_work_window_start(decision_tick, config.day_start_hour);
    let completion = Tick(start.0.saturating_add(config.schedule_duration_ticks));
    let mut candidate_ids: Vec<_> = world.sims.iter().map(|sim| sim.id).collect();
    candidate_ids.sort_unstable();
    candidate_ids.truncate(config.max_candidates_per_step);

    for sim_id in candidate_ids {
        report.candidates_considered = report.candidates_considered.saturating_add(1);
        if !is_live_policy_eligible(world, context, sim_id) {
            continue;
        }
        let has_active = context.work_schedules.values().any(|schedule| {
            schedule.sim_id == sim_id
                && matches!(schedule.status, WorkStatus::Scheduled | WorkStatus::Running)
        });
        if has_active || has_work_for_day(context, sim_id, day) {
            report
                .outcomes
                .push(AutonomousCareerOutcome::AlreadyAssigned);
            continue;
        }
        if report.assignment_attempts >= config.max_assignments_per_step {
            break;
        }
        report.assignment_attempts = report.assignment_attempts.saturating_add(1);
        // Preserve an existing assignment's career: the catalog only picks a
        // career for Sims without one. Otherwise a player-chosen profession
        // would be silently replaced by the per-Sim catalog pick once the
        // current block ends (TASK-126 review F-1).
        let definition = match context.work_assignments.get(&sim_id).copied() {
            Some(career_id) => match career_definition(career_id) {
                Some(definition) => definition,
                None => {
                    report.rejected = report.rejected.saturating_add(1);
                    report.outcomes.push(AutonomousCareerOutcome::Rejected(
                        AutonomousCareerError::Career(CareerError::UnknownCareer(career_id)),
                    ));
                    continue;
                }
            },
            None => CAREER_CATALOG[(sim_id.0 as usize) % CAREER_CATALOG.len()],
        };
        // Check capacity before removing the old assignment so a rejected
        // daily block cannot leave the Sim unassigned.
        if context.work_schedules.len() >= WORK_SCHEDULE_CAPACITY
            || context
                .due_work
                .values()
                .map(|ids| ids.len())
                .sum::<usize>()
                >= WORK_SCHEDULE_CAPACITY
        {
            report.rejected = report.rejected.saturating_add(1);
            report.outcomes.push(AutonomousCareerOutcome::Rejected(
                AutonomousCareerError::Work(WorkScheduleError::CapacityExceeded),
            ));
            continue;
        }
        if let Err(error) = ensure_career_definition(context, definition) {
            report.rejected = report.rejected.saturating_add(1);
            report.outcomes.push(AutonomousCareerOutcome::Rejected(
                AutonomousCareerError::Career(error),
            ));
            continue;
        }
        // Replace the previous assignment (if any) with a fresh daily block for
        // the same career; the branch above guarantees no schedule today.
        context.work_assignments.remove(&sim_id);
        match assign_career_and_schedule(
            world,
            context,
            sim_id,
            WorkDefinition {
                career_id: definition.id,
                work_unit_id: definition.work_unit_id,
            },
            start,
            completion,
        ) {
            Ok(schedule_id) => {
                report.assigned = report.assigned.saturating_add(1);
                report.outcomes.push(AutonomousCareerOutcome::Assigned {
                    sim_id,
                    career_id: definition.id,
                    work_unit_id: definition.work_unit_id,
                    schedule_id,
                });
            }
            Err(error) => {
                report.rejected = report.rejected.saturating_add(1);
                report.outcomes.push(AutonomousCareerOutcome::Rejected(
                    AutonomousCareerError::Work(error),
                ));
            }
        }
    }
}

/// Applies the bounded career policy in canonical world order.
pub fn advance_autonomous_career_system(
    world: &mut WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
) {
    let config = context.autonomous_career.clone();
    let report = advance_autonomous_career_system_with_config(world, context, &config);
    if config.enabled {
        trace.push(TraceEvent {
            tick: world.time.tick,
            name: "autonomous_career_assigned",
            value: report.assigned as u64,
        });
        trace.push(TraceEvent {
            tick: world.time.tick,
            name: "autonomous_career_rejected",
            value: report.rejected as u64,
        });
    }
}

pub fn advance_autonomous_career_system_with_config(
    world: &WorldState,
    context: &mut SimulationContext,
    config: &AutonomousCareerConfig,
) -> AutonomousCareerReport {
    let mut report = AutonomousCareerReport::default();
    if !config.enabled {
        return report;
    }
    if config.max_candidates_per_step > AUTONOMOUS_CAREER_CANDIDATE_CAPACITY
        || config.max_assignments_per_step > AUTONOMOUS_CAREER_ASSIGNMENT_CAPACITY
        || config.schedule_duration_ticks == 0
        || config.schedule_duration_ticks > AUTONOMOUS_CAREER_SCHEDULE_DURATION_CAPACITY
        || (config.use_catalog && config.day_start_hour >= 24)
    {
        report.rejected = 1;
        report.outcomes.push(AutonomousCareerOutcome::Rejected(
            AutonomousCareerError::InvalidConfiguration,
        ));
        return report;
    }
    if config.use_catalog {
        advance_autonomous_career_catalog(world, context, config, &mut report);
        return report;
    }

    let Some(definition) = context
        .work_definitions
        .values()
        .min_by_key(|definition| (definition.career_id, definition.work_unit_id))
        .copied()
    else {
        report.rejected = 1;
        report.outcomes.push(AutonomousCareerOutcome::Rejected(
            AutonomousCareerError::NoWorkDefinition,
        ));
        return report;
    };
    let decision_tick = context.autonomous_decision_tick.unwrap_or(world.time.tick);

    // Canonical candidate order regardless of stored Sim order (TASK-111):
    // the previous stored-order iteration contradicted this function's
    // documented canonical-order contract.
    let mut candidate_ids: Vec<_> = world.sims.iter().map(|sim| sim.id).collect();
    candidate_ids.sort_unstable();
    candidate_ids.truncate(config.max_candidates_per_step);

    for sim_id in candidate_ids {
        report.candidates_considered = report.candidates_considered.saturating_add(1);
        if !is_live_policy_eligible(world, context, sim_id) {
            continue;
        }
        if context.work_assignments.contains_key(&sim_id) {
            report
                .outcomes
                .push(AutonomousCareerOutcome::AlreadyAssigned);
            continue;
        }
        if report.assignment_attempts >= config.max_assignments_per_step {
            break;
        }
        report.assignment_attempts = report.assignment_attempts.saturating_add(1);
        let completion_tick = decision_tick
            .0
            .saturating_add(config.schedule_duration_ticks);
        match assign_career_and_schedule(
            world,
            context,
            sim_id,
            definition,
            decision_tick,
            Tick(completion_tick),
        ) {
            Ok(schedule_id) => {
                report.assigned = report.assigned.saturating_add(1);
                report.outcomes.push(AutonomousCareerOutcome::Assigned {
                    sim_id,
                    career_id: definition.career_id,
                    work_unit_id: definition.work_unit_id,
                    schedule_id,
                });
            }
            Err(error) => {
                report.rejected = report.rejected.saturating_add(1);
                report.outcomes.push(AutonomousCareerOutcome::Rejected(
                    AutonomousCareerError::Work(error),
                ));
            }
        }
    }
    report
}
