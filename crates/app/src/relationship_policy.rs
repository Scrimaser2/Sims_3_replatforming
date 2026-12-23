use crate::{InteractionCoordinator, InteractionFailure};
use replatform_autonomy::SocialInteractionIntent;
use replatform_navigation::ReservationTable;
use replatform_simulation::{
    decay_social_state, demo_world, has_canonical_sim_order, relationship_disposition,
    ActionStatus, ActivityLevel, GameTime, InteractionId, LotId, Motive, NeedKind,
    RelationshipDisposition, RelationshipKey, ReplayExternalEvent, SimId, SimulationContext,
    SimulationSeed, SimulationTrace, SocialInteractionKind, Tick, WorldState,
    SOCIAL_DECAY_DEFAULT_INTERVAL_TICKS, SOCIAL_DECAY_DEFAULT_STEP, SOCIAL_NEED_INTENT_THRESHOLD,
};
use std::collections::{BTreeMap, BTreeSet};

pub const RELATIONSHIP_RISK_MAX_CANDIDATES: usize = 64;
const RELATIONSHIP_RISK_MAX_PAIRS: usize = 16;
const RELATIONSHIP_RISK_COOLDOWN_TICKS: u64 = 2;
const RELATIONSHIP_RISK_FIXTURE_TICK: Tick = Tick(1);
const RELATIONSHIP_RISK_NEGATIVE_ENABLED: bool = true;
const RELATIONSHIP_RISK_DECAY_INTERVAL_TICKS: u64 = SOCIAL_DECAY_DEFAULT_INTERVAL_TICKS;
const RELATIONSHIP_RISK_DECAY_STEP: i16 = SOCIAL_DECAY_DEFAULT_STEP;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutonomousRelationshipConfig {
    pub enabled: bool,
    pub max_candidates: usize,
    pub max_pairs_per_step: usize,
    pub cooldown_ticks: u64,
    pub negative_enabled: bool,
}

impl Default for AutonomousRelationshipConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            max_candidates: RELATIONSHIP_RISK_MAX_CANDIDATES,
            max_pairs_per_step: RELATIONSHIP_RISK_MAX_PAIRS,
            cooldown_ticks: RELATIONSHIP_RISK_COOLDOWN_TICKS,
            negative_enabled: RELATIONSHIP_RISK_NEGATIVE_ENABLED,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutonomousRelationshipCompletion {
    pub interaction_id: InteractionId,
    pub pair: (SimId, SimId),
    pub before: RelationshipDisposition,
    pub after: RelationshipDisposition,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
/// Indicates whether candidate selection ran for this policy call.
pub enum RelationshipSelectionStatus {
    #[default]
    Disabled,
    NonCanonicalInput,
    Evaluated,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
/// Bounded counts collected during the relationship policy's existing selection pass.
pub struct RelationshipSelectionDiagnostics {
    pub status: RelationshipSelectionStatus,
    pub world_population_size: usize,
    pub prefix_sim_visits: usize,
    pub outside_prefix_population: usize,
    pub excluded_live_policy: usize,
    pub excluded_inactive: usize,
    pub excluded_social_need_satisfied: usize,
    pub excluded_busy: usize,
    pub actor_candidates: usize,
    pub actors_with_local_target: usize,
    pub actors_without_local_target: usize,
    pub actor_candidates_with_duplicate_pair: usize,
    pub actor_candidates_unvisited_by_pair_budget: usize,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
/// Read-only comparison of local relationship reachability at two candidate-prefix sizes.
pub(crate) struct RelationshipSelectionReachability {
    pub population_sim_ids: BTreeSet<SimId>,
    pub population_sim_ids_with_lot: BTreeSet<SimId>,
    pub population_sim_ids_with_position: BTreeSet<SimId>,
    pub population_sim_ids_with_lot_without_position: BTreeSet<SimId>,
    pub population_position_ids_without_sim: BTreeSet<SimId>,
    pub prefix_sim_ids: BTreeSet<SimId>,
    pub prefix_actor_ids: BTreeSet<SimId>,
    pub prefix_actors_with_local_target: BTreeSet<SimId>,
    pub prefix_eligible_target_ids: BTreeSet<SimId>,
    pub prefix_selected_target_ids: BTreeSet<SimId>,
    pub prefix_pairs: BTreeSet<(SimId, SimId)>,
    pub population_actor_ids: BTreeSet<SimId>,
    pub population_actors_with_local_target: BTreeSet<SimId>,
    pub population_eligible_target_ids: BTreeSet<SimId>,
    pub population_selected_target_ids: BTreeSet<SimId>,
    pub population_pairs: BTreeSet<(SimId, SimId)>,
    pub population_actors_with_same_lot_target: BTreeSet<SimId>,
    pub population_actors_with_positioned_target: BTreeSet<SimId>,
    pub population_actors_with_stationary_target: BTreeSet<SimId>,
    pub population_actors_with_live_policy_target: BTreeSet<SimId>,
    pub population_actors_with_socially_active_target: BTreeSet<SimId>,
    pub population_actors_with_unbusy_target: BTreeSet<SimId>,
    /// Directed (actor, target) reachability edges after all target predicates pass.
    pub population_eligible_edges: BTreeSet<(SimId, SimId)>,
    /// Undirected canonical pairs with at least one eligible actor-to-target edge.
    pub population_eligible_pairs: BTreeSet<(SimId, SimId)>,
}

/// Measures the policy's deterministic local-target predicate without dispatching interactions.
///
/// The ordinary set uses the supplied prefix limit. The comparison set considers the whole world.
pub(crate) fn relationship_selection_reachability(
    world: &WorldState,
    context: &SimulationContext,
    prefix_limit: usize,
) -> RelationshipSelectionReachability {
    if !has_canonical_sim_order(world) {
        return RelationshipSelectionReachability::default();
    }
    let busy_ids = world
        .sims
        .iter()
        .filter(|sim| {
            sim.actions.front().is_some_and(|action| {
                matches!(action.status, ActionStatus::Queued | ActionStatus::Running)
            })
        })
        .map(|sim| sim.id)
        .collect::<BTreeSet<_>>();
    let eligible_ids = world
        .sims
        .iter()
        .filter(|sim| {
            replatform_simulation::is_live_policy_eligible(world, context, sim.id)
                && is_socially_active(context, sim.id)
                && sim.needs.is_urgent(NeedKind::Social, world.time)
                && !busy_ids.contains(&sim.id)
        })
        .map(|sim| sim.id)
        .collect::<Vec<_>>();
    let prefix_len = prefix_limit.min(world.sims.len());
    let prefix_ids = world
        .sims
        .iter()
        .take(prefix_len)
        .map(|sim| sim.id)
        .collect::<BTreeSet<_>>();
    let prefix_actors = eligible_ids
        .iter()
        .copied()
        .filter(|id| prefix_ids.contains(id))
        .collect::<Vec<_>>();
    let population_actors = eligible_ids;
    let prefix_targets = world
        .sims
        .iter()
        .take(prefix_len)
        .map(|sim| sim.id)
        .collect::<Vec<_>>();
    let population_targets = world.sims.iter().map(|sim| sim.id).collect::<Vec<_>>();
    let population_sim_ids = world.sims.iter().map(|sim| sim.id).collect::<BTreeSet<_>>();
    let population_position_ids_without_sim = world
        .sim_positions
        .keys()
        .filter(|id| !population_sim_ids.contains(id))
        .copied()
        .collect();
    let mut result = RelationshipSelectionReachability {
        population_sim_ids,
        population_sim_ids_with_lot: world
            .sims
            .iter()
            .filter(|sim| context.sim_lots.contains_key(&sim.id))
            .map(|sim| sim.id)
            .collect(),
        population_sim_ids_with_position: world
            .sims
            .iter()
            .filter(|sim| world.sim_positions.contains_key(&sim.id))
            .map(|sim| sim.id)
            .collect(),
        population_sim_ids_with_lot_without_position: world
            .sims
            .iter()
            .filter(|sim| {
                context.sim_lots.contains_key(&sim.id) && !world.sim_positions.contains_key(&sim.id)
            })
            .map(|sim| sim.id)
            .collect(),
        population_position_ids_without_sim,
        prefix_sim_ids: prefix_ids,
        prefix_actor_ids: prefix_actors.iter().copied().collect(),
        population_actor_ids: population_actors.iter().copied().collect(),
        ..RelationshipSelectionReachability::default()
    };
    for (
        actor_ids,
        candidate_ids,
        actors_with_target,
        eligible_target_ids,
        selected_target_ids,
        pairs,
    ) in [
        (
            prefix_actors.as_slice(),
            prefix_targets.as_slice(),
            &mut result.prefix_actors_with_local_target,
            &mut result.prefix_eligible_target_ids,
            &mut result.prefix_selected_target_ids,
            &mut result.prefix_pairs,
        ),
        (
            population_actors.as_slice(),
            population_targets.as_slice(),
            &mut result.population_actors_with_local_target,
            &mut result.population_eligible_target_ids,
            &mut result.population_selected_target_ids,
            &mut result.population_pairs,
        ),
    ] {
        for actor_id in actor_ids.iter().copied() {
            let local_targets =
                eligible_local_targets(world, context, actor_id, candidate_ids, &busy_ids)
                    .collect::<Vec<_>>();
            eligible_target_ids.extend(local_targets.iter().copied());
            if let Some(target_id) = local_targets.into_iter().min() {
                actors_with_target.insert(actor_id);
                selected_target_ids.insert(target_id);
                pairs.insert((actor_id.min(target_id), actor_id.max(target_id)));
            }
        }
    }
    collect_local_target_stages(
        world,
        context,
        &population_actors,
        &population_targets,
        &busy_ids,
        &mut result,
    );
    result
}

fn collect_local_target_stages(
    world: &WorldState,
    context: &SimulationContext,
    actors: &[SimId],
    targets: &[SimId],
    busy_ids: &BTreeSet<SimId>,
    result: &mut RelationshipSelectionReachability,
) {
    for actor_id in actors.iter().copied() {
        let actor_lot = context.sim_lots.get(&actor_id).copied();
        let mut candidates = targets
            .iter()
            .copied()
            .filter(|target_id| *target_id != actor_id)
            .filter(|target_id| {
                actor_lot.is_some_and(|lot| context.sim_lots.get(target_id) == Some(&lot))
            })
            .collect::<Vec<_>>();
        if candidates.is_empty() {
            continue;
        }
        result
            .population_actors_with_same_lot_target
            .insert(actor_id);
        candidates.retain(|target_id| world.sim_positions.contains_key(target_id));
        if candidates.is_empty() {
            continue;
        }
        result
            .population_actors_with_positioned_target
            .insert(actor_id);
        candidates.retain(|target_id| !world.movements.contains_key(target_id));
        if candidates.is_empty() {
            continue;
        }
        result
            .population_actors_with_stationary_target
            .insert(actor_id);
        candidates.retain(|target_id| {
            replatform_simulation::is_live_policy_eligible(world, context, *target_id)
        });
        if candidates.is_empty() {
            continue;
        }
        result
            .population_actors_with_live_policy_target
            .insert(actor_id);
        candidates.retain(|target_id| is_socially_active(context, *target_id));
        if candidates.is_empty() {
            continue;
        }
        result
            .population_actors_with_socially_active_target
            .insert(actor_id);
        candidates.retain(|target_id| !busy_ids.contains(target_id));
        if candidates.is_empty() {
            continue;
        }
        result.population_actors_with_unbusy_target.insert(actor_id);
        for target_id in candidates {
            result
                .population_eligible_edges
                .insert((actor_id, target_id));
            result
                .population_eligible_pairs
                .insert((actor_id.min(target_id), actor_id.max(target_id)));
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
/// Bounded observations for dispatch and the coordinator result from one policy pass.
pub struct RelationshipDispatchDiagnostics {
    pub attempted: usize,
    pub policy_revalidation_failed: usize,
    pub started: usize,
    pub start_rejected: usize,
    pub completed: usize,
    pub pending: usize,
    pub advance_failed: usize,
    pub terminal_failed: usize,
    pub start_failures: BTreeMap<InteractionFailure, usize>,
    pub advance_failures: BTreeMap<InteractionFailure, usize>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AutonomousRelationshipReport {
    pub candidates_considered: usize,
    pub pairs_considered: usize,
    pub cooldown_skipped: usize,
    pub started: usize,
    pub completed: usize,
    pub last_completed_interaction: Option<InteractionId>,
    pub last_completed_kind: Option<SocialInteractionKind>,
    pub last_completed_pair: Option<(SimId, SimId)>,
    pub last_completed_before: Option<RelationshipDisposition>,
    pub last_completed_after: Option<RelationshipDisposition>,
    pub completed_interactions: Vec<AutonomousRelationshipCompletion>,
    pub failed: usize,
    pub relationships: usize,
    pub trace_events: usize,
    pub coordinator_active: bool,
    pub reservations: usize,
    pub movements: usize,
    pub negative_started: usize,
    pub negative_completed: usize,
    pub decayed_relationships: usize,
    pub canonical_order: bool,
    /// Typed coordinator events accumulated since its previous drain.
    pub event_provenance: Vec<ReplayExternalEvent>,
    /// True when the coordinator had to evict older entries from its bounded event buffer.
    pub event_provenance_truncated: bool,
}

/// Advances one bounded, stateless relationship-policy step.
///
/// The policy selects only local, active participants and delegates all
/// mutation and cleanup to the existing app coordinator and simulation owner.
pub fn advance_autonomous_relationship_policy(
    world: &mut WorldState,
    context: &mut SimulationContext,
    coordinator: &mut InteractionCoordinator,
    reservations: &mut ReservationTable,
    trace: &mut SimulationTrace,
    config: &AutonomousRelationshipConfig,
) -> AutonomousRelationshipReport {
    advance_autonomous_relationship_policy_with_diagnostics(
        world,
        context,
        coordinator,
        reservations,
        trace,
        config,
    )
    .0
}

/// Advances the existing relationship policy and returns bounded selection observations.
///
/// This opt-in result preserves the original report type and function for existing callers.
pub fn advance_autonomous_relationship_policy_with_diagnostics(
    world: &mut WorldState,
    context: &mut SimulationContext,
    coordinator: &mut InteractionCoordinator,
    reservations: &mut ReservationTable,
    trace: &mut SimulationTrace,
    config: &AutonomousRelationshipConfig,
) -> (
    AutonomousRelationshipReport,
    RelationshipSelectionDiagnostics,
) {
    let (report, selection, _) = advance_autonomous_relationship_policy_with_dispatch_diagnostics(
        world,
        context,
        coordinator,
        reservations,
        trace,
        config,
    );
    (report, selection)
}

/// Advances the policy once and returns bounded dispatch and immediate coordinator outcomes.
///
/// A pending interaction is advanced once on each subsequent policy call.
pub fn advance_autonomous_relationship_policy_with_dispatch_diagnostics(
    world: &mut WorldState,
    context: &mut SimulationContext,
    coordinator: &mut InteractionCoordinator,
    reservations: &mut ReservationTable,
    trace: &mut SimulationTrace,
    config: &AutonomousRelationshipConfig,
) -> (
    AutonomousRelationshipReport,
    RelationshipSelectionDiagnostics,
    RelationshipDispatchDiagnostics,
) {
    let mut report = AutonomousRelationshipReport::default();
    let mut selection = RelationshipSelectionDiagnostics::default();
    let mut dispatch = RelationshipDispatchDiagnostics::default();
    if coordinator.is_active() {
        report.canonical_order = has_canonical_sim_order(world);
        let Some((kind, before)) = coordinator.active_completion_context() else {
            report.failed = 1;
            dispatch.advance_failed = 1;
            dispatch.terminal_failed = 1;
            dispatch
                .advance_failures
                .insert(InteractionFailure::ParticipantBusy, 1);
            finish_relationship_report(
                &mut report,
                coordinator,
                world,
                context,
                reservations,
                trace,
            );
            return (report, selection, dispatch);
        };
        match coordinator.advance(world, context, reservations, trace) {
            Ok(Some(outcome)) => {
                report.completed = 1;
                dispatch.completed = 1;
                report.last_completed_interaction = Some(outcome.interaction_id);
                report.last_completed_kind = Some(kind);
                report.last_completed_pair = Some((outcome.actor, outcome.target));
                report.last_completed_before = Some(before);
                let after = relationship_disposition(context, outcome.actor, outcome.target);
                report.last_completed_after = Some(after);
                report
                    .completed_interactions
                    .push(AutonomousRelationshipCompletion {
                        interaction_id: outcome.interaction_id,
                        pair: (outcome.actor, outcome.target),
                        before,
                        after,
                    });
                if kind == SocialInteractionKind::Insult {
                    report.negative_completed = 1;
                }
            }
            Ok(None) => {
                report.failed = 1;
                dispatch.pending = 1;
                finish_relationship_report(
                    &mut report,
                    coordinator,
                    world,
                    context,
                    reservations,
                    trace,
                );
                return (report, selection, dispatch);
            }
            Err(failure) => {
                report.failed = 1;
                dispatch.advance_failed = 1;
                dispatch.terminal_failed = 1;
                dispatch.advance_failures.insert(failure, 1);
            }
        }
        finish_relationship_report(
            &mut report,
            coordinator,
            world,
            context,
            reservations,
            trace,
        );
        return (report, selection, dispatch);
    }
    if !config.enabled {
        return (report, selection, dispatch);
    }
    report.canonical_order = has_canonical_sim_order(world);
    if !report.canonical_order {
        selection.status = RelationshipSelectionStatus::NonCanonicalInput;
        return (report, selection, dispatch);
    }
    selection.status = RelationshipSelectionStatus::Evaluated;
    report.decayed_relationships = decay_social_state(
        context,
        world.time.tick,
        RELATIONSHIP_RISK_DECAY_INTERVAL_TICKS,
        RELATIONSHIP_RISK_DECAY_STEP,
    )
    .relationships_changed;

    let max_candidates = config.max_candidates.min(world.sims.len());
    let bounded_sims = world.sims.iter().take(max_candidates).collect::<Vec<_>>();
    selection.world_population_size = world.sims.len();
    selection.prefix_sim_visits = bounded_sims.len();
    selection.outside_prefix_population =
        selection.world_population_size - selection.prefix_sim_visits;
    let busy_ids = bounded_sims
        .iter()
        .filter(|sim| {
            sim.actions.front().is_some_and(|action| {
                matches!(action.status, ActionStatus::Queued | ActionStatus::Running)
            })
        })
        .map(|sim| sim.id)
        .collect::<BTreeSet<_>>();
    let mut candidate_ids = Vec::new();
    for sim in &bounded_sims {
        if !replatform_simulation::is_live_policy_eligible(world, context, sim.id) {
            selection.excluded_live_policy += 1;
            continue;
        }
        if !is_socially_active(context, sim.id) {
            selection.excluded_inactive += 1;
            continue;
        }
        if sim
            .needs
            .meets_threshold(NeedKind::Social, world.time, SOCIAL_NEED_INTENT_THRESHOLD)
        {
            selection.excluded_social_need_satisfied += 1;
            continue;
        }
        if busy_ids.contains(&sim.id) {
            selection.excluded_busy += 1;
            continue;
        }
        candidate_ids.push(sim.id);
    }
    candidate_ids.sort_unstable();
    report.candidates_considered = candidate_ids.len();
    selection.actor_candidates = candidate_ids.len();
    let mut seen_pairs = BTreeSet::new();

    'pairs: for (candidate_index, actor_id) in candidate_ids.iter().copied().enumerate() {
        if report.pairs_considered >= config.max_pairs_per_step {
            selection.actor_candidates_unvisited_by_pair_budget =
                candidate_ids.len() - candidate_index;
            break;
        }
        let Some(selected_target_id) =
            select_local_target(world, context, actor_id, &candidate_ids, &busy_ids)
        else {
            selection.actors_without_local_target += 1;
            continue;
        };
        selection.actors_with_local_target += 1;
        let Some(pair_key) = RelationshipKey::new(actor_id, selected_target_id) else {
            continue;
        };
        // The Sim who was addressed by the previous dyadic interaction takes
        // the next turn, making the post-outcome policy step an actual response.
        let (actor_id, target_id) = if context
            .relationships
            .get(&pair_key)
            .is_some_and(|state| state.interaction_count % 2 == 1)
            && actor_id < selected_target_id
        {
            (selected_target_id, actor_id)
        } else {
            (actor_id, selected_target_id)
        };
        if !seen_pairs.insert(pair_key) {
            selection.actor_candidates_with_duplicate_pair += 1;
            continue;
        }
        report.pairs_considered += 1;
        if in_cooldown(context, pair_key, world.time.tick, config.cooldown_ticks) {
            report.cooldown_skipped += 1;
            continue;
        }

        let kind = select_interaction_kind(context, pair_key, config.negative_enabled);
        let before = relationship_disposition(context, pair_key.0, pair_key.1);
        dispatch.attempted = dispatch.attempted.saturating_add(1);
        if !replatform_simulation::is_live_policy_eligible(world, context, actor_id)
            || !replatform_simulation::is_live_policy_eligible(world, context, target_id)
        {
            report.failed += 1;
            dispatch.policy_revalidation_failed =
                dispatch.policy_revalidation_failed.saturating_add(1);
            dispatch.terminal_failed = dispatch.terminal_failed.saturating_add(1);
            continue;
        }
        let intent = SocialInteractionIntent {
            actor: actor_id,
            target: target_id,
            kind,
        };
        match coordinator.start(world, context, reservations, trace, intent) {
            Ok(()) => {
                report.started += 1;
                dispatch.started = dispatch.started.saturating_add(1);
                if kind == SocialInteractionKind::Insult {
                    report.negative_started = report.negative_started.saturating_add(1);
                }
                match coordinator.advance(world, context, reservations, trace) {
                    Ok(Some(outcome)) => {
                        report.completed += 1;
                        dispatch.completed = dispatch.completed.saturating_add(1);
                        if outcome.social.conflict {
                            report.negative_completed = report.negative_completed.saturating_add(1);
                        }
                        report.last_completed_interaction = Some(outcome.interaction_id);
                        report.last_completed_kind = Some(kind);
                        report.last_completed_pair = Some((actor_id, target_id));
                        report.last_completed_before = Some(before);
                        report.last_completed_after =
                            Some(relationship_disposition(context, pair_key.0, pair_key.1));
                        report
                            .completed_interactions
                            .push(AutonomousRelationshipCompletion {
                                interaction_id: outcome.interaction_id,
                                pair: (actor_id, target_id),
                                before,
                                after: relationship_disposition(context, pair_key.0, pair_key.1),
                            });
                    }
                    Ok(None) => {
                        // The started interaction stays active (pending) on
                        // the sole coordinator; attempting more pairs now
                        // would only manufacture ParticipantBusy failures
                        // (M-APP-04). Stop the pass here.
                        report.failed += 1;
                        dispatch.pending = dispatch.pending.saturating_add(1);
                        break 'pairs;
                    }
                    Err(failure) => {
                        report.failed += 1;
                        dispatch.advance_failed = dispatch.advance_failed.saturating_add(1);
                        dispatch.terminal_failed = dispatch.terminal_failed.saturating_add(1);
                        let count = dispatch.advance_failures.entry(failure).or_default();
                        *count = count.saturating_add(1);
                    }
                }
            }
            Err(failure) => {
                report.failed += 1;
                dispatch.start_rejected = dispatch.start_rejected.saturating_add(1);
                dispatch.terminal_failed = dispatch.terminal_failed.saturating_add(1);
                let count = dispatch.start_failures.entry(failure).or_default();
                *count = count.saturating_add(1);
            }
        }
    }
    finish_relationship_report(
        &mut report,
        coordinator,
        world,
        context,
        reservations,
        trace,
    );
    (report, selection, dispatch)
}

fn finish_relationship_report(
    report: &mut AutonomousRelationshipReport,
    coordinator: &mut InteractionCoordinator,
    world: &WorldState,
    context: &SimulationContext,
    reservations: &ReservationTable,
    trace: &SimulationTrace,
) {
    report.relationships = context.relationships.len();
    report.trace_events = trace.work_counters().trace_events_emitted as usize;
    report.coordinator_active = coordinator.is_active();
    report.reservations = reservations.reservations().len();
    report.movements = world.movements.len();
    report.event_provenance = coordinator.drain_events();
    report.event_provenance_truncated = coordinator.take_provenance_truncated();
}

fn select_interaction_kind(
    context: &SimulationContext,
    pair_key: RelationshipKey,
    negative_enabled: bool,
) -> SocialInteractionKind {
    let Some(state) = context.relationships.get(&pair_key) else {
        return SocialInteractionKind::Greet;
    };
    if negative_enabled
        && state.interaction_count > 0
        && state.interaction_count % 2 == 1
        && relationship_disposition(context, pair_key.0, pair_key.1)
            != RelationshipDisposition::Hostile
    {
        SocialInteractionKind::Insult
    } else {
        SocialInteractionKind::Greet
    }
}

/// Runs the explicit bounded enabled relationship fixture used by app smoke.
pub fn run_autonomous_relationship_scenario(
    seed: u64,
) -> (WorldState, SimulationContext, AutonomousRelationshipReport) {
    let mut world = demo_world();
    let template = world.sims[0].clone();
    world.sims.push(replatform_simulation::Sim {
        id: SimId(2),
        ..template
    });
    world.time = GameTime::new(RELATIONSHIP_RISK_FIXTURE_TICK);
    world.sims[0].needs.social = Motive::new(0.2, 0.0, world.time);
    world.sims[1].needs.social = Motive::new(0.2, 0.0, world.time);
    world
        .sim_positions
        .insert(SimId(1), replatform_simulation::CellId(1));
    world
        .sim_positions
        .insert(SimId(2), replatform_simulation::CellId(1));

    let mut context = SimulationContext::new(SimulationSeed(seed));
    context.sim_lots.insert(SimId(1), LotId(1));
    context.sim_lots.insert(SimId(2), LotId(1));
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    let report = advance_autonomous_relationship_policy(
        &mut world,
        &mut context,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRelationshipConfig {
            enabled: true,
            ..AutonomousRelationshipConfig::default()
        },
    );
    (world, context, report)
}

fn select_local_target(
    world: &WorldState,
    context: &SimulationContext,
    actor_id: SimId,
    candidate_ids: &[SimId],
    busy_ids: &BTreeSet<SimId>,
) -> Option<SimId> {
    eligible_local_targets(world, context, actor_id, candidate_ids, busy_ids).min()
}

fn eligible_local_targets<'a>(
    world: &'a WorldState,
    context: &'a SimulationContext,
    actor_id: SimId,
    candidate_ids: &'a [SimId],
    busy_ids: &'a BTreeSet<SimId>,
) -> impl Iterator<Item = SimId> + 'a {
    let actor_lot = context.sim_lots.get(&actor_id).copied();
    candidate_ids
        .iter()
        .copied()
        .filter(move |candidate_id| *candidate_id != actor_id)
        .filter(|candidate_id| {
            replatform_simulation::is_live_policy_eligible(world, context, *candidate_id)
        })
        .filter(|candidate_id| is_socially_active(context, *candidate_id))
        .filter(move |candidate_id| {
            actor_lot.is_some_and(|lot| context.sim_lots.get(candidate_id) == Some(&lot))
        })
        .filter(|candidate_id| world.sim_positions.contains_key(candidate_id))
        .filter(|candidate_id| !world.movements.contains_key(candidate_id))
        .filter(|candidate_id| !busy_ids.contains(candidate_id))
}

fn is_socially_active(context: &SimulationContext, sim_id: SimId) -> bool {
    !matches!(
        context.activities.get(&sim_id).map(|state| state.level),
        Some(ActivityLevel::Background | ActivityLevel::Historical)
    )
}

fn in_cooldown(
    context: &SimulationContext,
    key: RelationshipKey,
    tick: Tick,
    cooldown_ticks: u64,
) -> bool {
    context
        .relationships
        .get(&key)
        .and_then(|state| state.last_interaction)
        .is_some_and(|last| tick.0.saturating_sub(last.0) < cooldown_ticks)
}
