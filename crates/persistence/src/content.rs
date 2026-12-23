use super::*;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct ContentId(pub u64);

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ObjectDefinition {
    pub id: ContentId,
    pub name: String,
    pub kind: WorldObjectKind,
    pub capabilities: Vec<String>,
}

impl ObjectDefinition {
    pub fn instantiate(&self) -> WorldObject {
        WorldObject {
            id: ObjectId(self.id.0),
            kind: self.kind,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ActionDefinition {
    pub id: ContentId,
    pub name: String,
    pub kind: Option<ActionKind>,
    pub duration_ticks: u32,
    pub target_required: bool,
    pub effects: Vec<ActionEffect>,
}

impl ActionDefinition {
    pub fn instantiate(&self) -> DataDrivenAction {
        DataDrivenAction {
            id: self.id,
            name: self.name.clone(),
            duration_ticks: self.duration_ticks,
            target_required: self.target_required,
            effects: self.effects.clone(),
        }
    }

    pub fn instantiate_builtin(&self) -> Option<Action> {
        self.kind
            .map(|kind| Action::new(ActionId(self.id.0), kind, self.duration_ticks))
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ActionEffect {
    TraceMarker(String),
    RestoreMotive {
        need: NeedKind,
        amount_milli: i32,
    },
    /// Applies a catalog affordance through the simulation effect owner.
    ApplyAffordance(AffordanceId),
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DataDrivenAction {
    pub id: ContentId,
    pub name: String,
    pub duration_ticks: u32,
    pub target_required: bool,
    pub effects: Vec<ActionEffect>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ContentExecutionError {
    UnknownSim(SimId),
    MissingTarget,
    UnknownObject(ObjectId),
    UnknownAffordance(AffordanceId),
}

pub fn execute_data_action(
    world: &mut WorldState,
    _context: &mut SimulationContext,
    trace: &mut SimulationTrace,
    action: &DataDrivenAction,
    sim_id: SimId,
    tick: Tick,
) -> Result<(), ContentExecutionError> {
    execute_data_action_with_target(world, _context, trace, action, sim_id, None, tick)
}

pub fn execute_data_action_with_target(
    world: &mut WorldState,
    _context: &mut SimulationContext,
    trace: &mut SimulationTrace,
    action: &DataDrivenAction,
    sim_id: SimId,
    target: Option<ObjectId>,
    tick: Tick,
) -> Result<(), ContentExecutionError> {
    // Resolve every referenced affordance before the first mutation so an
    // unknown id cannot leave a partially applied effect list.
    for effect in &action.effects {
        if let ActionEffect::ApplyAffordance(affordance) = effect {
            if replatform_simulation::affordance_definition(*affordance).is_none() {
                return Err(ContentExecutionError::UnknownAffordance(*affordance));
            }
        }
    }
    let Some(sim) = world.sims.iter_mut().find(|sim| sim.id == sim_id) else {
        return Err(ContentExecutionError::UnknownSim(sim_id));
    };
    if action.target_required && target.is_none() {
        return Err(ContentExecutionError::MissingTarget);
    }
    if let Some(target) = target {
        if !world.objects.iter().any(|object| object.id == target) {
            return Err(ContentExecutionError::UnknownObject(target));
        }
    }
    for effect in &action.effects {
        match effect {
            ActionEffect::TraceMarker(marker) => {
                trace.push_content_effect(replatform_simulation::ContentTraceEvent {
                    tick,
                    sim_id,
                    action_id: action.id.0,
                    marker: marker.clone(),
                });
            }
            ActionEffect::RestoreMotive { need, amount_milli } => {
                sim.needs.restore(
                    *need,
                    replatform_simulation::GameTime::new(tick),
                    *amount_milli as f32 / 1_000.0,
                );
            }
            ActionEffect::ApplyAffordance(affordance) => {
                let definition = replatform_simulation::affordance_definition(*affordance)
                    .expect("affordance resolved before mutation");
                replatform_simulation::apply_affordance_effects(
                    &mut sim.needs,
                    definition,
                    replatform_simulation::GameTime::new(tick),
                );
            }
        }
        trace.push(replatform_simulation::TraceEvent {
            tick,
            name: "content_action_effect",
            value: sim_id.0,
        });
    }
    Ok(())
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct ContentRegistry {
    pub objects: BTreeMap<ContentId, ObjectDefinition>,
    pub actions: BTreeMap<ContentId, ActionDefinition>,
    /// Affordances use the simulation-owned definition type; the registry
    /// only stores and validates them.
    #[serde(default)]
    pub affordances: BTreeMap<AffordanceId, AffordanceDefinition>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ContentError {
    DuplicateId(ContentId),
    EmptyName(ContentId),
    InvalidDuration(ContentId),
    InvalidAffordance(AffordanceId),
    DuplicateAffordance(AffordanceId),
}

impl ContentRegistry {
    pub fn register_object(&mut self, definition: ObjectDefinition) -> Result<(), ContentError> {
        if definition.name.trim().is_empty() {
            return Err(ContentError::EmptyName(definition.id));
        }
        if self.objects.contains_key(&definition.id) {
            return Err(ContentError::DuplicateId(definition.id));
        }
        self.objects.insert(definition.id, definition);
        Ok(())
    }

    pub fn register_action(&mut self, definition: ActionDefinition) -> Result<(), ContentError> {
        if definition.name.trim().is_empty() {
            return Err(ContentError::EmptyName(definition.id));
        }
        if definition.duration_ticks == 0 {
            return Err(ContentError::InvalidDuration(definition.id));
        }
        if self.actions.contains_key(&definition.id) {
            return Err(ContentError::DuplicateId(definition.id));
        }
        self.actions.insert(definition.id, definition);
        Ok(())
    }

    /// Registers one affordance definition under its own identity.
    pub fn register_affordance(
        &mut self,
        definition: AffordanceDefinition,
    ) -> Result<(), ContentError> {
        if definition.name.trim().is_empty()
            || definition.capacity == 0
            || definition.capacity > definition.object_kind.static_slots()
            || definition.duration_ticks == 0
            || definition.effects.iter().any(|effect| match effect {
                replatform_simulation::AffordanceEffect::RestoreMotive { amount_milli, .. } => {
                    *amount_milli <= 0
                }
            })
        {
            return Err(ContentError::InvalidAffordance(definition.id));
        }
        if self.affordances.contains_key(&definition.id) {
            return Err(ContentError::DuplicateAffordance(definition.id));
        }
        self.affordances.insert(definition.id, definition);
        Ok(())
    }
}
