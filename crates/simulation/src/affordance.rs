//! Affordance catalog, typed need effects, object slots and group sessions.
//!
//! `world` owns object identity, [`AffordanceId`] and static slot capacity per
//! [`WorldObjectKind`]. This module owns what an affordance means: its object
//! kind, duration, participant capacity and the needs it restores. Runtime
//! slot occupancy is transient and derived from the front running actions of
//! [`WorldState::sims`], never persisted as a second owner.

use super::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

/// Hard bound on concurrent group affordance sessions.
pub const MAX_GROUP_SESSIONS: usize = 64;

/// One typed effect an affordance applies to a Sim.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum AffordanceEffect {
    /// Raises one need by `amount_milli / 1000`, clamped by `Motive`.
    RestoreMotive { need: NeedKind, amount_milli: i32 },
}

/// Data definition of one object affordance.
///
/// Owned fields keep the same type usable by the persisted content registry;
/// the built-in catalog is initialized once and handed out by reference.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AffordanceDefinition {
    pub id: AffordanceId,
    pub name: String,
    pub object_kind: WorldObjectKind,
    /// Maximum simultaneous participants; `1` is a single-Sim affordance.
    pub capacity: u16,
    pub duration_ticks: u32,
    pub effects: Vec<AffordanceEffect>,
}

impl AffordanceDefinition {
    /// Whether this affordance restores `need`.
    pub fn serves(&self, need: NeedKind) -> bool {
        self.effects.iter().any(|effect| match effect {
            AffordanceEffect::RestoreMotive {
                need: served,
                amount_milli,
            } => *served == need && *amount_milli > 0,
        })
    }

    /// Whether the affordance is a multi-Sim group activity.
    pub const fn is_group(&self) -> bool {
        self.capacity > 1
    }
}

/// Stable built-in affordance identities.
///
/// The numeric values are serialized inside actions and saves, so they are
/// append-only: never renumber or reuse an id.
pub const AFFORDANCE_FRIDGE_SNACK: AffordanceId = AffordanceId(1);
pub const AFFORDANCE_DINING_SHARE_MEAL: AffordanceId = AffordanceId(2);
pub const AFFORDANCE_BED_SLEEP: AffordanceId = AffordanceId(3);
pub const AFFORDANCE_BED_NAP: AffordanceId = AffordanceId(4);
pub const AFFORDANCE_TOILET_USE: AffordanceId = AffordanceId(5);
pub const AFFORDANCE_SHOWER_SHOWER: AffordanceId = AffordanceId(6);
pub const AFFORDANCE_BATH_BATH: AffordanceId = AffordanceId(7);
pub const AFFORDANCE_SINK_WASH: AffordanceId = AffordanceId(8);
pub const AFFORDANCE_SOFA_RELAX: AffordanceId = AffordanceId(9);
pub const AFFORDANCE_SOFA_CHAT: AffordanceId = AffordanceId(10);
pub const AFFORDANCE_TV_WATCH: AffordanceId = AffordanceId(11);
pub const AFFORDANCE_TV_WATCH_TOGETHER: AffordanceId = AffordanceId(12);
pub const AFFORDANCE_DESK_STUDY: AffordanceId = AffordanceId(13);
pub const AFFORDANCE_CRIB_SOOTHE: AffordanceId = AffordanceId(14);
pub const AFFORDANCE_TOYBOX_PLAY: AffordanceId = AffordanceId(15);

fn restore(need: NeedKind, amount_milli: i32) -> AffordanceEffect {
    AffordanceEffect::RestoreMotive { need, amount_milli }
}

fn definition(
    id: AffordanceId,
    name: &str,
    object_kind: WorldObjectKind,
    capacity: u16,
    duration_ticks: u32,
    effects: Vec<AffordanceEffect>,
) -> AffordanceDefinition {
    AffordanceDefinition {
        id,
        name: name.to_owned(),
        object_kind,
        capacity,
        duration_ticks,
        effects,
    }
}

fn build_catalog() -> Vec<AffordanceDefinition> {
    vec![
        definition(
            AFFORDANCE_FRIDGE_SNACK,
            "Grab a snack",
            WorldObjectKind::Fridge,
            1,
            2,
            vec![restore(NeedKind::Hunger, 400)],
        ),
        definition(
            AFFORDANCE_DINING_SHARE_MEAL,
            "Share a meal",
            WorldObjectKind::DiningTable,
            4,
            3,
            vec![
                restore(NeedKind::Hunger, 800),
                restore(NeedKind::Social, 500),
            ],
        ),
        definition(
            AFFORDANCE_BED_SLEEP,
            "Sleep",
            WorldObjectKind::Bed,
            1,
            20,
            vec![restore(NeedKind::Energy, 1_000)],
        ),
        definition(
            AFFORDANCE_BED_NAP,
            "Nap",
            WorldObjectKind::Bed,
            1,
            5,
            vec![restore(NeedKind::Energy, 500)],
        ),
        definition(
            AFFORDANCE_TOILET_USE,
            "Use toilet",
            WorldObjectKind::Toilet,
            1,
            2,
            vec![restore(NeedKind::Bladder, 1_000)],
        ),
        definition(
            AFFORDANCE_SHOWER_SHOWER,
            "Shower",
            WorldObjectKind::Shower,
            1,
            5,
            vec![restore(NeedKind::Hygiene, 800)],
        ),
        definition(
            AFFORDANCE_BATH_BATH,
            "Take a bath",
            WorldObjectKind::Bath,
            1,
            8,
            vec![restore(NeedKind::Hygiene, 900)],
        ),
        definition(
            AFFORDANCE_SINK_WASH,
            "Wash up",
            WorldObjectKind::Sink,
            1,
            2,
            vec![restore(NeedKind::Hygiene, 300)],
        ),
        definition(
            AFFORDANCE_SOFA_RELAX,
            "Relax on sofa",
            WorldObjectKind::Sofa,
            2,
            4,
            vec![restore(NeedKind::Fun, 400)],
        ),
        definition(
            AFFORDANCE_SOFA_CHAT,
            "Chat on sofa",
            WorldObjectKind::Sofa,
            2,
            3,
            vec![restore(NeedKind::Social, 400)],
        ),
        definition(
            AFFORDANCE_TV_WATCH,
            "Watch TV",
            WorldObjectKind::Tv,
            2,
            4,
            vec![restore(NeedKind::Fun, 600)],
        ),
        definition(
            AFFORDANCE_TV_WATCH_TOGETHER,
            "Watch TV together",
            WorldObjectKind::Tv,
            2,
            4,
            vec![restore(NeedKind::Fun, 400), restore(NeedKind::Social, 400)],
        ),
        definition(
            AFFORDANCE_DESK_STUDY,
            "Study at desk",
            WorldObjectKind::Desk,
            1,
            6,
            vec![restore(NeedKind::Fun, 200)],
        ),
        definition(
            AFFORDANCE_CRIB_SOOTHE,
            "Soothe baby",
            WorldObjectKind::Crib,
            1,
            3,
            vec![
                restore(NeedKind::Energy, 300),
                restore(NeedKind::Social, 200),
            ],
        ),
        definition(
            AFFORDANCE_TOYBOX_PLAY,
            "Play with toys",
            WorldObjectKind::ToyBox,
            2,
            4,
            vec![restore(NeedKind::Fun, 500)],
        ),
    ]
}

/// The complete built-in catalog in stable id order.
pub fn affordance_catalog() -> &'static [AffordanceDefinition] {
    static CATALOG: OnceLock<Vec<AffordanceDefinition>> = OnceLock::new();
    CATALOG.get_or_init(build_catalog)
}

/// Looks up one built-in definition by identity.
pub fn affordance_definition(id: AffordanceId) -> Option<&'static AffordanceDefinition> {
    affordance_catalog()
        .iter()
        .find(|definition| definition.id == id)
}

/// Every built-in affordance offered by an object of `kind`.
pub fn affordances_for_object(
    kind: WorldObjectKind,
) -> impl Iterator<Item = &'static AffordanceDefinition> {
    affordance_catalog()
        .iter()
        .filter(move |definition| definition.object_kind == kind)
}

/// Every built-in affordance that restores `need`.
pub fn affordances_for_need(need: NeedKind) -> impl Iterator<Item = &'static AffordanceDefinition> {
    affordance_catalog()
        .iter()
        .filter(move |definition| definition.serves(need))
}

/// Typed rejection of an affordance, slot or group-session operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AffordanceFailure {
    UnknownAffordance(AffordanceId),
    UnknownObject(ObjectId),
    MissingTarget,
    ObjectKindMismatch {
        affordance: AffordanceId,
        object: ObjectId,
    },
    SlotOccupied {
        object: ObjectId,
        capacity: u16,
    },
    NotGroupAffordance(AffordanceId),
    UnknownSession(u64),
    SessionCapacityExceeded,
    GroupCapacityExceeded {
        session: u64,
    },
    DuplicateParticipant(SimId),
    EmptyParticipants,
}

/// Applies every typed effect of a resolved definition to `sim`.
///
/// The definition is resolved before this call, so there is no partial
/// application: all effects belong to one known affordance.
pub fn apply_affordance_effects(
    needs: &mut Needs,
    definition: &AffordanceDefinition,
    time: GameTime,
) -> usize {
    let mut applied = 0;
    for effect in &definition.effects {
        match effect {
            AffordanceEffect::RestoreMotive { need, amount_milli } => {
                needs.restore(*need, time, *amount_milli as f32 / 1_000.0);
                applied += 1;
            }
        }
    }
    applied
}

/// Transient occupancy of object slots.
///
/// Derived from the front running actions of the world, so a save/restore
/// always agrees with `Sim.actions`; the table is never persisted itself.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ObjectSlotTable {
    occupied: BTreeMap<ObjectId, BTreeSet<SimId>>,
}

impl ObjectSlotTable {
    /// Rebuilds occupancy from every running targeted action.
    ///
    /// All running actions are counted, not only the queue front, so a
    /// malformed queue cannot hide an occupant from validation.
    pub fn from_world(world: &WorldState) -> Self {
        let mut table = Self::default();
        for sim in &world.sims {
            for action in &sim.actions {
                if action.status != ActionStatus::Running {
                    continue;
                }
                let Some(target) = action.target else {
                    continue;
                };
                table.occupied.entry(target).or_default().insert(sim.id);
            }
        }
        table
    }

    /// Sims currently occupying `object` in canonical order.
    pub fn occupants(&self, object: ObjectId) -> impl Iterator<Item = SimId> + '_ {
        self.occupied.get(&object).into_iter().flatten().copied()
    }

    /// Whether `object` still has a free static slot.
    pub fn is_free(&self, object: &WorldObject) -> bool {
        self.occupants(object.id).count() < usize::from(object.kind.static_slots())
    }

    /// Acquires one slot for `sim`; idempotent for the same owner.
    pub fn try_acquire(
        &mut self,
        object: ObjectId,
        capacity: u16,
        sim: SimId,
    ) -> Result<(), AffordanceFailure> {
        let occupants = self.occupied.entry(object).or_default();
        if occupants.contains(&sim) {
            return Ok(());
        }
        if occupants.len() >= usize::from(capacity) {
            return Err(AffordanceFailure::SlotOccupied { object, capacity });
        }
        occupants.insert(sim);
        Ok(())
    }

    /// Releases one slot; returns whether `sim` actually held it.
    pub fn release(&mut self, object: ObjectId, sim: SimId) -> bool {
        let Some(occupants) = self.occupied.get_mut(&object) else {
            return false;
        };
        let released = occupants.remove(&sim);
        if occupants.is_empty() {
            self.occupied.remove(&object);
        }
        released
    }

    /// Validates the table against world identity and static capacity.
    pub fn validate(&self, world: &WorldState) -> Result<(), &'static str> {
        for (object_id, sims) in &self.occupied {
            let object = world
                .objects
                .iter()
                .find(|object| object.id == *object_id)
                .ok_or("slot table references an unknown object")?;
            if sims.len() > usize::from(object.kind.static_slots()) {
                return Err("object slots exceed static capacity");
            }
            if sims
                .iter()
                .any(|sim_id| !world.sims.iter().any(|sim| sim.id == *sim_id))
            {
                return Err("slot table references an unknown Sim");
            }
        }
        Ok(())
    }
}

/// One bounded multi-Sim activity on a shared object.
///
/// `simulation` owns the session; `InteractionCoordinator` keeps owning paired
/// social interactions and is not replaced by this type.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct GroupAffordanceSession {
    pub id: u64,
    pub affordance: AffordanceId,
    pub object: ObjectId,
    pub participants: BTreeSet<SimId>,
    pub remaining_ticks: u32,
    /// Participants whose effects were already applied exactly once.
    #[serde(default)]
    pub applied: BTreeSet<SimId>,
}

/// Persisted bounded set of group affordance sessions.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct GroupAffordanceSessions {
    pub next_id: u64,
    pub sessions: BTreeMap<u64, GroupAffordanceSession>,
}

impl GroupAffordanceSessions {
    /// Whether no session or id state is stored.
    pub fn is_empty(&self) -> bool {
        self.next_id == 0 && self.sessions.is_empty()
    }

    /// Starts a group session for `participants`.
    pub fn start(
        &mut self,
        definition: &AffordanceDefinition,
        object: ObjectId,
        participants: impl IntoIterator<Item = SimId>,
    ) -> Result<u64, AffordanceFailure> {
        if !definition.is_group() {
            return Err(AffordanceFailure::NotGroupAffordance(definition.id));
        }
        if self.sessions.len() >= MAX_GROUP_SESSIONS {
            return Err(AffordanceFailure::SessionCapacityExceeded);
        }
        let mut members = BTreeSet::new();
        for sim in participants {
            if !members.insert(sim) {
                return Err(AffordanceFailure::DuplicateParticipant(sim));
            }
        }
        if members.is_empty() {
            return Err(AffordanceFailure::EmptyParticipants);
        }
        let id = self.next_id;
        if members.len() > usize::from(definition.capacity) {
            return Err(AffordanceFailure::GroupCapacityExceeded { session: id });
        }
        self.next_id = self.next_id.saturating_add(1);
        self.sessions.insert(
            id,
            GroupAffordanceSession {
                id,
                affordance: definition.id,
                object,
                participants: members,
                remaining_ticks: definition.duration_ticks,
                applied: BTreeSet::new(),
            },
        );
        Ok(id)
    }

    /// Finds an existing session for the same affordance and object.
    pub fn find(&self, affordance: AffordanceId, object: ObjectId) -> Option<u64> {
        self.sessions
            .values()
            .find(|session| session.affordance == affordance && session.object == object)
            .map(|session| session.id)
    }

    /// Adds one participant, respecting the definition capacity.
    pub fn join(
        &mut self,
        session_id: u64,
        sim: SimId,
        definition: &AffordanceDefinition,
    ) -> Result<(), AffordanceFailure> {
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or(AffordanceFailure::UnknownSession(session_id))?;
        if session.participants.contains(&sim) {
            return Err(AffordanceFailure::DuplicateParticipant(sim));
        }
        if session.participants.len() >= usize::from(definition.capacity) {
            return Err(AffordanceFailure::GroupCapacityExceeded {
                session: session_id,
            });
        }
        session.participants.insert(sim);
        Ok(())
    }

    /// Removes one participant, dropping the session when it becomes empty.
    pub fn leave(&mut self, session_id: u64, sim: SimId) -> bool {
        let Some(session) = self.sessions.get_mut(&session_id) else {
            return false;
        };
        let removed = session.participants.remove(&sim);
        if session.participants.is_empty() {
            self.sessions.remove(&session_id);
        }
        removed
    }

    /// Interrupts one participant's membership. Occupancy is derived from the
    /// participant's action, so the action owner must interrupt it as well.
    pub fn interrupt(&mut self, session_id: u64, sim: SimId) -> bool {
        self.leave(session_id, sim)
    }

    /// Remaining synchronous duration of a session.
    pub fn remaining(&self, session_id: u64) -> Option<u32> {
        self.sessions
            .get(&session_id)
            .map(|session| session.remaining_ticks)
    }

    /// Session and remaining duration for a participant, if any.
    pub fn participant_session(&self, sim: SimId) -> Option<(u64, u32)> {
        self.sessions
            .values()
            .find(|session| session.participants.contains(&sim))
            .map(|session| (session.id, session.remaining_ticks))
    }

    /// Drops participants whose front action no longer matches the session.
    pub fn reconcile(&mut self, world: &WorldState) {
        self.sessions.retain(|_, session| {
            session.participants.retain(|sim_id| {
                world
                    .sims
                    .iter()
                    .find(|sim| sim.id == *sim_id)
                    .is_some_and(|sim| {
                        sim.actions.front().is_some_and(|action| {
                            action.status == ActionStatus::Running
                                && action.kind == ActionKind::Interact(session.affordance)
                                && action.target == Some(session.object)
                        })
                    })
            });
            session
                .applied
                .retain(|sim_id| session.participants.contains(sim_id));
            !session.participants.is_empty()
        });
    }

    /// Advances every session by one tick.
    ///
    /// At zero remaining ticks each participant's effects are applied exactly
    /// once through `applied`, and their matching front actions are completed.
    pub fn tick(&mut self, world: &mut WorldState, time: GameTime) -> Vec<u64> {
        let ids = self.sessions.keys().copied().collect::<Vec<_>>();
        let mut completed = Vec::new();
        for id in ids {
            let Some(mut session) = self.sessions.remove(&id) else {
                continue;
            };
            session.remaining_ticks = session.remaining_ticks.saturating_sub(1);
            if session.remaining_ticks > 0 {
                self.sessions.insert(id, session);
                continue;
            }
            if let Some(definition) = affordance_definition(session.affordance) {
                for sim_id in &session.participants {
                    let Some(sim) = world.sims.iter_mut().find(|sim| sim.id == *sim_id) else {
                        continue;
                    };
                    if session.applied.insert(*sim_id) {
                        apply_affordance_effects(&mut sim.needs, definition, time);
                    }
                    if let Some(action) = sim.actions.front_mut() {
                        if action.kind == ActionKind::Interact(session.affordance)
                            && action.target == Some(session.object)
                        {
                            action.status = ActionStatus::Completed;
                            action.effect_applied = true;
                        }
                    }
                }
            }
            completed.push(id);
        }
        completed
    }

    /// Releases a departed or dead Sim from every session.
    pub fn remove_sim(&mut self, sim: SimId) {
        let ids = self.sessions.keys().copied().collect::<Vec<_>>();
        for id in ids {
            self.leave(id, sim);
        }
    }

    /// Validates persisted sessions against the world and the catalog.
    pub fn validate(&self, world: &WorldState) -> Result<(), &'static str> {
        if self.sessions.len() > MAX_GROUP_SESSIONS {
            return Err("group session count exceeds capacity");
        }
        let mut seen_sims = BTreeSet::new();
        for (id, session) in &self.sessions {
            if *id != session.id {
                return Err("group session identity mismatch");
            }
            if session.id >= self.next_id {
                return Err("group session id is not below next id");
            }
            let definition = affordance_definition(session.affordance)
                .ok_or("group session references an unknown affordance")?;
            if !definition.is_group() {
                return Err("group session references a single-Sim affordance");
            }
            let object = world
                .objects
                .iter()
                .find(|object| object.id == session.object)
                .ok_or("group session references an unknown object")?;
            if object.kind != definition.object_kind {
                return Err("group session object kind does not match the affordance");
            }
            if session.participants.is_empty()
                || session.participants.len() > usize::from(definition.capacity)
            {
                return Err("group session participants exceed capacity");
            }
            if session.remaining_ticks > definition.duration_ticks {
                return Err("group session remaining ticks exceed duration");
            }
            if !session.applied.is_subset(&session.participants) {
                return Err("group session applied set is not a participant subset");
            }
            for sim_id in &session.participants {
                if !seen_sims.insert(*sim_id) {
                    return Err("Sim participates in more than one group session");
                }
                let sim = world
                    .sims
                    .iter()
                    .find(|sim| sim.id == *sim_id)
                    .ok_or("group session references an unknown Sim")?;
                let matches_action = sim.actions.front().is_some_and(|action| {
                    action.status == ActionStatus::Running
                        && action.kind == ActionKind::Interact(session.affordance)
                        && action.target == Some(session.object)
                });
                if !matches_action {
                    return Err("group session participant has no matching running action");
                }
            }
        }
        Ok(())
    }
}
