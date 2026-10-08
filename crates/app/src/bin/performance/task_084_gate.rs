use replatform_persistence::{decode, encode, restore, snapshot};
use replatform_simulation::WorldState;
use replatform_simulation::{
    advance_activity_system, advance_autonomous_career_system, advance_autonomous_policy_system,
    advance_work_system, assign_career, demo_world, register_work_definition,
    schedule_background_event, schedule_work, validate_work_state, ActivityLevel, ActivityState,
    CareerId, GameTime, Scheduler, SimId, SimulationContext, SimulationPhase, SimulationSeed,
    SimulationTrace, Tick, WorkCounters, WorkDefinition, WorkSchedule, WorkStatus, WorkUnitId,
    TICKS_PER_DAY,
};
use std::time::Instant;

const TASK_084_VERSION: u8 = 1;
const DEFAULT_SEED: u64 = 42;
const TASK_084_SIMS: u64 = 100;
const TASK_084_DAYS: u64 = 365;
const TASK_084_CHECKPOINT_DAY: u64 = TASK_084_DAYS / 2;
const TASK_084_ACTIVE: u64 = 16;
const TASK_084_NEAR: u64 = 16;
const TASK_084_BACKGROUND: u64 = TASK_084_SIMS - TASK_084_ACTIVE - TASK_084_NEAR;
const TASK_084_PROFILE: &str = "100-sim-year-fast-forward-v1";
const TASK_084_SYSTEMS: &str = "autonomous_policy,autonomous_career,activity,work,population";
const TASK_084_MEASUREMENT_MODE: &str = "host_wall_clock_semantic_daily_fast_forward";

struct Task084Run {
    world: WorldState,
    context: SimulationContext,
    trace: SimulationTrace,
}

#[derive(Clone, Debug)]
struct Task084Result {
    final_save: Vec<u8>,
    checkpoint_save_bytes: usize,
    counters: WorkCounters,
    invariant_violations: u64,
    final_sims: usize,
    final_tick: u64,
    work_schedules: usize,
    work_terminal: usize,
    work_effects: usize,
    elapsed_micros: u128,
}

fn task_084_scheduler() -> Scheduler {
    Scheduler::default()
        .with_phase_system(SimulationPhase::Autonomy, advance_autonomous_policy_system)
        .with_phase_system(SimulationPhase::Autonomy, advance_autonomous_career_system)
        .with_phase_system(SimulationPhase::Background, advance_activity_system)
        .with_phase_system(SimulationPhase::Background, advance_work_system)
        .with_phase_system(
            SimulationPhase::Background,
            replatform_simulation::advance_population_system,
        )
}

fn task_084_build(seed: u64) -> Result<Task084Run, String> {
    let mut world = demo_world();
    let template = world.sims[0].clone();
    world.sims.clear();
    let mut context = SimulationContext::new(SimulationSeed(seed));
    register_work_definition(
        &mut context,
        WorkDefinition {
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
        },
    )
    .map_err(|error| format!("work definition setup failed: {error:?}"))?;

    let mut next_schedule_id = 1;
    for (count, level) in [
        (TASK_084_ACTIVE, ActivityLevel::Active),
        (TASK_084_NEAR, ActivityLevel::NearBackground),
        (TASK_084_BACKGROUND, ActivityLevel::Background),
    ] {
        for _ in 0..count {
            let id = SimId(world.sims.len() as u64 + 1);
            let mut sim = template.clone();
            sim.id = id;
            world.sims.push(sim);
            context.activities.insert(
                id,
                ActivityState {
                    level,
                    next_due_tick: Some(Tick(0)),
                },
            );
            if level != ActivityLevel::Background {
                context
                    .due_activities
                    .entry(Tick(0))
                    .or_default()
                    .insert(id);
            }
            if level == ActivityLevel::Background {
                schedule_background_event(&world, &mut context, id, Tick(0));
            }
            assign_career(&world, &mut context, id, CareerId(1))
                .map_err(|error| format!("career setup failed for Sim {}: {error:?}", id.0))?;
            schedule_work(
                &world,
                &mut context,
                WorkSchedule::new(
                    replatform_simulation::ScheduleId(next_schedule_id),
                    id,
                    CareerId(1),
                    WorkUnitId(1),
                    Tick(0),
                    Tick(1),
                ),
            )
            .map_err(|error| format!("work schedule setup failed for Sim {}: {error:?}", id.0))?;
            next_schedule_id += 1;
        }
    }
    Ok(Task084Run {
        world,
        context,
        trace: SimulationTrace::default(),
    })
}

fn task_084_advance_days(run: &mut Task084Run, first_day: u64, end_day: u64) -> Result<(), String> {
    let scheduler = task_084_scheduler();
    for day in first_day..end_day {
        let target = Tick((day + 1).saturating_mul(TICKS_PER_DAY));
        scheduler
            .advance_to(
                &mut run.world,
                &mut run.context,
                &mut run.trace,
                GameTime::new(target),
            )
            .map_err(|error| format!("scheduler failed at day {}: {error:?}", day + 1))?;
    }
    Ok(())
}

fn task_084_finish(
    run: Task084Run,
    checkpoint_save_bytes: usize,
    elapsed_micros: u128,
) -> Result<Task084Result, String> {
    let counters = run.trace.work_counters().clone();
    let invariant_violations = u64::from(validate_work_state(&run.world, &run.context).is_err())
        + u64::from(counters.historical_entities_visited > 0);
    let final_sims = run.world.sims.len();
    let final_tick = run.world.time.tick.0;
    let work_schedules = run.context.work_schedules.len();
    let work_terminal = run
        .context
        .work_schedules
        .values()
        .filter(|schedule| !matches!(schedule.status, WorkStatus::Scheduled | WorkStatus::Running))
        .count();
    let work_effects = run.context.work_effects.len();
    let final_save = encode(snapshot(&run.world, &run.context, None, None))
        .map_err(|error| format!("final save encoding failed: {error:?}"))?;
    Ok(Task084Result {
        final_save,
        checkpoint_save_bytes,
        counters,
        invariant_violations,
        final_sims,
        final_tick,
        work_schedules,
        work_terminal,
        work_effects,
        elapsed_micros,
    })
}

fn task_084_full(seed: u64, started: Instant) -> Result<Task084Result, String> {
    let mut run = task_084_build(seed)?;
    task_084_advance_days(&mut run, 0, TASK_084_DAYS)?;
    task_084_finish(run, 0, started.elapsed().as_micros())
}

fn task_084_continuation(seed: u64, started: Instant) -> Result<Task084Result, String> {
    let mut run = task_084_build(seed)?;
    task_084_advance_days(&mut run, 0, TASK_084_CHECKPOINT_DAY)?;
    let checkpoint_bytes = encode(snapshot(&run.world, &run.context, None, None))
        .map_err(|error| format!("checkpoint encoding failed: {error:?}"))?;
    let restored = restore(
        decode(&checkpoint_bytes)
            .map_err(|error| format!("checkpoint decoding failed: {error:?}"))?,
    )
    .map_err(|error| format!("checkpoint restore failed: {error:?}"))?;
    let restored_checkpoint = encode(snapshot(&restored.world, &restored.context, None, None))
        .map_err(|error| format!("restored checkpoint encoding failed: {error:?}"))?;
    if restored_checkpoint != checkpoint_bytes {
        return Err("checkpoint roundtrip changed the canonical saved state".to_owned());
    }
    run.world = restored.world;
    run.context = restored.context;
    task_084_advance_days(&mut run, TASK_084_CHECKPOINT_DAY, TASK_084_DAYS)?;
    task_084_finish(run, checkpoint_bytes.len(), started.elapsed().as_micros())
}

fn task_084_manifest_line(seed: u64) -> String {
    format!(
        "scenario_version={} source_task=TASK-084 profile={} seed={} sims={} active={} near_background={} background={} days={} horizon_ticks={} checkpoint_day={} systems={} measurement_mode={} runtime_production=unverified elapsed_policy=observation_only active_work_growth_policy=unchanged_across_synthetic_historical_summary save_bytes=measured queue_peak=unavailable peak_memory=unavailable full_fixed_tick_execution=unsupported",
        TASK_084_VERSION,
        TASK_084_PROFILE,
        seed,
        TASK_084_SIMS,
        TASK_084_ACTIVE,
        TASK_084_NEAR,
        TASK_084_BACKGROUND,
        TASK_084_DAYS,
        TASK_084_DAYS.saturating_mul(TICKS_PER_DAY),
        TASK_084_CHECKPOINT_DAY,
        TASK_084_SYSTEMS,
        TASK_084_MEASUREMENT_MODE,
    )
}

fn task_084_gate_passes(
    profile_valid: bool,
    repeat_equal: bool,
    continuation_equal: bool,
    growth_equal: bool,
    invariant_violations: u64,
) -> bool {
    profile_valid && repeat_equal && continuation_equal && growth_equal && invariant_violations == 0
}

fn run_task_084(seed: u64, assert_gate: bool) -> Result<(), String> {
    let started = Instant::now();
    let uninterrupted = task_084_full(seed, started)?;
    let checkpoint_started = Instant::now();
    let continued = task_084_continuation(seed, checkpoint_started)?;
    let repeat_started = Instant::now();
    let repeated = task_084_full(seed, repeat_started)?;
    let growth_baseline = super::scenario(
        TASK_084_ACTIVE,
        TASK_084_NEAR,
        TASK_084_BACKGROUND,
        0,
        1,
        seed,
        super::DEFAULT_SAMPLE_TICKS,
    );
    let growth_historical = super::scenario(
        TASK_084_ACTIVE,
        TASK_084_NEAR,
        TASK_084_BACKGROUND,
        1_000_000,
        1,
        seed,
        super::DEFAULT_SAMPLE_TICKS,
    );
    let growth_equal = growth_baseline.counters == growth_historical.counters
        && growth_baseline.active_entities_visited == growth_historical.active_entities_visited
        && growth_baseline.invariant_violations == 0
        && growth_historical.invariant_violations == 0;
    let continuation_equal = uninterrupted.final_save == continued.final_save;
    let repeat_equal = uninterrupted.final_save == repeated.final_save;
    let invariants = uninterrupted.invariant_violations
        + continued.invariant_violations
        + repeated.invariant_violations;
    let expected_tick = TASK_084_DAYS.saturating_mul(TICKS_PER_DAY);
    let profile_valid = uninterrupted.final_sims == TASK_084_SIMS as usize
        && continued.final_sims == TASK_084_SIMS as usize
        && repeated.final_sims == TASK_084_SIMS as usize
        && uninterrupted.final_tick == expected_tick
        && continued.final_tick == expected_tick
        && repeated.final_tick == expected_tick
        && uninterrupted.counters.activity_entity_lookups >= TASK_084_ACTIVE + TASK_084_NEAR
        && uninterrupted.counters.trace_events_emitted >= TASK_084_SIMS;
    println!("{}", task_084_manifest_line(seed));
    println!(
        "profile_valid={} equal_seed_repeat={} checkpoint_continuation_equal={} synthetic_historical_growth_equal={} invariant_violations={} uninterrupted_elapsed_micros={} continuation_elapsed_micros={} repeat_elapsed_micros={} checkpoint_save_bytes={} final_save_bytes={} activity_lookups={} trace_events={} action_active_visits={} action_near_visits={} action_background_visits={} historical_visits={} growth_baseline_action_active_visits={} growth_historical_action_active_visits={} work_schedules={} work_terminal={} work_effects={}",
        profile_valid, repeat_equal, continuation_equal, growth_equal, invariants,
        uninterrupted.elapsed_micros, continued.elapsed_micros, repeated.elapsed_micros,
        continued.checkpoint_save_bytes, uninterrupted.final_save.len(),
        uninterrupted.counters.activity_entity_lookups,
        uninterrupted.counters.trace_events_emitted,
        uninterrupted.counters.active_entities_visited,
        uninterrupted.counters.near_background_entities_visited,
        uninterrupted.counters.background_entities_visited,
        uninterrupted.counters.historical_entities_visited,
        growth_baseline.active_entities_visited,
        growth_historical.active_entities_visited,
        uninterrupted.work_schedules,
        uninterrupted.work_terminal,
        uninterrupted.work_effects,
    );
    if assert_gate
        && !task_084_gate_passes(
            profile_valid,
            repeat_equal,
            continuation_equal,
            growth_equal,
            invariants,
        )
    {
        return Err("TASK-084 deterministic/invariant gate failed".to_owned());
    }
    Ok(())
}

fn parse_task_084_args(args: &[String]) -> Result<Option<(u64, bool)>, String> {
    if !args.iter().any(|argument| argument == "--task-084-local") {
        return Ok(None);
    }
    let mut seed = DEFAULT_SEED;
    let mut assert_gate = false;
    let mut iter = args.iter();
    while let Some(argument) = iter.next() {
        match argument.as_str() {
            "--task-084-local" => {}
            "--seed" => {
                seed = iter
                    .next()
                    .ok_or_else(|| "--seed requires a value".to_owned())?
                    .parse()
                    .map_err(|_| "--seed requires an unsigned integer".to_owned())?;
            }
            "--assert" => assert_gate = true,
            unknown => return Err(format!("unsupported TASK-084 argument: {unknown}")),
        }
    }
    Ok(Some((seed, assert_gate)))
}

pub fn run_if_requested(args: &[String]) -> Result<bool, String> {
    match parse_task_084_args(args)? {
        Some((seed, assert_gate)) => run_task_084(seed, assert_gate).map(|()| true),
        None => Ok(false),
    }
}

#[cfg(test)]
#[path = "task_084_gate_tests.rs"]
mod tests;
