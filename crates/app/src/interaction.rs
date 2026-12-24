use replatform_autonomy::SocialInteractionIntent;
use replatform_navigation::{
    advance_reserved_movement, find_route, start_reserved_movement, ReservationTable, RouteFailure,
    RouteRequest,
};
use replatform_simulation::{
    apply_social_interaction, interrupt_movement, relationship_disposition, restore_social_need,
    ActionStatus, ActivityLevel, InteractionId, NeedKind, RelationshipDisposition,
    ReplayExternalEvent, ReplayInteractionCleanup, ReplayInteractionOutcome, SimId,
    SimulationContext, SimulationTrace, SocialInteractionFailure, SocialOutcome, Tick, TraceEvent,
    WorldState, SOCIAL_NEED_INTENT_THRESHOLD,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const MAX_INTERACTION_ATTEMPTS: u8 = 3;
const MAX_RETRY_ENTRIES: usize = 4_096;
const MAX_PROVENANCE_EVENTS: usize = 4_096;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum InteractionFailure {
    InvalidActor,
    MissingActor,
    InvalidTarget,
    SelfInteraction,
    SocialNeedSatisfied,
    NotLivePolicyEligible,
    HistoricalParticipant,
    MissingPosition,
    ParticipantBusy,
    ParticipantMoved,
    LotMismatch,
    NoRoute,
    InvalidRoute,
    ReservationBlocked,
    LostReservation,
    Interrupted,
    UnsupportedInteraction,
    Social(SocialInteractionFailure),
    RepeatedFailureExhausted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InteractionOutcome {
    pub interaction_id: InteractionId,
    pub actor: SimId,
    pub target: SimId,
    pub social: SocialOutcome,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ActiveInteraction {
    interaction_id: InteractionId,
    actor: SimId,
    target: SimId,
    target_position: replatform_simulation::CellId,
    lot_id: replatform_world::LotId,
    kind: replatform_simulation::SocialInteractionKind,
    relationship_before: RelationshipDisposition,
}

/// Bounded retry state for one pair: failure count plus the sequence of its
/// last recorded failure, so eviction can drop the oldest entry (M-APP-01).
#[derive(Clone, Copy, Debug, Default)]
struct AttemptRecord {
    count: u8,
    sequence: u64,
}

#[derive(Default)]
pub struct InteractionCoordinator {
    claims: BTreeSet<SimId>,
    attempts: BTreeMap<(SimId, SimId), AttemptRecord>,
    next_attempt_sequence: u64,
    next_interaction_id: u64,
    active: Option<ActiveInteraction>,
    events: VecDeque<ReplayExternalEvent>,
    provenance_truncated: bool,
}

impl InteractionCoordinator {
    pub fn new() -> Self {
        Self {
            next_interaction_id: 1,
            ..Self::default()
        }
    }

    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    /// Participants of the active interaction, if any.
    ///
    /// The daily loop uses this to keep the claimed target from receiving an
    /// autonomy decision that would make the interaction abort.
    pub fn active_participants(&self) -> Option<(SimId, SimId)> {
        self.active.map(|active| (active.actor, active.target))
    }

    /// Avoids retrying an intent when its participants are already owned or its retry budget is spent.
    pub fn can_attempt(&self, intent: SocialInteractionIntent) -> bool {
        let pair = (intent.actor, intent.target);
        self.active.is_none()
            && !self.claims.contains(&intent.actor)
            && !self.claims.contains(&intent.target)
            && self.attempts.get(&pair).map_or(0, |record| record.count) < MAX_INTERACTION_ATTEMPTS
    }

    /// Captures the active interaction's policy context before it is advanced.
    pub fn active_completion_context(
        &self,
    ) -> Option<(
        replatform_simulation::SocialInteractionKind,
        RelationshipDisposition,
    )> {
        self.active
            .map(|active| (active.kind, active.relationship_before))
    }

    /// Returns and clears typed replay provenance emitted by this coordinator.
    pub fn drain_events(&mut self) -> Vec<ReplayExternalEvent> {
        std::mem::take(&mut self.events).into_iter().collect()
    }

    /// Reports and clears whether provenance was evicted since the previous check.
    pub fn take_provenance_truncated(&mut self) -> bool {
        std::mem::take(&mut self.provenance_truncated)
    }

    pub fn start(
        &mut self,
        world: &mut WorldState,
        context: &SimulationContext,
        reservations: &mut ReservationTable,
        trace: &mut SimulationTrace,
        intent: SocialInteractionIntent,
    ) -> Result<(), InteractionFailure> {
        if self.active.is_some() {
            return Err(InteractionFailure::ParticipantBusy);
        }
        if !matches!(
            intent.kind,
            replatform_simulation::SocialInteractionKind::Greet
                | replatform_simulation::SocialInteractionKind::Insult
        ) {
            return Err(InteractionFailure::UnsupportedInteraction);
        }
        self.validate_participants(world, context, reservations, intent)?;
        let pair = (intent.actor, intent.target);
        let attempt = self.attempts.get(&pair).map_or(0, |record| record.count);
        if attempt >= MAX_INTERACTION_ATTEMPTS {
            return Err(InteractionFailure::RepeatedFailureExhausted);
        }
        if self.claims.contains(&intent.actor) || self.claims.contains(&intent.target) {
            return Err(InteractionFailure::ParticipantBusy);
        }
        let actor_position = *world
            .sim_positions
            .get(&intent.actor)
            .ok_or(InteractionFailure::MissingPosition)?;
        let target_position = *world
            .sim_positions
            .get(&intent.target)
            .ok_or(InteractionFailure::MissingPosition)?;
        let lot_id = context
            .sim_lots
            .get(&intent.actor)
            .copied()
            .ok_or(InteractionFailure::LotMismatch)?;
        let relationship_before = relationship_disposition(context, intent.actor, intent.target);
        self.claims.insert(intent.actor);
        self.claims.insert(intent.target);
        let interaction_id = loop {
            let candidate = InteractionId(self.next_interaction_id);
            self.next_interaction_id = self.next_interaction_id.saturating_add(1);
            if !context.applied_interactions.contains(&candidate) {
                break candidate;
            }
        };
        self.record_event(ReplayExternalEvent::InteractionIntent {
            tick: world.time.tick,
            interaction_id,
            actor: intent.actor,
            target: intent.target,
            kind: intent.kind,
        });
        let route_request = RouteRequest {
            sim_id: intent.actor,
            origin: actor_position,
            target: target_position,
            object_id: None,
            action_id: None,
            request_tick: world.time.tick,
            request_sequence: u64::from(attempt),
        };
        if actor_position != target_position {
            let route = match find_route(world, route_request) {
                Ok(route) => route,
                Err(explanation) => {
                    trace_interaction_failure(trace, world.time.tick, intent.actor);
                    self.release_pair(intent.actor, intent.target, world, reservations, trace);
                    self.record_terminal(
                        interaction_id,
                        intent.actor,
                        intent.target,
                        world.time.tick,
                        ReplayInteractionOutcome::Failed,
                        ReplayInteractionCleanup::Failed,
                    );
                    return Err(self.record_failure(pair, route_failure(explanation.failure)));
                }
            };
            if let Err(failure) =
                start_reserved_movement(world, reservations, route_request, &route, trace)
            {
                trace_interaction_failure(trace, world.time.tick, intent.actor);
                self.release_pair(intent.actor, intent.target, world, reservations, trace);
                self.record_terminal(
                    interaction_id,
                    intent.actor,
                    intent.target,
                    world.time.tick,
                    ReplayInteractionOutcome::Failed,
                    ReplayInteractionCleanup::Failed,
                );
                return Err(self.record_failure(pair, route_failure(Some(failure))));
            }
        }
        self.record_event(ReplayExternalEvent::InteractionReservation {
            tick: world.time.tick,
            interaction_id,
            actor: intent.actor,
            target: intent.target,
        });
        self.active = Some(ActiveInteraction {
            interaction_id,
            actor: intent.actor,
            target: intent.target,
            target_position,
            lot_id,
            kind: intent.kind,
            relationship_before,
        });
        Ok(())
    }

    pub fn advance(
        &mut self,
        world: &mut WorldState,
        context: &mut SimulationContext,
        reservations: &mut ReservationTable,
        trace: &mut SimulationTrace,
    ) -> Result<Option<InteractionOutcome>, InteractionFailure> {
        let Some(active) = self.active else {
            return Ok(None);
        };
        // A removed actor must not be reported as a satisfied social need or
        // as generically ineligible (M-APP-02); check existence first.
        if !world.sims.iter().any(|sim| sim.id == active.actor) {
            trace_interaction_failure(trace, world.time.tick, active.actor);
            return Err(self.abort(
                active,
                world,
                reservations,
                trace,
                InteractionFailure::MissingActor,
            ));
        }
        if !replatform_simulation::is_live_policy_eligible(world, context, active.actor)
            || !replatform_simulation::is_live_policy_eligible(world, context, active.target)
        {
            trace_interaction_failure(trace, world.time.tick, active.actor);
            return Err(self.abort(
                active,
                world,
                reservations,
                trace,
                InteractionFailure::NotLivePolicyEligible,
            ));
        }
        if !is_socially_active(context, active.actor) || !is_socially_active(context, active.target)
        {
            trace_interaction_failure(trace, world.time.tick, active.actor);
            return Err(self.abort(
                active,
                world,
                reservations,
                trace,
                InteractionFailure::HistoricalParticipant,
            ));
        }
        if world
            .sims
            .iter()
            .find(|sim| sim.id == active.actor)
            .is_some_and(|actor| {
                actor.needs.meets_threshold(
                    NeedKind::Social,
                    world.time,
                    SOCIAL_NEED_INTENT_THRESHOLD,
                )
            })
        {
            trace_interaction_failure(trace, world.time.tick, active.actor);
            return Err(self.abort(
                active,
                world,
                reservations,
                trace,
                InteractionFailure::SocialNeedSatisfied,
            ));
        }
        if world.sims.iter().any(|sim| {
            sim.id == active.actor
                && sim.actions.front().is_some_and(|action| {
                    matches!(action.status, ActionStatus::Queued | ActionStatus::Running)
                })
        }) {
            trace_interaction_failure(trace, world.time.tick, active.actor);
            return Err(self.abort(
                active,
                world,
                reservations,
                trace,
                InteractionFailure::ParticipantBusy,
            ));
        }
        if context.sim_lots.get(&active.target) != Some(&active.lot_id)
            || world.sim_positions.get(&active.target) != Some(&active.target_position)
            || world.movements.contains_key(&active.target)
            || reservations
                .reservations()
                .iter()
                .any(|reservation| reservation.sim_id == active.target)
            || world.sims.iter().any(|sim| {
                sim.id == active.target
                    && sim.actions.front().is_some_and(|action| {
                        matches!(action.status, ActionStatus::Queued | ActionStatus::Running)
                    })
            })
        {
            trace_interaction_failure(trace, world.time.tick, active.actor);
            return Err(self.abort(
                active,
                world,
                reservations,
                trace,
                InteractionFailure::ParticipantMoved,
            ));
        }
        if world.sim_positions.get(&active.actor) == Some(&active.target_position) {
            return self
                .apply(active, world, context, reservations, trace)
                .map(Some);
        }
        let movement = advance_reserved_movement(world, reservations, active.actor, trace);
        match movement {
            Some(true)
                if world.sim_positions.get(&active.actor) == Some(&active.target_position) =>
            {
                self.apply(active, world, context, reservations, trace)
                    .map(Some)
            }
            Some(false) if world.movements.contains_key(&active.actor) => Ok(None),
            Some(false) | None => {
                trace_interaction_failure(trace, world.time.tick, active.actor);
                Err(self.abort(
                    active,
                    world,
                    reservations,
                    trace,
                    InteractionFailure::LostReservation,
                ))
            }
            Some(true) => {
                trace_interaction_failure(trace, world.time.tick, active.actor);
                Err(self.abort(
                    active,
                    world,
                    reservations,
                    trace,
                    InteractionFailure::Interrupted,
                ))
            }
        }
    }

    pub fn interrupt(
        &mut self,
        world: &mut WorldState,
        tick: Tick,
        reservations: &mut ReservationTable,
        trace: &mut SimulationTrace,
    ) -> Option<InteractionFailure> {
        let active = self.active?;
        trace_interaction_failure(trace, tick, active.actor);
        Some(self.abort(
            active,
            world,
            reservations,
            trace,
            InteractionFailure::Interrupted,
        ))
    }

    fn validate_participants(
        &self,
        world: &WorldState,
        context: &SimulationContext,
        reservations: &ReservationTable,
        intent: SocialInteractionIntent,
    ) -> Result<(), InteractionFailure> {
        if !world.sims.iter().any(|sim| sim.id == intent.actor) {
            return Err(InteractionFailure::InvalidActor);
        }
        if !world.sims.iter().any(|sim| sim.id == intent.target) {
            return Err(InteractionFailure::InvalidTarget);
        }
        if intent.actor == intent.target {
            return Err(InteractionFailure::SelfInteraction);
        }
        if !replatform_simulation::is_live_policy_eligible(world, context, intent.actor)
            || !replatform_simulation::is_live_policy_eligible(world, context, intent.target)
        {
            return Err(InteractionFailure::NotLivePolicyEligible);
        }
        let actor = world
            .sims
            .iter()
            .find(|sim| sim.id == intent.actor)
            .expect("actor existence checked above");
        if actor
            .needs
            .meets_threshold(NeedKind::Social, world.time, SOCIAL_NEED_INTENT_THRESHOLD)
        {
            return Err(InteractionFailure::SocialNeedSatisfied);
        }
        if !is_socially_active(context, intent.actor) || !is_socially_active(context, intent.target)
        {
            return Err(InteractionFailure::HistoricalParticipant);
        }
        let actor_lot = context
            .sim_lots
            .get(&intent.actor)
            .ok_or(InteractionFailure::LotMismatch)?;
        if context.sim_lots.get(&intent.target) != Some(actor_lot) {
            return Err(InteractionFailure::LotMismatch);
        }
        if !world.sim_positions.contains_key(&intent.actor)
            || !world.sim_positions.contains_key(&intent.target)
        {
            return Err(InteractionFailure::MissingPosition);
        }
        if world.movements.contains_key(&intent.actor)
            || world.movements.contains_key(&intent.target)
            || reservations.reservations().iter().any(|reservation| {
                reservation.sim_id == intent.actor || reservation.sim_id == intent.target
            })
            || world.sims.iter().any(|sim| {
                (sim.id == intent.actor || sim.id == intent.target)
                    && sim.actions.front().is_some_and(|action| {
                        matches!(action.status, ActionStatus::Queued | ActionStatus::Running)
                    })
            })
        {
            return Err(InteractionFailure::ParticipantBusy);
        }
        Ok(())
    }

    fn apply(
        &mut self,
        active: ActiveInteraction,
        world: &mut WorldState,
        context: &mut SimulationContext,
        reservations: &mut ReservationTable,
        trace: &mut SimulationTrace,
    ) -> Result<InteractionOutcome, InteractionFailure> {
        let request = replatform_simulation::SocialInteractionRequest {
            interaction_id: active.interaction_id,
            actor: active.actor,
            target: active.target,
            kind: active.kind,
            context: replatform_simulation::SocialContext {
                tick: world.time.tick,
                lot_id: Some(active.lot_id),
            },
        };
        match apply_social_interaction(world, context, trace, request) {
            Ok(social) => {
                if let Some(actor) = world.sims.iter_mut().find(|sim| sim.id == active.actor) {
                    restore_social_need(actor, world.time);
                }
                if let Some(target) = world.sims.iter_mut().find(|sim| sim.id == active.target) {
                    restore_social_need(target, world.time);
                }
                self.release_pair(active.actor, active.target, world, reservations, trace);
                self.attempts.remove(&(active.actor, active.target));
                self.active = None;
                self.record_terminal(
                    active.interaction_id,
                    active.actor,
                    active.target,
                    world.time.tick,
                    ReplayInteractionOutcome::Completed,
                    ReplayInteractionCleanup::Completed,
                );
                trace.push(TraceEvent {
                    tick: world.time.tick,
                    name: "interaction_completed",
                    value: active.actor.0,
                });
                Ok(InteractionOutcome {
                    interaction_id: active.interaction_id,
                    actor: active.actor,
                    target: active.target,
                    social,
                })
            }
            Err(failure) => {
                trace_interaction_failure(trace, world.time.tick, active.actor);
                Err(self.abort(
                    active,
                    world,
                    reservations,
                    trace,
                    InteractionFailure::Social(failure),
                ))
            }
        }
    }

    fn abort(
        &mut self,
        active: ActiveInteraction,
        world: &mut WorldState,
        reservations: &mut ReservationTable,
        trace: &mut SimulationTrace,
        failure: InteractionFailure,
    ) -> InteractionFailure {
        self.release_pair(active.actor, active.target, world, reservations, trace);
        self.active = None;
        let (outcome, cleanup) = if failure == InteractionFailure::Interrupted {
            (
                ReplayInteractionOutcome::Interrupted,
                ReplayInteractionCleanup::Interrupted,
            )
        } else {
            (
                ReplayInteractionOutcome::Failed,
                ReplayInteractionCleanup::Failed,
            )
        };
        self.record_terminal(
            active.interaction_id,
            active.actor,
            active.target,
            world.time.tick,
            outcome,
            cleanup,
        );
        self.record_failure((active.actor, active.target), failure)
    }

    fn record_terminal(
        &mut self,
        interaction_id: InteractionId,
        actor: SimId,
        target: SimId,
        tick: Tick,
        outcome: ReplayInteractionOutcome,
        reason: ReplayInteractionCleanup,
    ) {
        self.record_event(ReplayExternalEvent::InteractionOutcome {
            tick,
            interaction_id,
            actor,
            target,
            outcome,
        });
        self.record_event(ReplayExternalEvent::InteractionCleanup {
            tick,
            interaction_id,
            actor,
            target,
            reason,
        });
    }

    fn record_event(&mut self, event: ReplayExternalEvent) {
        if self.events.len() == MAX_PROVENANCE_EVENTS {
            self.events.pop_front();
            self.provenance_truncated = true;
        }
        self.events.push_back(event);
    }

    fn release_pair(
        &mut self,
        actor: SimId,
        target: SimId,
        world: &mut WorldState,
        reservations: &mut ReservationTable,
        trace: &mut SimulationTrace,
    ) {
        self.claims.remove(&actor);
        self.claims.remove(&target);
        interrupt_movement(world, actor, trace);
        reservations.release_sim(actor);
    }

    fn record_failure(
        &mut self,
        pair: (SimId, SimId),
        failure: InteractionFailure,
    ) -> InteractionFailure {
        if !self.attempts.contains_key(&pair) && self.attempts.len() >= MAX_RETRY_ENTRIES {
            // Evict the least recently failed pair (smallest sequence; pair
            // key breaks ties deterministically), not the smallest key.
            let oldest = self
                .attempts
                .iter()
                .min_by_key(|(candidate, record)| (record.sequence, *candidate))
                .map(|(candidate, _)| *candidate);
            if let Some(oldest) = oldest {
                self.attempts.remove(&oldest);
            }
        }
        let sequence = self.next_attempt_sequence;
        self.next_attempt_sequence = self.next_attempt_sequence.saturating_add(1);
        let record = self.attempts.entry(pair).or_default();
        record.count = record.count.saturating_add(1);
        record.sequence = sequence;
        if record.count >= MAX_INTERACTION_ATTEMPTS {
            InteractionFailure::RepeatedFailureExhausted
        } else {
            failure
        }
    }
}

fn is_socially_active(context: &SimulationContext, sim_id: SimId) -> bool {
    !matches!(
        context.activities.get(&sim_id).map(|state| state.level),
        Some(ActivityLevel::Background | ActivityLevel::Historical)
    )
}

fn route_failure(failure: Option<RouteFailure>) -> InteractionFailure {
    match failure {
        Some(RouteFailure::ReservationBlocked) => InteractionFailure::ReservationBlocked,
        Some(RouteFailure::InvalidRoute) => InteractionFailure::InvalidRoute,
        Some(RouteFailure::InvalidOrigin) => InteractionFailure::MissingPosition,
        Some(RouteFailure::NoRoute | RouteFailure::SearchBoundExceeded) | None => {
            InteractionFailure::NoRoute
        }
    }
}

fn trace_interaction_failure(trace: &mut SimulationTrace, tick: Tick, actor: SimId) {
    trace.push(TraceEvent {
        tick,
        name: "interaction_failed",
        value: actor.0,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attempts_eviction_removes_oldest_sequence_not_smallest_key() {
        let mut coordinator = InteractionCoordinator::new();
        let refreshed = (SimId(9000), SimId(9001));
        let oldest = (SimId(5000), SimId(5001));
        let smallest_key = (SimId(1), SimId(2));
        for pair in [refreshed, oldest, smallest_key] {
            coordinator.record_failure(pair, InteractionFailure::NoRoute);
        }
        for index in 0..(MAX_RETRY_ENTRIES - 3) {
            coordinator.record_failure(
                (SimId(10_000 + index as u64), SimId(20_000 + index as u64)),
                InteractionFailure::NoRoute,
            );
        }
        assert_eq!(coordinator.attempts.len(), MAX_RETRY_ENTRIES);

        // Refreshing the originally oldest pair makes `oldest` the least
        // recently failed entry, even though `smallest_key` sorts first.
        coordinator.record_failure(refreshed, InteractionFailure::NoRoute);
        coordinator.record_failure((SimId(30_000), SimId(30_001)), InteractionFailure::NoRoute);

        assert_eq!(coordinator.attempts.len(), MAX_RETRY_ENTRIES);
        assert!(coordinator.attempts.contains_key(&refreshed));
        assert!(coordinator.attempts.contains_key(&smallest_key));
        assert!(!coordinator.attempts.contains_key(&oldest));
        assert!(coordinator
            .attempts
            .contains_key(&(SimId(30_000), SimId(30_001))));
    }
}
