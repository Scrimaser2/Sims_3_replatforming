use replatform_persistence::{restore, snapshot};
use replatform_simulation::{
    account_balance, apply_estate, demo_world, open_account, plan_estate,
    validate_estate_decisions, validate_lifecycle_state, validate_population,
    AutonomousPolicyRequest, AutonomousPolicyStage, CareerId, DeathCause, EstateApplyError,
    EstateApplyResult, EstateDecision, EstateDisposition, GameTime, HouseholdId, LifeStage,
    LifeStagePolicy, LotId, Money, Motive, PopulationEventKind, ScheduleId, Sim, SimId,
    SimLifecycle, SimulationContext, SimulationSeed, SimulationTrace, Tick, WorkSchedule,
    WorkStatus, WorkUnitId, WorldState,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutonomousDeathEstateNegativeEvidence {
    pub active_work: EstateDisposition,
    pub active_work_no_mutation: bool,
    pub sole_member_economy: EstateDisposition,
    pub sole_member_no_mutation: bool,
    pub conflicting_decision: bool,
    pub conflicting_decision_no_mutation: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutonomousDeathPolicyEvidence {
    pub request: AutonomousPolicyRequest,
    pub decision: EstateDecision,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutonomousDeathEstateReport {
    pub deceased: SimId,
    pub beneficiary: Option<SimId>,
    pub disposition: EstateDisposition,
    pub applied: bool,
    pub idempotent_reapply: bool,
    pub active_sims: usize,
    pub historical_sims: usize,
    pub household_home: Option<LotId>,
    pub economy_balance: Money,
    pub lifecycle_valid: bool,
    pub estate_valid: bool,
    pub population_valid: bool,
    pub policy_stage_enabled: bool,
    pub policy: AutonomousDeathPolicyEvidence,
    pub negatives: AutonomousDeathEstateNegativeEvidence,
}

pub struct AutonomousDeathEstateCheckpoint {
    pub world: WorldState,
    pub context: SimulationContext,
    pub deceased: SimId,
    pub decision: replatform_simulation::EstateDecision,
    pub policy: AutonomousDeathPolicyEvidence,
}

fn build_autonomous_death_policy(
    world: &WorldState,
    context: &SimulationContext,
) -> Result<AutonomousDeathPolicyEvidence, &'static str> {
    if !context
        .autonomous_policy
        .enabled_stages
        .contains(&AutonomousPolicyStage::Estate)
    {
        return Err("estate policy stage is disabled");
    }
    let mut candidates = world
        .sims
        .iter()
        .filter(|sim| {
            context
                .lifecycle
                .records
                .get(&sim.id)
                .is_some_and(|record| {
                    record.death_tick.is_none()
                        && context
                            .lifecycle
                            .policy
                            .stage_at(record.birth_tick, world.time.tick)
                            == LifeStage::Adult
                })
        })
        .collect::<Vec<_>>();
    candidates.sort_by_key(|sim| sim.id);
    for sim in candidates
        .into_iter()
        .take(context.autonomous_policy.max_candidates_per_stage)
    {
        let decision = plan_estate(world, context, sim.id).map_err(|_| "estate planning failed")?;
        if decision.disposition == EstateDisposition::RetainHouseholdAssets
            && decision.beneficiary.is_some()
        {
            return Ok(AutonomousDeathPolicyEvidence {
                request: AutonomousPolicyRequest {
                    stage: AutonomousPolicyStage::Estate,
                    due_tick: world.time.tick,
                    kind: PopulationEventKind::Death {
                        sim_id: sim.id,
                        cause: DeathCause::Scenario,
                        death_tick: world.time.tick,
                    },
                },
                decision,
            });
        }
    }
    Err("no eligible autonomous estate candidate")
}

fn build_negative_evidence(
    world: &WorldState,
    context: &SimulationContext,
    decision: EstateDecision,
) -> AutonomousDeathEstateNegativeEvidence {
    let Some(active_state) = restore(snapshot(world, context, None, None)).ok() else {
        return AutonomousDeathEstateNegativeEvidence {
            active_work: EstateDisposition::SoleMemberUnsupported,
            active_work_no_mutation: false,
            sole_member_economy: EstateDisposition::SoleMemberUnsupported,
            sole_member_no_mutation: false,
            conflicting_decision: false,
            conflicting_decision_no_mutation: false,
        };
    };
    let mut active_context = active_state.context;
    let active_world = active_state.world;
    active_context.work_schedules.insert(
        ScheduleId(1),
        WorkSchedule {
            id: ScheduleId(1),
            sim_id: decision.deceased,
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
            start_tick: Tick(1),
            completion_tick: Tick(10),
            status: WorkStatus::Scheduled,
        },
    );
    let active_before = active_context.snapshot();
    let active_work = plan_estate(&active_world, &active_context, decision.deceased)
        .map(|candidate| candidate.disposition)
        .unwrap_or(EstateDisposition::SoleMemberUnsupported);

    let Some(sole_state) = restore(snapshot(world, context, None, None)).ok() else {
        return AutonomousDeathEstateNegativeEvidence {
            active_work,
            active_work_no_mutation: active_before == active_context.snapshot(),
            sole_member_economy: EstateDisposition::SoleMemberUnsupported,
            sole_member_no_mutation: false,
            conflicting_decision: false,
            conflicting_decision_no_mutation: false,
        };
    };
    let mut sole_world = sole_state.world;
    let sole_context = sole_state.context;
    sole_world.sims.retain(|sim| sim.id == decision.deceased);
    let sole_before = sole_world.clone();
    let sole_member_economy = plan_estate(&sole_world, &sole_context, decision.deceased)
        .map(|candidate| candidate.disposition)
        .unwrap_or(EstateDisposition::SoleMemberUnsupported);

    let Some(conflicting_state) = restore(snapshot(world, context, None, None)).ok() else {
        return AutonomousDeathEstateNegativeEvidence {
            active_work,
            active_work_no_mutation: active_before == active_context.snapshot(),
            sole_member_economy,
            sole_member_no_mutation: sole_before == sole_world,
            conflicting_decision: false,
            conflicting_decision_no_mutation: false,
        };
    };
    let mut conflicting_context = conflicting_state.context;
    conflicting_context.estate_decisions.insert(
        decision.deceased,
        EstateDecision {
            disposition: EstateDisposition::ActiveWork,
            ..decision
        },
    );
    let conflicting_before = conflicting_context.snapshot();
    let mut conflicting_world = conflicting_state.world;
    let mut trace = SimulationTrace::default();
    let conflicting_decision = matches!(
        apply_estate(
            &mut conflicting_world,
            &mut conflicting_context,
            decision,
            DeathCause::Scenario,
            Tick(1),
            &mut trace,
        ),
        Err(EstateApplyError::ConflictingDecision)
    );

    AutonomousDeathEstateNegativeEvidence {
        active_work,
        active_work_no_mutation: active_before == active_context.snapshot(),
        sole_member_economy,
        sole_member_no_mutation: sole_before == sole_world,
        conflicting_decision,
        conflicting_decision_no_mutation: conflicting_before == conflicting_context.snapshot(),
    }
}

/// Builds the live pre-death checkpoint selected by the explicit Estate policy.
pub fn build_autonomous_death_estate_checkpoint(
    seed: u64,
) -> Result<AutonomousDeathEstateCheckpoint, &'static str> {
    let mut world = demo_world();
    let template = world.sims.first().cloned().ok_or("missing fixture Sim")?;
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: template.actions.clone(),
        next_action_id: 1,
    });
    world.time = GameTime::new(Tick(1));
    let mut context = SimulationContext::new(SimulationSeed(seed));
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 0,
        elder_ticks: 10_000,
    };
    context
        .autonomous_policy
        .enabled_stages
        .insert(AutonomousPolicyStage::Estate);
    context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    context.lifecycle.records.insert(
        SimId(2),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    context.household_homes.insert(HouseholdId(1), LotId(2));
    open_account(&world, &mut context, HouseholdId(1), Money(25))
        .map_err(|_| "household account setup failed")?;
    let policy = build_autonomous_death_policy(&world, &context)?;
    let deceased = policy.decision.deceased;
    let decision = policy.decision;
    if decision.disposition != EstateDisposition::RetainHouseholdAssets
        || decision.beneficiary != Some(SimId(2))
    {
        return Err("fixture did not produce supported estate retention");
    }
    Ok(AutonomousDeathEstateCheckpoint {
        world,
        context,
        deceased,
        decision,
        policy,
    })
}

/// Runs one explicit bounded death → estate-retention continuation path.
pub fn run_autonomous_death_estate_scenario(
    seed: u64,
) -> Result<(WorldState, SimulationContext, AutonomousDeathEstateReport), &'static str> {
    let checkpoint = build_autonomous_death_estate_checkpoint(seed)?;
    let mut world = checkpoint.world;
    let mut context = checkpoint.context;
    let deceased = checkpoint.deceased;
    let decision = checkpoint.decision;
    let policy = checkpoint.policy.clone();
    let negatives = build_negative_evidence(&world, &context, decision);
    let mut trace = SimulationTrace::default();
    let applied = apply_estate(
        &mut world,
        &mut context,
        decision,
        DeathCause::Scenario,
        Tick(1),
        &mut trace,
    )
    .map_err(|_| "estate application failed")?
        == EstateApplyResult::Applied;
    let idempotent_reapply = apply_estate(
        &mut world,
        &mut context,
        decision,
        DeathCause::Scenario,
        Tick(1),
        &mut trace,
    )
    .map_err(|_| "estate idempotency check failed")?
        == EstateApplyResult::AlreadyApplied;

    let historical_sims = context
        .lifecycle
        .records
        .values()
        .filter(|record| record.death_tick.is_some())
        .count();
    let lifecycle_valid = validate_lifecycle_state(&world, &context).is_ok();
    let estate_valid = validate_estate_decisions(&world, &context).is_ok();
    let population_valid = validate_population(&world, &context).is_ok();
    let economy_balance = account_balance(&context, HouseholdId(1));
    let active_sims = world.sims.len();
    let policy_stage_enabled = context
        .autonomous_policy
        .enabled_stages
        .contains(&AutonomousPolicyStage::Estate);
    Ok((
        world,
        context,
        AutonomousDeathEstateReport {
            deceased,
            beneficiary: decision.beneficiary,
            disposition: decision.disposition,
            applied,
            idempotent_reapply,
            active_sims,
            historical_sims,
            household_home: Some(LotId(2)),
            economy_balance,
            lifecycle_valid,
            estate_valid,
            population_valid,
            policy_stage_enabled,
            policy,
            negatives,
        },
    ))
}
