use crate::{InteractionCoordinator, InteractionFailure};
use replatform_autonomy::{
    revalidate_action_plan, DailyDecision, PlanRevalidationFailure, Planner,
};
use replatform_navigation::{
    find_macro_route, start_macro_movement, MacroRouteFailure, MacroRoutePlan, MacroRouteRequest,
    ReservationTable,
};
use replatform_simulation::{
    recover_interrupted_action, set_sim_lot, set_sim_position, try_enqueue_actions, LotId,
    Scheduler, SimId, SimulationContext, SimulationPhase, SimulationTrace, WorldState,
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
    pub failure_kinds: BTreeMap<DailyFailureKind, u32>,
}

impl DailyStepReport {
    fn record_failure(&mut self, kind: DailyFailureKind) {
        self.failures = self.failures.saturating_add(1);
        let count = self.failure_kinds.entry(kind).or_default();
        *count = count.saturating_add(1);
    }
}

pub fn advance_daily_step(
    world: &mut WorldState,
    context: &mut SimulationContext,
    district: Option<&DistrictLayout>,
    mut streaming: Option<&mut StreamingState>,
    reservations: &mut ReservationTable,
    interactions: &mut InteractionCoordinator,
    trace: &mut SimulationTrace,
) -> DailyStepReport {
    let mut report = DailyStepReport::default();
    let mut sim_ids = world.sims.iter().map(|sim| sim.id).collect::<Vec<_>>();
    sim_ids.sort_unstable();
    let planner = Planner;
    for sim_id in sim_ids {
        let Some(decision) = planner.choose_daily_decision(world, sim_id, context) else {
            continue;
        };
        report.decisions = report.decisions.saturating_add(1);
        match decision {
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
                if !recover_interrupted_action(world, sim_id, trace) {
                    report.record_failure(DailyFailureKind::InterruptedRecovery);
                }
            }
            DailyDecision::ReturnHome { from, .. } => {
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
                    &decision,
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
                        // Legacy macro movement only updates the lot (I-19);
                        // the canonical cell of the new lot is owned here.
                        match movement.advance(context, world.time.tick.0) {
                            Some(lot) if sync_position_to_lot(world, district, sim_id, lot) => {
                                report.home_steps = report.home_steps.saturating_add(1);
                            }
                            Some(_) => {
                                set_sim_lot(context, sim_id, from);
                                tracing::debug!(sim_id = ?sim_id, "daily return-home failure: no canonical cell for arrived lot");
                                report.record_failure(DailyFailureKind::ReturnHomeMovement);
                            }
                            None => {}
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
    let mut report = DailyStepReport::default();
    let mut streaming = streaming;
    scheduler.step_with_external(
        world,
        context,
        trace,
        &mut |phase, world, context, trace| {
            if phase == SimulationPhase::Autonomy {
                report = advance_daily_step(
                    world,
                    context,
                    district,
                    streaming.as_deref_mut(),
                    reservations,
                    interactions,
                    trace,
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

/// Places `sim_id` on the canonical (smallest) cell of `lot`, matching the
/// `MacroRouteProgress` convention. Returns false when the lot has no
/// canonical cell or the Sim is absent; callers roll the lot back.
fn sync_position_to_lot(
    world: &mut WorldState,
    district: &DistrictLayout,
    sim_id: SimId,
    lot: LotId,
) -> bool {
    let Some(cell) = district
        .lot_cells
        .get(&lot)
        .and_then(|cells| cells.iter().min().copied())
    else {
        return false;
    };
    set_sim_position(world, sim_id, cell)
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
