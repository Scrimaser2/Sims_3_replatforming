use replatform_persistence::{
    compact, decode, encode, materialize_compacted, restore, snapshot, CompactionPolicy,
};
use replatform_simulation::{
    advance_autonomous_policy_system_with_requests, build_autonomous_mortality_requests,
    build_autonomous_policy_plan, demo_world, process_due_events, validate_estate_decisions,
    validate_lifecycle_state, validate_population, AutonomousPolicyStage, DeathCause, GameTime,
    Household, HouseholdId, LifeStage, LifeStagePolicy, Sim, SimId, SimLifecycle,
    SimulationContext, SimulationContextSnapshot, SimulationSeed, SimulationTrace, Tick,
    WorldState,
};

pub const AUTONOMOUS_MORTALITY_SCHEMA_VERSION: u16 = 1;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutonomousMortalityReport {
    pub schema_version: u16,
    pub seeds: usize,
    pub steps: usize,
    pub candidates: usize,
    pub requests: usize,
    pub applied: usize,
    pub failed: usize,
    pub deferred: usize,
    pub natural_deaths: usize,
    pub retained_empty_households: usize,
    pub repeated_equal: bool,
    pub checkpoint_continuation_equal: bool,
    pub compact_continuation_equal: bool,
    pub lifecycle_valid: bool,
    pub estate_valid: bool,
    pub population_valid: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct MortalityRun {
    world: WorldState,
    context: SimulationContextSnapshot,
    report: (usize, usize, usize, usize, usize),
}

fn mortality_fixture(seed: u64) -> Result<(WorldState, SimulationContext), &'static str> {
    let mut world = demo_world();
    world.households.push(Household { id: HouseholdId(2) });
    let template = world
        .sims
        .first()
        .cloned()
        .ok_or("mortality fixture is missing its initial Sim")?;
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(2),
        hunger: template.hunger,
        social_need: template.social_need,
        actions: template.actions,
        next_action_id: template.next_action_id,
    });
    world.time = GameTime::new(Tick(10));
    let mut context = SimulationContext::new(SimulationSeed(seed));
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 0,
        elder_ticks: 5,
    };
    for sim_id in [SimId(1), SimId(2)] {
        context.lifecycle.records.insert(
            sim_id,
            SimLifecycle {
                birth_tick: Tick(0),
                stage: LifeStage::Elder,
                death_tick: None,
                death_cause: None,
            },
        );
    }
    context
        .autonomous_policy
        .enabled_stages
        .insert(AutonomousPolicyStage::Mortality);
    Ok((world, context))
}

fn run_steps(
    mut world: WorldState,
    mut context: SimulationContext,
    steps: usize,
) -> Result<MortalityRun, &'static str> {
    let mut trace = SimulationTrace::default();
    let mut candidates = 0;
    let mut requests_count = 0;
    let mut applied = 0;
    let mut failed = 0;
    let mut natural_deaths = 0;
    for _ in 0..steps {
        let plan = build_autonomous_policy_plan(&world, &context, &context.autonomous_policy);
        candidates += plan
            .candidates
            .get(&AutonomousPolicyStage::Mortality)
            .map_or(0, Vec::len);
        let requests = build_autonomous_mortality_requests(&world, &context);
        requests_count += requests.len();
        natural_deaths += requests
            .iter()
            .filter(|request| {
                matches!(
                    request.kind,
                    replatform_simulation::PopulationEventKind::Death {
                        cause: DeathCause::Natural,
                        ..
                    }
                )
            })
            .count();
        let policy_config = context.autonomous_policy.clone();
        let policy_report = advance_autonomous_policy_system_with_requests(
            &world,
            &mut context,
            &mut trace,
            &policy_config,
            &requests,
        );
        failed += policy_report.rejected;
        let population_report = process_due_events(&mut world, &mut context, &mut trace)
            .map_err(|_| "mortality population processing failed")?;
        applied += population_report.applied;
        failed += population_report.failed;
    }
    let lifecycle_valid = validate_lifecycle_state(&world, &context).is_ok();
    let estate_valid = validate_estate_decisions(&world, &context).is_ok();
    let population_valid = validate_population(&world, &context).is_ok();
    if !(lifecycle_valid && estate_valid && population_valid) {
        return Err("mortality fixture validation failed");
    }
    Ok(MortalityRun {
        world,
        context: context.snapshot(),
        report: (candidates, requests_count, applied, failed, natural_deaths),
    })
}

pub fn run_autonomous_mortality_characterization(
    seeds: &[u64],
    steps: usize,
) -> Result<AutonomousMortalityReport, &'static str> {
    if seeds.is_empty() || steps == 0 {
        return Err("mortality characterization requires seeds and steps");
    }
    let mut seed_runs = Vec::with_capacity(seeds.len());
    for seed in seeds {
        let (world, context) = mortality_fixture(*seed)?;
        seed_runs.push(run_steps(world, context, steps)?);
    }
    let continuous = seed_runs
        .first()
        .cloned()
        .ok_or("mortality characterization produced no seed run")?;
    let (candidates, requests, applied, failed, natural_deaths) = seed_runs.iter().fold(
        (0, 0, 0, 0, 0),
        |(candidates, requests, applied, failed, natural_deaths), run| {
            (
                candidates + run.report.0,
                requests + run.report.1,
                applied + run.report.2,
                failed + run.report.3,
                natural_deaths + run.report.4,
            )
        },
    );
    let (repeat_world, repeat_context) = mortality_fixture(seeds[0])?;
    let repeated = run_steps(repeat_world, repeat_context, steps)?;
    let (checkpoint_world, checkpoint_context) = mortality_fixture(seeds[0])?;
    let checkpoint_payload = snapshot(&checkpoint_world, &checkpoint_context, None, None);
    let restored = restore(
        decode(
            &encode(checkpoint_payload.clone())
                .map_err(|_| "mortality checkpoint encoding failed")?,
        )
        .map_err(|_| "mortality checkpoint decoding failed")?,
    )
    .map_err(|_| "mortality checkpoint restore failed")?;
    let restored_run = run_steps(restored.world, restored.context, steps)?;
    let compacted = compact(
        &checkpoint_payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .map_err(|_| "mortality compaction failed")?;
    let materialized = materialize_compacted(&compacted)
        .map_err(|_| "mortality compact materialization failed")?;
    let compact_run = run_steps(
        materialized.world,
        SimulationContext::from_snapshot(materialized.context),
        steps,
    )?;
    let repeated_equal = continuous == repeated;
    let checkpoint_continuation_equal = continuous == restored_run;
    let compact_continuation_equal = continuous == compact_run;
    let retained_empty_households = continuous
        .context
        .estate_decisions
        .values()
        .filter(|decision| {
            decision.disposition == replatform_simulation::EstateDisposition::RetainEmptyHousehold
        })
        .count();
    Ok(AutonomousMortalityReport {
        schema_version: AUTONOMOUS_MORTALITY_SCHEMA_VERSION,
        seeds: seeds.len(),
        steps,
        candidates,
        requests,
        applied,
        failed,
        deferred: 0,
        natural_deaths,
        retained_empty_households,
        repeated_equal,
        checkpoint_continuation_equal,
        compact_continuation_equal,
        lifecycle_valid: validate_lifecycle_state(
            &continuous.world,
            &SimulationContext::from_snapshot(continuous.context.clone()),
        )
        .is_ok(),
        estate_valid: validate_estate_decisions(
            &continuous.world,
            &SimulationContext::from_snapshot(continuous.context.clone()),
        )
        .is_ok(),
        population_valid: validate_population(
            &continuous.world,
            &SimulationContext::from_snapshot(continuous.context),
        )
        .is_ok(),
    })
}
