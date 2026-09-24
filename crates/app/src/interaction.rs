use replatform_autonomy::SocialInteractionIntent;
use replatform_navigation::{
    advance_reserved_movement, find_route, start_reserved_movement, ReservationTable, RouteFailure,
    RouteRequest,
};
use replatform_simulation::{
    apply_social_interaction, interrupt_movement, restore_social_need, ActionStatus, ActivityLevel,
    InteractionId, SimId, SimulationContext, SimulationTrace, SocialInteractionFailure,
    SocialOutcome, Tick, TraceEvent, WorldState, SOCIAL_NEED_INTENT_THRESHOLD,
};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_INTERACTION_ATTEMPTS: u8 = 3;
const MAX_RETRY_ENTRIES: usize = 4_096;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum InteractionFailure {
    InvalidActor,
    InvalidTarget,
    SelfInteraction,
    SocialNeedSatisfied,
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
}

#[derive(Default)]
pub struct InteractionCoordinator {
    claims: BTreeSet<SimId>,
    attempts: BTreeMap<(SimId, SimId), u8>,
    next_interaction_id: u64,
    active: Option<ActiveInteraction>,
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
        let attempt = self.attempts.get(&pair).copied().unwrap_or(0);
        if attempt >= MAX_INTERACTION_ATTEMPTS {
            return Err(InteractionFailure::RepeatedFailureExhausted);
        }
        if self.claims.contains(&intent.actor) || self.claims.contains(&intent.target) {
            return Err(InteractionFailure::ParticipantBusy);
        }
        self.claims.insert(intent.actor);
        self.claims.insert(intent.target);

        let actor_position = *world
            .sim_positions
            .get(&intent.actor)
            .ok_or(InteractionFailure::MissingPosition)?;
        let target_position = *world
            .sim_positions
            .get(&intent.target)
            .ok_or(InteractionFailure::MissingPosition)?;
        let interaction_id = loop {
            let candidate = InteractionId(self.next_interaction_id);
            self.next_interaction_id = self.next_interaction_id.saturating_add(1);
            if !context.applied_interactions.contains(&candidate) {
                break candidate;
            }
        };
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
                    return Err(self.record_failure(pair, route_failure(explanation.failure)));
                }
            };
            if let Err(failure) =
                start_reserved_movement(world, reservations, route_request, &route, trace)
            {
                trace_interaction_failure(trace, world.time.tick, intent.actor);
                self.release_pair(intent.actor, intent.target, world, reservations, trace);
                return Err(self.record_failure(pair, route_failure(Some(failure))));
            }
        }
        let lot_id = context
            .sim_lots
            .get(&intent.actor)
            .copied()
            .ok_or(InteractionFailure::LotMismatch)?;
        self.active = Some(ActiveInteraction {
            interaction_id,
            actor: intent.actor,
            target: intent.target,
            target_position,
            lot_id,
            kind: intent.kind,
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
        if context.sim_lots.get(&active.target) != Some(&active.lot_id)
            || world.sim_positions.get(&active.target) != Some(&active.target_position)
            || world.movements.contains_key(&active.target)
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
        let actor = world
            .sims
            .iter()
            .find(|sim| sim.id == intent.actor)
            .expect("actor existence checked above");
        if actor.social_need.value_at(world.time) >= SOCIAL_NEED_INTENT_THRESHOLD {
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
        self.record_failure((active.actor, active.target), failure)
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
            if let Some(oldest) = self.attempts.keys().next().copied() {
                self.attempts.remove(&oldest);
            }
        }
        let attempts = self.attempts.entry(pair).or_default();
        *attempts = attempts.saturating_add(1);
        if *attempts >= MAX_INTERACTION_ATTEMPTS {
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
