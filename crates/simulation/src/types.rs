#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct SimId(pub u64);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct HouseholdId(pub u64);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct Tick(pub u64);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct SimulationTick(pub u64);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct GameTime {
    pub tick: Tick,
}

impl GameTime {
    pub const fn new(tick: Tick) -> Self {
        Self { tick }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SimulationSeed(pub u64);

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum TraitKind {
    Empathy,
    Assertiveness,
    Sociability,
    Honesty,
    Temper,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Traits {
    pub empathy: i8,
    pub assertiveness: i8,
    pub sociability: i8,
    pub honesty: i8,
    pub temper: i8,
}

impl Traits {
    pub const fn new(
        empathy: i8,
        assertiveness: i8,
        sociability: i8,
        honesty: i8,
        temper: i8,
    ) -> Self {
        Self {
            empathy: clamp_trait(empathy),
            assertiveness: clamp_trait(assertiveness),
            sociability: clamp_trait(sociability),
            honesty: clamp_trait(honesty),
            temper: clamp_trait(temper),
        }
    }

    pub const fn value(self, kind: TraitKind) -> i8 {
        match kind {
            TraitKind::Empathy => self.empathy,
            TraitKind::Assertiveness => self.assertiveness,
            TraitKind::Sociability => self.sociability,
            TraitKind::Honesty => self.honesty,
            TraitKind::Temper => self.temper,
        }
    }
}

impl Default for Traits {
    fn default() -> Self {
        Self::new(0, 0, 0, 0, 0)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RelationshipKey(pub SimId, pub SimId);

impl serde::Serialize for RelationshipKey {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&format!("{}:{}", self.0 .0, self.1 .0))
    }
}

impl<'de> serde::Deserialize<'de> for RelationshipKey {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let encoded = String::deserialize(deserializer)?;
        let (first, second) = encoded
            .split_once(':')
            .ok_or_else(|| D::Error::custom("relationship key must be encoded as first:second"))?;
        let first = first
            .parse::<u64>()
            .map_err(|_| D::Error::custom("relationship key contains an invalid first SimId"))?;
        let second = second
            .parse::<u64>()
            .map_err(|_| D::Error::custom("relationship key contains an invalid second SimId"))?;
        if first >= second {
            return Err(D::Error::custom(
                "relationship key must contain a canonical non-self pair",
            ));
        }
        Ok(Self(SimId(first), SimId(second)))
    }
}

impl RelationshipKey {
    pub fn new(first: SimId, second: SimId) -> Option<Self> {
        if first == second {
            None
        } else if first < second {
            Some(Self(first, second))
        } else {
            Some(Self(second, first))
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct RelationshipState {
    pub affinity: i16,
    pub trust: i16,
    pub respect: i16,
    pub tension: i16,
    pub interaction_count: u32,
    pub last_interaction: Option<Tick>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum EmotionKind {
    Joy,
    Anger,
    Sadness,
    Fear,
    Embarrassment,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct EmotionState {
    pub kind: EmotionKind,
    pub intensity: i16,
    pub updated_at: Tick,
    pub expires_at: Option<Tick>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum SocialInteractionKind {
    Greet,
    Compliment,
    Help,
    Insult,
    Challenge,
    Apologize,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SocialContext {
    pub tick: Tick,
    pub lot_id: Option<LotId>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SocialInteractionRequest {
    pub interaction_id: InteractionId,
    pub actor: SimId,
    pub target: SimId,
    pub kind: SocialInteractionKind,
    pub context: SocialContext,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct InteractionId(pub u64);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SocialInteractionFailure {
    InvalidActor,
    InvalidTarget,
    SelfInteraction,
    InvalidContext,
    UnavailableParticipant,
    DuplicateInteraction,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SocialOutcome {
    pub relationship: RelationshipState,
    pub conflict: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ActivityLevel {
    Active,
    NearBackground,
    Background,
    Historical,
}

impl ActivityLevel {
    pub const fn period_ticks(self) -> Option<u64> {
        match self {
            Self::Active => Some(1),
            Self::NearBackground => Some(10),
            Self::Background | Self::Historical => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ActivityState {
    pub level: ActivityLevel,
    pub next_due_tick: Option<Tick>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ActivityTransitionReason {
    Interest,
    Travel,
    Interaction,
    Event,
    Scenario,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Sim {
    pub id: SimId,
    pub household: HouseholdId,
    pub hunger: Motive,
    #[serde(default = "default_social_need")]
    pub social_need: Motive,
    pub actions: ActionQueue,
    pub next_action_id: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Household {
    pub id: HouseholdId,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct MovementState {
    pub route: Vec<CellId>,
    pub next_step: usize,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct WorldState {
    pub time: GameTime,
    pub sims: Vec<Sim>,
    pub households: Vec<Household>,
    pub objects: Vec<WorldObject>,
    pub layout: HouseLayout,
    pub sim_positions: BTreeMap<SimId, CellId>,
    pub movements: BTreeMap<SimId, MovementState>,
}

pub fn has_canonical_sim_order(world: &WorldState) -> bool {
    world.sims.windows(2).all(|sims| sims[0].id < sims[1].id)
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct Motive {
    pub value: f32,
    pub rate_per_tick: f32,
    pub updated_at: GameTime,
}

impl Motive {
    pub const fn new(value: f32, rate_per_tick: f32, updated_at: GameTime) -> Self {
        Self {
            value,
            rate_per_tick,
            updated_at,
        }
    }

    pub fn value_at(&self, time: GameTime) -> f32 {
        let elapsed = time.tick.0.saturating_sub(self.updated_at.tick.0) as f32;
        (self.value + self.rate_per_tick * elapsed).clamp(0.0, 1.0)
    }

    pub fn sync_to(&mut self, time: GameTime) {
        self.value = self.value_at(time);
        self.updated_at = time;
    }

    pub fn restore(&mut self, time: GameTime, amount: f32) {
        self.sync_to(time);
        self.value = (self.value + amount).clamp(0.0, 1.0);
    }
}

impl Default for Motive {
    fn default() -> Self {
        Self::new(1.0, -0.00001, GameTime::new(Tick(0)))
    }
}

pub fn default_social_need() -> Motive {
    Motive::new(1.0, -0.00005, GameTime::new(Tick(0)))
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct ActionId(pub u64);

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ActionKind {
    SelectFood,
    PrepareEat,
    Eat,
    Sleep,
    UseObject,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ActionStatus {
    Queued,
    Running,
    Completed,
    Interrupted,
    Failed,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Action {
    pub id: ActionId,
    pub kind: ActionKind,
    pub target: Option<ObjectId>,
    pub status: ActionStatus,
    pub remaining_ticks: u32,
    pub effect_applied: bool,
}

impl Action {
    pub const fn new(id: ActionId, kind: ActionKind, duration_ticks: u32) -> Self {
        Self {
            id,
            kind,
            target: None,
            status: ActionStatus::Queued,
            remaining_ticks: duration_ticks,
            effect_applied: false,
        }
    }

    pub const fn new_targeted(
        id: ActionId,
        kind: ActionKind,
        target: ObjectId,
        duration_ticks: u32,
    ) -> Self {
        Self {
            id,
            kind,
            target: Some(target),
            status: ActionStatus::Queued,
            remaining_ticks: duration_ticks,
            effect_applied: false,
        }
    }
}

pub type ActionQueue = VecDeque<Action>;

impl Default for WorldState {
    fn default() -> Self {
        Self {
            time: GameTime::new(Tick(0)),
            sims: Vec::new(),
            households: Vec::new(),
            objects: Vec::new(),
            layout: HouseLayout::default(),
            sim_positions: BTreeMap::new(),
            movements: BTreeMap::new(),
        }
    }
}

/// A `name` chosen by a producer as a `&'static str`.
///
/// Intentionally `Serialize`-only (M-S-09): `Deserialize` for
/// `&'static str` cannot be satisfied from ordinary owned input, and no
/// workspace consumer deserializes `TraceEvent`. Making the name owned
/// (e.g. `Cow<'static, str>`) would break every producer site, so the
/// false deserialization contract is removed instead. Do not re-add
/// `Deserialize` without also changing `name` to an owned/borrowed type.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct TraceEvent {
    pub tick: Tick,
    pub name: &'static str,
    pub value: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SimulationTrace {
    events: VecDeque<TraceEvent>,
    content_events: VecDeque<ContentTraceEvent>,
    capacity: usize,
    work_counters: WorkCounters,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WorkCounters {
    pub action_entities_visited: u64,
    pub active_entities_visited: u64,
    pub near_background_entities_visited: u64,
    pub background_entities_visited: u64,
    pub historical_entities_visited: u64,
    pub activity_entity_lookups: u64,
    pub scheduler_phase_runs: u64,
    pub trace_events_emitted: u64,
    pub queue_events: u64,
    pub failures: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContentTraceEvent {
    pub tick: Tick,
    pub sim_id: SimId,
    pub action_id: u64,
    pub marker: String,
}

impl SimulationTrace {
    /// Smallest retained capacity; `new(0)` clamps to this instead of
    /// panicking (M-S-14).
    pub const MIN_CAPACITY: usize = 1;

    /// Creates a bounded ring trace retaining the most recent `capacity`
    /// domain and content events each. A requested capacity of `0` is
    /// clamped to [`Self::MIN_CAPACITY`] (documented semantics: zero means
    /// "keep only the latest event"), so no input panics.
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(Self::MIN_CAPACITY);
        Self {
            events: VecDeque::with_capacity(capacity),
            content_events: VecDeque::with_capacity(capacity),
            capacity,
            work_counters: WorkCounters::default(),
        }
    }

    pub fn work_counters(&self) -> &WorkCounters {
        &self.work_counters
    }

    pub fn record_scheduler_phase(&mut self) {
        self.work_counters.scheduler_phase_runs =
            self.work_counters.scheduler_phase_runs.saturating_add(1);
    }

    pub fn record_action_entity_visit(&mut self, level: ActivityLevel) {
        self.work_counters.action_entities_visited =
            self.work_counters.action_entities_visited.saturating_add(1);
        match level {
            ActivityLevel::Active => {
                self.work_counters.active_entities_visited =
                    self.work_counters.active_entities_visited.saturating_add(1);
            }
            ActivityLevel::NearBackground => {
                self.work_counters.near_background_entities_visited = self
                    .work_counters
                    .near_background_entities_visited
                    .saturating_add(1);
            }
            ActivityLevel::Background => {
                self.work_counters.background_entities_visited = self
                    .work_counters
                    .background_entities_visited
                    .saturating_add(1);
            }
            ActivityLevel::Historical => {
                self.work_counters.historical_entities_visited = self
                    .work_counters
                    .historical_entities_visited
                    .saturating_add(1);
            }
        }
    }

    pub fn record_activity_entity_lookup(&mut self, entities: u64) {
        self.work_counters.activity_entity_lookups = self
            .work_counters
            .activity_entity_lookups
            .saturating_add(entities);
    }

    pub fn push(&mut self, event: TraceEvent) {
        self.work_counters.trace_events_emitted =
            self.work_counters.trace_events_emitted.saturating_add(1);
        if event.name.contains("action_") || event.name.contains("queue") {
            self.work_counters.queue_events = self.work_counters.queue_events.saturating_add(1);
        }
        if event.name.contains("failed") || event.name.contains("failure") {
            self.work_counters.failures = self.work_counters.failures.saturating_add(1);
        }
        if self.events.len() == self.capacity {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }

    pub fn events(&self) -> impl Iterator<Item = &TraceEvent> {
        self.events.iter()
    }

    pub fn push_content_effect(&mut self, event: ContentTraceEvent) {
        if self.content_events.len() == self.capacity {
            self.content_events.pop_front();
        }
        self.content_events.push_back(event);
    }

    pub fn content_events(&self) -> impl Iterator<Item = &ContentTraceEvent> {
        self.content_events.iter()
    }

    /// Deterministic FNV-style hash over the retained trace in ring order:
    /// first every [`TraceEvent`], then every [`ContentTraceEvent`] (M-S-10),
    /// each content event contributing its tick, sim id, action id and
    /// marker behind a per-event domain separator. Work counters are
    /// excluded. A trace with no content events keeps its historical
    /// domain-only value; traces with content events hash differently
    /// from the pre-M-S-10 algorithm.
    pub fn replay_hash(&self) -> u64 {
        let hash = self
            .events
            .iter()
            .fold(14695981039346656037, |hash, event| {
                let hash = hash ^ event.tick.0;
                let hash = hash.wrapping_mul(1099511628211);
                let hash = event.name.bytes().fold(hash, |hash, byte| {
                    (hash ^ u64::from(byte)).wrapping_mul(1099511628211)
                });
                (hash ^ event.value).wrapping_mul(1099511628211)
            });
        self.content_events.iter().fold(hash, |hash, event| {
            let hash = (hash ^ 0x9e37_79b9_7f4a_7c15).wrapping_mul(1099511628211);
            let hash = (hash ^ event.tick.0).wrapping_mul(1099511628211);
            let hash = (hash ^ event.sim_id.0).wrapping_mul(1099511628211);
            let hash = (hash ^ event.action_id).wrapping_mul(1099511628211);
            event.marker.bytes().fold(hash, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(1099511628211)
            })
        })
    }
}

impl Default for SimulationTrace {
    fn default() -> Self {
        Self::new(4_096)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SimulationContextSnapshot {
    pub version: String,
    pub seed: SimulationSeed,
    pub activities: BTreeMap<SimId, ActivityState>,
    pub due_activities: BTreeMap<Tick, BTreeSet<SimId>>,
    pub background_events: BTreeMap<Tick, BTreeSet<SimId>>,
    pub sim_lots: BTreeMap<SimId, LotId>,
    #[serde(default)]
    pub household_homes: BTreeMap<HouseholdId, LotId>,
    pub traits: BTreeMap<SimId, Traits>,
    pub relationships: BTreeMap<RelationshipKey, RelationshipState>,
    #[serde(default)]
    pub social_decay_last: BTreeMap<RelationshipKey, Tick>,
    pub emotions: BTreeMap<SimId, Vec<EmotionState>>,
    pub applied_interactions: BTreeSet<InteractionId>,
    pub applied_interaction_order: VecDeque<(Tick, InteractionId)>,
    pub rng_draws: u64,
    #[serde(default)]
    pub work_definitions: BTreeMap<WorkUnitId, WorkDefinition>,
    #[serde(default)]
    pub work_assignments: BTreeMap<SimId, CareerId>,
    #[serde(default)]
    pub work_schedules: BTreeMap<ScheduleId, WorkSchedule>,
    #[serde(default)]
    pub due_work: BTreeMap<Tick, BTreeSet<ScheduleId>>,
    #[serde(default)]
    pub applied_work_transitions: BTreeSet<WorkTransitionKey>,
    #[serde(default, with = "crate::serde_work_effects")]
    pub work_effects: BTreeMap<WorkTransitionKey, WorkEffect>,
    #[serde(default)]
    pub economy: EconomicState,
    #[serde(default)]
    pub lifecycle: LifecycleState,
    #[serde(default)]
    pub genealogy: GenealogyState,
    #[serde(default)]
    pub population: PopulationState,
    #[serde(default)]
    pub autonomous_policy: AutonomousPolicyConfig,
    #[serde(default)]
    pub autonomous_policy_requests: Vec<AutonomousPolicyRequest>,
    #[serde(default)]
    pub autonomous_career: AutonomousCareerConfig,
    #[serde(default)]
    pub autonomous_birth: AutonomousBirthConfig,
    #[serde(default)]
    pub autonomous_mortality: AutonomousMortalityConfig,
    #[serde(default)]
    pub autonomous_birth_last: BTreeMap<RelationshipKey, Tick>,
    #[serde(default)]
    pub estate_decisions: BTreeMap<SimId, EstateDecision>,
    /// In-flight fast-forward decision tick. Persisted so checkpoint-only
    /// continuation cannot silently change autonomous career decisions.
    #[serde(default)]
    pub autonomous_decision_tick: Option<Tick>,
    /// Optional per-Sim identity. Appended last and skipped when empty so a
    /// legacy artifact re-encodes to its original bytes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub identities: BTreeMap<SimId, SimIdentity>,
}

pub struct SimulationContext {
    pub version: &'static str,
    pub seed: SimulationSeed,
    pub activities: BTreeMap<SimId, ActivityState>,
    pub due_activities: BTreeMap<Tick, BTreeSet<SimId>>,
    pub background_events: BTreeMap<Tick, BTreeSet<SimId>>,
    pub sim_lots: BTreeMap<SimId, LotId>,
    pub household_homes: BTreeMap<HouseholdId, LotId>,
    pub traits: BTreeMap<SimId, Traits>,
    pub relationships: BTreeMap<RelationshipKey, RelationshipState>,
    pub social_decay_last: BTreeMap<RelationshipKey, Tick>,
    pub emotions: BTreeMap<SimId, Vec<EmotionState>>,
    pub applied_interactions: BTreeSet<InteractionId>,
    pub(crate) applied_interaction_order: VecDeque<(Tick, InteractionId)>,
    rng_draws: u64,
    rng: ChaCha8Rng,
    pub work_definitions: BTreeMap<WorkUnitId, WorkDefinition>,
    pub work_assignments: BTreeMap<SimId, CareerId>,
    pub work_schedules: BTreeMap<ScheduleId, WorkSchedule>,
    pub due_work: BTreeMap<Tick, BTreeSet<ScheduleId>>,
    pub applied_work_transitions: BTreeSet<WorkTransitionKey>,
    pub work_effects: BTreeMap<WorkTransitionKey, WorkEffect>,
    pub economy: EconomicState,
    pub lifecycle: LifecycleState,
    pub genealogy: GenealogyState,
    pub population: PopulationState,
    pub autonomous_policy: AutonomousPolicyConfig,
    pub autonomous_policy_requests: Vec<AutonomousPolicyRequest>,
    pub autonomous_career: AutonomousCareerConfig,
    pub autonomous_birth: AutonomousBirthConfig,
    pub autonomous_mortality: AutonomousMortalityConfig,
    pub autonomous_birth_last: BTreeMap<RelationshipKey, Tick>,
    pub estate_decisions: BTreeMap<SimId, EstateDecision>,
    pub(crate) autonomous_decision_tick: Option<Tick>,
    pub identities: BTreeMap<SimId, SimIdentity>,
}

impl fmt::Debug for SimulationContext {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SimulationContext")
            .field("version", &self.version)
            .field("seed", &self.seed)
            .field("activities", &self.activities)
            .field("due_activities", &self.due_activities)
            .field("background_events", &self.background_events)
            .field("sim_lots", &self.sim_lots)
            .field("household_homes", &self.household_homes)
            .field("traits", &self.traits)
            .field("relationships", &self.relationships)
            .field("social_decay_last", &self.social_decay_last)
            .field("emotions", &self.emotions)
            .finish_non_exhaustive()
    }
}

impl SimulationContext {
    pub fn new(seed: SimulationSeed) -> Self {
        Self {
            version: SIMULATION_VERSION,
            seed,
            activities: BTreeMap::new(),
            due_activities: BTreeMap::new(),
            background_events: BTreeMap::new(),
            sim_lots: BTreeMap::new(),
            household_homes: BTreeMap::new(),
            traits: BTreeMap::new(),
            relationships: BTreeMap::new(),
            social_decay_last: BTreeMap::new(),
            emotions: BTreeMap::new(),
            applied_interactions: BTreeSet::new(),
            applied_interaction_order: VecDeque::new(),
            rng_draws: 0,
            rng: ChaCha8Rng::seed_from_u64(seed.0),
            work_definitions: BTreeMap::new(),
            work_assignments: BTreeMap::new(),
            work_schedules: BTreeMap::new(),
            due_work: BTreeMap::new(),
            applied_work_transitions: BTreeSet::new(),
            work_effects: BTreeMap::new(),
            economy: EconomicState::default(),
            lifecycle: LifecycleState::default(),
            genealogy: GenealogyState::default(),
            population: PopulationState::default(),
            autonomous_policy: AutonomousPolicyConfig::default(),
            autonomous_policy_requests: Vec::new(),
            autonomous_career: AutonomousCareerConfig::default(),
            autonomous_birth: AutonomousBirthConfig::default(),
            autonomous_mortality: AutonomousMortalityConfig::default(),
            autonomous_birth_last: BTreeMap::new(),
            estate_decisions: BTreeMap::new(),
            autonomous_decision_tick: None,
            identities: BTreeMap::new(),
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.rng_draws = self.rng_draws.saturating_add(1);
        self.rng.random()
    }

    pub fn snapshot(&self) -> SimulationContextSnapshot {
        SimulationContextSnapshot {
            version: self.version.to_owned(),
            seed: self.seed,
            activities: self.activities.clone(),
            due_activities: self.due_activities.clone(),
            background_events: self.background_events.clone(),
            sim_lots: self.sim_lots.clone(),
            household_homes: self.household_homes.clone(),
            traits: self.traits.clone(),
            relationships: self.relationships.clone(),
            social_decay_last: self.social_decay_last.clone(),
            emotions: self.emotions.clone(),
            applied_interactions: self.applied_interactions.clone(),
            applied_interaction_order: self.applied_interaction_order.clone(),
            rng_draws: self.rng_draws,
            work_definitions: self.work_definitions.clone(),
            work_assignments: self.work_assignments.clone(),
            work_schedules: self.work_schedules.clone(),
            due_work: self.due_work.clone(),
            applied_work_transitions: self.applied_work_transitions.clone(),
            work_effects: self.work_effects.clone(),
            economy: self.economy.clone(),
            lifecycle: self.lifecycle.clone(),
            genealogy: self.genealogy.clone(),
            population: self.population.clone(),
            autonomous_policy: self.autonomous_policy.clone(),
            autonomous_policy_requests: self.autonomous_policy_requests.clone(),
            autonomous_career: self.autonomous_career.clone(),
            autonomous_birth: self.autonomous_birth.clone(),
            autonomous_mortality: self.autonomous_mortality.clone(),
            autonomous_birth_last: self.autonomous_birth_last.clone(),
            estate_decisions: self.estate_decisions.clone(),
            autonomous_decision_tick: self.autonomous_decision_tick,
            identities: self.identities.clone(),
        }
    }

    pub fn from_snapshot(snapshot: SimulationContextSnapshot) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(snapshot.seed.0);
        rng.set_word_pos(u128::from(snapshot.rng_draws).saturating_mul(2));
        Self {
            version: SIMULATION_VERSION,
            seed: snapshot.seed,
            activities: snapshot.activities,
            due_activities: snapshot.due_activities,
            background_events: snapshot.background_events,
            sim_lots: snapshot.sim_lots,
            household_homes: snapshot.household_homes,
            traits: snapshot.traits,
            relationships: snapshot.relationships,
            social_decay_last: snapshot.social_decay_last,
            emotions: snapshot.emotions,
            applied_interactions: snapshot.applied_interactions,
            applied_interaction_order: snapshot.applied_interaction_order,
            rng_draws: snapshot.rng_draws,
            rng,
            work_definitions: snapshot.work_definitions,
            work_assignments: snapshot.work_assignments,
            work_schedules: snapshot.work_schedules,
            due_work: snapshot.due_work,
            applied_work_transitions: snapshot.applied_work_transitions,
            work_effects: snapshot.work_effects,
            economy: snapshot.economy,
            lifecycle: snapshot.lifecycle,
            genealogy: snapshot.genealogy,
            population: snapshot.population,
            autonomous_policy: snapshot.autonomous_policy,
            autonomous_policy_requests: snapshot.autonomous_policy_requests,
            autonomous_career: snapshot.autonomous_career,
            autonomous_birth: snapshot.autonomous_birth,
            autonomous_mortality: snapshot.autonomous_mortality,
            autonomous_birth_last: snapshot.autonomous_birth_last,
            estate_decisions: snapshot.estate_decisions,
            autonomous_decision_tick: snapshot.autonomous_decision_tick,
            identities: snapshot.identities,
        }
    }
}
use super::*;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{de::Error as DeError, Deserialize, Deserializer, Serialize, Serializer};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
