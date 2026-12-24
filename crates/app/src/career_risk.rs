use replatform_persistence::{decode, encode, restore, snapshot, SaveError};
use replatform_simulation::{
    account_balance, advance_autonomous_career_system, advance_work_system, demo_world,
    open_account, register_work_definition, register_work_income, validate_economy_state,
    validate_work_state, AutonomousCareerConfig, CareerId, EconomicEventKey, HouseholdId, Money,
    Scheduler, Sim, SimId, SimulationContext, SimulationPhase, SimulationSeed, SimulationTrace,
    WorkDefinition, WorkStatus, WorkUnitId, WorldState,
};

pub const CAREER_RISK_MAX_SIMS: usize = 500;
const CAREER_RISK_CANDIDATE_BUDGET: usize = 64;
const CAREER_RISK_ASSIGNMENT_BUDGET: usize = 16;
const CAREER_RISK_SCHEDULE_DURATION: u64 = 2;
const CAREER_RISK_STEPS: usize = 10;
const CAREER_RISK_SAVE_SPLIT: usize = 5;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutonomousCareerRiskReport {
    pub sim_count: usize,
    pub assigned: usize,
    pub completed: usize,
    pub income_events: usize,
    pub balance: Money,
    pub due_entries: usize,
    pub applied_transitions: usize,
    pub effects: usize,
    pub continuation_equal: bool,
    pub invariant_violations: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AutonomousCareerRiskError {
    InvalidSimCount,
    Save(SaveError),
}

/// Runs the explicit bounded enabled-career risk fixture.
pub fn run_autonomous_career_risk_scenario(
    sim_count: usize,
    seed: u64,
) -> Result<AutonomousCareerRiskReport, AutonomousCareerRiskError> {
    if sim_count == 0 || sim_count > CAREER_RISK_MAX_SIMS {
        return Err(AutonomousCareerRiskError::InvalidSimCount);
    }
    let (world, context) = build_fixture(sim_count, seed);
    let (mut continuous_world, mut continuous_context) = clone_fixture(&world, &context);
    let (mut continued_world, mut continued_context) = clone_fixture(&world, &context);
    let mut continuous_trace = SimulationTrace::default();
    let mut continued_trace = SimulationTrace::default();

    advance_steps(
        &mut continuous_world,
        &mut continuous_context,
        &mut continuous_trace,
        CAREER_RISK_STEPS,
    );
    advance_steps(
        &mut continued_world,
        &mut continued_context,
        &mut continued_trace,
        CAREER_RISK_SAVE_SPLIT,
    );
    let restored = restore(
        decode(
            &encode(snapshot(&continued_world, &continued_context, None, None))
                .map_err(AutonomousCareerRiskError::Save)?,
        )
        .map_err(AutonomousCareerRiskError::Save)?,
    )
    .map_err(AutonomousCareerRiskError::Save)?;
    continued_world = restored.world;
    continued_context = restored.context;
    advance_steps(
        &mut continued_world,
        &mut continued_context,
        &mut continued_trace,
        CAREER_RISK_STEPS - CAREER_RISK_SAVE_SPLIT,
    );

    let continuation_equal = continuous_world == continued_world
        && continuous_context.snapshot() == continued_context.snapshot();
    Ok(build_report(
        &continuous_world,
        &continuous_context,
        continuation_equal,
    ))
}

fn build_fixture(sim_count: usize, seed: u64) -> (WorldState, SimulationContext) {
    let mut world = demo_world();
    let template = world.sims[0].clone();
    world.sims = (1..=sim_count)
        .map(|id| Sim {
            id: SimId(id as u64),
            ..template.clone()
        })
        .collect();
    let mut context = SimulationContext::new(SimulationSeed(seed));
    register_work_definition(
        &mut context,
        WorkDefinition {
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
        },
    )
    .expect("fixture work definition must be unique");
    open_account(&world, &mut context, HouseholdId(1), Money(0))
        .expect("fixture household must have an account");
    register_work_income(&mut context, WorkUnitId(1), Money(100))
        .expect("fixture wage must be positive");
    context.autonomous_career = AutonomousCareerConfig {
        enabled: true,
        max_candidates_per_step: CAREER_RISK_CANDIDATE_BUDGET,
        max_assignments_per_step: CAREER_RISK_ASSIGNMENT_BUDGET,
        schedule_duration_ticks: CAREER_RISK_SCHEDULE_DURATION,
        ..Default::default()
    };
    (world, context)
}

fn clone_fixture(
    world: &WorldState,
    context: &SimulationContext,
) -> (WorldState, SimulationContext) {
    (
        world.clone(),
        SimulationContext::from_snapshot(context.snapshot()),
    )
}

fn advance_steps(
    world: &mut WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
    steps: usize,
) {
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Autonomy, advance_autonomous_career_system)
        .with_phase_system(SimulationPhase::Background, advance_work_system);
    for _ in 0..steps {
        scheduler.step(world, context, trace);
    }
}

fn build_report(
    world: &WorldState,
    context: &SimulationContext,
    continuation_equal: bool,
) -> AutonomousCareerRiskReport {
    let invariant_violations = usize::from(validate_work_state(world, context).is_err())
        + usize::from(validate_economy_state(world, context).is_err());
    AutonomousCareerRiskReport {
        sim_count: world.sims.len(),
        assigned: context.work_assignments.len(),
        completed: context
            .work_schedules
            .values()
            .filter(|schedule| schedule.status == WorkStatus::Completed)
            .count(),
        income_events: context
            .economy
            .applied_events
            .keys()
            .filter(|key| matches!(key, EconomicEventKey::WorkCompletion(_)))
            .count(),
        balance: account_balance(context, HouseholdId(1)),
        due_entries: context
            .due_work
            .values()
            .map(std::collections::BTreeSet::len)
            .sum(),
        applied_transitions: context.applied_work_transitions.len(),
        effects: context.work_effects.len(),
        continuation_equal,
        invariant_violations,
    }
}
