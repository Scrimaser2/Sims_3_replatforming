use super::*;
use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const SOCIAL_POSITIVE_THRESHOLD: i16 = 20;
pub const SOCIAL_STRAINED_TENSION_THRESHOLD: i16 = 20;
pub const SOCIAL_HOSTILE_TENSION_THRESHOLD: i16 = 60;
pub const SOCIAL_HOSTILE_NEGATIVE_THRESHOLD: i16 = -60;
pub const SOCIAL_NEED_INTENT_THRESHOLD: f32 = NeedKind::Social.profile().urgency_threshold;
pub const SOCIAL_DECAY_DEFAULT_INTERVAL_TICKS: u64 = TICKS_PER_SECOND * 60 * 10;
pub const SOCIAL_DECAY_DEFAULT_STEP: i16 = 1;
/// Per-Sim bound enforced by `add_emotion` (oldest entry evicted).
pub const EMOTION_CAPACITY_PER_SIM: usize = 4;

pub fn sync_social_need(sim: &mut Sim, time: GameTime) {
    sim.needs.sync(NeedKind::Social, time);
}

pub fn restore_social_need(sim: &mut Sim, time: GameTime) {
    sim.needs.restore(NeedKind::Social, time, 1.0);
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RelationshipDisposition {
    Unknown,
    Neutral,
    Positive,
    Strained,
    Hostile,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SocialPruneReport {
    pub relationships_removed: usize,
    pub emotions_removed: usize,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SocialDecayReport {
    pub relationships_changed: usize,
    pub dimensions_changed: usize,
}

pub fn relationship_state(
    context: &SimulationContext,
    first: SimId,
    second: SimId,
) -> Option<RelationshipState> {
    RelationshipKey::new(first, second).and_then(|key| context.relationships.get(&key).copied())
}

pub fn relationship_disposition(
    context: &SimulationContext,
    first: SimId,
    second: SimId,
) -> RelationshipDisposition {
    let Some(state) = relationship_state(context, first, second) else {
        return RelationshipDisposition::Unknown;
    };
    if state.tension >= SOCIAL_HOSTILE_TENSION_THRESHOLD
        || state.affinity <= SOCIAL_HOSTILE_NEGATIVE_THRESHOLD
        || state.trust <= SOCIAL_HOSTILE_NEGATIVE_THRESHOLD
    {
        RelationshipDisposition::Hostile
    } else if state.tension >= SOCIAL_STRAINED_TENSION_THRESHOLD {
        RelationshipDisposition::Strained
    } else if state.affinity >= SOCIAL_POSITIVE_THRESHOLD
        || state.trust >= SOCIAL_POSITIVE_THRESHOLD
        || state.respect >= SOCIAL_POSITIVE_THRESHOLD
    {
        RelationshipDisposition::Positive
    } else {
        RelationshipDisposition::Neutral
    }
}

pub fn prune_social_state(
    context: &mut SimulationContext,
    active_sim_ids: &BTreeSet<SimId>,
) -> SocialPruneReport {
    let mut report = SocialPruneReport::default();
    context.relationships.retain(|key, _| {
        let keep = active_sim_ids.contains(&key.0) && active_sim_ids.contains(&key.1);
        if !keep {
            report.relationships_removed = report.relationships_removed.saturating_add(1);
        }
        keep
    });
    context
        .social_decay_last
        .retain(|key, _| context.relationships.contains_key(key));
    context.emotions.retain(|sim_id, emotions| {
        if active_sim_ids.contains(sim_id) {
            true
        } else {
            report.emotions_removed = report.emotions_removed.saturating_add(emotions.len());
            false
        }
    });
    report
}

/// Moves relationship dimensions toward neutral after a bounded period without
/// interaction. Decay bookkeeping is persisted separately so this does not
/// rewrite the timestamp of the last actual interaction.
pub fn decay_social_state(
    context: &mut SimulationContext,
    tick: Tick,
    interval_ticks: u64,
    step: i16,
) -> SocialDecayReport {
    let mut report = SocialDecayReport::default();
    if interval_ticks == 0 || step <= 0 {
        return report;
    }
    let relationship_keys = context.relationships.keys().copied().collect::<Vec<_>>();
    for key in relationship_keys {
        let Some(relationship) = context.relationships.get_mut(&key) else {
            continue;
        };
        let baseline = context
            .social_decay_last
            .get(&key)
            .copied()
            .or(relationship.last_interaction)
            .map_or(0, |value| value.0);
        let steps = tick.0.saturating_sub(baseline) / interval_ticks;
        if steps == 0 {
            context.social_decay_last.entry(key).or_insert(tick);
            continue;
        }
        let amount = i16::try_from(steps.saturating_mul(step as u64)).unwrap_or(i16::MAX);
        let before = [
            relationship.affinity,
            relationship.trust,
            relationship.respect,
            relationship.tension,
        ];
        relationship.affinity = move_toward_zero(relationship.affinity, amount);
        relationship.trust = move_toward_zero(relationship.trust, amount);
        relationship.respect = move_toward_zero(relationship.respect, amount);
        relationship.tension = move_toward_zero(relationship.tension, amount);
        context.social_decay_last.insert(key, tick);
        let after = [
            relationship.affinity,
            relationship.trust,
            relationship.respect,
            relationship.tension,
        ];
        if before != after {
            report.relationships_changed = report.relationships_changed.saturating_add(1);
            report.dimensions_changed = report.dimensions_changed.saturating_add(
                before
                    .into_iter()
                    .zip(after)
                    .filter(|(a, b)| a != b)
                    .count(),
            );
        }
    }
    report
}

fn move_toward_zero(value: i16, amount: i16) -> i16 {
    if value > 0 {
        value.saturating_sub(amount).max(0)
    } else {
        value.saturating_add(amount).min(0)
    }
}

/// Validates persisted social state at a save/restore boundary.
pub fn validate_social_state(
    world: &WorldState,
    context: &SimulationContext,
) -> Result<(), &'static str> {
    let active_ids = world.sims.iter().map(|sim| sim.id).collect::<BTreeSet<_>>();
    validate_social_components(
        world.time.tick,
        &active_ids,
        &context.relationships,
        &context.social_decay_last,
        &context.applied_interactions,
        &context.applied_interaction_order,
    )?;
    validate_emotions(world.time.tick, &active_ids, &context.emotions)
}

/// Validates emotion state against the invariants `add_emotion` maintains:
/// active Sim, non-empty list within per-Sim capacity, unique kinds,
/// intensity within the clamped range, and a coherent expiry window
/// (`updated_at <= now < expires_at` when an expiry is set; `None` is a
/// persistent emotion, as `expire_social_state` retains it).
pub fn validate_emotions(
    tick: Tick,
    active_ids: &BTreeSet<SimId>,
    emotions: &BTreeMap<SimId, Vec<EmotionState>>,
) -> Result<(), &'static str> {
    for (sim_id, sim_emotions) in emotions {
        if !active_ids.contains(sim_id)
            || sim_emotions.is_empty()
            || sim_emotions.len() > EMOTION_CAPACITY_PER_SIM
        {
            return Err("invalid social emotion state");
        }
        let mut seen_kinds: Vec<EmotionKind> = Vec::new();
        for emotion in sim_emotions {
            if !(-100..=100).contains(&emotion.intensity)
                || seen_kinds.contains(&emotion.kind)
                || emotion.updated_at > tick
                // Expired-but-coherent entries are inert (removed by the next
                // expire_social_state maintenance); incoherent expiry
                // (expires_at <= updated_at) is still rejected.
                || emotion
                    .expires_at
                    .is_some_and(|expires| expires <= emotion.updated_at)
            {
                return Err("invalid social emotion state");
            }
            seen_kinds.push(emotion.kind);
        }
    }
    Ok(())
}

/// Validates compacted social state, whose transient applied-interaction
/// window is intentionally omitted from the archival representation.
pub fn validate_social_components(
    tick: Tick,
    active_ids: &BTreeSet<SimId>,
    relationships: &BTreeMap<RelationshipKey, RelationshipState>,
    social_decay_last: &BTreeMap<RelationshipKey, Tick>,
    applied_interactions: &BTreeSet<InteractionId>,
    applied_interaction_order: &VecDeque<(Tick, InteractionId)>,
) -> Result<(), &'static str> {
    if relationships.len() > SOCIAL_RELATIONSHIP_CAPACITY
        || applied_interactions.len() > SOCIAL_INTERACTION_WINDOW_CAPACITY
        || applied_interaction_order.len() > SOCIAL_INTERACTION_WINDOW_CAPACITY
        || social_decay_last.len() > SOCIAL_RELATIONSHIP_CAPACITY
    {
        return Err("social state exceeds capacity");
    }
    for (key, state) in relationships {
        if RelationshipKey::new(key.0, key.1) != Some(*key)
            || !active_ids.contains(&key.0)
            || !active_ids.contains(&key.1)
            || !(-100..=100).contains(&state.affinity)
            || !(-100..=100).contains(&state.trust)
            || !(-100..=100).contains(&state.respect)
            || !(-100..=100).contains(&state.tension)
            || state.last_interaction.is_some_and(|value| value > tick)
        {
            return Err("invalid social relationship state");
        }
    }
    if social_decay_last
        .keys()
        .any(|key| !relationships.contains_key(key))
        || social_decay_last.values().any(|value| *value > tick)
        || social_decay_last.iter().any(|(key, decay_tick)| {
            relationships
                .get(key)
                .and_then(|state| state.last_interaction)
                .is_some_and(|interaction_tick| *decay_tick < interaction_tick)
        })
    {
        return Err("invalid social decay state");
    }
    if applied_interactions.len() != applied_interaction_order.len() {
        return Err("invalid applied social interaction history");
    }
    let mut previous_tick = None;
    let mut ordered_ids = BTreeSet::new();
    if applied_interaction_order.iter().any(|(entry_tick, id)| {
        let monotonic = previous_tick.is_none_or(|previous| *entry_tick >= previous);
        previous_tick = Some(*entry_tick);
        !monotonic
            || *entry_tick > tick
            || !applied_interactions.contains(id)
            || !ordered_ids.insert(*id)
    }) || ordered_ids != *applied_interactions
    {
        return Err("invalid applied social interaction history");
    }
    Ok(())
}

pub fn apply_social_interaction(
    world: &WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
    request: SocialInteractionRequest,
) -> Result<SocialOutcome, SocialInteractionFailure> {
    apply_social_interaction_with_resolver(
        world,
        context,
        trace,
        request,
        |context: &mut SimulationContext| (context.next_u64() % 3) as i16 - 1,
    )
}

/// FNV-1a mixing of `(seed, domain, event_id)` into a stream seed. The mix is
/// deterministic and dependency-free so a contact's outcome is reproducible
/// from its canonical event key regardless of what else consumed the global
/// context RNG in the same tick.
fn mix_seed(seed: u64, domain: &str, event_id: u64) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in seed.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    for byte in domain.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    for byte in event_id.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Per-event deterministic RNG stream derived from `(seed, domain, event_id)`.
pub fn event_rng(seed: u64, domain: &str, event_id: u64) -> ChaCha8Rng {
    ChaCha8Rng::seed_from_u64(mix_seed(seed, domain, event_id))
}

/// Applies a social contact using a per-event RNG stream. The relationship
/// transition, identity checks and provenance are the canonical
/// [`apply_social_interaction`] path; only the random modifier source differs.
pub fn apply_social_interaction_streamed(
    world: &WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
    request: SocialInteractionRequest,
    domain: &str,
    event_id: u64,
) -> Result<SocialOutcome, SocialInteractionFailure> {
    let mut rng = event_rng(context.seed.0, domain, event_id);
    apply_social_interaction_with_resolver(world, context, trace, request, move |_context| {
        (rng.next_u64() % 3) as i16 - 1
    })
}

fn apply_social_interaction_with_resolver<F>(
    world: &WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
    request: SocialInteractionRequest,
    mut random: F,
) -> Result<SocialOutcome, SocialInteractionFailure>
where
    F: FnMut(&mut SimulationContext) -> i16,
{
    if !world.sims.iter().any(|sim| sim.id == request.actor) {
        return Err(SocialInteractionFailure::InvalidActor);
    }
    if !world.sims.iter().any(|sim| sim.id == request.target) {
        return Err(SocialInteractionFailure::InvalidTarget);
    }
    let Some(key) = RelationshipKey::new(request.actor, request.target) else {
        return Err(SocialInteractionFailure::SelfInteraction);
    };
    if request.context.tick != world.time.tick {
        return Err(SocialInteractionFailure::InvalidContext);
    }
    if let Some(lot_id) = request.context.lot_id {
        let participants_share_lot = context.sim_lots.get(&request.actor) == Some(&lot_id)
            && context.sim_lots.get(&request.target) == Some(&lot_id);
        if !participants_share_lot {
            return Err(SocialInteractionFailure::UnavailableParticipant);
        }
    }
    if context
        .applied_interactions
        .contains(&request.interaction_id)
    {
        return Err(SocialInteractionFailure::DuplicateInteraction);
    }
    expire_social_state(context, request.context.tick);

    let actor_traits = context
        .traits
        .get(&request.actor)
        .copied()
        .unwrap_or_default();
    let target_traits = context
        .traits
        .get(&request.target)
        .copied()
        .unwrap_or_default();
    let current_relationship = context.relationships.get(&key).copied().unwrap_or_default();
    let actor_anger = emotion_intensity(context, request.actor, EmotionKind::Anger);
    let target_joy = emotion_intensity(context, request.target, EmotionKind::Joy);
    let history_modifier = (current_relationship.affinity + current_relationship.trust
        - current_relationship.tension)
        / 40;
    let emotion_modifier = (actor_anger - target_joy) / 20;
    let context_modifier = request
        .context
        .lot_id
        .map(|lot_id| if lot_id.0 % 2 == 0 { 1 } else { -1 })
        .unwrap_or(0);
    // Drawn after all validation/duplicate checks so rejected requests do not
    // consume the global or per-event stream (TASK-128 RNG contract).
    let random_modifier = random(context);
    let relationship_modifier = history_modifier + emotion_modifier + context_modifier;
    let (affinity_delta, trust_delta, respect_delta, tension_delta, conflict) = social_deltas(
        request.kind,
        actor_traits,
        target_traits,
        relationship_modifier + random_modifier,
    );
    if !context.relationships.contains_key(&key)
        && context.relationships.len() >= SOCIAL_RELATIONSHIP_CAPACITY
    {
        let eviction_key = context
            .relationships
            .iter()
            .min_by_key(|(candidate_key, state)| {
                (
                    state.last_interaction.map_or(0, |tick| tick.0),
                    **candidate_key,
                )
            })
            .map(|(candidate_key, _)| *candidate_key);
        if let Some(eviction_key) = eviction_key {
            context.relationships.remove(&eviction_key);
            context.social_decay_last.remove(&eviction_key);
        }
        context
            .social_decay_last
            .retain(|decay_key, _| context.relationships.contains_key(decay_key));
    }
    let relationship = context.relationships.entry(key).or_default();
    relationship.affinity = clamp_social(relationship.affinity + affinity_delta);
    relationship.trust = clamp_social(relationship.trust + trust_delta);
    relationship.respect = clamp_social(relationship.respect + respect_delta);
    relationship.tension = clamp_social(relationship.tension + tension_delta);
    relationship.interaction_count = relationship.interaction_count.saturating_add(1);
    relationship.last_interaction = Some(request.context.tick);
    context.social_decay_last.remove(&key);
    let relationship_snapshot = *relationship;

    remember_interaction(context, request.context.tick, request.interaction_id);
    if conflict {
        add_emotion(
            context,
            request.actor,
            EmotionKind::Anger,
            40 + i16::from(actor_traits.temper.max(0)),
            request.context.tick,
        );
        add_emotion(
            context,
            request.target,
            EmotionKind::Sadness,
            30 + i16::from(target_traits.empathy.max(0)),
            request.context.tick,
        );
        trace.push(TraceEvent {
            tick: request.context.tick,
            name: "social_conflict",
            value: request.target.0,
        });
    } else {
        add_emotion(
            context,
            request.actor,
            EmotionKind::Joy,
            10 + i16::from(actor_traits.sociability.max(0)),
            request.context.tick,
        );
    }
    trace.push(TraceEvent {
        tick: request.context.tick,
        name: "social_interaction",
        value: request.interaction_id.0,
    });
    trace.push(TraceEvent {
        tick: request.context.tick,
        name: "relationship_changed",
        value: request.actor.0,
    });
    Ok(SocialOutcome {
        relationship: relationship_snapshot,
        conflict,
    })
}

const BACKGROUND_SOCIAL_DOMAIN: &str = "background_social";

/// Bounded background social contact pass.
///
/// Due background events are the only trigger. For each Background Sim the
/// pass picks a deterministic co-located target from a per-event stream, then
/// applies the contact through the canonical social owner
/// (`apply_social_interaction_streamed`). No direct relationship write and no
/// global-RNG consumption happens here, so the outcome depends on the event
/// key, not on the interleaving with Active social interactions.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BackgroundSocialReport {
    pub due_events: usize,
    pub interactions: usize,
    pub skipped: usize,
    pub conflicts: usize,
}

fn background_interaction_id(
    now: Tick,
    actor: SimId,
    target: SimId,
    kind: SocialInteractionKind,
) -> InteractionId {
    let kind_code = match kind {
        SocialInteractionKind::Greet => 1u64,
        SocialInteractionKind::Compliment => 2,
        SocialInteractionKind::Help => 3,
        SocialInteractionKind::Insult => 4,
        SocialInteractionKind::Challenge => 5,
        SocialInteractionKind::Apologize => 6,
    };
    // The target is part of the key: two contacts in the same tick must not
    // collapse into one idempotent ID.
    let mixed = mix_seed(
        now.0,
        "background_contact",
        actor.0 ^ (target.0 << 20) ^ kind_code.wrapping_mul(0x9e37_79b9_7f4a_7c15),
    );
    InteractionId(mixed | 1)
}

pub fn advance_background_social(
    world: &mut WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
) -> BackgroundSocialReport {
    let now = world.time.tick;
    let due: Vec<SimId> = context
        .background_events
        .range(..=now)
        .flat_map(|(_, sim_ids)| sim_ids.iter().copied())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut report = BackgroundSocialReport::default();
    for sim_id in due {
        report.due_events += 1;
        if !world.sims.iter().any(|sim| sim.id == sim_id) {
            report.skipped += 1;
            continue;
        }
        if context
            .activities
            .get(&sim_id)
            .is_some_and(|state| state.level != ActivityLevel::Background)
        {
            report.skipped += 1;
            continue;
        }
        trace.push(TraceEvent {
            tick: now,
            name: "background_event_tick",
            value: sim_id.0,
        });
        let Some(lot) = context.sim_lots.get(&sim_id).copied() else {
            report.skipped += 1;
            continue;
        };
        let mut candidates: Vec<SimId> = world
            .sims
            .iter()
            .filter(|sim| sim.id != sim_id)
            .filter(|sim| context.sim_lots.get(&sim.id) == Some(&lot))
            .filter(|sim| {
                context
                    .lifecycle
                    .records
                    .get(&sim.id)
                    .is_none_or(|record| record.death_tick.is_none())
            })
            .filter(|sim| {
                // Historical Sims are archived and must not be contacted by
                // background social passes (matrix: Historical social = none).
                !context
                    .activities
                    .get(&sim.id)
                    .is_some_and(|state| state.level == ActivityLevel::Historical)
            })
            .map(|sim| sim.id)
            .collect();
        candidates.sort_unstable();
        if candidates.is_empty() {
            report.skipped += 1;
            continue;
        }
        let mut rng = event_rng(
            context.seed.0,
            BACKGROUND_SOCIAL_DOMAIN,
            mix_seed(now.0, "target", sim_id.0),
        );
        let target = candidates[(rng.next_u64() as usize) % candidates.len()];
        let kind = if rng.next_u64().is_multiple_of(4) {
            SocialInteractionKind::Compliment
        } else {
            SocialInteractionKind::Greet
        };
        let interaction_id = background_interaction_id(now, sim_id, target, kind);
        if context.applied_interactions.contains(&interaction_id) {
            report.skipped += 1;
            continue;
        }
        let request = SocialInteractionRequest {
            interaction_id,
            actor: sim_id,
            target,
            kind,
            context: SocialContext {
                tick: now,
                lot_id: Some(lot),
            },
        };
        match apply_social_interaction_streamed(
            world,
            context,
            trace,
            request,
            BACKGROUND_SOCIAL_DOMAIN,
            interaction_id.0,
        ) {
            Ok(outcome) => {
                report.interactions += 1;
                if outcome.conflict {
                    report.conflicts += 1;
                }
                trace.push(TraceEvent {
                    tick: now,
                    name: "background_social_contact",
                    value: interaction_id.0,
                });
            }
            Err(_) => report.skipped += 1,
        }
    }
    report
}

/// Scheduler adapter for the background social pass; the report is
/// observability-only and the canonical effects remain in the context.
pub fn advance_background_social_system(
    world: &mut WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
) {
    let _ = advance_background_social(world, context, trace);
}

fn social_deltas(
    kind: SocialInteractionKind,
    actor: Traits,
    target: Traits,
    modifier: i16,
) -> (i16, i16, i16, i16, bool) {
    let empathy_gap = i16::from(actor.empathy) - i16::from(target.temper);
    let sociability = i16::from(actor.sociability);
    match kind {
        SocialInteractionKind::Greet => (1 + sociability / 20 + modifier, 0, 0, 0, false),
        SocialInteractionKind::Compliment => (2 + empathy_gap / 20 + modifier, 1, 1, 0, false),
        SocialInteractionKind::Help => (2 + empathy_gap / 20 + modifier, 3, 1, -1, false),
        SocialInteractionKind::Insult => (
            -3 - i16::from(target.empathy) / 20 + modifier,
            -2,
            -2,
            4,
            true,
        ),
        SocialInteractionKind::Challenge => (
            -1 + modifier,
            -1,
            2 + i16::from(actor.assertiveness) / 20,
            5,
            true,
        ),
        SocialInteractionKind::Apologize => (1 + modifier, 2, 0, -3, false),
    }
}

pub(crate) const fn clamp_trait(value: i8) -> i8 {
    if value < -100 {
        -100
    } else if value > 100 {
        100
    } else {
        value
    }
}

fn clamp_social(value: i16) -> i16 {
    value.clamp(-100, 100)
}

fn emotion_intensity(context: &SimulationContext, sim_id: SimId, kind: EmotionKind) -> i16 {
    context
        .emotions
        .get(&sim_id)
        .and_then(|emotions| emotions.iter().find(|emotion| emotion.kind == kind))
        .map_or(0, |emotion| emotion.intensity)
}

fn remember_interaction(
    context: &mut SimulationContext,
    tick: Tick,
    interaction_id: InteractionId,
) {
    while context
        .applied_interaction_order
        .front()
        .is_some_and(|(oldest_tick, _)| {
            tick.0.saturating_sub(oldest_tick.0) > SOCIAL_INTERACTION_WINDOW_TICKS
        })
    {
        let Some((_, expired_id)) = context.applied_interaction_order.pop_front() else {
            break;
        };
        context.applied_interactions.remove(&expired_id);
    }
    while context.applied_interaction_order.len() >= SOCIAL_INTERACTION_WINDOW_CAPACITY {
        let Some((_, evicted_id)) = context.applied_interaction_order.pop_front() else {
            break;
        };
        context.applied_interactions.remove(&evicted_id);
    }
    context
        .applied_interaction_order
        .push_back((tick, interaction_id));
    context.applied_interactions.insert(interaction_id);
}

pub fn expire_social_state(context: &mut SimulationContext, tick: Tick) {
    context.emotions.retain(|_, emotions| {
        emotions.retain(|emotion| emotion.expires_at.is_none_or(|expires| expires > tick));
        !emotions.is_empty()
    });
    while context
        .applied_interaction_order
        .front()
        .is_some_and(|(oldest_tick, _)| {
            tick.0.saturating_sub(oldest_tick.0) > SOCIAL_INTERACTION_WINDOW_TICKS
        })
    {
        let Some((_, expired_id)) = context.applied_interaction_order.pop_front() else {
            break;
        };
        context.applied_interactions.remove(&expired_id);
    }
}

pub(crate) fn add_emotion(
    context: &mut SimulationContext,
    sim_id: SimId,
    kind: EmotionKind,
    intensity: i16,
    tick: Tick,
) {
    expire_social_state(context, tick);
    let emotions = context.emotions.entry(sim_id).or_default();
    if let Some(emotion) = emotions.iter_mut().find(|emotion| emotion.kind == kind) {
        emotion.intensity = clamp_social(emotion.intensity.saturating_add(intensity));
        emotion.updated_at = tick;
        emotion.expires_at = Some(Tick(tick.0.saturating_add(20)));
    } else {
        if emotions.len() >= EMOTION_CAPACITY_PER_SIM {
            emotions.remove(0);
        }
        emotions.push(EmotionState {
            kind,
            intensity: clamp_social(intensity),
            updated_at: tick,
            expires_at: Some(Tick(tick.0.saturating_add(20))),
        });
    }
}
