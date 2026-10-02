use crate::InteractionCoordinator;
use replatform_autonomy::{DailyDecision, Planner};
use replatform_navigation::{
    find_macro_route, start_macro_movement, MacroRouteFailure, MacroRoutePlan, MacroRouteRequest,
    ReservationTable,
};
use replatform_simulation::{
    enqueue_actions, recover_interrupted_action, Scheduler, SimId, SimulationContext,
    SimulationPhase, SimulationTrace, WorldState,
};
use replatform_world::{DistrictLayout, StreamingState};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DailyDecisionResolution {
    NoNavigation,
    ReturnHomeReady { sim_id: SimId, plan: MacroRoutePlan },
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DailyStepReport {
    pub decisions: u32,
    pub actions_enqueued: u32,
    pub home_steps: u32,
    pub social_started: u32,
    pub failures: u32,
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
                if let Some(sim) = world.sims.iter_mut().find(|sim| sim.id == sim_id) {
                    enqueue_actions(sim, plan.actions);
                    report.actions_enqueued = report.actions_enqueued.saturating_add(1);
                } else {
                    report.failures = report.failures.saturating_add(1);
                }
            }
            DailyDecision::RecoverInterrupted { .. } => {
                if !recover_interrupted_action(world, sim_id, trace) {
                    report.failures = report.failures.saturating_add(1);
                }
            }
            DailyDecision::ReturnHome { .. } => {
                let Some(district) = district else {
                    tracing::debug!(sim_id = ?sim_id, "daily return-home failure: district unavailable");
                    report.failures = report.failures.saturating_add(1);
                    continue;
                };
                let Some(streaming) = streaming.as_deref_mut() else {
                    tracing::debug!(sim_id = ?sim_id, "daily return-home failure: streaming unavailable");
                    report.failures = report.failures.saturating_add(1);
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
                        report.failures = report.failures.saturating_add(1);
                        continue;
                    }
                    Err(failure) => {
                        tracing::debug!(sim_id = ?sim_id, ?failure, "daily return-home resolution failed");
                        report.failures = report.failures.saturating_add(1);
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
                        if movement.advance(context, world.time.tick.0).is_some() {
                            report.home_steps = report.home_steps.saturating_add(1);
                        }
                    }
                    Err(failure) => {
                        tracing::debug!(sim_id = ?sim_id, ?failure, "daily return-home movement failed");
                        report.failures = report.failures.saturating_add(1);
                    }
                }
            }
            DailyDecision::Social { intent, .. } => {
                if interactions
                    .start(world, context, reservations, trace, intent)
                    .is_ok()
                {
                    report.social_started = report.social_started.saturating_add(1);
                } else {
                    tracing::debug!(sim_id = ?sim_id, ?intent, "daily social start failed");
                    report.failures = report.failures.saturating_add(1);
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
                    report.failures = report.failures.saturating_add(1);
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

fn map_macro_route_failure(failure: MacroRouteFailure) -> DailyNavigationFailure {
    match failure {
        MacroRouteFailure::InvalidOrigin => DailyNavigationFailure::InvalidOrigin,
        MacroRouteFailure::InvalidRoute => DailyNavigationFailure::InvalidRoute,
        MacroRouteFailure::RegionUnavailable => DailyNavigationFailure::RegionUnavailable,
        MacroRouteFailure::NoRoute => DailyNavigationFailure::NoRoute,
        MacroRouteFailure::SearchBoundExceeded => DailyNavigationFailure::SearchBoundExceeded,
    }
}
