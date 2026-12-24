use crate::{build_alpha_neighborhood, AlphaNeighborhoodError, AlphaNeighborhoodManifest};
use replatform_persistence::{decode, encode, restore, snapshot, SaveError};
use replatform_simulation::{
    account_balance, advance_autonomous_career_system, advance_work_system, interrupt_work,
    open_account, register_work_definition, register_work_income, schedule_work,
    validate_economy_state, validate_work_state, AutonomousCareerConfig, CareerId, EconomicError,
    EconomicTransaction, HouseholdId, Money, ScheduleId, Scheduler, SimId, SimulationContext,
    SimulationPhase, SimulationTrace, Tick, WorkDefinition, WorkSchedule, WorkScheduleError,
    WorkStatus, WorkUnitId, WorldState,
};
use std::collections::BTreeMap;

pub const CAREER_ECONOMY_ALPHA_SIM_COUNT: usize = 10;
pub const CAREER_ECONOMY_ALPHA_ASSIGNMENT_COUNT: usize = 4;

const CAREER_ECONOMY_ALPHA_WORK_TICKS: u64 = 2;
const CAREER_ECONOMY_ALPHA_STEPS: usize = 3;
const CAREER_ECONOMY_ALPHA_POST_SETTLEMENT_CONTINUATION_STEPS: usize = 1;
const CAREER_ECONOMY_ALPHA_INCOME: Money = Money(250);
const CAREER_ECONOMY_ALPHA_WORK_UNIT: WorkUnitId = WorkUnitId(1);
const CAREER_ECONOMY_ALPHA_CAREER: CareerId = CareerId(1);
const CAREER_ECONOMY_ALPHA_INTERRUPTED_SCHEDULE: ScheduleId = ScheduleId(5);
const CAREER_ECONOMY_ALPHA_UNAVAILABLE_SCHEDULE: ScheduleId = ScheduleId(6);
const CAREER_ECONOMY_ALPHA_MISSING_WORK_UNIT: WorkUnitId = WorkUnitId(2);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CareerEconomyAlphaReport {
    pub seed: u64,
    pub sim_count: usize,
    pub assigned_sims: Vec<SimId>,
    pub completed_schedules: usize,
    pub interrupted_schedules: usize,
    pub unavailable_schedules: usize,
    pub income_events: usize,
    pub income_transactions: Vec<EconomicTransaction>,
    pub household_balances: BTreeMap<HouseholdId, Money>,
    pub total_income: Money,
    pub duplicate_processing_is_idempotent: bool,
    pub pre_settlement_continuation_equal: bool,
    pub post_settlement_restore_equal: bool,
    pub post_settlement_continuation_equal: bool,
    pub work_state_valid: bool,
    pub economy_state_valid: bool,
}

struct CareerEconomyAlphaEvidence {
    income_transactions: Vec<EconomicTransaction>,
    income_events: usize,
    total_income: Money,
    household_balances: BTreeMap<HouseholdId, Money>,
    duplicate_processing_is_idempotent: bool,
    pre_settlement_continuation_equal: bool,
    post_settlement_restore_equal: bool,
    post_settlement_continuation_equal: bool,
}

#[derive(Debug)]
pub enum CareerEconomyAlphaError {
    Neighborhood(AlphaNeighborhoodError),
    Persistence(SaveError),
    Economic(EconomicError),
    Work(WorkScheduleError),
    InvalidFixtureState(&'static str),
}

/// Runs the opt-in 10-Sim career/economy fixture without changing the default runtime.
pub fn run_career_economy_alpha_scenario(
    seed: u64,
) -> Result<CareerEconomyAlphaReport, CareerEconomyAlphaError> {
    let (world, context) = build_fixture(seed)?;
    let (mut continuous_world, mut continuous_context) = clone_fixture(&world, &context);
    let (mut resumed_world, mut resumed_context) = clone_fixture(&world, &context);
    let mut continuous_trace = SimulationTrace::default();
    let mut resumed_trace = SimulationTrace::default();

    let continuous_scheduler = build_scheduler();
    continuous_scheduler.step(
        &mut continuous_world,
        &mut continuous_context,
        &mut continuous_trace,
    );
    continuous_context.autonomous_career.enabled = false;
    advance_steps(
        &continuous_scheduler,
        &mut continuous_world,
        &mut continuous_context,
        &mut continuous_trace,
        CAREER_ECONOMY_ALPHA_STEPS - 1,
    );

    resumed_scheduler_step(&mut resumed_world, &mut resumed_context, &mut resumed_trace);
    resumed_context.autonomous_career.enabled = false;
    let save_bytes = encode(snapshot(&resumed_world, &resumed_context, None, None))
        .map_err(CareerEconomyAlphaError::Persistence)?;
    let restored = restore(decode(&save_bytes).map_err(CareerEconomyAlphaError::Persistence)?)
        .map_err(CareerEconomyAlphaError::Persistence)?;
    resumed_world = restored.world;
    resumed_context = restored.context;
    let resumed_scheduler = build_scheduler();
    advance_steps(
        &resumed_scheduler,
        &mut resumed_world,
        &mut resumed_context,
        &mut resumed_trace,
        CAREER_ECONOMY_ALPHA_STEPS - 1,
    );

    let pre_settlement_continuation_equal = continuous_world == resumed_world
        && continuous_context.snapshot() == resumed_context.snapshot();
    let income_transactions = work_income_transactions(&resumed_context);
    let income_events = resumed_context
        .economy
        .applied_events
        .keys()
        .filter(|key| {
            matches!(
                key,
                replatform_simulation::EconomicEventKey::WorkCompletion(_)
            )
        })
        .count();
    let total_income = income_transactions
        .iter()
        .fold(0_u64, |total, transaction| {
            total.saturating_add(transaction.amount.0)
        });
    let household_balances = resumed_world
        .households
        .iter()
        .map(|household| {
            (
                household.id,
                account_balance(&resumed_context, household.id),
            )
        })
        .collect();

    let (duplicate_schedule_id, duplicate_completion_tick) = resumed_context
        .work_schedules
        .values()
        .find(|schedule| schedule.status == WorkStatus::Completed)
        .map(|schedule| (schedule.id, schedule.completion_tick))
        .ok_or(CareerEconomyAlphaError::InvalidFixtureState(
            "fixture has no completed schedule to replay",
        ))?;
    resumed_context
        .due_work
        .entry(duplicate_completion_tick)
        .or_default()
        .insert(duplicate_schedule_id);

    let economy_before_duplicate = resumed_context.economy.clone();
    let mut duplicate_trace = SimulationTrace::default();
    advance_work_system(
        &mut resumed_world,
        &mut resumed_context,
        &mut duplicate_trace,
    );
    let duplicate_processing_is_idempotent = resumed_context.economy == economy_before_duplicate;

    let final_save = encode(snapshot(&resumed_world, &resumed_context, None, None))
        .map_err(CareerEconomyAlphaError::Persistence)?;
    let after_settlement =
        restore(decode(&final_save).map_err(CareerEconomyAlphaError::Persistence)?)
            .map_err(CareerEconomyAlphaError::Persistence)?;
    let post_settlement_restore_equal = after_settlement.world == resumed_world
        && after_settlement.context.snapshot() == resumed_context.snapshot();
    let (mut baseline_world, mut baseline_context) =
        clone_fixture(&resumed_world, &resumed_context);
    let (mut restored_world, mut restored_context) =
        (after_settlement.world, after_settlement.context);
    let continuation_scheduler = build_scheduler();
    let mut baseline_trace = SimulationTrace::default();
    let mut restored_trace = SimulationTrace::default();
    advance_steps(
        &continuation_scheduler,
        &mut baseline_world,
        &mut baseline_context,
        &mut baseline_trace,
        CAREER_ECONOMY_ALPHA_POST_SETTLEMENT_CONTINUATION_STEPS,
    );
    advance_steps(
        &continuation_scheduler,
        &mut restored_world,
        &mut restored_context,
        &mut restored_trace,
        CAREER_ECONOMY_ALPHA_POST_SETTLEMENT_CONTINUATION_STEPS,
    );
    let post_settlement_continuation_equal = restored_world == baseline_world
        && restored_context.snapshot() == baseline_context.snapshot();

    Ok(build_report(
        seed,
        &restored_world,
        &restored_context,
        CareerEconomyAlphaEvidence {
            income_transactions,
            income_events,
            total_income: Money(total_income),
            household_balances,
            duplicate_processing_is_idempotent,
            pre_settlement_continuation_equal,
            post_settlement_restore_equal,
            post_settlement_continuation_equal,
        },
    ))
}

fn build_fixture(seed: u64) -> Result<(WorldState, SimulationContext), CareerEconomyAlphaError> {
    let manifest = AlphaNeighborhoodManifest {
        seed,
        household_count: 4,
        ..AlphaNeighborhoodManifest::default()
    };
    let mut fixture =
        build_alpha_neighborhood(manifest).map_err(CareerEconomyAlphaError::Neighborhood)?;
    if fixture.world.sims.len() != CAREER_ECONOMY_ALPHA_SIM_COUNT {
        return Err(CareerEconomyAlphaError::InvalidFixtureState(
            "alpha neighborhood has an unexpected Sim count",
        ));
    }

    register_work_definition(
        &mut fixture.context,
        WorkDefinition {
            career_id: CAREER_ECONOMY_ALPHA_CAREER,
            work_unit_id: CAREER_ECONOMY_ALPHA_WORK_UNIT,
        },
    )
    .map_err(CareerEconomyAlphaError::Work)?;
    for household in &fixture.world.households {
        open_account(&fixture.world, &mut fixture.context, household.id, Money(0))
            .map_err(CareerEconomyAlphaError::Economic)?;
    }
    register_work_income(
        &mut fixture.context,
        CAREER_ECONOMY_ALPHA_WORK_UNIT,
        CAREER_ECONOMY_ALPHA_INCOME,
    )
    .map_err(CareerEconomyAlphaError::Economic)?;
    fixture.context.autonomous_career = AutonomousCareerConfig {
        enabled: true,
        max_candidates_per_step: CAREER_ECONOMY_ALPHA_SIM_COUNT,
        max_assignments_per_step: CAREER_ECONOMY_ALPHA_ASSIGNMENT_COUNT,
        schedule_duration_ticks: CAREER_ECONOMY_ALPHA_WORK_TICKS,
        ..Default::default()
    };

    let interrupted_sim = SimId((CAREER_ECONOMY_ALPHA_ASSIGNMENT_COUNT + 1) as u64);
    schedule_work(
        &fixture.world,
        &mut fixture.context,
        WorkSchedule::new(
            CAREER_ECONOMY_ALPHA_INTERRUPTED_SCHEDULE,
            interrupted_sim,
            CAREER_ECONOMY_ALPHA_CAREER,
            CAREER_ECONOMY_ALPHA_WORK_UNIT,
            Tick(0),
            Tick(CAREER_ECONOMY_ALPHA_WORK_TICKS),
        ),
    )
    .map_err(CareerEconomyAlphaError::Work)?;
    let mut trace = SimulationTrace::default();
    if !interrupt_work(
        &mut fixture.context,
        CAREER_ECONOMY_ALPHA_INTERRUPTED_SCHEDULE,
        &mut trace,
        Tick(0),
    ) {
        return Err(CareerEconomyAlphaError::InvalidFixtureState(
            "fixture interruption did not produce a typed terminal transition",
        ));
    }

    let unavailable_sim = SimId((CAREER_ECONOMY_ALPHA_ASSIGNMENT_COUNT + 2) as u64);
    schedule_work(
        &fixture.world,
        &mut fixture.context,
        WorkSchedule::new(
            CAREER_ECONOMY_ALPHA_UNAVAILABLE_SCHEDULE,
            unavailable_sim,
            CAREER_ECONOMY_ALPHA_CAREER,
            CAREER_ECONOMY_ALPHA_MISSING_WORK_UNIT,
            Tick(0),
            Tick(CAREER_ECONOMY_ALPHA_WORK_TICKS),
        ),
    )
    .map_err(CareerEconomyAlphaError::Work)?;

    Ok((fixture.world, fixture.context))
}

fn build_scheduler() -> Scheduler {
    Scheduler::default()
        .with_phase_system(SimulationPhase::Autonomy, advance_autonomous_career_system)
        .with_phase_system(SimulationPhase::Background, advance_work_system)
}

fn resumed_scheduler_step(
    world: &mut WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
) {
    build_scheduler().step(world, context, trace);
}

fn advance_steps(
    scheduler: &Scheduler,
    world: &mut WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
    steps: usize,
) {
    for _ in 0..steps {
        scheduler.step(world, context, trace);
    }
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

fn work_income_transactions(context: &SimulationContext) -> Vec<EconomicTransaction> {
    context
        .economy
        .transactions
        .values()
        .filter(|transaction| {
            matches!(
                transaction.source,
                replatform_simulation::EconomicSource::WorkCompletion { .. }
            )
        })
        .copied()
        .collect()
}

fn build_report(
    seed: u64,
    world: &WorldState,
    context: &SimulationContext,
    evidence: CareerEconomyAlphaEvidence,
) -> CareerEconomyAlphaReport {
    CareerEconomyAlphaReport {
        seed,
        sim_count: world.sims.len(),
        assigned_sims: context.work_assignments.keys().copied().collect(),
        completed_schedules: context
            .work_schedules
            .values()
            .filter(|schedule| schedule.status == WorkStatus::Completed)
            .count(),
        interrupted_schedules: context
            .work_schedules
            .values()
            .filter(|schedule| schedule.status == WorkStatus::Interrupted)
            .count(),
        unavailable_schedules: context
            .work_schedules
            .values()
            .filter(|schedule| schedule.status == WorkStatus::Unavailable)
            .count(),
        income_events: evidence.income_events,
        income_transactions: evidence.income_transactions,
        household_balances: evidence.household_balances,
        total_income: evidence.total_income,
        duplicate_processing_is_idempotent: evidence.duplicate_processing_is_idempotent,
        pre_settlement_continuation_equal: evidence.pre_settlement_continuation_equal,
        post_settlement_restore_equal: evidence.post_settlement_restore_equal,
        post_settlement_continuation_equal: evidence.post_settlement_continuation_equal,
        work_state_valid: validate_work_state(world, context).is_ok(),
        economy_state_valid: validate_economy_state(world, context).is_ok(),
    }
}
