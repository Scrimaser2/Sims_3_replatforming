use replatform_persistence::{
    compact, decode, decode_compacted, encode, encode_compacted, materialize_compacted, restore,
    snapshot, CompactionPolicy, HistoricalSummary, SavePayload,
};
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

const TASK_084_VERSION: u8 = 3;
const DEFAULT_SEED: u64 = 42;
const TASK_084_SIMS: u64 = 100;
const TASK_084_DAYS: u64 = 365;
const TASK_084_CHECKPOINT_DAY: u64 = TASK_084_DAYS / 2;
const TASK_084_ACTIVE: u64 = 16;
const TASK_084_NEAR: u64 = 16;
const TASK_084_BACKGROUND: u64 = TASK_084_SIMS - TASK_084_ACTIVE - TASK_084_NEAR;
const TASK_084_PROFILE: &str = "100-sim-year-fast-forward-v3";
const TASK_084_HISTORY_BASELINE: usize = 0;
const TASK_084_HISTORY_EXPANDED: usize = 1_000_000;
const TASK_084_MIN_ACTIVITY_LOOKUPS: u64 = TASK_084_ACTIVE + TASK_084_NEAR;
const TASK_084_MIN_TRACE_EVENTS: u64 = TASK_084_SIMS;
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

#[derive(Clone, Debug)]
struct Task084GrowthResult {
    retained_summaries: usize,
    materialized_sim_ids: Vec<SimId>,
    counters: WorkCounters,
    compacted_bytes: usize,
    elapsed_micros: u128,
    invariant_violations: u64,
}

fn task_084_semantic_results_equal(first: &Task084Result, second: &Task084Result) -> bool {
    first.final_save == second.final_save
        && first.counters == second.counters
        && first.invariant_violations == second.invariant_violations
        && first.final_sims == second.final_sims
        && first.final_tick == second.final_tick
        && first.work_schedules == second.work_schedules
        && first.work_terminal == second.work_terminal
        && first.work_effects == second.work_effects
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

fn task_084_growth_branch(
    source: &SavePayload,
    expected_sim_ids: &[SimId],
    summary_count: usize,
) -> Result<Task084GrowthResult, String> {
    let started = Instant::now();
    let household = source
        .world
        .sims
        .first()
        .map(|sim| sim.household)
        .ok_or_else(|| "growth source has no active Sims".to_owned())?;
    let first_summary_id = expected_sim_ids
        .last()
        .map(|id| id.0.saturating_add(1))
        .ok_or_else(|| "growth source has no expected Sim IDs".to_owned())?;
    let historical = (0..summary_count)
        .map(|index| HistoricalSummary {
            sim_id: SimId(first_summary_id.saturating_add(index as u64)),
            household,
            activity: ActivityLevel::Historical,
            last_tick: source.world.time.tick,
        })
        .collect();
    let compacted = compact(source, historical, Vec::new(), CompactionPolicy::default())
        .map_err(|error| format!("growth compaction failed: {error:?}"))?;
    if compacted.historical.len() != summary_count {
        return Err(format!(
            "growth compaction retained {} summaries, expected {summary_count}",
            compacted.historical.len()
        ));
    }
    let compacted_bytes = encode_compacted(&compacted)
        .map_err(|error| format!("growth compacted encoding failed: {error:?}"))?;
    drop(compacted);
    let decoded = decode_compacted(&compacted_bytes)
        .map_err(|error| format!("growth compacted decoding failed: {error:?}"))?;
    if decoded.historical.len() != summary_count {
        return Err(format!(
            "growth decode retained {} summaries, expected {summary_count}",
            decoded.historical.len()
        ));
    }
    let retained_summaries = decoded.historical.len();
    let materialized = materialize_compacted(&decoded)
        .map_err(|error| format!("growth materialization failed: {error:?}"))?;
    drop(decoded);
    let compacted_bytes_len = compacted_bytes.len();
    drop(compacted_bytes);
    let mut restored =
        restore(materialized).map_err(|error| format!("growth restore failed: {error:?}"))?;
    let materialized_sim_ids = restored
        .world
        .sims
        .iter()
        .map(|sim| sim.id)
        .collect::<Vec<_>>();
    if materialized_sim_ids != expected_sim_ids {
        return Err("growth materialization changed the active Sim identity set".to_owned());
    }

    // Compaction intentionally omits transient activity queues; rebuild the same fixture queues.
    let activities = restored
        .context
        .activities
        .iter()
        .map(|(id, activity)| (*id, activity.clone()))
        .collect::<Vec<_>>();
    for (id, activity) in activities {
        if activity.level == ActivityLevel::Background {
            if let Some(tick) = activity.next_due_tick {
                schedule_background_event(&restored.world, &mut restored.context, id, tick);
            }
        } else if let Some(tick) = activity.next_due_tick {
            restored
                .context
                .due_activities
                .entry(tick)
                .or_default()
                .insert(id);
        }
    }
    let mut run = Task084Run {
        world: restored.world,
        context: restored.context,
        trace: SimulationTrace::default(),
    };
    task_084_advance_days(&mut run, 0, TASK_084_DAYS)?;
    let counters = run.trace.work_counters().clone();
    let invariant_violations = u64::from(validate_work_state(&run.world, &run.context).is_err());
    Ok(Task084GrowthResult {
        retained_summaries,
        materialized_sim_ids,
        counters,
        compacted_bytes: compacted_bytes_len,
        elapsed_micros: started.elapsed().as_micros(),
        invariant_violations,
    })
}

fn task_084_manifest_line(seed: u64) -> String {
    format!(
        "scenario_version={} source_task=TASK-084 profile={} seed={} sims={} active={} near_background={} background={} days={} horizon_ticks={} checkpoint_day={} systems={} measurement_mode={} growth_boundary=compacted_persistence_v1 historical_summary_counts={},{} min_activity_entity_lookups={} unit=entity_lookups min_trace_events_emitted={} unit=events runtime_production=unverified elapsed_policy=observation_only save_bytes=measured queue_peak=unavailable peak_memory=unavailable full_fixed_tick_execution=unsupported",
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
        TASK_084_HISTORY_BASELINE,
        TASK_084_HISTORY_EXPANDED,
        TASK_084_MIN_ACTIVITY_LOOKUPS,
        TASK_084_MIN_TRACE_EVENTS,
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

fn task_084_resource_thresholds_met(counters: &WorkCounters) -> bool {
    counters.activity_entity_lookups >= TASK_084_MIN_ACTIVITY_LOOKUPS
        && counters.trace_events_emitted >= TASK_084_MIN_TRACE_EVENTS
}

fn run_task_084(seed: u64, assert_gate: bool) -> Result<(), String> {
    let started = Instant::now();
    let uninterrupted = task_084_full(seed, started)?;
    let checkpoint_started = Instant::now();
    let continued = task_084_continuation(seed, checkpoint_started)?;
    let repeat_started = Instant::now();
    let repeated = task_084_full(seed, repeat_started)?;
    let source_run = task_084_build(seed)?;
    let source_payload = snapshot(&source_run.world, &source_run.context, None, None);
    let expected_sim_ids = source_run
        .world
        .sims
        .iter()
        .map(|sim| sim.id)
        .collect::<Vec<_>>();
    let growth_baseline = task_084_growth_branch(
        &source_payload,
        &expected_sim_ids,
        TASK_084_HISTORY_BASELINE,
    )?;
    let growth_expanded = task_084_growth_branch(
        &source_payload,
        &expected_sim_ids,
        TASK_084_HISTORY_EXPANDED,
    )?;
    let continuation_equal = task_084_semantic_results_equal(&uninterrupted, &continued);
    let repeat_equal = task_084_semantic_results_equal(&uninterrupted, &repeated);
    let growth_equal = growth_baseline.retained_summaries == TASK_084_HISTORY_BASELINE
        && growth_expanded.retained_summaries == TASK_084_HISTORY_EXPANDED
        && growth_baseline.materialized_sim_ids == expected_sim_ids
        && growth_expanded.materialized_sim_ids == expected_sim_ids
        && growth_baseline.counters == growth_expanded.counters;
    let invariants = uninterrupted.invariant_violations
        + continued.invariant_violations
        + repeated.invariant_violations
        + growth_baseline.invariant_violations
        + growth_expanded.invariant_violations;
    let expected_tick = TASK_084_DAYS.saturating_mul(TICKS_PER_DAY);
    let profile_valid = uninterrupted.final_sims == TASK_084_SIMS as usize
        && continued.final_sims == TASK_084_SIMS as usize
        && repeated.final_sims == TASK_084_SIMS as usize
        && uninterrupted.final_tick == expected_tick
        && continued.final_tick == expected_tick
        && repeated.final_tick == expected_tick
        && task_084_resource_thresholds_met(&uninterrupted.counters);
    println!("{}", task_084_manifest_line(seed));
    println!(
        "profile_valid={} equal_seed_repeat={} checkpoint_continuation_equal={} growth_equal={} growth_boundary=compacted_persistence_v1 history_baseline={} history_expanded={} materialized_active_sims_baseline={} materialized_active_sims_expanded={} growth_counters_equal={} growth_baseline_elapsed_micros={} growth_expanded_elapsed_micros={} compacted_bytes_baseline={} compacted_bytes_expanded={} invariant_violations={} uninterrupted_elapsed_micros={} continuation_elapsed_micros={} repeat_elapsed_micros={} checkpoint_save_bytes={} final_save_bytes={} activity_lookups={} activity_lookups_min={} trace_events={} trace_events_min={} action_active_visits={} action_near_visits={} action_background_visits={} historical_visits={} work_schedules={} work_terminal={} work_effects={}",
        profile_valid, repeat_equal, continuation_equal, growth_equal,
        growth_baseline.retained_summaries, growth_expanded.retained_summaries,
        growth_baseline.materialized_sim_ids.len(), growth_expanded.materialized_sim_ids.len(),
        growth_baseline.counters == growth_expanded.counters,
        growth_baseline.elapsed_micros, growth_expanded.elapsed_micros,
        growth_baseline.compacted_bytes, growth_expanded.compacted_bytes, invariants,
        uninterrupted.elapsed_micros, continued.elapsed_micros, repeated.elapsed_micros,
        continued.checkpoint_save_bytes, uninterrupted.final_save.len(),
        uninterrupted.counters.activity_entity_lookups,
        TASK_084_MIN_ACTIVITY_LOOKUPS,
        uninterrupted.counters.trace_events_emitted,
        TASK_084_MIN_TRACE_EVENTS,
        uninterrupted.counters.active_entities_visited,
        uninterrupted.counters.near_background_entities_visited,
        uninterrupted.counters.background_entities_visited,
        uninterrupted.counters.historical_entities_visited,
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
        return Err("TASK-084 profile/determinism/growth/invariant gate failed".to_owned());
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
