use super::death_estate::{
    build_autonomous_death_estate_checkpoint, run_autonomous_death_estate_scenario,
};
use replatform_persistence::{
    compact, decode, encode, materialize_compacted, restore, snapshot, CompactionPolicy,
};
use replatform_simulation::{
    apply_estate, AutonomousPolicyStage, DeathCause, EstateApplyResult, EstateDisposition,
    HouseholdId, LotId, Money, PopulationEventKind, SimId, SimulationTrace, Tick,
};

#[test]
fn death_estate_fixture_is_deterministic_and_preserves_retention_invariants() {
    let first = run_autonomous_death_estate_scenario(42).unwrap();
    let second = run_autonomous_death_estate_scenario(42).unwrap();

    assert_eq!(first.0, second.0);
    assert_eq!(first.1.snapshot(), second.1.snapshot());
    assert_eq!(first.2, second.2);
    assert_eq!(first.2.deceased.0, 1);
    assert_eq!(first.2.beneficiary.map(|id| id.0), Some(2));
    assert_eq!(
        first.2.disposition,
        EstateDisposition::RetainHouseholdAssets
    );
    assert!(first.2.applied);
    assert!(first.2.idempotent_reapply);
    assert_eq!(first.2.active_sims, 1);
    assert_eq!(first.2.historical_sims, 1);
    assert_eq!(first.2.household_home, Some(LotId(2)));
    assert_eq!(first.2.economy_balance, Money(25));
    assert!(first.2.lifecycle_valid);
    assert!(first.2.estate_valid);
    assert!(first.2.population_valid);
    assert!(first.2.policy_stage_enabled);
    assert_eq!(first.2.policy.request.stage, AutonomousPolicyStage::Estate);
    assert_eq!(first.2.policy.request.due_tick, Tick(1));
    assert_eq!(first.2.policy.decision, first.1.estate_decisions[&SimId(1)]);
    assert!(matches!(
        first.2.policy.request.kind,
        PopulationEventKind::Death {
            sim_id: SimId(1),
            cause: DeathCause::Scenario,
            death_tick: Tick(1),
        }
    ));
    assert_eq!(first.2.negatives.active_work, EstateDisposition::ActiveWork);
    assert!(first.2.negatives.active_work_no_mutation);
    assert_eq!(
        first.2.negatives.sole_member_economy,
        EstateDisposition::SoleMemberEconomy
    );
    assert!(first.2.negatives.sole_member_no_mutation);
    assert!(first.2.negatives.conflicting_decision);
    assert!(first.2.negatives.conflicting_decision_no_mutation);
}

#[test]
fn death_estate_fixture_roundtrips_through_save_and_compaction() {
    let (world, context, report) = run_autonomous_death_estate_scenario(42).unwrap();
    let payload = snapshot(&world, &context, None, None);
    let restored = restore(decode(&encode(payload.clone()).unwrap()).unwrap()).unwrap();
    assert_eq!(restored.world, world);
    assert_eq!(restored.context.snapshot(), context.snapshot());
    assert_eq!(restored.context.estate_decisions, context.estate_decisions);

    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let materialized = materialize_compacted(&compacted).unwrap();
    let compacted_restored = restore(decode(&encode(materialized).unwrap()).unwrap()).unwrap();
    assert_eq!(compacted_restored.world, world);
    assert_eq!(
        compacted_restored.context.estate_decisions,
        context.estate_decisions
    );
    assert_eq!(
        compacted_restored
            .context
            .household_homes
            .get(&HouseholdId(1)),
        Some(&LotId(2))
    );
    assert_eq!(report.active_sims, 1);
    assert_eq!(report.historical_sims, 1);
}

#[test]
fn death_estate_pre_death_checkpoint_continues_equally_after_restore_and_compaction() {
    let continuous_checkpoint = build_autonomous_death_estate_checkpoint(42).unwrap();
    let restored_checkpoint = build_autonomous_death_estate_checkpoint(42).unwrap();
    let payload = snapshot(
        &restored_checkpoint.world,
        &restored_checkpoint.context,
        None,
        None,
    );
    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let materialized = materialize_compacted(&compacted).unwrap();
    let restored = restore(decode(&encode(materialized).unwrap()).unwrap()).unwrap();

    let apply = |mut world, mut context, decision| {
        let mut trace = SimulationTrace::default();
        let result = apply_estate(
            &mut world,
            &mut context,
            decision,
            DeathCause::Scenario,
            Tick(1),
            &mut trace,
        )
        .unwrap();
        (world, context, result)
    };
    let continuous = apply(
        continuous_checkpoint.world,
        continuous_checkpoint.context,
        continuous_checkpoint.decision,
    );
    let resumed = apply(
        restored.world,
        restored.context,
        restored_checkpoint.decision,
    );

    assert_eq!(continuous.0, resumed.0);
    assert_eq!(continuous.1.snapshot(), resumed.1.snapshot());
    assert_eq!(continuous.2, EstateApplyResult::Applied);
    assert_eq!(resumed.2, EstateApplyResult::Applied);
    assert_eq!(continuous.1.estate_decisions, resumed.1.estate_decisions);
}
