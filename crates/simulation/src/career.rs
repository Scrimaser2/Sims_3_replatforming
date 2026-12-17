use super::*;
use serde::{Deserialize, Serialize};

pub const AUTONOMOUS_CAREER_CANDIDATE_CAPACITY: usize = 64;
pub const AUTONOMOUS_CAREER_ASSIGNMENT_CAPACITY: usize = 16;
pub const AUTONOMOUS_CAREER_SCHEDULE_DURATION_CAPACITY: u64 = 1_000_000;

const fn default_career_candidates() -> usize {
    AUTONOMOUS_CAREER_CANDIDATE_CAPACITY
}

const fn default_career_assignments() -> usize {
    1
}

const fn default_career_duration() -> u64 {
    1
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
}

impl Default for AutonomousCareerConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            max_candidates_per_step: default_career_candidates(),
            max_assignments_per_step: default_career_assignments(),
            schedule_duration_ticks: default_career_duration(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutonomousCareerError {
    InvalidConfiguration,
    NoWorkDefinition,
    Work(WorkScheduleError),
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
    {
        report.rejected = 1;
        report.outcomes.push(AutonomousCareerOutcome::Rejected(
            AutonomousCareerError::InvalidConfiguration,
        ));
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
