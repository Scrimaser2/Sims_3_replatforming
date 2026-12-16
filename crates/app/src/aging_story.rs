//! Opt-in deterministic aging and household continuation slice.

use crate::{build_alpha_neighborhood, AlphaNeighborhoodManifest};
use replatform_persistence::{decode, encode, restore, snapshot};
use replatform_simulation::{
    advance_lifecycle, current_life_stage, household_members, join_household,
    register_birth_with_parents, validate_genealogy_state, validate_households,
    validate_lifecycle_state, GameTime, HouseholdId, HouseholdJoinRequest, LifeStage,
    LifeStagePolicy, SimId, SimLifecycle, SimulationContext, SimulationTrace, Tick,
};

pub const AGING_STORY_SCHEMA_VERSION: u16 = 1;
pub const AGING_STORY_CHILD_ID: SimId = SimId(1);
const AGING_STORY_MAX_DESTINATION_MEMBERS: usize = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AgingStoryEventKind {
    AdultTransition,
    HouseholdJoin,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AgingStoryProvenance {
    pub kind: AgingStoryEventKind,
    pub tick: Tick,
    pub subject: SimId,
    pub source_household: Option<HouseholdId>,
    pub destination_household: Option<HouseholdId>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AgingStoryDeferredReason {
    MissingGenealogyParent,
    AmbiguousGenealogyParents,
    ParentInactive,
    ParentNotAdult,
    SameHousehold,
    HouseholdCapacity,
    MissingHousehold,
    InvalidMembership,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AgingStoryOutcome {
    HouseholdJoined,
    Deferred(AgingStoryDeferredReason),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgingStoryReport {
    pub schema_version: u16,
    pub child_id: SimId,
    pub parent_id: Option<SimId>,
    pub adult_tick: Tick,
    pub outcome: AgingStoryOutcome,
    pub provenance: Vec<AgingStoryProvenance>,
    pub repeated_equal: bool,
    pub continuation_equal: bool,
    pub lifecycle_valid: bool,
    pub genealogy_valid: bool,
    pub households_valid: bool,
}

struct StoryRun {
    world: replatform_simulation::WorldState,
    context: SimulationContext,
    report: AgingStoryReport,
}

/// Runs a bounded alpha-only story continuation and proves save/restore replay equality.
pub fn run_aging_story_household_continuation(seed: u64) -> Result<AgingStoryReport, &'static str> {
    let mut fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest {
        seed,
        household_count: 3,
        ..AlphaNeighborhoodManifest::default()
    })
    .map_err(|_| "aging story neighborhood setup failed")?;
    let child_id = prepare_runtime_born_child(&mut fixture.world, &mut fixture.context)?;
    let checkpoint = encode(snapshot(
        &fixture.world,
        &fixture.context,
        Some(fixture.district.clone()),
        Some(fixture.streaming.clone()),
    ))
    .map_err(|_| "aging story checkpoint encoding failed")?;

    let uninterrupted = continue_story(fixture.world, fixture.context, child_id)?;
    let restored =
        restore(decode(&checkpoint).map_err(|_| "aging story checkpoint decoding failed")?)
            .map_err(|_| "aging story checkpoint restore failed")?;
    let restored_district = restored
        .district
        .ok_or("aging story checkpoint omitted district")?;
    let restored_streaming = restored
        .streaming
        .ok_or("aging story checkpoint omitted streaming")?;
    let continued = continue_story(restored.world, restored.context, child_id)?;

    let repeated_restore =
        restore(decode(&checkpoint).map_err(|_| "aging story repeat checkpoint decoding failed")?)
            .map_err(|_| "aging story repeat checkpoint restore failed")?;
    let repeated = continue_story(repeated_restore.world, repeated_restore.context, child_id)?;
    let repeated_equal = uninterrupted.world == repeated.world
        && uninterrupted.context.snapshot() == repeated.context.snapshot()
        && uninterrupted.report == repeated.report;
    // Streaming leases are runtime-only (I-12): restore normalizes them to
    // zero, so compare against the normalized fixture streaming state.
    let normalized_fixture_streaming = {
        let mut normalized = fixture.streaming.clone();
        for lease in normalized.regions.values_mut() {
            lease.lease_count = 0;
        }
        normalized
    };
    let continuation_equal = uninterrupted.world == continued.world
        && uninterrupted.context.snapshot() == continued.context.snapshot()
        && uninterrupted.report == continued.report
        && restored_district == fixture.district
        && restored_streaming == normalized_fixture_streaming;

    let mut report = uninterrupted.report;
    report.repeated_equal = repeated_equal;
    report.continuation_equal = continuation_equal;
    Ok(report)
}

fn prepare_runtime_born_child(
    world: &mut replatform_simulation::WorldState,
    context: &mut SimulationContext,
) -> Result<SimId, &'static str> {
    let parent_id = SimId(5);
    let parent = world
        .sims
        .iter()
        .find(|sim| sim.id == parent_id)
        .cloned()
        .ok_or("aging story fixture parent is missing")?;
    let child = world
        .sims
        .iter()
        .find(|sim| sim.id == SimId(1))
        .cloned()
        .ok_or("aging story child seed is missing")?;
    let child_lot = context
        .sim_lots
        .get(&SimId(1))
        .copied()
        .ok_or("aging story child seed has no lot")?;

    // Re-register the fixture slot as a runtime-born Sim; the seed has no lifecycle history.
    world.sims.retain(|sim| sim.id != SimId(1));
    context.sim_lots.remove(&SimId(1));
    context.traits.remove(&SimId(1));
    context.activities.remove(&SimId(1));
    context.due_activities.retain(|_, ids| {
        ids.remove(&SimId(1));
        !ids.is_empty()
    });
    context.background_events.retain(|_, ids| {
        ids.remove(&SimId(1));
        !ids.is_empty()
    });
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 2,
        elder_ticks: 100,
    };
    // Start at the parent's Adult boundary so only the child ages in this continuation.
    let story_start_tick = Tick(context.lifecycle.policy.newborn_ticks);
    world.time = GameTime::new(story_start_tick);
    context.sim_lots.insert(AGING_STORY_CHILD_ID, child_lot);
    context.traits.insert(
        AGING_STORY_CHILD_ID,
        replatform_simulation::Traits::default(),
    );
    context.lifecycle.records.insert(
        parent_id,
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    let child_birth_tick = world.time.tick;
    register_birth_with_parents(world, context, child, child_birth_tick, &[parent_id])
        .map_err(|_| "aging story runtime birth failed")?;
    world.sims.sort_unstable_by_key(|sim| sim.id);
    if !world.sims.iter().any(|sim| sim.id == parent.id) {
        return Err("aging story fixture parent disappeared during setup");
    }
    Ok(AGING_STORY_CHILD_ID)
}

fn continue_story(
    mut world: replatform_simulation::WorldState,
    mut context: SimulationContext,
    child_id: SimId,
) -> Result<StoryRun, &'static str> {
    let child_record = context
        .lifecycle
        .records
        .get(&child_id)
        .copied()
        .ok_or("aging story child has no lifecycle record")?;
    if child_record.stage != LifeStage::Newborn {
        return Err("aging story adult boundary was already applied");
    }
    let adult_tick = Tick(
        child_record
            .birth_tick
            .0
            .saturating_add(context.lifecycle.policy.newborn_ticks),
    );
    world.time = GameTime::new(Tick(world.time.tick.0.max(adult_tick.0)));
    let mut trace = SimulationTrace::default();
    advance_lifecycle(&world, &mut context, &mut trace);
    if current_life_stage(&world, &context, child_id) != Some(LifeStage::Adult) {
        return Err("aging story child did not reach the adult boundary");
    }

    let mut provenance = vec![AgingStoryProvenance {
        kind: AgingStoryEventKind::AdultTransition,
        tick: adult_tick,
        subject: child_id,
        source_household: None,
        destination_household: None,
    }];
    let (parent_id, outcome, join_provenance) =
        join_sole_genealogical_parent(&mut world, &mut context, child_id, adult_tick);
    if let Some(event) = join_provenance {
        provenance.push(event);
    }
    let lifecycle_valid = validate_lifecycle_state(&world, &context).is_ok();
    let genealogy_valid = validate_genealogy_state(&world, &context).is_ok();
    let households_valid = validate_households(&world, &context.household_homes, None).is_ok();
    let report = AgingStoryReport {
        schema_version: AGING_STORY_SCHEMA_VERSION,
        child_id,
        parent_id,
        adult_tick,
        outcome,
        provenance,
        repeated_equal: false,
        continuation_equal: false,
        lifecycle_valid,
        genealogy_valid,
        households_valid,
    };
    Ok(StoryRun {
        world,
        context,
        report,
    })
}

fn join_sole_genealogical_parent(
    world: &mut replatform_simulation::WorldState,
    context: &mut SimulationContext,
    child_id: SimId,
    tick: Tick,
) -> (
    Option<SimId>,
    AgingStoryOutcome,
    Option<AgingStoryProvenance>,
) {
    let mut parents = context
        .genealogy
        .edges
        .iter()
        .filter(|edge| edge.child == child_id)
        .map(|edge| edge.parent)
        .collect::<Vec<_>>();
    parents.sort_unstable();
    parents.dedup();
    let [parent_id] = parents.as_slice() else {
        return (
            None,
            AgingStoryOutcome::Deferred(if parents.is_empty() {
                AgingStoryDeferredReason::MissingGenealogyParent
            } else {
                AgingStoryDeferredReason::AmbiguousGenealogyParents
            }),
            None,
        );
    };
    let Some(parent) = world.sims.iter().find(|sim| sim.id == *parent_id) else {
        return (
            Some(*parent_id),
            AgingStoryOutcome::Deferred(AgingStoryDeferredReason::ParentInactive),
            None,
        );
    };
    if !replatform_simulation::is_live_policy_eligible(world, context, *parent_id)
        || !matches!(
            current_life_stage(world, context, *parent_id),
            Some(LifeStage::Adult | LifeStage::Elder)
        )
    {
        return (
            Some(*parent_id),
            AgingStoryOutcome::Deferred(AgingStoryDeferredReason::ParentNotAdult),
            None,
        );
    }
    let Some(child) = world.sims.iter().find(|sim| sim.id == child_id) else {
        return (
            Some(*parent_id),
            AgingStoryOutcome::Deferred(AgingStoryDeferredReason::ParentInactive),
            None,
        );
    };
    if parent.household == child.household {
        return (
            Some(*parent_id),
            AgingStoryOutcome::Deferred(AgingStoryDeferredReason::SameHousehold),
            None,
        );
    }
    if !world
        .households
        .iter()
        .any(|household| household.id == parent.household)
        || !context.household_homes.contains_key(&parent.household)
    {
        return (
            Some(*parent_id),
            AgingStoryOutcome::Deferred(AgingStoryDeferredReason::MissingHousehold),
            None,
        );
    }
    if household_members(world, parent.household).len() >= AGING_STORY_MAX_DESTINATION_MEMBERS {
        return (
            Some(*parent_id),
            AgingStoryOutcome::Deferred(AgingStoryDeferredReason::HouseholdCapacity),
            None,
        );
    }
    let source_household = child.household;
    let destination_household = parent.household;
    match join_household(
        world,
        context,
        &HouseholdJoinRequest {
            source_household,
            destination_household,
            member_id: child_id,
        },
    ) {
        Ok(()) => (
            Some(*parent_id),
            AgingStoryOutcome::HouseholdJoined,
            Some(AgingStoryProvenance {
                kind: AgingStoryEventKind::HouseholdJoin,
                tick,
                subject: child_id,
                source_household: Some(source_household),
                destination_household: Some(destination_household),
            }),
        ),
        Err(_) => (
            Some(*parent_id),
            AgingStoryOutcome::Deferred(AgingStoryDeferredReason::InvalidMembership),
            None,
        ),
    }
}

#[cfg(test)]
#[path = "test_modules/aging_story.rs"]
mod tests;
