use crate::{
    current_life_stage, enqueue_event, relationship_disposition, DeathCause, LifeStage,
    PopulationDomain, PopulationEnqueueError, PopulationEnqueueResult, PopulationEvent,
    PopulationEventId, PopulationEventKind, RelationshipDisposition, RelationshipKey, SimId,
    SimulationContext, SimulationTrace, Tick, TraceEvent, WorldState,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const AUTONOMOUS_POLICY_REQUEST_CAPACITY: usize = 256;
pub const AUTONOMOUS_BIRTH_PAIR_CAPACITY: usize = 4_096;

/// Hard upper bound on the parent-candidate window examined per birth
/// step (M-S-13), regardless of external `AutonomousBirthConfig` /
/// `AutonomousPolicyConfig` values. Pair enumeration is separately
/// bounded by [`AUTONOMOUS_BIRTH_PAIR_CAPACITY`] considered pairs and
/// generated requests by [`AUTONOMOUS_POLICY_REQUEST_CAPACITY`], so
/// per-step work is O(window + pair capacity), never O(candidates^2)
/// beyond the pair budget.
pub const AUTONOMOUS_BIRTH_PARENT_CAPACITY: usize = 256;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AutonomousMortalityConfig {
    #[serde(default = "default_mortality_budget")]
    pub max_deaths_per_step: usize,
}

const fn default_mortality_budget() -> usize {
    1
}

impl Default for AutonomousMortalityConfig {
    fn default() -> Self {
        Self {
            max_deaths_per_step: default_mortality_budget(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AutonomousBirthConfig {
    #[serde(default = "default_birth_parent_budget")]
    pub max_parent_candidates: usize,
    #[serde(default = "default_birth_pair_budget")]
    pub max_pairs_per_step: usize,
    #[serde(default = "default_birth_budget")]
    pub max_births_per_step: usize,
    #[serde(default = "default_birth_cooldown")]
    pub cooldown_ticks: u64,
    #[serde(default)]
    pub max_household_members: Option<usize>,
}

const fn default_birth_parent_budget() -> usize {
    64
}
const fn default_birth_pair_budget() -> usize {
    128
}
const fn default_birth_budget() -> usize {
    16
}
const fn default_birth_cooldown() -> u64 {
    1
}

impl Default for AutonomousBirthConfig {
    fn default() -> Self {
        Self {
            max_parent_candidates: default_birth_parent_budget(),
            max_pairs_per_step: default_birth_pair_budget(),
            max_births_per_step: default_birth_budget(),
            cooldown_ticks: default_birth_cooldown(),
            max_household_members: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub enum AutonomousPolicyStage {
    Career,
    Relationship,
    Household,
    Birth,
    Estate,
    Mortality,
}

impl AutonomousPolicyStage {
    const ALL: [Self; 6] = [
        Self::Career,
        Self::Relationship,
        Self::Household,
        Self::Birth,
        Self::Estate,
        Self::Mortality,
    ];
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AutonomousPolicyConfig {
    #[serde(default = "default_candidate_budget")]
    pub max_candidates_per_stage: usize,
    #[serde(default = "default_request_budget")]
    pub max_requests_per_step: usize,
    #[serde(default = "default_enabled_stages")]
    pub enabled_stages: BTreeSet<AutonomousPolicyStage>,
}

const fn default_candidate_budget() -> usize {
    64
}

const fn default_request_budget() -> usize {
    AUTONOMOUS_POLICY_REQUEST_CAPACITY
}

fn default_enabled_stages() -> BTreeSet<AutonomousPolicyStage> {
    BTreeSet::new()
}

impl Default for AutonomousPolicyConfig {
    fn default() -> Self {
        Self {
            max_candidates_per_stage: default_candidate_budget(),
            max_requests_per_step: default_request_budget(),
            enabled_stages: default_enabled_stages(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutonomousPolicyPlan {
    pub tick: Tick,
    pub candidates: BTreeMap<AutonomousPolicyStage, Vec<SimId>>,
    pub candidates_considered: usize,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AutonomousPolicyRequest {
    pub stage: AutonomousPolicyStage,
    pub due_tick: Tick,
    pub kind: PopulationEventKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutonomousPolicyRequestError {
    CandidateNotInPlan,
    RequestBudgetExceeded,
    DisabledStage,
    InvalidStageEvent,
    PastDueTick,
    EventIdExhausted,
    Enqueue(PopulationEnqueueError),
}

impl AutonomousPolicyRequestError {
    fn trace_name(self) -> &'static str {
        match self {
            Self::CandidateNotInPlan => "autonomous_policy_rejected_candidate_not_in_plan",
            Self::RequestBudgetExceeded => "autonomous_policy_rejected_request_budget_exceeded",
            Self::DisabledStage => "autonomous_policy_rejected_disabled_stage",
            Self::InvalidStageEvent => "autonomous_policy_rejected_invalid_stage_event",
            Self::PastDueTick => "autonomous_policy_rejected_past_due_tick",
            Self::EventIdExhausted => "autonomous_policy_rejected_event_id_exhausted",
            Self::Enqueue(PopulationEnqueueError::InvalidEvent) => {
                "autonomous_policy_rejected_invalid_event"
            }
            Self::Enqueue(PopulationEnqueueError::ConflictingEvent(_)) => {
                "autonomous_policy_rejected_conflicting_event"
            }
            Self::Enqueue(PopulationEnqueueError::CapacityExceeded) => {
                "autonomous_policy_rejected_population_capacity"
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutonomousPolicyQueueError {
    CapacityExceeded,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutonomousPolicyRequestOutcome {
    Queued(PopulationEventId),
    AlreadyPresent,
    Rejected(AutonomousPolicyRequestError),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AutonomousPolicyReport {
    pub requests_considered: usize,
    pub queued: usize,
    pub already_present: usize,
    pub rejected: usize,
    pub budget_exceeded: usize,
    pub outcomes: Vec<AutonomousPolicyRequestOutcome>,
}

/// Builds a read-only, stable-order candidate plan for the enabled policy stages.
pub fn build_autonomous_policy_plan(
    world: &WorldState,
    context: &SimulationContext,
    config: &AutonomousPolicyConfig,
) -> AutonomousPolicyPlan {
    // Deterministic candidate window regardless of stored Sim order
    // (M-S-05): sort a borrowed view by SimId first; canonical worlds are
    // unaffected, non-canonical worlds no longer silently yield empty plans.
    let mut ordered_sims: Vec<_> = world.sims.iter().collect();
    ordered_sims.sort_by_key(|sim| sim.id);
    let mut active_ids = ordered_sims
        .into_iter()
        .take(config.max_candidates_per_stage)
        .filter(|sim| {
            context
                .lifecycle
                .records
                .get(&sim.id)
                .is_none_or(|record| record.death_tick.is_none())
        })
        .map(|sim| sim.id)
        .collect::<Vec<_>>();
    active_ids.sort_unstable();
    active_ids.truncate(config.max_candidates_per_stage);

    let mut candidates = BTreeMap::new();
    let mut candidates_considered: usize = 0;
    for stage in AutonomousPolicyStage::ALL {
        if !config.enabled_stages.contains(&stage) {
            continue;
        }
        let stage_candidates = active_ids
            .iter()
            .copied()
            .filter(|sim_id| match stage {
                AutonomousPolicyStage::Birth => true,
                AutonomousPolicyStage::Career
                | AutonomousPolicyStage::Relationship
                | AutonomousPolicyStage::Household => {
                    matches!(
                        current_life_stage(world, context, *sim_id),
                        Some(LifeStage::Adult | LifeStage::Elder)
                    ) || !context.lifecycle.records.contains_key(sim_id)
                }
                AutonomousPolicyStage::Estate => true,
                AutonomousPolicyStage::Mortality => {
                    current_life_stage(world, context, *sim_id) == Some(LifeStage::Elder)
                }
            })
            .collect::<Vec<_>>();
        candidates_considered = candidates_considered.saturating_add(stage_candidates.len());
        candidates.insert(stage, stage_candidates);
    }

    AutonomousPolicyPlan {
        tick: world.time.tick,
        candidates,
        candidates_considered,
    }
}

/// Builds deterministic, read-only birth intents. The canonical population
/// boundary remains responsible for allocating the child and mutating state.
///
/// External limits are clamped to canonical caps (M-S-13): the examined
/// parent window to [`AUTONOMOUS_BIRTH_PARENT_CAPACITY`] entries, pairs
/// considered per step to [`AUTONOMOUS_BIRTH_PAIR_CAPACITY`], and generated
/// requests to [`AUTONOMOUS_POLICY_REQUEST_CAPACITY`]. Enumeration stops
/// at those effective budgets, so hostile or misconfigured limits
/// (including `usize::MAX`) cannot reintroduce unbounded quadratic pair
/// scans or unbounded request vectors.
pub fn build_autonomous_birth_requests(
    world: &WorldState,
    context: &SimulationContext,
) -> Vec<AutonomousPolicyRequest> {
    if !context
        .autonomous_policy
        .enabled_stages
        .contains(&AutonomousPolicyStage::Birth)
    {
        return Vec::new();
    }
    let config = &context.autonomous_birth;
    let candidate_budget = config
        .max_parent_candidates
        .min(context.autonomous_policy.max_candidates_per_stage)
        .min(AUTONOMOUS_BIRTH_PARENT_CAPACITY);
    let pair_budget = config
        .max_pairs_per_step
        .min(AUTONOMOUS_BIRTH_PAIR_CAPACITY);
    let birth_budget = config
        .max_births_per_step
        .min(AUTONOMOUS_POLICY_REQUEST_CAPACITY);
    if pair_budget == 0 || birth_budget == 0 {
        return Vec::new();
    }
    // Deterministic window regardless of stored Sim order (M-S-05).
    let mut ordered_sims: Vec<_> = world.sims.iter().collect();
    ordered_sims.sort_by_key(|sim| sim.id);
    let mut candidates = ordered_sims
        .into_iter()
        .take(candidate_budget)
        .filter(|sim| {
            context
                .lifecycle
                .records
                .get(&sim.id)
                .is_some_and(|record| {
                    record.death_tick.is_none()
                        && current_life_stage(world, context, sim.id) == Some(LifeStage::Adult)
                })
        })
        .collect::<Vec<_>>();
    candidates.sort_by_key(|sim| sim.id);

    let mut requests = Vec::new();
    let mut pairs_considered = 0usize;
    // Batch-aware reservations: the guards below must account for requests
    // already produced in this call, not only the current world state, or a
    // batch can still overflow the cap and pollute the failed ledger
    // (independent review finding, TASK-109).
    let mut reserved_active_sims = 0usize;
    let mut reserved_household_members: BTreeMap<crate::HouseholdId, usize> = BTreeMap::new();
    let mut reserved_new_pairs = 0usize;
    'outer: for (index, first) in candidates.iter().enumerate() {
        for second in candidates.iter().skip(index + 1) {
            if pairs_considered >= pair_budget || requests.len() >= birth_budget {
                break 'outer;
            }
            pairs_considered = pairs_considered.saturating_add(1);
            if first.household != second.household
                || relationship_disposition(context, first.id, second.id)
                    != RelationshipDisposition::Positive
            {
                continue;
            }
            if recent_birth_for_pair(
                context,
                first.id,
                second.id,
                world.time.tick,
                config.cooldown_ticks,
            ) {
                continue;
            }
            // Capacity pre-checks mirror the canonical guards in
            // `population::apply_event` for `BirthRequest`. They are
            // best-effort (the population owner remains the authority), but
            // they stop the policy from producing deterministically
            // unapplicable requests every step: such requests would fill the
            // bounded failed ledger with `PolicyBoundExceeded` and mask real
            // failures (TASK-109, TASK-104 residual 5).
            if context
                .population
                .policy
                .max_active_sims
                .is_some_and(|limit| {
                    world
                        .sims
                        .len()
                        .saturating_add(reserved_active_sims)
                        .saturating_add(1)
                        > limit
                })
            {
                // Global cap: no later pair can fit either.
                break 'outer;
            }
            let household_members = world
                .sims
                .iter()
                .filter(|sim| sim.household == first.household)
                .count()
                .saturating_add(
                    reserved_household_members
                        .get(&first.household)
                        .copied()
                        .unwrap_or(0),
                );
            if context
                .autonomous_birth
                .max_household_members
                .is_some_and(|limit| household_members.saturating_add(1) > limit)
            {
                continue;
            }
            let pair_key = RelationshipKey::new(first.id, second.id);
            let is_new_pair =
                pair_key.is_some_and(|key| !context.autonomous_birth_last.contains_key(&key));
            if is_new_pair
                && context
                    .autonomous_birth_last
                    .len()
                    .saturating_add(reserved_new_pairs)
                    >= AUTONOMOUS_BIRTH_PAIR_CAPACITY
            {
                continue;
            }
            requests.push(AutonomousPolicyRequest {
                stage: AutonomousPolicyStage::Birth,
                due_tick: world.time.tick,
                kind: PopulationEventKind::BirthRequest {
                    parents: vec![first.id, second.id],
                    household_id: first.household,
                    birth_tick: world.time.tick,
                },
            });
            reserved_active_sims = reserved_active_sims.saturating_add(1);
            *reserved_household_members
                .entry(first.household)
                .or_insert(0) += 1;
            if is_new_pair {
                reserved_new_pairs = reserved_new_pairs.saturating_add(1);
            }
        }
    }
    requests
}

fn recent_birth_for_pair(
    context: &SimulationContext,
    first: SimId,
    second: SimId,
    now: Tick,
    cooldown: u64,
) -> bool {
    let Some(key) = RelationshipKey::new(first, second) else {
        return false;
    };
    context
        .autonomous_birth_last
        .get(&key)
        .is_some_and(|last| now.0.saturating_sub(last.0) < cooldown)
}

/// Scheduler-compatible entry point using the context-owned policy configuration
/// and bounded pending request queue.
pub fn advance_autonomous_policy_system(
    world: &mut WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
) {
    // Bound long-running growth (TASK-100): entries older than the birth
    // cooldown can never satisfy recent_birth_for_pair again, so they are
    // pruned deterministically on each policy step.
    let cooldown = context.autonomous_birth.cooldown_ticks;
    let now = world.time.tick.0;
    context
        .autonomous_birth_last
        .retain(|_, last_tick| now.saturating_sub(last_tick.0) < cooldown.max(1));
    let config = context.autonomous_policy.clone();
    let mut requests = std::mem::take(&mut context.autonomous_policy_requests);
    requests.extend(build_autonomous_birth_requests(world, context));
    requests.extend(build_autonomous_mortality_requests(world, context));
    let _ =
        advance_autonomous_policy_system_with_requests(world, context, trace, &config, &requests);
}

/// Builds bounded deterministic Natural death requests for explicit Elder Sims.
pub fn build_autonomous_mortality_requests(
    world: &WorldState,
    context: &SimulationContext,
) -> Vec<AutonomousPolicyRequest> {
    if !context
        .autonomous_policy
        .enabled_stages
        .contains(&AutonomousPolicyStage::Mortality)
    {
        return Vec::new();
    }
    let budget = context
        .autonomous_mortality
        .max_deaths_per_step
        .min(context.autonomous_policy.max_candidates_per_stage)
        .min(AUTONOMOUS_POLICY_REQUEST_CAPACITY);
    let mut candidates = world
        .sims
        .iter()
        .filter(|sim| current_life_stage(world, context, sim.id) == Some(LifeStage::Elder))
        .map(|sim| sim.id)
        .collect::<Vec<_>>();
    candidates.sort_unstable();
    candidates
        .into_iter()
        .take(budget)
        .map(|sim_id| AutonomousPolicyRequest {
            stage: AutonomousPolicyStage::Mortality,
            due_tick: world.time.tick,
            kind: PopulationEventKind::Death {
                sim_id,
                cause: DeathCause::Natural,
                death_tick: world.time.tick,
            },
        })
        .collect()
}

pub fn queue_autonomous_policy_request(
    context: &mut SimulationContext,
    request: AutonomousPolicyRequest,
) -> Result<(), AutonomousPolicyQueueError> {
    if context.autonomous_policy_requests.len() >= AUTONOMOUS_POLICY_REQUEST_CAPACITY {
        return Err(AutonomousPolicyQueueError::CapacityExceeded);
    }
    context.autonomous_policy_requests.push(request);
    Ok(())
}

/// Scheduler/app boundary for a concrete policy pipeline.
///
/// The caller owns policy generation and supplies a bounded request slice. This
/// adapter builds the read-only plan, allocates event identity, applies semantic
/// deduplication and delegates mutation to the population ledger.
pub fn advance_autonomous_policy_system_with_requests(
    world: &WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
    config: &AutonomousPolicyConfig,
    requests: &[AutonomousPolicyRequest],
) -> AutonomousPolicyReport {
    let plan = build_autonomous_policy_plan(world, context, config);
    let report = enqueue_autonomous_policy_requests(context, config, &plan, requests);
    if report.requests_considered > 0 || !config.enabled_stages.is_empty() {
        trace.push(TraceEvent {
            tick: world.time.tick,
            name: "autonomous_policy_queued",
            value: report.queued as u64,
        });
        trace.push(TraceEvent {
            tick: world.time.tick,
            name: "autonomous_policy_already_present",
            value: report.already_present as u64,
        });
        trace.push(TraceEvent {
            tick: world.time.tick,
            name: "autonomous_policy_rejected",
            value: report.rejected as u64,
        });
        trace.push(TraceEvent {
            tick: world.time.tick,
            name: "autonomous_policy_budget_exceeded",
            value: report.budget_exceeded as u64,
        });
        for outcome in &report.outcomes {
            if let AutonomousPolicyRequestOutcome::Rejected(error) = outcome {
                trace.push(TraceEvent {
                    tick: world.time.tick,
                    name: error.trace_name(),
                    value: 1,
                });
            }
        }
    }
    report
}

/// Enqueues policy-produced semantic requests without mutating a canonical domain owner.
pub fn enqueue_autonomous_policy_requests(
    context: &mut SimulationContext,
    config: &AutonomousPolicyConfig,
    plan: &AutonomousPolicyPlan,
    requests: &[AutonomousPolicyRequest],
) -> AutonomousPolicyReport {
    let mut report = AutonomousPolicyReport::default();
    let request_budget = config
        .max_requests_per_step
        .min(AUTONOMOUS_POLICY_REQUEST_CAPACITY);
    for request in requests.iter().take(request_budget) {
        report.requests_considered += 1;
        let outcome = match validate_request(request, config, plan) {
            Err(error) => AutonomousPolicyRequestOutcome::Rejected(error),
            Ok(()) => {
                if has_semantic_duplicate(context, request) {
                    AutonomousPolicyRequestOutcome::AlreadyPresent
                } else if context.population.next_event_id == u64::MAX {
                    // Exhausted sentinel: never allocated, consumes nothing.
                    AutonomousPolicyRequestOutcome::Rejected(
                        AutonomousPolicyRequestError::EventIdExhausted,
                    )
                } else {
                    // Peek the next id instead of allocating it up front:
                    // `enqueue_event` (the population owner) advances
                    // `next_event_id` only for a freshly queued event, so
                    // semantic duplicates, capacity and invalid rejections
                    // consume no id. In a valid ledger every id is below
                    // `next_event_id`, hence the peeked id is unused.
                    let id = PopulationEventId(context.population.next_event_id);
                    let event = PopulationEvent {
                        id,
                        due_tick: request.due_tick,
                        kind: request.kind.clone(),
                    };
                    match enqueue_event(&mut context.population, event) {
                        Ok(PopulationEnqueueResult::Queued) => {
                            AutonomousPolicyRequestOutcome::Queued(id)
                        }
                        Ok(PopulationEnqueueResult::AlreadyQueued)
                        | Ok(PopulationEnqueueResult::AlreadyApplied)
                        | Ok(PopulationEnqueueResult::AlreadyFailed) => {
                            AutonomousPolicyRequestOutcome::AlreadyPresent
                        }
                        Err(error) => AutonomousPolicyRequestOutcome::Rejected(
                            AutonomousPolicyRequestError::Enqueue(error),
                        ),
                    }
                }
            }
        };
        match outcome {
            AutonomousPolicyRequestOutcome::Queued(_) => report.queued += 1,
            AutonomousPolicyRequestOutcome::AlreadyPresent => report.already_present += 1,
            AutonomousPolicyRequestOutcome::Rejected(_) => report.rejected += 1,
        }
        report.outcomes.push(outcome);
    }
    let dropped = requests.len().saturating_sub(request_budget);
    if dropped > 0 {
        report.rejected = report.rejected.saturating_add(dropped);
        report.budget_exceeded = dropped;
        report
            .outcomes
            .push(AutonomousPolicyRequestOutcome::Rejected(
                AutonomousPolicyRequestError::RequestBudgetExceeded,
            ));
    }
    report
}

fn validate_request(
    request: &AutonomousPolicyRequest,
    config: &AutonomousPolicyConfig,
    plan: &AutonomousPolicyPlan,
) -> Result<(), AutonomousPolicyRequestError> {
    if !config.enabled_stages.contains(&request.stage) {
        return Err(AutonomousPolicyRequestError::DisabledStage);
    }
    if request.due_tick < plan.tick {
        return Err(AutonomousPolicyRequestError::PastDueTick);
    }
    if !stage_accepts_event(request.stage, &request.kind) {
        return Err(AutonomousPolicyRequestError::InvalidStageEvent);
    }
    if !request_matches_plan(request, plan) {
        return Err(AutonomousPolicyRequestError::CandidateNotInPlan);
    }
    Ok(())
}

fn stage_accepts_event(stage: AutonomousPolicyStage, kind: &PopulationEventKind) -> bool {
    matches!(
        (stage, kind),
        (
            AutonomousPolicyStage::Career,
            PopulationEventKind::Deferred {
                domain: PopulationDomain::Career,
                ..
            },
        ) | (
            AutonomousPolicyStage::Relationship,
            PopulationEventKind::Deferred {
                domain: PopulationDomain::Social,
                ..
            },
        ) | (
            AutonomousPolicyStage::Household,
            PopulationEventKind::Deferred {
                domain: PopulationDomain::HouseholdTransfer,
                ..
            },
        ) | (
            AutonomousPolicyStage::Household,
            PopulationEventKind::MoveHomeAtEpoch { .. }
        ) | (
            AutonomousPolicyStage::Household,
            PopulationEventKind::SplitHousehold { .. }
        ) | (
            AutonomousPolicyStage::Household,
            PopulationEventKind::CohabitationSplit { .. }
        ) | (
            AutonomousPolicyStage::Household,
            PopulationEventKind::HouseholdJoin { .. }
        ) | (
            AutonomousPolicyStage::Birth,
            PopulationEventKind::Birth { .. }
        ) | (
            AutonomousPolicyStage::Birth,
            PopulationEventKind::BirthRequest { .. }
        ) | (
            AutonomousPolicyStage::Estate,
            PopulationEventKind::Death { .. }
        ) | (
            AutonomousPolicyStage::Mortality,
            PopulationEventKind::Death { .. }
        )
    )
}

fn request_matches_plan(request: &AutonomousPolicyRequest, plan: &AutonomousPolicyPlan) -> bool {
    let Some(candidates) = plan.candidates.get(&request.stage) else {
        return false;
    };
    match &request.kind {
        PopulationEventKind::Birth { sim, parents, .. } => {
            if parents.is_empty() {
                candidates.contains(&sim.id)
            } else {
                parents.iter().all(|parent| candidates.contains(parent))
            }
        }
        PopulationEventKind::BirthRequest { parents, .. } => {
            parents.iter().all(|parent| candidates.contains(parent))
        }
        PopulationEventKind::Death { sim_id, .. }
        | PopulationEventKind::Deferred {
            subject_id: sim_id, ..
        } => candidates.contains(sim_id),
        PopulationEventKind::MoveHome { .. } => false,
        PopulationEventKind::MoveHomeAtEpoch { .. } => true,
        PopulationEventKind::SplitHousehold { member_ids, .. } => {
            member_ids.iter().all(|member| candidates.contains(member))
        }
        PopulationEventKind::CohabitationSplit { member_ids, .. } => {
            member_ids.iter().all(|member| candidates.contains(member))
        }
        PopulationEventKind::HouseholdJoin { member_id, .. } => candidates.contains(member_id),
    }
}

fn has_semantic_duplicate(context: &SimulationContext, request: &AutonomousPolicyRequest) -> bool {
    // Death is subject-keyed: a Sim can die at most once, so a second
    // Death for the same subject is a duplicate regardless of due tick,
    // death tick or cause. This mirrors the population owner's
    // `semantic_death_duplicate` (pending/applied/failed; cancelled is
    // deliberately excluded there and here) and runs before any id is
    // consumed. `enqueue_event` remains the final authority. All other
    // kinds dedupe on exact (due tick, kind).
    context
        .population
        .pending
        .values()
        .chain(context.population.applied.values())
        .chain(
            context
                .population
                .failed
                .values()
                .map(|failure| &failure.event),
        )
        .any(|event| match (&event.kind, &request.kind) {
            (
                PopulationEventKind::Death {
                    sim_id: existing_id,
                    ..
                },
                PopulationEventKind::Death {
                    sim_id: requested_id,
                    ..
                },
            ) => existing_id == requested_id,
            _ => event.due_tick == request.due_tick && event.kind == request.kind,
        })
}
