use crate::household_economy::HouseholdExpensePolicy;
use crate::{InteractionCoordinator, InteractionFailure};
use replatform_autonomy::{
    revalidate_action_plan, trace_decision_reason, ActionMemory, AutonomyManifest, DailyDecision,
    DecisionReason, PlanRevalidationFailure, Planner,
};
use replatform_navigation::{
    find_macro_route, start_macro_movement, MacroRouteFailure, MacroRoutePlan, MacroRouteRequest,
    ReservationTable,
};
use replatform_simulation::{
    cancel_front_action, interrupt_current_action, recover_interrupted_action, try_enqueue_actions,
    NeedKind, Scheduler, SimId, SimulationContext, SimulationPhase, SimulationTrace, Tick,
    WorldState,
};
use replatform_world::{DistrictLayout, StreamingState};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum DailyNavigationFailure {
    InvalidActor,
    ActorHouseholdMismatch,
    CurrentLotMismatch,
    DistrictUnavailable,
    InvalidOrigin,
    InvalidRoute,
    RegionUnavailable,
    NoRoute,
    SearchBoundExceeded,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum DailyFailureKind {
    ActionActorMissing,
    ActionQueueTruncated,
    StalePlan(PlanRevalidationFailure),
    InterruptedRecovery,
    InterruptRejected,
    PreemptionRejected,
    AbandonRejected,
    StuckAbandoned,
    InterruptedAbandoned,
    ReturnHomeDistrictMissing,
    ReturnHomeStreamingMissing,
    ReturnHomeNoNavigation,
    ReturnHomeResolution(DailyNavigationFailure),
    ReturnHomeMovement,
    SocialStart(InteractionFailure),
    SocialMovement,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DailyDecisionResolution {
    NoNavigation,
    ReturnHomeReady { sim_id: SimId, plan: MacroRoutePlan },
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DailyStepReport {
    pub decisions: u32,
    pub actions_enqueued: u32,
    pub home_steps: u32,
    pub social_started: u32,
    pub failures: u32,
    pub interrupts: u32,
    pub preemptions: u32,
    pub recoveries: u32,
    pub abandoned: u32,
    pub expenses_processed: u32,
    pub expense_rejections: u32,
    pub expense_skipped: u32,
    pub failure_kinds: BTreeMap<DailyFailureKind, u32>,
}

impl DailyStepReport {
    fn record_failure(&mut self, kind: DailyFailureKind) {
        self.failures = self.failures.saturating_add(1);
        let count = self.failure_kinds.entry(kind).or_default();
        *count = count.saturating_add(1);
    }
}

/// Bounded counters accumulated across daily runtime steps.
///
/// Every field is derived from executed decisions and their reports; the M1
/// milestone reads this aggregate instead of scanning the bounded trace.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DailyRuntimeCounters {
    pub decisions: u32,
    pub actions_enqueued: u32,
    pub home_steps: u32,
    pub social_started: u32,
    pub failures: u32,
    pub interrupts: u32,
    pub preemptions: u32,
    pub recoveries: u32,
    pub abandoned: u32,
    /// Typed failure reasons across the run.
    pub failure_kinds: BTreeMap<DailyFailureKind, u32>,
    /// Decision reasons keyed by their stable trace name.
    pub decision_reasons: BTreeMap<&'static str, u32>,
    /// Needs selected by utility arbitration.
    pub selected_needs: BTreeMap<NeedKind, u32>,
}

/// Transient cross-tick autonomy memory for the daily loop.
///
/// Holds the serializable autonomy manifest and one bounded [`ActionMemory`]
/// per Sim. It is runtime-only: durable session persistence belongs to
/// TASK-143, and entries for Sims no longer in the world are pruned.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DailyRuntime {
    manifest: AutonomyManifest,
    memories: BTreeMap<SimId, ActionMemory>,
    counters: DailyRuntimeCounters,
    expense_policy: HouseholdExpensePolicy,
}

impl DailyRuntime {
    /// Builds the runtime after validating the supplied manifest.
    pub fn new(
        manifest: AutonomyManifest,
    ) -> Result<Self, replatform_autonomy::AutonomyManifestError> {
        manifest.validate()?;
        Ok(Self {
            manifest,
            ..Self::default()
        })
    }

    pub fn manifest(&self) -> &AutonomyManifest {
        &self.manifest
    }

    pub fn memory(&self, sim_id: SimId) -> Option<&ActionMemory> {
        self.memories.get(&sim_id)
    }

    pub fn counters(&self) -> DailyRuntimeCounters {
        self.counters.clone()
    }

    pub fn expense_policy(&self) -> HouseholdExpensePolicy {
        self.expense_policy
    }

    /// Replaces the daily expense policy (composition roots/tests).
    pub fn with_expense_policy(mut self, policy: HouseholdExpensePolicy) -> Self {
        self.expense_policy = policy;
        self
    }

    fn memory_mut(&mut self, sim_id: SimId) -> &mut ActionMemory {
        self.memories.entry(sim_id).or_default()
    }

    fn prune(&mut self, world: &WorldState) {
        self.memories
            .retain(|sim_id, _| world.sims.iter().any(|sim| sim.id == *sim_id));
    }
}

pub fn advance_daily_step(
    world: &mut WorldState,
    context: &mut SimulationContext,
    district: Option<&DistrictLayout>,
    streaming: Option<&mut StreamingState>,
    reservations: &mut ReservationTable,
    interactions: &mut InteractionCoordinator,
    trace: &mut SimulationTrace,
) -> DailyStepReport {
    advance_daily_step_inner(
        world,
        context,
        district,
        streaming,
        reservations,
        interactions,
        trace,
        &mut None,
    )
}

/// Daily step with bounded interruption, stuck and preemption policy.
// The seam keeps each mutable owner explicit instead of bundling unrelated
// simulation/navigation/interaction/runtime references.
#[allow(clippy::too_many_arguments)]
pub fn advance_daily_step_with_runtime(
    world: &mut WorldState,
    context: &mut SimulationContext,
    district: Option<&DistrictLayout>,
    streaming: Option<&mut StreamingState>,
    reservations: &mut ReservationTable,
    interactions: &mut InteractionCoordinator,
    trace: &mut SimulationTrace,
    runtime: &mut DailyRuntime,
) -> DailyStepReport {
    let mut slot = Some(runtime);
    advance_daily_step_inner(
        world,
        context,
        district,
        streaming,
        reservations,
        interactions,
        trace,
        &mut slot,
    )
}

// The scheduler seam keeps each mutable owner explicit; bundling these
// references would obscure the simulation/navigation/interaction boundaries.
#[allow(clippy::too_many_arguments)]
fn advance_daily_step_inner(
    world: &mut WorldState,
    context: &mut SimulationContext,
    district: Option<&DistrictLayout>,
    mut streaming: Option<&mut StreamingState>,
    reservations: &mut ReservationTable,
    interactions: &mut InteractionCoordinator,
    trace: &mut SimulationTrace,
    runtime: &mut Option<&mut DailyRuntime>,
) -> DailyStepReport {
    let mut report = DailyStepReport::default();
    let mut sim_ids = world.sims.iter().map(|sim| sim.id).collect::<Vec<_>>();
    sim_ids.sort_unstable();
    let planner = Planner;
    if let Some(runtime) = runtime.as_deref_mut() {
        runtime.prune(world);
    }
    let manifest = runtime
        .as_deref()
        .map(|runtime| runtime.manifest.clone())
        .unwrap_or_default();
    for sim_id in sim_ids {
        let tick = world.time.tick;
        // Background/Historical Sims are driven by the background society
        // pass, not by the daily autonomy loop; NearBackground is decided on
        // its 10-tick batching cadence. This keeps focus-independent policy
        // cadence while preventing background work duplication.
        if !daily_decision_allowed(context, sim_id, tick) {
            continue;
        }
        // An active interaction owns both participants: a new decision for
        // the target would make the interaction abort as ParticipantBusy.
        if interactions
            .active_participants()
            .is_some_and(|(actor, target)| sim_id == actor || sim_id == target)
        {
            continue;
        }
        let explained = match runtime.as_deref_mut() {
            Some(runtime) => {
                let memory = runtime.memory_mut(sim_id);
                planner
                    .choose_daily_decision_with_runtime(world, sim_id, context, &manifest, memory)
            }
            None => planner.choose_daily_decision_with_diagnostic(world, sim_id, context),
        };
        let Some(explained) = explained else {
            continue;
        };
        report.decisions = report.decisions.saturating_add(1);
        if let Some(runtime) = runtime.as_deref_mut() {
            *runtime
                .counters
                .decision_reasons
                .entry(explained.diagnostic.reason.trace_name())
                .or_default() += 1;
            if let Some(need) = explained.diagnostic.selected_need {
                *runtime.counters.selected_needs.entry(need).or_default() += 1;
            }
        }
        let tick = world.time.tick;
        match explained.decision {
            DailyDecision::Action { plan, .. } => {
                // Execution seam (M-A-01): never enqueue a plan whose Sim or
                // required objects vanished after planning.
                match revalidate_action_plan(world, sim_id, &plan) {
                    Ok(()) => {
                        if let Some(sim) = world.sims.iter_mut().find(|sim| sim.id == sim_id) {
                            let outcome = try_enqueue_actions(sim, plan.actions);
                            if outcome.truncated {
                                report.record_failure(DailyFailureKind::ActionQueueTruncated);
                            }
                            report.actions_enqueued = report.actions_enqueued.saturating_add(1);
                        } else {
                            report.record_failure(DailyFailureKind::ActionActorMissing);
                        }
                    }
                    Err(PlanRevalidationFailure::MissingSim) => {
                        report.record_failure(DailyFailureKind::ActionActorMissing);
                    }
                    Err(failure) => {
                        tracing::debug!(sim_id = ?sim_id, ?failure, "daily stale plan rejected");
                        report.record_failure(DailyFailureKind::StalePlan(failure));
                    }
                }
            }
            DailyDecision::RecoverInterrupted { .. } => {
                if recover_interrupted_action(world, sim_id, trace) {
                    report.recoveries = report.recoveries.saturating_add(1);
                } else {
                    report.record_failure(DailyFailureKind::InterruptedRecovery);
                }
                trace_decision_reason(
                    trace,
                    tick,
                    sim_id,
                    DecisionReason::RecoverInterruptedAction,
                    None,
                );
            }
            DailyDecision::InterruptStuck { .. } => {
                if interrupt_current_action(world, sim_id, trace) {
                    context.group_sessions.remove_sim(sim_id);
                    report.interrupts = report.interrupts.saturating_add(1);
                } else {
                    report.record_failure(DailyFailureKind::InterruptRejected);
                }
                trace_decision_reason(
                    trace,
                    tick,
                    sim_id,
                    DecisionReason::InterruptStuckAction,
                    None,
                );
            }
            DailyDecision::AbandonStuck { .. } => {
                if cancel_front_action(world, sim_id, trace).is_some() {
                    context.group_sessions.remove_sim(sim_id);
                    report.abandoned = report.abandoned.saturating_add(1);
                    report.record_failure(DailyFailureKind::StuckAbandoned);
                } else {
                    report.record_failure(DailyFailureKind::AbandonRejected);
                }
                trace_decision_reason(
                    trace,
                    tick,
                    sim_id,
                    DecisionReason::AbandonStuckAction,
                    None,
                );
            }
            DailyDecision::AbandonInterrupted { .. } => {
                let need = runtime
                    .as_deref()
                    .and_then(|runtime| runtime.memory(sim_id))
                    .and_then(|memory| memory.last_interrupt_reason)
                    .and_then(|reason| match reason {
                        replatform_autonomy::InterruptReason::CriticalNeed(need) => Some(need),
                        replatform_autonomy::InterruptReason::Stuck => None,
                    });
                if cancel_front_action(world, sim_id, trace).is_some() {
                    context.group_sessions.remove_sim(sim_id);
                    report.abandoned = report.abandoned.saturating_add(1);
                    report.record_failure(DailyFailureKind::InterruptedAbandoned);
                } else {
                    report.record_failure(DailyFailureKind::AbandonRejected);
                }
                trace_decision_reason(
                    trace,
                    tick,
                    sim_id,
                    DecisionReason::AbandonInterruptedAction,
                    need,
                );
            }
            DailyDecision::Preempt { need, plan, .. } => {
                match revalidate_action_plan(world, sim_id, &plan) {
                    Ok(()) => {
                        if cancel_front_action(world, sim_id, trace).is_some() {
                            context.group_sessions.remove_sim(sim_id);
                            if let Some(sim) = world.sims.iter_mut().find(|sim| sim.id == sim_id) {
                                let outcome = try_enqueue_actions(sim, plan.actions);
                                if outcome.truncated {
                                    report.record_failure(DailyFailureKind::ActionQueueTruncated);
                                }
                                report.preemptions = report.preemptions.saturating_add(1);
                            } else {
                                report.record_failure(DailyFailureKind::ActionActorMissing);
                            }
                        } else {
                            report.record_failure(DailyFailureKind::PreemptionRejected);
                        }
                    }
                    Err(failure) => {
                        tracing::debug!(sim_id = ?sim_id, ?failure, "daily preemption plan rejected");
                        report.record_failure(DailyFailureKind::StalePlan(failure));
                    }
                }
                trace_decision_reason(
                    trace,
                    tick,
                    sim_id,
                    DecisionReason::PreemptCriticalNeed,
                    Some(need),
                );
            }
            DailyDecision::ReturnHome { .. } => {
                let Some(district) = district else {
                    tracing::debug!(sim_id = ?sim_id, "daily return-home failure: district unavailable");
                    report.record_failure(DailyFailureKind::ReturnHomeDistrictMissing);
                    continue;
                };
                let Some(streaming) = streaming.as_deref_mut() else {
                    tracing::debug!(sim_id = ?sim_id, "daily return-home failure: streaming unavailable");
                    report.record_failure(DailyFailureKind::ReturnHomeStreamingMissing);
                    continue;
                };
                let resolved = resolve_daily_decision(
                    world,
                    context,
                    Some(district),
                    Some(streaming),
                    sim_id,
                    &explained.decision,
                );
                let plan = match resolved {
                    Ok(DailyDecisionResolution::ReturnHomeReady { plan, .. }) => plan,
                    Ok(DailyDecisionResolution::NoNavigation) => {
                        tracing::debug!(sim_id = ?sim_id, "daily return-home failure: no navigation");
                        report.record_failure(DailyFailureKind::ReturnHomeNoNavigation);
                        continue;
                    }
                    Err(failure) => {
                        tracing::debug!(sim_id = ?sim_id, ?failure, "daily return-home resolution failed");
                        report.record_failure(DailyFailureKind::ReturnHomeResolution(failure));
                        continue;
                    }
                };
                match start_macro_movement(
                    district,
                    streaming,
                    plan,
                    sim_id,
                    world.time.tick.0,
                    context,
                ) {
                    Ok(mut movement) => {
                        // `advance` keeps the Sim's lot and position
                        // together and is atomic: on `None` nothing moved.
                        if movement
                            .advance(world, context, world.time.tick.0)
                            .is_some()
                        {
                            report.home_steps = report.home_steps.saturating_add(1);
                        }
                    }
                    Err(failure) => {
                        tracing::debug!(sim_id = ?sim_id, ?failure, "daily return-home movement failed");
                        report.record_failure(DailyFailureKind::ReturnHomeMovement);
                    }
                }
            }
            DailyDecision::Social { intent, .. } => {
                if !interactions.can_attempt(intent) {
                    // The pair retry budget is spent or another interaction is
                    // active. Serve the need through a free affordance instead
                    // of leaving the Sim idle forever.
                    let plan = world
                        .sims
                        .iter()
                        .find(|sim| sim.id == sim_id)
                        .and_then(|sim| {
                            replatform_autonomy::plan_for_need(
                                world,
                                sim,
                                context,
                                NeedKind::Social,
                                &manifest,
                            )
                        });
                    if let Some(plan) = plan {
                        match revalidate_action_plan(world, sim_id, &plan) {
                            Ok(()) => {
                                if let Some(sim) =
                                    world.sims.iter_mut().find(|sim| sim.id == sim_id)
                                {
                                    let outcome = try_enqueue_actions(sim, plan.actions);
                                    if outcome.truncated {
                                        report
                                            .record_failure(DailyFailureKind::ActionQueueTruncated);
                                    }
                                    report.actions_enqueued =
                                        report.actions_enqueued.saturating_add(1);
                                } else {
                                    report.record_failure(DailyFailureKind::ActionActorMissing);
                                }
                            }
                            Err(failure) => {
                                report.record_failure(DailyFailureKind::StalePlan(failure));
                            }
                        }
                    }
                    continue;
                }
                match interactions.start(world, context, reservations, trace, intent) {
                    Ok(()) => report.social_started = report.social_started.saturating_add(1),
                    Err(failure) => {
                        tracing::debug!(sim_id = ?sim_id, ?intent, ?failure, "daily social start failed");
                        report.record_failure(DailyFailureKind::SocialStart(failure));
                    }
                }
            }
            DailyDecision::ContinueCurrent { .. } | DailyDecision::Idle { .. } => {}
        }
    }
    // Work schedules are part of the daily loop: complete due schedules and
    // settle their income through the existing economy owner before expenses.
    replatform_simulation::advance_work_system(world, context, trace);
    // Household mandatory expenses run exactly once per daily step and are
    // idempotent per (household, day, kind), so a retry/restore cannot
    // double-charge. Households without accounts (legacy fixtures) are
    // skipped without trace events to preserve their baseline.
    let expense_policy = runtime
        .as_deref()
        .map(|runtime| runtime.expense_policy)
        .unwrap_or_default();
    let expense_report = crate::household_economy::advance_household_expenses(
        world,
        context,
        &expense_policy,
        trace,
    );
    report.expenses_processed = expense_report.charges as u32;
    report.expense_rejections = expense_report.rejected as u32;
    report.expense_skipped = expense_report.skipped_no_account as u32;
    if let Some(runtime) = runtime.as_deref_mut() {
        let counters = &mut runtime.counters;
        counters.decisions = counters.decisions.saturating_add(report.decisions);
        counters.actions_enqueued = counters
            .actions_enqueued
            .saturating_add(report.actions_enqueued);
        counters.home_steps = counters.home_steps.saturating_add(report.home_steps);
        counters.social_started = counters
            .social_started
            .saturating_add(report.social_started);
        counters.failures = counters.failures.saturating_add(report.failures);
        counters.interrupts = counters.interrupts.saturating_add(report.interrupts);
        counters.preemptions = counters.preemptions.saturating_add(report.preemptions);
        counters.recoveries = counters.recoveries.saturating_add(report.recoveries);
        counters.abandoned = counters.abandoned.saturating_add(report.abandoned);
        for (kind, count) in &report.failure_kinds {
            let total = counters.failure_kinds.entry(*kind).or_default();
            *total = total.saturating_add(*count);
        }
    }
    report
}

// The scheduler seam keeps each mutable owner explicit; bundling these
// references would obscure the simulation/navigation/interaction boundaries.
#[allow(clippy::too_many_arguments)]
pub fn advance_daily_step_with_scheduler(
    scheduler: &Scheduler,
    world: &mut WorldState,
    context: &mut SimulationContext,
    district: Option<&DistrictLayout>,
    streaming: Option<&mut StreamingState>,
    reservations: &mut ReservationTable,
    interactions: &mut InteractionCoordinator,
    trace: &mut SimulationTrace,
) -> DailyStepReport {
    advance_daily_step_with_scheduler_inner(
        scheduler,
        world,
        context,
        district,
        streaming,
        reservations,
        interactions,
        trace,
        &mut None,
    )
}

/// Scheduler-bound daily step with bounded interruption policy.
#[allow(clippy::too_many_arguments)]
pub fn advance_daily_step_with_scheduler_and_runtime(
    scheduler: &Scheduler,
    world: &mut WorldState,
    context: &mut SimulationContext,
    district: Option<&DistrictLayout>,
    streaming: Option<&mut StreamingState>,
    reservations: &mut ReservationTable,
    interactions: &mut InteractionCoordinator,
    trace: &mut SimulationTrace,
    runtime: &mut DailyRuntime,
) -> DailyStepReport {
    advance_daily_step_with_scheduler_inner(
        scheduler,
        world,
        context,
        district,
        streaming,
        reservations,
        interactions,
        trace,
        &mut Some(runtime),
    )
}

#[allow(clippy::too_many_arguments)]
fn advance_daily_step_with_scheduler_inner(
    scheduler: &Scheduler,
    world: &mut WorldState,
    context: &mut SimulationContext,
    district: Option<&DistrictLayout>,
    streaming: Option<&mut StreamingState>,
    reservations: &mut ReservationTable,
    interactions: &mut InteractionCoordinator,
    trace: &mut SimulationTrace,
    runtime: &mut Option<&mut DailyRuntime>,
) -> DailyStepReport {
    let mut report = DailyStepReport::default();
    let mut streaming = streaming;
    scheduler.step_with_external(
        world,
        context,
        trace,
        &mut |phase, world, context, trace| {
            if phase == SimulationPhase::Autonomy {
                report = advance_daily_step_inner(
                    world,
                    context,
                    district,
                    streaming.as_deref_mut(),
                    reservations,
                    interactions,
                    trace,
                    runtime,
                );
            } else if phase == SimulationPhase::Movement && interactions.is_active() {
                if let Err(failure) = interactions.advance(world, context, reservations, trace) {
                    tracing::debug!(?failure, "daily social movement failed");
                    report.record_failure(DailyFailureKind::SocialMovement);
                }
            }
        },
    );
    report
}

fn daily_decision_allowed(context: &SimulationContext, sim_id: SimId, tick: Tick) -> bool {
    use replatform_simulation::{background_event_due, ActivityLevel};
    match context
        .activities
        .get(&sim_id)
        .map(|state| state.level)
        .unwrap_or(ActivityLevel::Active)
    {
        ActivityLevel::Active => true,
        ActivityLevel::NearBackground => {
            tick.0.is_multiple_of(10) || background_event_due(context, sim_id, tick)
        }
        ActivityLevel::Background | ActivityLevel::Historical => false,
    }
}

pub fn resolve_daily_decision(
    world: &WorldState,
    context: &SimulationContext,
    district: Option<&DistrictLayout>,
    streaming: Option<&StreamingState>,
    sim_id: SimId,
    decision: &DailyDecision,
) -> Result<DailyDecisionResolution, DailyNavigationFailure> {
    let DailyDecision::ReturnHome {
        household,
        from,
        target,
        ..
    } = decision
    else {
        return Ok(DailyDecisionResolution::NoNavigation);
    };
    let sim = world
        .sims
        .iter()
        .find(|sim| sim.id == sim_id)
        .ok_or(DailyNavigationFailure::InvalidActor)?;
    if sim.household != *household {
        return Err(DailyNavigationFailure::ActorHouseholdMismatch);
    }
    if context.sim_lots.get(&sim_id) != Some(from) {
        return Err(DailyNavigationFailure::CurrentLotMismatch);
    }
    let district = district.ok_or(DailyNavigationFailure::DistrictUnavailable)?;
    let streaming = streaming.ok_or(DailyNavigationFailure::RegionUnavailable)?;
    let plan = find_macro_route(
        district,
        streaming,
        MacroRouteRequest {
            origin: *from,
            target: *target,
            request_tick: world.time.tick,
        },
    )
    .map_err(map_macro_route_failure)?;
    Ok(DailyDecisionResolution::ReturnHomeReady { sim_id, plan })
}

fn map_macro_route_failure(failure: MacroRouteFailure) -> DailyNavigationFailure {
    match failure {
        MacroRouteFailure::InvalidOrigin => DailyNavigationFailure::InvalidOrigin,
        MacroRouteFailure::InvalidRoute => DailyNavigationFailure::InvalidRoute,
        MacroRouteFailure::RegionUnavailable => DailyNavigationFailure::RegionUnavailable,
        MacroRouteFailure::NoRoute => DailyNavigationFailure::NoRoute,
        MacroRouteFailure::SearchBoundExceeded => DailyNavigationFailure::SearchBoundExceeded,
    }
}
