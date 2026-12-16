use super::{
    has_canonical_sim_order, register_birth, LifecycleApplyResult, LifecycleError, Sim, SimId,
    SimulationContext, Tick, WorldState,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const GENEALOGY_EDGE_CAPACITY: usize = 16_384;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct GenealogyEdge {
    pub parent: SimId,
    pub child: SimId,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct GenealogyState {
    #[serde(default)]
    pub edges: BTreeSet<GenealogyEdge>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GenealogyApplyResult {
    Applied,
    AlreadyApplied,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GenealogyError {
    Lifecycle(LifecycleError),
    UnknownSim(SimId),
    DuplicateParent(SimId),
    SelfReference(SimId),
    CycleDetected { parent: SimId, child: SimId },
    CapacityExceeded,
    NonCanonicalSimOrder,
}

/// Diagnoses the canonical SimId-order precondition shared by lifecycle
/// and policy consumers instead of letting them fail silently.
pub fn ensure_canonical_sim_order(world: &WorldState) -> Result<(), GenealogyError> {
    if has_canonical_sim_order(world) {
        Ok(())
    } else {
        Err(GenealogyError::NonCanonicalSimOrder)
    }
}

pub fn register_parent_child(
    world: &WorldState,
    context: &mut SimulationContext,
    parent: SimId,
    child: SimId,
) -> Result<GenealogyApplyResult, GenealogyError> {
    let edge = GenealogyEdge { parent, child };
    if context.genealogy.edges.contains(&edge) {
        return Ok(GenealogyApplyResult::AlreadyApplied);
    }
    validate_edge_endpoints(world, context, edge)?;
    if context.genealogy.edges.len() >= GENEALOGY_EDGE_CAPACITY {
        return Err(GenealogyError::CapacityExceeded);
    }
    if path_exists(&context.genealogy.edges, child, parent) {
        return Err(GenealogyError::CycleDetected { parent, child });
    }
    context.genealogy.edges.insert(edge);
    Ok(GenealogyApplyResult::Applied)
}

pub fn register_birth_with_parents(
    world: &mut WorldState,
    context: &mut SimulationContext,
    sim: Sim,
    birth_tick: Tick,
    parents: &[SimId],
) -> Result<LifecycleApplyResult, GenealogyError> {
    ensure_canonical_sim_order(world)?;
    let parent_set = parents.iter().copied().collect::<BTreeSet<_>>();
    if parent_set.len() != parents.len() {
        let duplicate = parents
            .iter()
            .find(|parent| {
                parents
                    .iter()
                    .filter(|candidate| candidate == parent)
                    .count()
                    > 1
            })
            .copied()
            .unwrap_or(SimId(0));
        return Err(GenealogyError::DuplicateParent(duplicate));
    }
    for parent in &parent_set {
        if !known_sim_ids(world, context).contains(parent) {
            return Err(GenealogyError::UnknownSim(*parent));
        }
        if *parent == sim.id {
            return Err(GenealogyError::SelfReference(sim.id));
        }
    }
    let new_edges = parent_set
        .iter()
        .filter(|parent| {
            !context.genealogy.edges.contains(&GenealogyEdge {
                parent: **parent,
                child: sim.id,
            })
        })
        .count();
    if context.genealogy.edges.len().saturating_add(new_edges) > GENEALOGY_EDGE_CAPACITY {
        return Err(GenealogyError::CapacityExceeded);
    }
    for parent in &parent_set {
        let edge = GenealogyEdge {
            parent: *parent,
            child: sim.id,
        };
        if !context.genealogy.edges.contains(&edge)
            && path_exists(&context.genealogy.edges, edge.child, edge.parent)
        {
            return Err(GenealogyError::CycleDetected {
                parent: edge.parent,
                child: edge.child,
            });
        }
    }
    let child = sim.id;
    let result =
        register_birth(world, context, sim, birth_tick).map_err(GenealogyError::Lifecycle)?;
    // Parent edges belong to the birth that created the child. A replay
    // (AlreadyApplied) must not add edges for a different parent set.
    if result == LifecycleApplyResult::Applied {
        // register_birth appends; restore canonical SimId order
        // deterministically when the new child id is not the largest.
        world.sims.sort_unstable_by_key(|sim| sim.id);
        for parent in parent_set {
            context
                .genealogy
                .edges
                .insert(GenealogyEdge { parent, child });
        }
    }
    Ok(result)
}

pub fn parents_of(context: &SimulationContext, child: SimId) -> Vec<SimId> {
    context
        .genealogy
        .edges
        .iter()
        .filter(|edge| edge.child == child)
        .map(|edge| edge.parent)
        .collect()
}

pub fn children_of(context: &SimulationContext, parent: SimId) -> Vec<SimId> {
    context
        .genealogy
        .edges
        .iter()
        .filter(|edge| edge.parent == parent)
        .map(|edge| edge.child)
        .collect()
}

pub fn validate_genealogy_state(
    world: &WorldState,
    context: &SimulationContext,
) -> Result<(), &'static str> {
    if context.genealogy.edges.len() > GENEALOGY_EDGE_CAPACITY {
        return Err("genealogy state exceeds edge capacity");
    }
    let known = known_sim_ids(world, context);
    // Single topological pass (Kahn) over adjacency built once, instead of
    // a graph search per edge. Unknown/self-reference errors are reported
    // in edge order before the cycle verdict.
    let mut children: BTreeMap<SimId, Vec<SimId>> = BTreeMap::new();
    let mut indegree: BTreeMap<SimId, usize> = BTreeMap::new();
    for edge in &context.genealogy.edges {
        if !known.contains(&edge.parent) || !known.contains(&edge.child) {
            return Err("genealogy edge references unknown Sim");
        }
        if edge.parent == edge.child {
            return Err("genealogy contains a self-reference");
        }
        children.entry(edge.parent).or_default().push(edge.child);
        indegree.entry(edge.parent).or_insert(0);
        *indegree.entry(edge.child).or_insert(0) += 1;
    }
    let mut ready: VecDeque<SimId> = indegree
        .iter()
        .filter(|(_, degree)| **degree == 0)
        .map(|(sim_id, _)| *sim_id)
        .collect();
    let mut processed = 0usize;
    while let Some(current) = ready.pop_front() {
        processed += 1;
        if let Some(edge_children) = children.get(&current) {
            for child in edge_children {
                let degree = indegree
                    .get_mut(child)
                    .expect("child indegree recorded above");
                *degree -= 1;
                if *degree == 0 {
                    ready.push_back(*child);
                }
            }
        }
    }
    if processed != indegree.len() {
        return Err("genealogy contains a cycle");
    }
    Ok(())
}

fn validate_edge_endpoints(
    world: &WorldState,
    context: &SimulationContext,
    edge: GenealogyEdge,
) -> Result<(), GenealogyError> {
    let known = known_sim_ids(world, context);
    if !known.contains(&edge.parent) {
        return Err(GenealogyError::UnknownSim(edge.parent));
    }
    if !known.contains(&edge.child) {
        return Err(GenealogyError::UnknownSim(edge.child));
    }
    if edge.parent == edge.child {
        return Err(GenealogyError::SelfReference(edge.parent));
    }
    Ok(())
}

fn known_sim_ids(world: &WorldState, context: &SimulationContext) -> BTreeSet<SimId> {
    world
        .sims
        .iter()
        .map(|sim| sim.id)
        .chain(context.lifecycle.records.keys().copied())
        .collect()
}

fn path_exists(edges: &BTreeSet<GenealogyEdge>, start: SimId, target: SimId) -> bool {
    // Build parent -> children adjacency once per search.
    let mut children: BTreeMap<SimId, Vec<SimId>> = BTreeMap::new();
    for edge in edges {
        children.entry(edge.parent).or_default().push(edge.child);
    }
    let mut queue = VecDeque::from([start]);
    let mut visited = BTreeSet::new();
    while let Some(current) = queue.pop_front() {
        if !visited.insert(current) {
            continue;
        }
        if current == target {
            return true;
        }
        if let Some(edge_children) = children.get(&current) {
            queue.extend(edge_children.iter().copied());
        }
    }
    false
}
