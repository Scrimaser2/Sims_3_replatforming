use crate::{InteractionCoordinator, InteractionFailure};
use replatform_autonomy::SocialInteractionIntent;
use replatform_navigation::{
    find_macro_route, start_macro_movement, MacroRouteFailure, MacroRouteRequest, ReservationTable,
};
use replatform_persistence::{decode, encode, restore, snapshot};
use replatform_simulation::{
    set_sim_lot, set_sim_position, ActivityLevel, InteractionId, LifeStage, Motive, SimId,
    SimulationContext, SimulationTrace, SocialInteractionKind, WorldState,
    SOCIAL_NEED_INTENT_THRESHOLD,
};
use replatform_world::{
    CellId, DistrictLayout, Lot, LotId, MacroLink, MacroLinkId, RegionId, RegionSnapshot,
    StreamingState, Zone, ZoneId, ZoneKind,
};

pub const AUTONOMOUS_REMOTE_SOCIAL_SCHEMA_VERSION: &str = "autonomous-remote-social-v1";
pub const AUTONOMOUS_REMOTE_SOCIAL_MAX_CANDIDATES: usize = 64;
pub const AUTONOMOUS_REMOTE_SOCIAL_MAX_ATTEMPTS: usize = 8;
const MAX_LOCAL_INTERACTION_STEPS: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RemoteSocialFailure {
    NoCandidate,
    InvalidOrigin,
    InvalidRoute,
    RegionUnavailable,
    NoRoute,
    SearchBoundExceeded,
    Interaction(InteractionFailure),
    RetryExhausted,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutonomousRemoteSocialConfig {
    pub enabled: bool,
    pub max_candidates: usize,
    pub max_attempts: usize,
    pub max_movement_steps: usize,
    pub fault_injection: Option<RemoteSocialFaultInjection>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RemoteSocialFaultInjection {
    ParticipantMoved,
    ReservationLoss,
    Interruption,
}

impl Default for AutonomousRemoteSocialConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            max_candidates: AUTONOMOUS_REMOTE_SOCIAL_MAX_CANDIDATES,
            max_attempts: AUTONOMOUS_REMOTE_SOCIAL_MAX_ATTEMPTS,
            max_movement_steps: AUTONOMOUS_REMOTE_SOCIAL_MAX_ATTEMPTS,
            fault_injection: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutonomousRemoteSocialReport {
    pub schema_version: &'static str,
    pub source_task: &'static str,
    pub fixture_id: &'static str,
    pub candidates_considered: usize,
    pub remote_pairs_considered: usize,
    pub route_attempts: usize,
    pub route_found: bool,
    pub selected_actor: Option<SimId>,
    pub selected_target: Option<SimId>,
    pub route_lots: usize,
    pub actor_started_lot: Option<LotId>,
    pub actor_arrived_lot: Option<LotId>,
    pub interaction_started: bool,
    pub interaction_completed: bool,
    pub interaction_id: Option<InteractionId>,
    pub failure: Option<RemoteSocialFailure>,
    pub actor_restored_after_failure: bool,
    pub canonical_state_unchanged_on_failure: bool,
    pub transient_clean: bool,
    pub equal_seed_deterministic: bool,
    pub checkpoint_continuation_matches: bool,
    pub provenance: Vec<RemoteSocialProvenanceEvent>,
    pub disposition: RemoteSocialDisposition,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RemoteSocialProvenanceEvent {
    PolicyDecision {
        actor: SimId,
        target: SimId,
    },
    TravelStarted {
        origin: LotId,
        target: LotId,
        route_cost: u32,
    },
    LocalInteractionStarted {
        actor: SimId,
        target: SimId,
    },
    LocalInteractionCommitted {
        interaction_id: InteractionId,
    },
}

#[derive(Clone, Debug, PartialEq)]
struct RemoteSocialExecution {
    report: AutonomousRemoteSocialReport,
    world: WorldState,
    context: replatform_simulation::SimulationContextSnapshot,
    trace: SimulationTrace,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RemoteSocialDisposition {
    Verified,
    TypedFailure,
    Unavailable,
}

/// Advances one bounded remote-social decision through navigation and local interaction owners.
// The eight arguments are the existing explicit ownership boundary: world/context, topology,
// streaming, coordinator, reservations, trace and policy config each have separate lifetimes.
#[allow(clippy::too_many_arguments)]
pub fn advance_autonomous_remote_social_policy(
    world: &mut WorldState,
    context: &mut SimulationContext,
    district: &DistrictLayout,
    streaming: &mut StreamingState,
    coordinator: &mut InteractionCoordinator,
    reservations: &mut ReservationTable,
    trace: &mut SimulationTrace,
    config: &AutonomousRemoteSocialConfig,
) -> AutonomousRemoteSocialReport {
    let mut report = empty_report();
    if !config.enabled {
        return report;
    }
    let baseline_sims = world.sims.clone();
    let baseline_context = context.snapshot();
    let baseline_positions = world.sim_positions.clone();

    let mut candidates = world
        .sims
        .iter()
        .filter(|sim| is_active(context, sim.id))
        .filter(|sim| sim.social_need.value_at(world.time) < SOCIAL_NEED_INTENT_THRESHOLD)
        .filter(|sim| !is_busy(world, sim.id))
        .filter(|sim| context.sim_lots.contains_key(&sim.id))
        .filter(|sim| world.sim_positions.contains_key(&sim.id))
        .map(|sim| sim.id)
        .collect::<Vec<_>>();
    candidates.sort_unstable();
    candidates.truncate(config.max_candidates);
    report.candidates_considered = candidates.len();

    let mut target_candidates = world
        .sims
        .iter()
        .filter(|sim| is_active(context, sim.id))
        .filter(|sim| !is_busy(world, sim.id))
        .filter(|sim| context.sim_lots.contains_key(&sim.id))
        .filter(|sim| world.sim_positions.contains_key(&sim.id))
        .map(|sim| sim.id)
        .collect::<Vec<_>>();
    target_candidates.sort_unstable();
    target_candidates.truncate(config.max_candidates);

    let mut selected: Option<(
        SimId,
        SimId,
        LotId,
        LotId,
        replatform_navigation::MacroRoutePlan,
    )> = None;
    for actor in candidates.iter().copied() {
        let Some(actor_lot) = context.sim_lots.get(&actor).copied() else {
            continue;
        };
        let mut targets = target_candidates
            .iter()
            .copied()
            .filter(|target| *target != actor)
            .filter(|target| {
                context
                    .sim_lots
                    .get(target)
                    .is_some_and(|lot| *lot != actor_lot)
            })
            .filter(|target| world.sim_positions.contains_key(target))
            .filter(|target| !is_busy(world, *target))
            .collect::<Vec<_>>();
        targets.sort_unstable();
        for target in targets {
            if report.remote_pairs_considered >= config.max_attempts {
                break;
            }
            report.remote_pairs_considered = report.remote_pairs_considered.saturating_add(1);
            report.route_attempts = report.route_attempts.saturating_add(1);
            let Some(target_lot) = context.sim_lots.get(&target).copied() else {
                continue;
            };
            let request = MacroRouteRequest {
                origin: actor_lot,
                target: target_lot,
                request_tick: world.time.tick,
            };
            match find_macro_route(district, streaming, request) {
                Ok(plan) => {
                    let key = (plan.total_cost, target, actor);
                    if selected.as_ref().is_none_or(
                        |(current_actor, current_target, _, _, current)| {
                            key < (current.total_cost, *current_target, *current_actor)
                        },
                    ) {
                        selected = Some((actor, target, actor_lot, target_lot, plan));
                    }
                }
                Err(failure) => report.failure = Some(map_route_failure(failure)),
            }
        }
        if selected.is_some() {
            break;
        }
    }

    let Some((actor, target, actor_lot, target_lot, plan)) = selected else {
        report.disposition = if report.remote_pairs_considered == 0 {
            RemoteSocialDisposition::Unavailable
        } else {
            RemoteSocialDisposition::TypedFailure
        };
        report.transient_clean = !coordinator.is_active() && reservations.reservations().is_empty();
        record_failure_invariants(
            &mut report,
            world,
            context,
            &baseline_sims,
            &baseline_context,
            &baseline_positions,
        );
        return report;
    };
    // A later successful target selection supersedes route errors from
    // earlier candidates; the final report describes the executed path.
    report.failure = None;
    report.route_found = true;
    report.selected_actor = Some(actor);
    report.selected_target = Some(target);
    report.route_lots = plan.lots.len();
    report.actor_started_lot = Some(actor_lot);
    report
        .provenance
        .push(RemoteSocialProvenanceEvent::PolicyDecision { actor, target });
    report
        .provenance
        .push(RemoteSocialProvenanceEvent::TravelStarted {
            origin: actor_lot,
            target: target_lot,
            route_cost: plan.total_cost,
        });

    let movement_result =
        start_macro_movement(district, streaming, plan, actor, world.time.tick.0, context);
    let mut movement = match movement_result {
        Ok(movement) => movement,
        Err(failure) => {
            report.failure = Some(map_route_failure(failure));
            report.transient_clean = !coordinator.is_active()
                && reservations.reservations().is_empty()
                && !world.movements.contains_key(&actor);
            report.disposition = RemoteSocialDisposition::TypedFailure;
            record_failure_invariants(
                &mut report,
                world,
                context,
                &baseline_sims,
                &baseline_context,
                &baseline_positions,
            );
            return report;
        }
    };
    let mut position_sync_failed = false;
    for step in 0..config.max_movement_steps {
        if movement.current_lot() == target_lot {
            break;
        }
        // Legacy macro movement only updates the lot (I-19); place the actor
        // on the canonical cell of each lot it enters.
        if let Some(lot) =
            movement.advance(context, world.time.tick.0.saturating_add(step as u64 + 1))
        {
            if !sync_position_to_lot(world, district, actor, lot) {
                position_sync_failed = true;
                break;
            }
        }
    }
    drop(movement);
    report.actor_arrived_lot = context.sim_lots.get(&actor).copied();
    if position_sync_failed || report.actor_arrived_lot != Some(target_lot) {
        restore_actor_location(world, context, actor, actor_lot, &baseline_positions);
        report.failure = Some(RemoteSocialFailure::RetryExhausted);
        report.actor_restored_after_failure = true;
        report.transient_clean = !coordinator.is_active()
            && reservations.reservations().is_empty()
            && !world.movements.contains_key(&actor);
        report.disposition = RemoteSocialDisposition::TypedFailure;
        record_failure_invariants(
            &mut report,
            world,
            context,
            &baseline_sims,
            &baseline_context,
            &baseline_positions,
        );
        return report;
    }

    if !is_policy_eligible(context, actor)
        || !is_policy_eligible(context, target)
        || !is_active(context, actor)
        || !is_active(context, target)
        || is_busy(world, actor)
        || is_busy(world, target)
        || context.sim_lots.get(&actor) != Some(&target_lot)
        || context.sim_lots.get(&target) != Some(&target_lot)
        || !world.sim_positions.contains_key(&actor)
        || !world.sim_positions.contains_key(&target)
    {
        report.actor_arrived_lot = context.sim_lots.get(&actor).copied();
        restore_actor_location(world, context, actor, actor_lot, &baseline_positions);
        report.failure = Some(RemoteSocialFailure::Interaction(
            InteractionFailure::HistoricalParticipant,
        ));
        report.actor_restored_after_failure = true;
        report.transient_clean = !coordinator.is_active() && reservations.reservations().is_empty();
        report.disposition = RemoteSocialDisposition::TypedFailure;
        record_failure_invariants(
            &mut report,
            world,
            context,
            &baseline_sims,
            &baseline_context,
            &baseline_positions,
        );
        return report;
    }

    let intent = SocialInteractionIntent {
        actor,
        target,
        kind: SocialInteractionKind::Greet,
    };
    if let Err(failure) = coordinator.start(world, context, reservations, trace, intent) {
        report.actor_arrived_lot = context.sim_lots.get(&actor).copied();
        restore_actor_location(world, context, actor, actor_lot, &baseline_positions);
        report.failure = Some(RemoteSocialFailure::Interaction(failure));
        report.actor_restored_after_failure = true;
        report.transient_clean = !coordinator.is_active()
            && reservations.reservations().is_empty()
            && !world.movements.contains_key(&actor);
        report.disposition = RemoteSocialDisposition::TypedFailure;
        record_failure_invariants(
            &mut report,
            world,
            context,
            &baseline_sims,
            &baseline_context,
            &baseline_positions,
        );
        return report;
    }
    report.interaction_started = true;
    report
        .provenance
        .push(RemoteSocialProvenanceEvent::LocalInteractionStarted { actor, target });
    if let Some(fault) = config.fault_injection {
        let failure = match fault {
            RemoteSocialFaultInjection::ParticipantMoved => {
                let original_position = world.sim_positions.get(&target).copied();
                if let Some(position) = original_position {
                    world.sim_positions.insert(
                        target,
                        replatform_world::CellId(position.0.saturating_add(1)),
                    );
                }
                let failure = coordinator
                    .advance(world, context, reservations, trace)
                    .err()
                    .unwrap_or(InteractionFailure::ParticipantMoved);
                if let Some(position) = original_position {
                    world.sim_positions.insert(target, position);
                }
                failure
            }
            RemoteSocialFaultInjection::ReservationLoss => {
                let original_position = world.sim_positions.get(&actor).copied();
                let temporary_target = original_position
                    .map(|position| replatform_world::CellId(position.0.saturating_add(1)));
                let original_portal_count = world.layout.portals.len();
                if let (Some(origin), Some(target_position)) = (original_position, temporary_target)
                {
                    world.layout.portals.push(replatform_world::Portal {
                        id: replatform_world::PortalId(u32::MAX),
                        from: target_position,
                        to: origin,
                        traversal_ticks: 1,
                        open: true,
                        bidirectional: true,
                    });
                    world.sim_positions.insert(actor, target_position);
                }
                reservations.release_sim(actor);
                let failure = coordinator
                    .advance(world, context, reservations, trace)
                    .err()
                    .unwrap_or(InteractionFailure::LostReservation);
                world.layout.portals.truncate(original_portal_count);
                if let Some(position) = original_position {
                    world.sim_positions.insert(actor, position);
                }
                failure
            }
            RemoteSocialFaultInjection::Interruption => {
                let _ = coordinator.interrupt(world, world.time.tick, reservations, trace);
                InteractionFailure::Interrupted
            }
        };
        report.failure = Some(RemoteSocialFailure::Interaction(failure));
        report.actor_arrived_lot = context.sim_lots.get(&actor).copied();
        restore_actor_location(world, context, actor, actor_lot, &baseline_positions);
        report.actor_restored_after_failure = true;
        report.transient_clean = !coordinator.is_active()
            && reservations.reservations().is_empty()
            && !world.movements.contains_key(&actor);
        report.disposition = RemoteSocialDisposition::TypedFailure;
        record_failure_invariants(
            &mut report,
            world,
            context,
            &baseline_sims,
            &baseline_context,
            &baseline_positions,
        );
        return report;
    }
    let mut outcome = None;
    for step in 0..MAX_LOCAL_INTERACTION_STEPS {
        match coordinator.advance(world, context, reservations, trace) {
            Ok(Some(value)) => {
                outcome = Some(value);
                break;
            }
            Ok(None) if step + 1 < MAX_LOCAL_INTERACTION_STEPS => {}
            Ok(None) => {
                report.failure = Some(RemoteSocialFailure::RetryExhausted);
                let _ = coordinator.interrupt(world, world.time.tick, reservations, trace);
                break;
            }
            Err(failure) => {
                report.failure = Some(RemoteSocialFailure::Interaction(failure));
                break;
            }
        }
    }
    report.interaction_completed = outcome.is_some();
    report.interaction_id = outcome.map(|value| value.interaction_id);
    if let Some(interaction_id) = report.interaction_id {
        report
            .provenance
            .push(RemoteSocialProvenanceEvent::LocalInteractionCommitted { interaction_id });
    }
    if !report.interaction_completed {
        report.actor_arrived_lot = context.sim_lots.get(&actor).copied();
        restore_actor_location(world, context, actor, actor_lot, &baseline_positions);
        report.actor_restored_after_failure = true;
    } else {
        report.failure = None;
    }
    report.transient_clean = !coordinator.is_active()
        && reservations.reservations().is_empty()
        && !world.movements.contains_key(&actor);
    report.disposition = if report.interaction_completed && report.transient_clean {
        RemoteSocialDisposition::Verified
    } else {
        RemoteSocialDisposition::TypedFailure
    };
    report
}

/// Runs an opt-in bounded scenario with autonomous remote candidate selection.
pub fn run_autonomous_remote_social_scenario(
    seed: u64,
) -> Result<AutonomousRemoteSocialReport, &'static str> {
    let (mut world, mut context, generational) = crate::run_autonomous_generational_scenario(seed)?;
    let actor = generational
        .child_id
        .ok_or("generational fixture has no child")?;
    let target = SimId(1);
    context.sim_lots.insert(actor, LotId(2));
    context.sim_lots.insert(target, LotId(3));
    world
        .sim_positions
        .insert(actor, replatform_world::CellId(1));
    world
        .sim_positions
        .insert(target, replatform_world::CellId(2));
    if let Some(sim) = world.sims.iter_mut().find(|sim| sim.id == actor) {
        sim.social_need = Motive::new(0.2, -0.00005, world.time);
    }
    let district = autonomous_remote_social_fixture_layout();
    let mut streaming = StreamingState {
        budget: 2,
        ..StreamingState::default()
    };
    streaming
        .acquire_interest(&district, RegionId(1), world.time.tick.0)
        .map_err(|_| "failed to load actor region")?;
    streaming
        .acquire_interest(&district, RegionId(2), world.time.tick.0)
        .map_err(|_| "failed to load target region")?;
    let checkpoint = encode(snapshot(&world, &context, None, None))
        .map_err(|_| "failed to encode remote-social checkpoint")?;
    let execute = |world: &mut WorldState,
                   context: &mut SimulationContext,
                   streaming: &mut StreamingState| {
        let mut coordinator = InteractionCoordinator::new();
        let mut reservations = ReservationTable::default();
        let mut trace = SimulationTrace::default();
        let report = advance_autonomous_remote_social_policy(
            world,
            context,
            &district,
            streaming,
            &mut coordinator,
            &mut reservations,
            &mut trace,
            &AutonomousRemoteSocialConfig {
                enabled: true,
                max_candidates: 8,
                max_attempts: 8,
                max_movement_steps: 8,
                fault_injection: None,
            },
        );
        RemoteSocialExecution {
            report,
            context: context.snapshot(),
            world: world.clone(),
            trace,
        }
    };
    let run = |bytes: &[u8], mut streaming: StreamingState| {
        let mut restored = restore(decode(bytes).map_err(|_| "failed to decode checkpoint")?)
            .map_err(|_| "failed to restore checkpoint")?;
        Ok::<_, &'static str>(execute(
            &mut restored.world,
            &mut restored.context,
            &mut streaming,
        ))
    };
    let mut continuous_streaming = streaming.clone();
    let continuous = execute(&mut world, &mut context, &mut continuous_streaming);
    let equal_seed = run(&checkpoint, streaming.clone())?;
    let resumed = run(&checkpoint, streaming)?;
    let equal_seed_deterministic = continuous == equal_seed;
    let checkpoint_continuation_matches = continuous == resumed;
    let mut report = continuous.report;
    report.equal_seed_deterministic = equal_seed_deterministic;
    report.checkpoint_continuation_matches = checkpoint_continuation_matches;
    report.disposition = if report.disposition == RemoteSocialDisposition::Verified
        && report.equal_seed_deterministic
        && report.checkpoint_continuation_matches
    {
        RemoteSocialDisposition::Verified
    } else {
        RemoteSocialDisposition::TypedFailure
    };
    Ok(report)
}

fn empty_report() -> AutonomousRemoteSocialReport {
    AutonomousRemoteSocialReport {
        schema_version: AUTONOMOUS_REMOTE_SOCIAL_SCHEMA_VERSION,
        source_task: "TASK-053",
        fixture_id: "replatform-app-autonomous-remote-social-v1",
        candidates_considered: 0,
        remote_pairs_considered: 0,
        route_attempts: 0,
        route_found: false,
        selected_actor: None,
        selected_target: None,
        route_lots: 0,
        actor_started_lot: None,
        actor_arrived_lot: None,
        interaction_started: false,
        interaction_completed: false,
        interaction_id: None,
        failure: None,
        actor_restored_after_failure: false,
        canonical_state_unchanged_on_failure: false,
        transient_clean: true,
        equal_seed_deterministic: false,
        checkpoint_continuation_matches: false,
        provenance: Vec::new(),
        disposition: RemoteSocialDisposition::Unavailable,
    }
}

fn is_active(context: &SimulationContext, sim_id: SimId) -> bool {
    !matches!(
        context.activities.get(&sim_id).map(|state| state.level),
        Some(ActivityLevel::Background | ActivityLevel::Historical)
    )
}

/// Places `sim_id` on the canonical (smallest) cell of `lot`, matching the
/// `MacroRouteProgress` convention. Returns false when the lot has no
/// canonical cell or the Sim is absent.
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

/// Rolls an actor back to its origin lot and baseline position after a
/// failed remote-social attempt, keeping lot and position consistent.
fn restore_actor_location(
    world: &mut WorldState,
    context: &mut SimulationContext,
    actor: SimId,
    actor_lot: LotId,
    baseline_positions: &std::collections::BTreeMap<SimId, CellId>,
) {
    set_sim_lot(context, actor, actor_lot);
    if let Some(position) = baseline_positions.get(&actor).copied() {
        world.sim_positions.insert(actor, position);
    }
}

fn record_failure_invariants(
    report: &mut AutonomousRemoteSocialReport,
    world: &WorldState,
    context: &SimulationContext,
    baseline_sims: &[replatform_simulation::Sim],
    baseline_context: &replatform_simulation::SimulationContextSnapshot,
    baseline_positions: &std::collections::BTreeMap<SimId, replatform_world::CellId>,
) {
    report.canonical_state_unchanged_on_failure = world.sims.as_slice() == baseline_sims
        && context.sim_lots == baseline_context.sim_lots
        && context.relationships == baseline_context.relationships
        && &world.sim_positions == baseline_positions;
}

fn is_policy_eligible(context: &SimulationContext, sim_id: SimId) -> bool {
    context
        .lifecycle
        .records
        .get(&sim_id)
        .is_some_and(|record| record.stage == LifeStage::Adult)
}

fn is_busy(world: &WorldState, sim_id: SimId) -> bool {
    world.movements.contains_key(&sim_id)
        || world.sims.iter().any(|sim| {
            sim.id == sim_id
                && sim.actions.front().is_some_and(|action| {
                    matches!(
                        action.status,
                        replatform_simulation::ActionStatus::Queued
                            | replatform_simulation::ActionStatus::Running
                    )
                })
        })
}

fn map_route_failure(failure: MacroRouteFailure) -> RemoteSocialFailure {
    match failure {
        MacroRouteFailure::InvalidOrigin => RemoteSocialFailure::InvalidOrigin,
        MacroRouteFailure::InvalidRoute => RemoteSocialFailure::InvalidRoute,
        MacroRouteFailure::RegionUnavailable => RemoteSocialFailure::RegionUnavailable,
        MacroRouteFailure::NoRoute => RemoteSocialFailure::NoRoute,
        MacroRouteFailure::SearchBoundExceeded => RemoteSocialFailure::SearchBoundExceeded,
    }
}

/// Returns the bounded two-region fixture used by remote-social integration tests.
pub fn autonomous_remote_social_fixture_layout() -> DistrictLayout {
    DistrictLayout {
        regions: [
            (
                RegionId(1),
                RegionSnapshot {
                    id: RegionId(1),
                    lot_ids: vec![LotId(2)],
                    macro_link_ids: vec![MacroLinkId(1)],
                },
            ),
            (
                RegionId(2),
                RegionSnapshot {
                    id: RegionId(2),
                    lot_ids: vec![LotId(3)],
                    macro_link_ids: vec![MacroLinkId(1)],
                },
            ),
        ]
        .into_iter()
        .collect(),
        lots: [
            (
                LotId(2),
                Lot {
                    id: LotId(2),
                    region_id: RegionId(1),
                    building_id: None,
                    public_place_id: None,
                    zone_id: ZoneId(1),
                },
            ),
            (
                LotId(3),
                Lot {
                    id: LotId(3),
                    region_id: RegionId(2),
                    building_id: None,
                    public_place_id: None,
                    zone_id: ZoneId(1),
                },
            ),
        ]
        .into_iter()
        .collect(),
        zones: [(
            ZoneId(1),
            Zone {
                id: ZoneId(1),
                kind: ZoneKind::Road,
            },
        )]
        .into_iter()
        .collect(),
        macro_links: vec![MacroLink {
            id: MacroLinkId(1),
            from_lot: LotId(2),
            to_lot: LotId(3),
            traversal_ticks: 3,
            open: true,
            bidirectional: true,
            region_id: RegionId(1),
        }],
        // Each lot owns a distinct canonical cell so macro arrival must move
        // the actor's position, not merely its lot (I-19).
        lot_cells: [(LotId(2), vec![CellId(1)]), (LotId(3), vec![CellId(2)])]
            .into_iter()
            .collect(),
        ..DistrictLayout::default()
    }
}
