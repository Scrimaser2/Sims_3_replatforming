use super::*;

#[derive(Clone, Debug, PartialEq)]
pub struct SimInspection {
    pub sim: Sim,
    pub traits: Traits,
    pub activity: Option<ActivityState>,
    pub lot: Option<replatform_world::LotId>,
    pub relationships: Vec<(RelationshipKey, RelationshipState)>,
    pub emotions: Vec<EmotionState>,
    pub recent_events: Vec<replatform_simulation::TraceEvent>,
    pub recent_content_events: Vec<replatform_simulation::ContentTraceEvent>,
}

pub fn inspect_sim(
    world: &WorldState,
    context: &SimulationContext,
    trace: &SimulationTrace,
    sim_id: SimId,
) -> Option<SimInspection> {
    let sim = world.sims.iter().find(|sim| sim.id == sim_id)?.clone();
    let mut relationships = context
        .relationships
        .iter()
        .filter(|(key, _)| key.0 == sim_id || key.1 == sim_id)
        .map(|(key, state)| (*key, *state))
        .collect::<Vec<_>>();
    relationships.sort_by_key(|(key, _)| *key);
    let recent_events = trace
        .events()
        .filter(|event| event.value == sim_id.0)
        .cloned()
        .collect();
    let recent_content_events = trace
        .content_events()
        .filter(|event| event.sim_id == sim_id)
        .cloned()
        .collect();
    Some(SimInspection {
        sim,
        traits: context.traits.get(&sim_id).copied().unwrap_or_default(),
        activity: context.activities.get(&sim_id).copied(),
        lot: context.sim_lots.get(&sim_id).copied(),
        relationships,
        emotions: context.emotions.get(&sim_id).cloned().unwrap_or_default(),
        recent_events,
        recent_content_events,
    })
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EventFilter {
    pub tick: Option<Tick>,
    pub value: Option<u64>,
    pub name: Option<String>,
}

pub fn query_events(
    trace: &SimulationTrace,
    filter: &EventFilter,
) -> Vec<replatform_simulation::TraceEvent> {
    trace
        .events()
        .filter(|event| filter.tick.is_none_or(|tick| event.tick == tick))
        .filter(|event| filter.value.is_none_or(|value| event.value == value))
        .filter(|event| filter.name.as_deref().is_none_or(|name| event.name == name))
        .cloned()
        .collect()
}

pub fn query_content_events(
    trace: &SimulationTrace,
    sim_id: Option<SimId>,
    action_id: Option<ContentId>,
    marker: Option<&str>,
) -> Vec<replatform_simulation::ContentTraceEvent> {
    trace
        .content_events()
        .filter(|event| sim_id.is_none_or(|id| event.sim_id == id))
        .filter(|event| action_id.is_none_or(|id| event.action_id == id.0))
        .filter(|event| marker.is_none_or(|value| event.marker == value))
        .cloned()
        .collect()
}
