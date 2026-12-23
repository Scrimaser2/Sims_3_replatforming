use crate::{
    apply_estate, plan_estate, register_birth, register_birth_with_parents,
    relationship_disposition, DeathCause, EstateApplyError, EstatePlanError, GenealogyError,
    LifeStage, LifecycleError, Motive, RelationshipDisposition, RelationshipKey, Sim, SimId,
    SimulationContext, SimulationTrace, Tick, WorldState,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const POPULATION_EVENT_CAPACITY: usize = 16_384;
pub const POPULATION_APPLIED_CAPACITY: usize = 16_384;
pub const POPULATION_FAILURE_CAPACITY: usize = 4_096;
/// Maximum backoff delay (ticks) between `Death` retries. Transient estate
/// blocks (active work, pending income) retry with exponential backoff
/// capped here and never reach a terminal failure solely by attempt count:
/// a death blocked longer than any fixed attempt budget must still apply
/// once the block clears (TASK-105 N1). Permanent failure codes remain
/// terminal on the first attempt. All non-`Death` kinds keep
/// single-attempt terminal failure semantics.
pub const POPULATION_DEATH_MAX_BACKOFF_TICKS: u64 = 64;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct PopulationEventId(pub u64);

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PopulationPolicy {
    /// Scenario-owned bounds. `None` means that this coordinator does not impose a
    /// demographic bound; storage and per-step limits still apply.
    #[serde(default)]
    pub max_active_sims: Option<usize>,
    #[serde(default)]
    pub max_households: Option<usize>,
    /// A structural work budget, not a gameplay tuning value.
    #[serde(default = "default_transition_budget")]
    pub max_transitions_per_step: usize,
    #[serde(default = "default_event_capacity")]
    pub event_capacity: usize,
    #[serde(default = "default_applied_capacity")]
    pub applied_capacity: usize,
    #[serde(default = "default_failure_capacity")]
    pub failure_capacity: usize,
    /// Explicit topology supplied by the caller for scheduler-driven home moves.
    #[serde(default)]
    pub known_lots: Option<BTreeSet<crate::LotId>>,
    /// Monotonic topology generation associated with `known_lots`.
    #[serde(default)]
    pub topology_epoch: Option<u64>,
}

const fn default_transition_budget() -> usize {
    256
}
const fn default_event_capacity() -> usize {
    POPULATION_EVENT_CAPACITY
}
const fn default_applied_capacity() -> usize {
    POPULATION_APPLIED_CAPACITY
}
const fn default_failure_capacity() -> usize {
    POPULATION_FAILURE_CAPACITY
}

impl Default for PopulationPolicy {
    fn default() -> Self {
        Self {
            max_active_sims: None,
            max_households: None,
            max_transitions_per_step: default_transition_budget(),
            event_capacity: default_event_capacity(),
            applied_capacity: default_applied_capacity(),
            failure_capacity: default_failure_capacity(),
            known_lots: None,
            topology_epoch: None,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub enum PopulationEventKind {
    Birth {
        sim: Sim,
        birth_tick: Tick,
        parents: Vec<SimId>,
    },
    BirthRequest {
        parents: Vec<SimId>,
        household_id: crate::HouseholdId,
        birth_tick: Tick,
    },
    Death {
        sim_id: SimId,
        cause: DeathCause,
        death_tick: Tick,
    },
    MoveHome {
        household_id: crate::HouseholdId,
        lot_id: crate::LotId,
    },
    MoveHomeAtEpoch {
        household_id: crate::HouseholdId,
        lot_id: crate::LotId,
        #[serde(default)]
        topology_epoch: Option<u64>,
    },
    SplitHousehold {
        source_household: crate::HouseholdId,
        member_ids: Vec<SimId>,
        destination_household: crate::HouseholdId,
        destination_home: crate::LotId,
        #[serde(default)]
        topology_epoch: Option<u64>,
    },
    CohabitationSplit {
        source_household: crate::HouseholdId,
        member_ids: Vec<SimId>,
        destination_household: crate::HouseholdId,
        destination_home: crate::LotId,
        topology_epoch: u64,
        relationship_pair: RelationshipKey,
        relationship_tick: Tick,
    },
    HouseholdJoin {
        source_household: crate::HouseholdId,
        destination_household: crate::HouseholdId,
        member_id: SimId,
        relationship_pair: RelationshipKey,
        relationship_tick: Tick,
    },
    Deferred {
        subject_id: SimId,
        domain: PopulationDomain,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum PopulationDomain {
    Social,
    Career,
    Economy,
    Story,
    HouseholdTransfer,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct PopulationEvent {
    pub id: PopulationEventId,
    pub due_tick: Tick,
    pub kind: PopulationEventKind,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum PopulationFailureCode {
    InvalidEvent,
    UnknownSim,
    UnknownHousehold,
    LifecycleRejected,
    GenealogyRejected,
    UnsupportedTransition,
    PolicyBoundExceeded,
    StaleTopology,
    MissingTopologyEpoch,
    HouseholdRejected,
    UnknownHomeLot,
    OccupiedHomeLot,
    DuplicateDestinationHousehold,
    InvalidMembership,
    InvalidEconomyState,
    AllocatorExhausted,
    Ineligible,
}

impl PopulationFailureCode {
    /// Stable diagnostic label for reports and traces. Exhaustive so a new
    /// failure code cannot silently fall into an anonymous bucket.
    pub const fn label(self) -> &'static str {
        match self {
            Self::InvalidEvent => "InvalidEvent",
            Self::UnknownSim => "UnknownSim",
            Self::UnknownHousehold => "UnknownHousehold",
            Self::LifecycleRejected => "LifecycleRejected",
            Self::GenealogyRejected => "GenealogyRejected",
            Self::UnsupportedTransition => "UnsupportedTransition",
            Self::PolicyBoundExceeded => "PolicyBoundExceeded",
            Self::StaleTopology => "StaleTopology",
            Self::MissingTopologyEpoch => "MissingTopologyEpoch",
            Self::HouseholdRejected => "HouseholdRejected",
            Self::UnknownHomeLot => "UnknownHomeLot",
            Self::OccupiedHomeLot => "OccupiedHomeLot",
            Self::DuplicateDestinationHousehold => "DuplicateDestinationHousehold",
            Self::InvalidMembership => "InvalidMembership",
            Self::InvalidEconomyState => "InvalidEconomyState",
            Self::AllocatorExhausted => "AllocatorExhausted",
            Self::Ineligible => "Ineligible",
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct PopulationFailure {
    pub event: PopulationEvent,
    pub code: PopulationFailureCode,
}

/// Terminal disposition of a pending event removed via the explicit
/// cancel/supersede lifecycle. Kept in its own ledger (not `failed`) so
/// cancelling a stale pending event never depends on failure capacity and
/// the audit trail survives for save-time diagnostics.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum PopulationCancellationDisposition {
    Cancelled,
    SupersededBy(PopulationEventId),
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PopulationCancelledEvent {
    pub event: PopulationEvent,
    pub disposition: PopulationCancellationDisposition,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct PopulationState {
    #[serde(default)]
    pub policy: PopulationPolicy,
    #[serde(default)]
    pub next_event_id: u64,
    #[serde(default)]
    pub next_sim_id: u64,
    #[serde(default)]
    pub pending: BTreeMap<PopulationEventId, PopulationEvent>,
    #[serde(default)]
    pub applied: BTreeMap<PopulationEventId, PopulationEvent>,
    #[serde(default)]
    pub failed: BTreeMap<PopulationEventId, PopulationFailure>,
    #[serde(default)]
    pub cancelled: BTreeMap<PopulationEventId, PopulationCancelledEvent>,
    /// Failed-attempt counts for pending `Death` events awaiting bounded
    /// retry. Entries exist only while the event is pending.
    #[serde(default)]
    pub retry_attempts: BTreeMap<PopulationEventId, u32>,
    #[serde(default)]
    pub last_topology_epoch: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PopulationEnqueueError {
    InvalidEvent,
    ConflictingEvent(PopulationEventId),
    CapacityExceeded,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PopulationEventIdError {
    Exhausted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PopulationCancelError {
    /// No pending event with this id (unknown, applied, or failed);
    /// nothing was mutated.
    NotPending(PopulationEventId),
    /// A cancelled record already exists for this id; nothing was mutated.
    ConflictingEvent(PopulationEventId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PopulationSupersedeError {
    NotPending(PopulationEventId),
    ConflictingEvent(PopulationEventId),
    Enqueue(PopulationEnqueueError),
    /// The replacement was not freshly queued (already queued/applied/
    /// failed/cancelled semantically or by id); the old event is restored.
    ReplacementNotQueued(PopulationEnqueueResult),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PopulationEnqueueResult {
    Queued,
    AlreadyQueued,
    AlreadyApplied,
    AlreadyFailed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PopulationProcessError {
    AppliedCapacityExceeded,
    FailureCapacityExceeded,
    Invariant(PopulationInvariantError),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PopulationProcessReport {
    pub processed: usize,
    pub applied: usize,
    /// Terminal failures in this call, including overflow-dropped ones.
    pub failed: usize,
    /// Death failures kept pending for a bounded retry in this call.
    pub retried: usize,
    /// Terminal failures dropped because the failure ledger was full.
    /// They are counted here (and traced) instead of halting processing.
    pub failed_overflow: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PopulationInvariantError {
    PendingCapacityExceeded,
    AppliedCapacityExceeded,
    FailureCapacityExceeded,
    ActiveSimBoundExceeded,
    HouseholdBoundExceeded,
    InvalidEventId,
    InvalidEventPayload,
    TopologyEpochRollback,
}

impl PopulationEventKind {
    fn subject_id(&self) -> SimId {
        match self {
            Self::Birth { sim, .. } => sim.id,
            Self::BirthRequest { parents, .. } => parents.first().copied().unwrap_or(SimId(0)),
            Self::Death { sim_id, .. } => *sim_id,
            Self::MoveHome { .. } | Self::MoveHomeAtEpoch { .. } => SimId(0),
            Self::SplitHousehold { member_ids, .. } => {
                member_ids.first().copied().unwrap_or(SimId(0))
            }
            Self::CohabitationSplit { member_ids, .. } => {
                member_ids.first().copied().unwrap_or(SimId(0))
            }
            Self::HouseholdJoin { member_id, .. } => *member_id,
            Self::Deferred { subject_id, .. } => *subject_id,
        }
    }
}

// Manual Eq relies on the canonical invariant that Sim motive values are
// finite: persistence validation rejects non-finite hunger/social-need
// values, so NaN cannot enter canonical population state through save/load.
// Removing Eq cascade-wide would break app evidence contracts (M-S-08).
impl Eq for PopulationEventKind {}

impl PopulationEvent {
    fn subject_id(&self) -> SimId {
        self.kind.subject_id()
    }
}

impl Eq for PopulationEvent {}
impl Eq for PopulationFailure {}
impl Eq for PopulationState {}

pub fn allocate_event_id(
    state: &mut PopulationState,
) -> Result<PopulationEventId, PopulationEventIdError> {
    if state.next_event_id == u64::MAX {
        return Err(PopulationEventIdError::Exhausted);
    }
    let id = PopulationEventId(state.next_event_id);
    state.next_event_id += 1;
    Ok(id)
}

/// Next unused SimId without mutating the allocator.
///
/// The candidate is the maximum of active Sims, lifecycle records and the
/// persisted `next_sim_id`, plus one. Callers that register the Sim advance
/// `PopulationState.next_sim_id` after a successful commit, like birth
/// processing does.
pub fn next_sim_id(world: &WorldState, context: &SimulationContext) -> Option<SimId> {
    let max_existing = world
        .sims
        .iter()
        .map(|sim| sim.id.0)
        .chain(context.lifecycle.records.keys().map(|id| id.0))
        .max()
        .unwrap_or(0);
    let candidate = context
        .population
        .next_sim_id
        .max(max_existing.saturating_add(1));
    (candidate != 0
        && !world.sims.iter().any(|sim| sim.id.0 == candidate)
        && !context.lifecycle.records.contains_key(&SimId(candidate)))
    .then_some(SimId(candidate))
}

pub fn enqueue_event(
    state: &mut PopulationState,
    event: PopulationEvent,
) -> Result<PopulationEnqueueResult, PopulationEnqueueError> {
    // Validate everything before touching the allocator: rejected,
    // duplicate, and semantically deduped events must not consume an id.
    // `next_event_id` advances only for a freshly queued event below.
    if event.id.0 == u64::MAX || event.due_tick.0 == u64::MAX {
        return Err(PopulationEnqueueError::InvalidEvent);
    }
    if let Some(existing) = state
        .pending
        .get(&event.id)
        .or_else(|| state.applied.get(&event.id))
    {
        if *existing == event {
            return Ok(if state.pending.contains_key(&event.id) {
                PopulationEnqueueResult::AlreadyQueued
            } else {
                PopulationEnqueueResult::AlreadyApplied
            });
        }
        return Err(PopulationEnqueueError::ConflictingEvent(event.id));
    }
    if let Some(existing) = state.failed.get(&event.id) {
        if existing.event == event {
            return Ok(PopulationEnqueueResult::AlreadyFailed);
        }
        return Err(PopulationEnqueueError::ConflictingEvent(event.id));
    }
    if state.cancelled.contains_key(&event.id) {
        // Cancelled ids are tombstoned for audit; reuse with a fresh id
        // (see `supersede_pending_event`) instead of resurrecting the id.
        return Err(PopulationEnqueueError::ConflictingEvent(event.id));
    }
    if let Some(result) = semantic_death_duplicate(state, &event) {
        return Ok(result);
    }
    if state.pending.len() >= state.policy.event_capacity {
        return Err(PopulationEnqueueError::CapacityExceeded);
    }
    let id = event.id;
    state.pending.insert(id, event);
    if id.0 >= state.next_event_id {
        state.next_event_id = id.0 + 1;
    }
    Ok(PopulationEnqueueResult::Queued)
}

/// Semantic dedupe for generated `Death` requests: a Sim can die at most
/// once, so a second Death for the same subject is a duplicate regardless
/// of id, due tick, death tick, or cause. This stops per-tick mortality
/// generation from refiling the same rejected death into the failure
/// ledger until capacity halts population processing. Cancelled deaths are
/// deliberately not deduped: cancellation is the explicit escape hatch.
fn semantic_death_duplicate(
    state: &PopulationState,
    event: &PopulationEvent,
) -> Option<PopulationEnqueueResult> {
    let PopulationEventKind::Death { sim_id, .. } = &event.kind else {
        return None;
    };
    let is_same_death = |existing: &PopulationEvent| matches!(&existing.kind, PopulationEventKind::Death { sim_id: existing_id, .. } if existing_id == sim_id);
    if state.pending.values().any(is_same_death) {
        return Some(PopulationEnqueueResult::AlreadyQueued);
    }
    if state.applied.values().any(is_same_death) {
        return Some(PopulationEnqueueResult::AlreadyApplied);
    }
    if state
        .failed
        .values()
        .any(|failure| is_same_death(&failure.event))
    {
        return Some(PopulationEnqueueResult::AlreadyFailed);
    }
    None
}

/// Cancels a pending event, moving it to the cancelled ledger with an
/// audit record, so a stale pending payload no longer blocks validation /
/// save forever. Applied, failed, and already-cancelled ids are rejected
/// without mutation.
pub fn cancel_pending_event(
    state: &mut PopulationState,
    id: PopulationEventId,
) -> Result<PopulationCancelledEvent, PopulationCancelError> {
    if state.cancelled.contains_key(&id) {
        return Err(PopulationCancelError::ConflictingEvent(id));
    }
    let Some(event) = state.pending.remove(&id) else {
        return Err(PopulationCancelError::NotPending(id));
    };
    state.retry_attempts.remove(&id);
    let record = PopulationCancelledEvent {
        event,
        disposition: PopulationCancellationDisposition::Cancelled,
    };
    // Bounded retention (TASK-100): cancelled tombstones share the failure
    // ledger budget; oldest tombstones are dropped deterministically.
    let cap = state.policy.failure_capacity.max(1);
    while state.cancelled.len() >= cap {
        let Some(oldest) = state.cancelled.keys().next().copied() else {
            break;
        };
        state.cancelled.remove(&oldest);
    }
    state.cancelled.insert(id, record.clone());
    Ok(record)
}

/// Atomically supersedes a pending event: the old event moves to the
/// cancelled ledger as `SupersededBy(replacement.id)` and the replacement
/// is queued. If the replacement cannot be freshly queued, the old event
/// (and its retry state) is restored unchanged.
pub fn supersede_pending_event(
    state: &mut PopulationState,
    id: PopulationEventId,
    replacement: PopulationEvent,
) -> Result<PopulationCancelledEvent, PopulationSupersedeError> {
    if replacement.id == id || state.cancelled.contains_key(&id) {
        return Err(PopulationSupersedeError::ConflictingEvent(id));
    }
    let Some(old_event) = state.pending.remove(&id) else {
        return Err(PopulationSupersedeError::NotPending(id));
    };
    let old_attempts = state.retry_attempts.remove(&id);
    let replacement_id = replacement.id;
    match enqueue_event(state, replacement) {
        Ok(PopulationEnqueueResult::Queued) => {
            state.retry_attempts.remove(&replacement_id);
            let record = PopulationCancelledEvent {
                event: old_event,
                disposition: PopulationCancellationDisposition::SupersededBy(replacement_id),
            };
            let cap = state.policy.failure_capacity.max(1);
            while state.cancelled.len() >= cap {
                let Some(oldest) = state.cancelled.keys().next().copied() else {
                    break;
                };
                state.cancelled.remove(&oldest);
            }
            state.cancelled.insert(id, record.clone());
            Ok(record)
        }
        Ok(result) => {
            state.pending.insert(id, old_event);
            if let Some(attempts) = old_attempts {
                state.retry_attempts.insert(id, attempts);
            }
            Err(PopulationSupersedeError::ReplacementNotQueued(result))
        }
        Err(error) => {
            state.pending.insert(id, old_event);
            if let Some(attempts) = old_attempts {
                state.retry_attempts.insert(id, attempts);
            }
            Err(PopulationSupersedeError::Enqueue(error))
        }
    }
}

pub fn process_due_events(
    world: &mut WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
) -> Result<PopulationProcessReport, PopulationProcessError> {
    let known_lots = context.population.policy.known_lots.clone();
    process_due_events_with_known_lots(world, context, trace, known_lots.as_ref())
}

pub fn process_due_events_with_known_lots(
    world: &mut WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
    known_lots: Option<&BTreeSet<crate::LotId>>,
) -> Result<PopulationProcessReport, PopulationProcessError> {
    validate_population(world, context).map_err(PopulationProcessError::Invariant)?;
    if let Some(epoch) = context.population.policy.topology_epoch {
        if context
            .population
            .last_topology_epoch
            .is_none_or(|last| epoch > last)
        {
            context.population.last_topology_epoch = Some(epoch);
        }
    }
    let due = world.time.tick;
    let mut ids = context
        .population
        .pending
        .values()
        .filter(|event| event.due_tick <= due)
        .map(|event| (event.due_tick, event.id, event.subject_id()))
        .collect::<Vec<_>>();
    ids.sort_unstable();
    ids.truncate(context.population.policy.max_transitions_per_step);

    let mut report = PopulationProcessReport::default();
    for (_, id, _) in ids {
        let event = context
            .population
            .pending
            .remove(&id)
            .expect("due event exists");
        if context.population.applied.len() >= context.population.policy.applied_capacity {
            context.population.pending.insert(id, event);
            return Err(PopulationProcessError::AppliedCapacityExceeded);
        }
        match apply_event(world, context, trace, &event, known_lots) {
            Ok(()) => {
                context.population.retry_attempts.remove(&id);
                context.population.applied.insert(id, event);
                report.applied += 1;
            }
            Err(code) => {
                if let Some(event) = schedule_death_retry(world, context, id, &event, code) {
                    context.population.pending.insert(id, event);
                    report.retried += 1;
                } else if context.population.failed.len()
                    >= context.population.policy.failure_capacity
                {
                    report.failed += 1;
                    // Terminal overflow disposition: the failure ledger is
                    // full, so this event is dropped with an explicit trace
                    // diagnostic and counted in the report instead of
                    // halting all population processing forever. Remaining
                    // due events in this call still process.
                    context.population.retry_attempts.remove(&id);
                    report.failed_overflow += 1;
                    trace.push(crate::TraceEvent {
                        tick: world.time.tick,
                        name: "population_failure_capacity_exceeded",
                        value: id.0,
                    });
                } else {
                    report.failed += 1;
                    context.population.retry_attempts.remove(&id);
                    context
                        .population
                        .failed
                        .insert(id, PopulationFailure { event, code });
                }
            }
        }
        report.processed += 1;
    }
    Ok(report)
}

/// Scheduler-compatible population wakeup. The runtime remains caller-ordered;
/// queue pressure is surfaced in the trace instead of being silently dropped.
pub fn advance_population_system(
    world: &mut WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
) {
    if let Err(error) = process_due_events(world, context, trace) {
        trace.push(crate::TraceEvent {
            tick: world.time.tick,
            name: "population_processing_blocked",
            value: error.code(),
        });
    }
}

impl PopulationProcessError {
    const fn code(self) -> u64 {
        match self {
            Self::AppliedCapacityExceeded => 1,
            Self::FailureCapacityExceeded => 2,
            Self::Invariant(_) => 3,
        }
    }
}

/// Retry for transiently blocked `Death` events: keeps the event pending
/// with an attempt count and an exponentially backed-off due tick
/// (1, 2, 4, ... capped at `POPULATION_DEATH_MAX_BACKOFF_TICKS`). Returns
/// `Some` only for `Death` failures with code `LifecycleRejected`, which is
/// how estate/lifecycle report transient blocks (active work, pending
/// income). There is deliberately no attempt-count terminal limit for those:
/// a block lasting longer than any fixed budget must not lose the death
/// permanently (TASK-105 N1). Permanent codes (unknown Sim, conflicting
/// decision, estate capacity, ...) and all non-`Death` kinds return `None`
/// and reach the caller's terminal failed disposition. Attempt state is
/// cleared for terminal kinds so stale entries cannot outlive the event.
fn schedule_death_retry(
    world: &WorldState,
    context: &mut SimulationContext,
    id: PopulationEventId,
    event: &PopulationEvent,
    code: PopulationFailureCode,
) -> Option<PopulationEvent> {
    if !matches!(event.kind, PopulationEventKind::Death { .. })
        || code != PopulationFailureCode::LifecycleRejected
    {
        context.population.retry_attempts.remove(&id);
        return None;
    }
    let attempts = context
        .population
        .retry_attempts
        .get(&id)
        .copied()
        .unwrap_or(0)
        .saturating_add(1);
    context.population.retry_attempts.insert(id, attempts);
    let backoff_exp = attempts.saturating_sub(1).min(6);
    let delay = (1u64 << backoff_exp).min(POPULATION_DEATH_MAX_BACKOFF_TICKS);
    let mut retry = event.clone();
    retry.due_tick = Tick(world.time.tick.0.saturating_add(delay));
    Some(retry)
}

fn apply_event(
    world: &mut WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
    event: &PopulationEvent,
    known_lots: Option<&BTreeSet<crate::LotId>>,
) -> Result<(), PopulationFailureCode> {
    match &event.kind {
        PopulationEventKind::Birth {
            sim,
            birth_tick,
            parents,
        } => {
            if context
                .population
                .policy
                .max_active_sims
                .is_some_and(|limit| world.sims.len().saturating_add(1) > limit)
            {
                return Err(PopulationFailureCode::PolicyBoundExceeded);
            }
            if parents.is_empty() {
                register_birth(world, context, sim.clone(), *birth_tick)
                    .map(|_| ())
                    .map_err(map_lifecycle_error)
            } else {
                if parents.iter().any(|parent| {
                    context.lifecycle.records.get(parent).is_some_and(|record| {
                        record.death_tick.is_some()
                            || context
                                .lifecycle
                                .policy
                                .stage_at(record.birth_tick, world.time.tick)
                                != LifeStage::Adult
                    })
                }) {
                    return Err(PopulationFailureCode::Ineligible);
                }
                register_birth_with_parents(world, context, sim.clone(), *birth_tick, parents)
                    .map(|_| ())
                    .map_err(map_genealogy_error)
            }
        }
        PopulationEventKind::BirthRequest {
            parents,
            household_id,
            birth_tick,
        } => {
            if parents.len() != 2 || parents[0] >= parents[1] {
                return Err(PopulationFailureCode::InvalidEvent);
            }
            if context
                .population
                .policy
                .max_active_sims
                .is_some_and(|limit| world.sims.len().saturating_add(1) > limit)
            {
                return Err(PopulationFailureCode::PolicyBoundExceeded);
            }
            let parent_sims = parents
                .iter()
                .map(|parent| world.sims.iter().find(|sim| sim.id == *parent))
                .collect::<Option<Vec<_>>>()
                .ok_or(PopulationFailureCode::UnknownSim)?;
            if !world
                .households
                .iter()
                .any(|household| household.id == *household_id)
                || parent_sims.iter().any(|sim| sim.household != *household_id)
            {
                return Err(PopulationFailureCode::UnknownHousehold);
            }
            if parents.iter().any(|parent| {
                context.lifecycle.records.get(parent).is_none_or(|record| {
                    record.death_tick.is_some()
                        || context
                            .lifecycle
                            .policy
                            .stage_at(record.birth_tick, world.time.tick)
                            != crate::LifeStage::Adult
                })
            }) || relationship_disposition(context, parents[0], parents[1])
                != RelationshipDisposition::Positive
            {
                return Err(PopulationFailureCode::Ineligible);
            }
            let pair_key = RelationshipKey::new(parents[0], parents[1])
                .ok_or(PopulationFailureCode::InvalidEvent)?;
            if context
                .autonomous_birth_last
                .get(&pair_key)
                .is_some_and(|last| {
                    world.time.tick.0.saturating_sub(last.0)
                        < context.autonomous_birth.cooldown_ticks
                })
            {
                return Err(PopulationFailureCode::PolicyBoundExceeded);
            }
            if context.autonomous_birth_last.len() >= crate::AUTONOMOUS_BIRTH_PAIR_CAPACITY
                && !context.autonomous_birth_last.contains_key(&pair_key)
            {
                return Err(PopulationFailureCode::PolicyBoundExceeded);
            }
            let household_members = world
                .sims
                .iter()
                .filter(|sim| sim.household == *household_id)
                .count();
            if context
                .autonomous_birth
                .max_household_members
                .is_some_and(|limit| household_members.saturating_add(1) > limit)
            {
                return Err(PopulationFailureCode::PolicyBoundExceeded);
            }
            let child_id =
                next_sim_id(world, context).ok_or(PopulationFailureCode::AllocatorExhausted)?;
            let child = Sim {
                id: child_id,
                household: *household_id,
                hunger: Motive::new(1.0, -0.00001, world.time),
                social_need: Motive::new(1.0, -0.00005, world.time),
                actions: VecDeque::new(),
                next_action_id: 1,
            };
            register_birth_with_parents(world, context, child, *birth_tick, parents)
                .map(|_| {
                    context.population.next_sim_id = child_id.0.saturating_add(1);
                    context.autonomous_birth_last.insert(pair_key, *birth_tick);
                })
                .map_err(map_genealogy_error)
        }
        PopulationEventKind::Death {
            sim_id,
            cause,
            death_tick,
        } => {
            let decision = plan_estate(world, context, *sim_id).map_err(|error| match error {
                EstatePlanError::UnknownSim(_) => PopulationFailureCode::UnknownSim,
            })?;
            apply_estate(world, context, decision, *cause, *death_tick, trace)
                .map(|_| ())
                .map_err(map_estate_error)
        }
        PopulationEventKind::MoveHome { .. } => Err(PopulationFailureCode::UnsupportedTransition),
        PopulationEventKind::MoveHomeAtEpoch {
            household_id,
            lot_id,
            topology_epoch,
        } => crate::move_household_home(
            world,
            context,
            *household_id,
            *lot_id,
            *topology_epoch,
            known_lots,
        )
        .map_err(map_household_error),
        PopulationEventKind::SplitHousehold {
            source_household,
            member_ids,
            destination_household,
            destination_home,
            topology_epoch,
        } => {
            let Some(topology_epoch) = topology_epoch else {
                return Err(PopulationFailureCode::MissingTopologyEpoch);
            };
            if context
                .population
                .policy
                .max_households
                .is_some_and(|limit| world.households.len().saturating_add(1) > limit)
            {
                return Err(PopulationFailureCode::PolicyBoundExceeded);
            }
            let request = crate::HouseholdSplitRequest {
                source_household: *source_household,
                member_ids: member_ids.clone(),
                destination_household: *destination_household,
                destination_home: *destination_home,
                topology_epoch: *topology_epoch,
            };
            if member_ids
                .iter()
                .any(|sim_id| !crate::is_live_policy_eligible(world, context, *sim_id))
            {
                return Err(PopulationFailureCode::Ineligible);
            }
            crate::split_household(world, context, &request, known_lots)
                .map_err(map_household_error)
        }
        PopulationEventKind::CohabitationSplit {
            source_household,
            member_ids,
            destination_household,
            destination_home,
            topology_epoch,
            relationship_pair,
            relationship_tick,
        } => {
            if relationship_pair.0 >= relationship_pair.1
                || member_ids.len() != 1
                || member_ids.first() != Some(&relationship_pair.1)
                || !member_ids
                    .iter()
                    .all(|sim_id| crate::is_live_policy_eligible(world, context, *sim_id))
                || !crate::is_live_policy_eligible(world, context, relationship_pair.1)
                || !world
                    .sims
                    .iter()
                    .any(|sim| sim.id == relationship_pair.0 && sim.household == *source_household)
                || !world
                    .sims
                    .iter()
                    .any(|sim| sim.id == relationship_pair.1 && sim.household == *source_household)
                || relationship_disposition(context, relationship_pair.0, relationship_pair.1)
                    != RelationshipDisposition::Positive
                || context
                    .relationships
                    .get(relationship_pair)
                    .and_then(|relationship| relationship.last_interaction)
                    .is_none_or(|tick| tick < *relationship_tick)
            {
                return Err(PopulationFailureCode::Ineligible);
            }
            if context
                .population
                .policy
                .max_households
                .is_some_and(|limit| world.households.len().saturating_add(1) > limit)
            {
                return Err(PopulationFailureCode::PolicyBoundExceeded);
            }
            let request = crate::HouseholdSplitRequest {
                source_household: *source_household,
                member_ids: member_ids.clone(),
                destination_household: *destination_household,
                destination_home: *destination_home,
                topology_epoch: *topology_epoch,
            };
            crate::split_household(world, context, &request, known_lots)
                .map_err(map_household_error)
        }
        PopulationEventKind::HouseholdJoin {
            source_household,
            destination_household,
            member_id,
            relationship_pair,
            relationship_tick,
        } => {
            if relationship_pair.0 >= relationship_pair.1 || *member_id != relationship_pair.1 {
                return Err(PopulationFailureCode::InvalidEvent);
            }
            if !household_exists(world, *source_household)
                || !household_exists(world, *destination_household)
            {
                return Err(PopulationFailureCode::UnknownHousehold);
            }
            let Some(member) = world.sims.iter().find(|sim| sim.id == *member_id) else {
                return Err(PopulationFailureCode::UnknownSim);
            };
            let Some(destination_member) =
                world.sims.iter().find(|sim| sim.id == relationship_pair.0)
            else {
                return Err(PopulationFailureCode::UnknownSim);
            };
            if member.household != *source_household
                || destination_member.household != *destination_household
            {
                return Err(PopulationFailureCode::InvalidMembership);
            }
            if !crate::is_live_policy_eligible(world, context, relationship_pair.0)
                || !crate::is_live_policy_eligible(world, context, relationship_pair.1)
                || relationship_disposition(context, relationship_pair.0, relationship_pair.1)
                    != RelationshipDisposition::Positive
                || context
                    .relationships
                    .get(relationship_pair)
                    .and_then(|relationship| relationship.last_interaction)
                    .is_none_or(|tick| tick < *relationship_tick)
            {
                return Err(PopulationFailureCode::Ineligible);
            }
            let request = crate::HouseholdJoinRequest {
                source_household: *source_household,
                destination_household: *destination_household,
                member_id: *member_id,
            };
            crate::join_household(world, context, &request).map_err(map_household_error)
        }
        PopulationEventKind::Deferred { .. } => Err(PopulationFailureCode::UnsupportedTransition),
    }
}

fn map_estate_error(error: EstateApplyError) -> PopulationFailureCode {
    // Classification tightening (TASK-105 N7): only genuinely transient
    // blocks retry (active work / pending income). Everything else is a
    // permanent terminal failure, so `AlreadyFailed` dedupe stays correct
    // and no death churns pending forever on a permanent condition.
    match error {
        EstateApplyError::UnknownSim(_) => PopulationFailureCode::UnknownSim,
        EstateApplyError::ConflictingDecision => PopulationFailureCode::InvalidEvent,
        EstateApplyError::CapacityExceeded => PopulationFailureCode::PolicyBoundExceeded,
        EstateApplyError::InvalidHouseholdState => PopulationFailureCode::InvalidMembership,
        EstateApplyError::Rejected(
            crate::EstateDisposition::ActiveWork | crate::EstateDisposition::PendingIncome,
        ) => PopulationFailureCode::LifecycleRejected,
        EstateApplyError::Rejected(_) => PopulationFailureCode::InvalidEvent,
        EstateApplyError::Lifecycle(
            crate::LifecycleError::ActiveWorkReference(_)
            | crate::LifecycleError::PendingWorkIncome(_),
        ) => PopulationFailureCode::LifecycleRejected,
        // `InvalidDeathTick` is terminal here: due events are processed only
        // at/after their death tick, so `death_tick > now` means a malformed
        // event, and `death_tick < birth_tick` is permanently invalid.
        // Retrying it forever would churn the pending queue with backoff and
        // never reach a disposition (TASK-105 N7 / TASK-109).
        EstateApplyError::Lifecycle(crate::LifecycleError::InvalidDeathTick) => {
            PopulationFailureCode::InvalidEvent
        }
        EstateApplyError::Lifecycle(crate::LifecycleError::CapacityExceeded) => {
            PopulationFailureCode::PolicyBoundExceeded
        }
        EstateApplyError::Lifecycle(crate::LifecycleError::EconomyReferenceRequiresPolicy(_)) => {
            PopulationFailureCode::InvalidMembership
        }
        EstateApplyError::Lifecycle(_) => PopulationFailureCode::InvalidEvent,
    }
}

fn map_lifecycle_error(error: LifecycleError) -> PopulationFailureCode {
    match error {
        LifecycleError::UnknownSim(_) => PopulationFailureCode::UnknownSim,
        LifecycleError::UnknownHousehold(_) => PopulationFailureCode::UnknownHousehold,
        LifecycleError::DuplicateSim(_) | LifecycleError::ConflictingEvent(_) => {
            PopulationFailureCode::InvalidEvent
        }
        _ => PopulationFailureCode::LifecycleRejected,
    }
}

fn map_genealogy_error(error: GenealogyError) -> PopulationFailureCode {
    match error {
        GenealogyError::UnknownSim(_) => PopulationFailureCode::UnknownSim,
        GenealogyError::Lifecycle(error) => map_lifecycle_error(error),
        _ => PopulationFailureCode::GenealogyRejected,
    }
}

fn map_household_error(error: crate::HouseholdTransitionError) -> PopulationFailureCode {
    match error {
        crate::HouseholdTransitionError::UnknownSourceHousehold(_) => {
            PopulationFailureCode::UnknownHousehold
        }
        crate::HouseholdTransitionError::UnknownDestinationHousehold(_) => {
            PopulationFailureCode::UnknownHousehold
        }
        crate::HouseholdTransitionError::SameHousehold => PopulationFailureCode::InvalidMembership,
        crate::HouseholdTransitionError::UnknownSim(_) => PopulationFailureCode::UnknownSim,
        crate::HouseholdTransitionError::HouseholdCapacityExceeded
        | crate::HouseholdTransitionError::TransitionCapacityExceeded => {
            PopulationFailureCode::PolicyBoundExceeded
        }
        crate::HouseholdTransitionError::MissingTopologyEpoch => {
            PopulationFailureCode::MissingTopologyEpoch
        }
        crate::HouseholdTransitionError::StaleTopology => PopulationFailureCode::StaleTopology,
        crate::HouseholdTransitionError::UnknownHomeLot(_) => PopulationFailureCode::UnknownHomeLot,
        crate::HouseholdTransitionError::OccupiedHomeLot(_) => {
            PopulationFailureCode::OccupiedHomeLot
        }
        crate::HouseholdTransitionError::DuplicateDestinationHousehold(_) => {
            PopulationFailureCode::DuplicateDestinationHousehold
        }
        crate::HouseholdTransitionError::SimNotMember(_)
        | crate::HouseholdTransitionError::EmptySelection
        | crate::HouseholdTransitionError::EmptySourceHousehold
        | crate::HouseholdTransitionError::InvalidHouseholdState => {
            PopulationFailureCode::InvalidMembership
        }
        crate::HouseholdTransitionError::InvalidEconomyState => {
            PopulationFailureCode::InvalidEconomyState
        }
        crate::HouseholdTransitionError::MissingKnownLots => {
            PopulationFailureCode::UnsupportedTransition
        }
    }
}

pub fn validate_population(
    world: &WorldState,
    context: &SimulationContext,
) -> Result<(), PopulationInvariantError> {
    validate_population_inner(world, context, None, false)
}

pub fn validate_population_with_known_lots(
    world: &WorldState,
    context: &SimulationContext,
    known_lots: Option<&BTreeSet<crate::LotId>>,
) -> Result<(), PopulationInvariantError> {
    validate_population_inner(world, context, known_lots, true)
}

fn validate_population_inner(
    world: &WorldState,
    context: &SimulationContext,
    known_lots: Option<&BTreeSet<crate::LotId>>,
    validate_event_payloads: bool,
) -> Result<(), PopulationInvariantError> {
    let state = &context.population;
    if state.pending.len() > state.policy.event_capacity {
        return Err(PopulationInvariantError::PendingCapacityExceeded);
    }
    if state.applied.len() > state.policy.applied_capacity {
        return Err(PopulationInvariantError::AppliedCapacityExceeded);
    }
    if state.failed.len() > state.policy.failure_capacity {
        return Err(PopulationInvariantError::FailureCapacityExceeded);
    }
    let mut ledger_ids = BTreeSet::new();
    if state
        .pending
        .keys()
        .chain(state.applied.keys())
        .chain(state.failed.keys())
        .chain(state.cancelled.keys())
        .any(|id| id.0 >= state.next_event_id || !ledger_ids.insert(*id))
    {
        return Err(PopulationInvariantError::InvalidEventId);
    }
    // Retry attempts are auxiliary state for pending Death events only:
    // every entry must reference a pending Death and count at least one
    // failure. There is no attempt-count upper bound: transiently blocked
    // deaths retry with capped backoff until the block clears (N1).
    if state.retry_attempts.iter().any(|(id, attempts)| {
        *attempts == 0
            || !matches!(
                state.pending.get(id).map(|event| &event.kind),
                Some(PopulationEventKind::Death { .. })
            )
    }) {
        return Err(PopulationInvariantError::InvalidEventPayload);
    }
    for (id, event) in &state.pending {
        if event.id != *id
            || (validate_event_payloads && !valid_pending_event(event, world, context, known_lots))
        {
            return Err(PopulationInvariantError::InvalidEventPayload);
        }
    }
    for (id, event) in &state.applied {
        if event.id != *id || (validate_event_payloads && !valid_event_shape(event)) {
            return Err(PopulationInvariantError::InvalidEventPayload);
        }
    }
    for (id, failure) in &state.failed {
        if failure.event.id != *id
            || (validate_event_payloads && !valid_event_shape(&failure.event))
        {
            return Err(PopulationInvariantError::InvalidEventPayload);
        }
    }
    for (id, cancelled) in &state.cancelled {
        if cancelled.event.id != *id
            || (validate_event_payloads && !valid_event_shape(&cancelled.event))
        {
            return Err(PopulationInvariantError::InvalidEventPayload);
        }
        if let PopulationCancellationDisposition::SupersededBy(replacement) = cancelled.disposition
        {
            if replacement == *id {
                return Err(PopulationInvariantError::InvalidEventPayload);
            }
        }
    }
    if state
        .policy
        .max_active_sims
        .is_some_and(|limit| world.sims.len() > limit)
    {
        return Err(PopulationInvariantError::ActiveSimBoundExceeded);
    }
    if state
        .policy
        .max_households
        .is_some_and(|limit| world.households.len() > limit)
    {
        return Err(PopulationInvariantError::HouseholdBoundExceeded);
    }
    match (state.last_topology_epoch, state.policy.topology_epoch) {
        (Some(last), Some(current)) if current < last => {
            return Err(PopulationInvariantError::TopologyEpochRollback);
        }
        (Some(_), None) => return Err(PopulationInvariantError::TopologyEpochRollback),
        _ => {}
    }
    Ok(())
}

fn valid_event_shape(event: &PopulationEvent) -> bool {
    match &event.kind {
        PopulationEventKind::BirthRequest { parents, .. } => {
            parents.len() == 2 && parents[0] < parents[1]
        }
        PopulationEventKind::MoveHomeAtEpoch { topology_epoch, .. } => topology_epoch.is_some(),
        PopulationEventKind::SplitHousehold {
            topology_epoch,
            member_ids,
            ..
        } => {
            topology_epoch.is_some()
                && !member_ids.is_empty()
                && member_ids.windows(2).all(|members| members[0] < members[1])
        }
        PopulationEventKind::CohabitationSplit {
            member_ids,
            relationship_pair,
            ..
        } => member_ids.len() == 1 && member_ids.first() == Some(&relationship_pair.1),
        PopulationEventKind::HouseholdJoin {
            source_household,
            destination_household,
            member_id,
            relationship_pair,
            relationship_tick,
        } => {
            source_household != destination_household
                && relationship_pair.0 < relationship_pair.1
                && *member_id == relationship_pair.1
                && relationship_tick.0 <= event.due_tick.0
        }
        _ => true,
    }
}

fn valid_pending_event(
    event: &PopulationEvent,
    world: &WorldState,
    context: &SimulationContext,
    known_lots: Option<&BTreeSet<crate::LotId>>,
) -> bool {
    if !valid_event_shape(event) {
        return false;
    }
    match &event.kind {
        PopulationEventKind::BirthRequest {
            parents,
            household_id,
            ..
        } => {
            household_exists(world, *household_id)
                && world
                    .sims
                    .iter()
                    .filter(|sim| sim.household == *household_id)
                    .map(|sim| sim.id)
                    .collect::<BTreeSet<_>>()
                    .is_superset(&parents.iter().copied().collect())
        }
        PopulationEventKind::MoveHome { .. } => true,
        PopulationEventKind::MoveHomeAtEpoch {
            household_id,
            lot_id,
            topology_epoch,
        } => {
            household_exists(world, *household_id)
                && known_lots.is_none_or(|lots| lots.contains(lot_id))
                && context.population.policy.topology_epoch == *topology_epoch
        }
        PopulationEventKind::SplitHousehold {
            source_household,
            member_ids,
            destination_household,
            destination_home,
            topology_epoch,
        } => {
            let source_members = world
                .sims
                .iter()
                .filter(|sim| sim.household == *source_household)
                .map(|sim| sim.id)
                .collect::<BTreeSet<_>>();
            household_exists(world, *source_household)
                && !household_exists(world, *destination_household)
                && member_ids.iter().all(|sim| source_members.contains(sim))
                && source_members.len() > member_ids.len()
                && known_lots.is_none_or(|lots| lots.contains(destination_home))
                && context.population.policy.topology_epoch == *topology_epoch
        }
        PopulationEventKind::CohabitationSplit {
            source_household,
            member_ids,
            destination_household,
            destination_home,
            topology_epoch,
            relationship_pair,
            relationship_tick,
        } => {
            relationship_pair.0 < relationship_pair.1
                && !member_ids.is_empty()
                && member_ids.windows(2).all(|members| members[0] < members[1])
                && member_ids.len() == 1
                && member_ids.first() == Some(&relationship_pair.1)
                && relationship_tick.0 <= event.due_tick.0
                && household_exists(world, *source_household)
                && !household_exists(world, *destination_household)
                && member_ids.iter().all(|sim| {
                    world.sims.iter().any(|candidate| {
                        candidate.id == *sim && candidate.household == *source_household
                    })
                })
                && world
                    .sims
                    .iter()
                    .filter(|sim| sim.household == *source_household)
                    .count()
                    > member_ids.len()
                && world
                    .sims
                    .iter()
                    .any(|sim| sim.id == relationship_pair.1 && sim.household == *source_household)
                && known_lots.is_none_or(|lots| lots.contains(destination_home))
                && context.population.policy.topology_epoch == Some(*topology_epoch)
        }
        PopulationEventKind::HouseholdJoin {
            source_household,
            destination_household,
            member_id,
            relationship_pair,
            relationship_tick,
        } => {
            household_exists(world, *source_household)
                && household_exists(world, *destination_household)
                && source_household != destination_household
                && world
                    .sims
                    .iter()
                    .any(|sim| sim.id == *member_id && sim.household == *source_household)
                && world.sims.iter().any(|sim| {
                    sim.id == relationship_pair.0 && sim.household == *destination_household
                })
                && *member_id == relationship_pair.1
                && relationship_pair.0 < relationship_pair.1
                && relationship_tick.0 <= event.due_tick.0
                && context
                    .relationships
                    .get(relationship_pair)
                    .and_then(|relationship| relationship.last_interaction)
                    .is_some_and(|tick| tick >= *relationship_tick)
        }
        _ => true,
    }
}

fn household_exists(world: &WorldState, household_id: crate::HouseholdId) -> bool {
    world
        .households
        .iter()
        .any(|household| household.id == household_id)
}

pub fn pending_event_ids(state: &PopulationState) -> BTreeSet<PopulationEventId> {
    state.pending.keys().copied().collect()
}
