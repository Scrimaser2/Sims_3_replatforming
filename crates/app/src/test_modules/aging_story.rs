use super::*;
use crate::{build_alpha_neighborhood, AlphaNeighborhoodManifest};
use replatform_simulation::{register_parent_child, WorldState};

fn newborn_fixture() -> (WorldState, SimulationContext, SimId) {
    let mut fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest::default())
        .expect("alpha neighborhood should build");
    let child_id = prepare_runtime_born_child(&mut fixture.world, &mut fixture.context)
        .expect("runtime-born child should register");
    (fixture.world, fixture.context, child_id)
}

fn adult_fixture() -> (WorldState, SimulationContext, SimId) {
    let (mut world, mut context, child_id) = newborn_fixture();
    let child_birth_tick = context.lifecycle.records[&child_id].birth_tick;
    let adult_tick = Tick(
        child_birth_tick
            .0
            .saturating_add(context.lifecycle.policy.newborn_ticks),
    );
    world.time = GameTime::new(adult_tick);
    assert_eq!(
        advance_lifecycle(&world, &mut context, &mut SimulationTrace::default()),
        1
    );
    (world, context, child_id)
}

#[test]
fn aging_story_alpha_joins_the_only_parent_and_restores_across_boundary() {
    let report = run_aging_story_household_continuation(42)
        .expect("bounded aging story scenario should complete");

    assert_eq!(report.schema_version, AGING_STORY_SCHEMA_VERSION);
    assert_eq!(report.child_id, AGING_STORY_CHILD_ID);
    assert_eq!(report.parent_id, Some(SimId(5)));
    assert_eq!(report.adult_tick, Tick(4));
    assert_eq!(report.outcome, AgingStoryOutcome::HouseholdJoined);
    assert_eq!(
        report.provenance,
        vec![
            AgingStoryProvenance {
                kind: AgingStoryEventKind::AdultTransition,
                tick: Tick(4),
                subject: AGING_STORY_CHILD_ID,
                source_household: None,
                destination_household: None,
            },
            AgingStoryProvenance {
                kind: AgingStoryEventKind::HouseholdJoin,
                tick: Tick(4),
                subject: AGING_STORY_CHILD_ID,
                source_household: Some(HouseholdId(1)),
                destination_household: Some(HouseholdId(2)),
            },
        ]
    );
    assert!(report.repeated_equal);
    assert!(report.continuation_equal);
    assert!(report.lifecycle_valid && report.genealogy_valid && report.households_valid);
}

#[test]
fn lifecycle_transition_occurs_at_adult_tick_once() {
    let (mut world, mut context, child_id) = newborn_fixture();
    let mut trace = SimulationTrace::default();

    assert_eq!(world.time.tick, Tick(2));
    assert_eq!(context.lifecycle.records[&SimId(5)].stage, LifeStage::Adult);

    world.time = GameTime::new(Tick(3));
    assert_eq!(advance_lifecycle(&world, &mut context, &mut trace), 0);
    assert_eq!(
        context.lifecycle.records[&child_id].stage,
        LifeStage::Newborn
    );
    assert_eq!(context.lifecycle.records[&SimId(5)].stage, LifeStage::Adult);

    world.time = GameTime::new(Tick(4));
    assert_eq!(advance_lifecycle(&world, &mut context, &mut trace), 1);
    assert_eq!(context.lifecycle.records[&child_id].stage, LifeStage::Adult);
    assert_eq!(context.lifecycle.records[&SimId(5)].stage, LifeStage::Adult);
    assert_eq!(advance_lifecycle(&world, &mut context, &mut trace), 0);
}

#[test]
fn completed_story_continuation_is_rejected_without_duplicate_outcome() {
    let (world, context, child_id) = newborn_fixture();
    let completed = continue_story(world, context, child_id)
        .expect("pre-boundary story continuation should complete");

    assert_eq!(completed.report.outcome, AgingStoryOutcome::HouseholdJoined);
    assert_eq!(completed.report.provenance.len(), 2);
    let repeated = continue_story(completed.world, completed.context, child_id);

    match repeated {
        Err(reason) => assert_eq!(reason, "aging story adult boundary was already applied"),
        Ok(_) => panic!("completed story continuation must not emit another result"),
    }
}

#[test]
fn ambiguous_parent_defers_without_changing_household_membership() {
    let (mut world, mut context, child_id) = adult_fixture();
    register_parent_child(&world, &mut context, SimId(6), child_id)
        .expect("second genealogy edge should register");
    let before = world.clone();

    let (_, outcome, provenance) =
        join_sole_genealogical_parent(&mut world, &mut context, child_id, Tick(4));

    assert_eq!(
        outcome,
        AgingStoryOutcome::Deferred(AgingStoryDeferredReason::AmbiguousGenealogyParents)
    );
    assert!(provenance.is_none());
    assert_eq!(world, before);
    assert_eq!(
        world
            .sims
            .iter()
            .find(|sim| sim.id == child_id)
            .unwrap()
            .household,
        HouseholdId(1)
    );
}

#[test]
fn parent_at_destination_capacity_defers_without_changing_membership() {
    let (mut world, mut context, child_id) = adult_fixture();
    world
        .sims
        .iter_mut()
        .find(|sim| sim.id == SimId(8))
        .expect("third-household Sim should exist")
        .household = HouseholdId(2);
    let before = world.clone();

    let (_, outcome, provenance) =
        join_sole_genealogical_parent(&mut world, &mut context, child_id, Tick(4));

    assert_eq!(
        outcome,
        AgingStoryOutcome::Deferred(AgingStoryDeferredReason::HouseholdCapacity)
    );
    assert!(provenance.is_none());
    assert_eq!(world, before);
}

#[test]
fn inactive_genealogical_parent_defers_without_changing_household_membership() {
    let (mut world, mut context, child_id) = adult_fixture();
    world.sims.retain(|sim| sim.id != SimId(5));
    let before = world.clone();

    let (parent_id, outcome, provenance) =
        join_sole_genealogical_parent(&mut world, &mut context, child_id, Tick(4));

    assert_eq!(parent_id, Some(SimId(5)));
    assert_eq!(
        outcome,
        AgingStoryOutcome::Deferred(AgingStoryDeferredReason::ParentInactive)
    );
    assert!(provenance.is_none());
    assert_eq!(world, before);
}
