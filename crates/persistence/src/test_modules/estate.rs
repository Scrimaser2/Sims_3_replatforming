use super::*;
use replatform_simulation::{
    apply_estate, plan_estate, DeathCause, EstateApplyResult, EstateDisposition, LifeStage, LotId,
    SimId, SimLifecycle, Tick,
};

#[test]
fn estate_decision_save_roundtrip_preserves_idempotency_state() {
    let (mut world, mut context) = fixture();
    let second = world.sims[0].clone();
    let mut second = second;
    second.id = SimId(2);
    world.sims.push(second);
    for id in [SimId(1), SimId(2)] {
        context.lifecycle.records.insert(
            id,
            SimLifecycle {
                birth_tick: Tick(0),
                stage: LifeStage::Adult,
                death_tick: None,
                death_cause: None,
            },
        );
    }
    // Stage/policy coherence (M-S-07a): Adult at tick 0 requires no newborn window.
    context.lifecycle.policy.newborn_ticks = 0;
    context
        .household_homes
        .insert(replatform_simulation::HouseholdId(1), LotId(7));
    let decision = plan_estate(&world, &context, SimId(1)).unwrap();
    assert_eq!(
        decision.disposition,
        EstateDisposition::RetainHouseholdAssets
    );
    let mut trace = replatform_simulation::SimulationTrace::default();
    assert_eq!(
        apply_estate(
            &mut world,
            &mut context,
            decision,
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        )
        .unwrap(),
        EstateApplyResult::Applied
    );

    let restored =
        restore(decode(&encode(snapshot(&world, &context, None, None)).unwrap()).unwrap()).unwrap();
    assert_eq!(restored.context.estate_decisions, context.estate_decisions);
    assert_eq!(restored.context.household_homes, context.household_homes);
    assert_eq!(restored.world, world);

    let compacted = compact(
        &snapshot(&world, &context, None, None),
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let materialized = materialize_compacted(&compacted).unwrap();
    assert_eq!(
        materialized.context.estate_decisions,
        context.estate_decisions
    );
    assert_eq!(materialized.world, world);
}

#[test]
fn estate_save_validation_rejects_unknown_beneficiary() {
    let (world, context) = fixture();
    let mut payload = snapshot(&world, &context, None, None);
    payload.context.estate_decisions.insert(
        SimId(1),
        replatform_simulation::EstateDecision {
            deceased: SimId(1),
            household: replatform_simulation::HouseholdId(1),
            beneficiary: Some(SimId(999)),
            disposition: EstateDisposition::RetainHouseholdAssets,
        },
    );
    assert!(validate(&payload).is_err());
}

#[test]
fn empty_household_estate_roundtrips_through_save_and_compaction() {
    let (mut world, mut context) = fixture();
    context
        .household_homes
        .insert(replatform_simulation::HouseholdId(1), LotId(7));
    context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    let decision = plan_estate(&world, &context, SimId(1)).unwrap();
    assert_eq!(
        decision.disposition,
        EstateDisposition::RetainEmptyHousehold
    );
    assert_eq!(decision.beneficiary, None);

    let mut trace = replatform_simulation::SimulationTrace::default();
    assert_eq!(
        apply_estate(
            &mut world,
            &mut context,
            decision,
            DeathCause::Scenario,
            Tick(0),
            &mut trace,
        )
        .unwrap(),
        EstateApplyResult::Applied
    );
    let payload = snapshot(&world, &context, None, None);
    let restored = restore(decode(&encode(payload).unwrap()).unwrap()).unwrap();
    assert_eq!(restored.world, world);
    assert_eq!(restored.context.estate_decisions, context.estate_decisions);
    assert_eq!(restored.context.household_homes, context.household_homes);

    let compacted = compact(
        &snapshot(&world, &context, None, None),
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let materialized = materialize_compacted(&compacted).unwrap();
    assert_eq!(materialized.world, world);
    assert_eq!(
        materialized.context.estate_decisions,
        context.estate_decisions
    );
    assert_eq!(
        materialized.context.household_homes,
        context.household_homes
    );
}
