use super::*;
use replatform_simulation::{
    EconomicDirection, EconomicEventKey, EconomicSource, HouseholdId, Money, SimId, WorkTransition,
};
use std::collections::BTreeMap;

#[test]
fn career_economy_alpha_settles_income_once_to_the_earning_households() {
    let report = run_career_economy_alpha_scenario(42).unwrap();

    assert_eq!(report.sim_count, 10);
    assert_eq!(
        report.assigned_sims,
        [SimId(1), SimId(2), SimId(3), SimId(4)]
    );
    assert_eq!(report.completed_schedules, 4);
    assert_eq!(report.interrupted_schedules, 1);
    assert_eq!(report.unavailable_schedules, 1);
    assert_eq!(report.income_events, 4);
    assert_eq!(report.income_transactions.len(), 4);
    assert_eq!(report.total_income, Money(1_000));

    let mut income_by_household = BTreeMap::new();
    let mut settled_schedules = std::collections::BTreeSet::new();
    for transaction in &report.income_transactions {
        assert_eq!(transaction.direction, EconomicDirection::Income);
        assert_eq!(transaction.amount, Money(250));
        match (transaction.source, transaction.event_key) {
            (
                EconomicSource::WorkCompletion { schedule_id },
                EconomicEventKey::WorkCompletion(key),
            ) => {
                assert_eq!(key.schedule_id, schedule_id);
                assert_eq!(key.transition, WorkTransition::WorkCompleted);
                assert!(settled_schedules.insert(schedule_id));
                *income_by_household
                    .entry(transaction.household)
                    .or_insert(0) += 1;
            }
            unexpected => panic!("unexpected work income provenance: {unexpected:?}"),
        }
    }
    assert_eq!(income_by_household.get(&HouseholdId(1)), Some(&3));
    assert_eq!(income_by_household.get(&HouseholdId(2)), Some(&1));
    assert_eq!(
        report.household_balances.get(&HouseholdId(1)),
        Some(&Money(750))
    );
    assert_eq!(
        report.household_balances.get(&HouseholdId(2)),
        Some(&Money(250))
    );
    assert_eq!(
        report.household_balances.get(&HouseholdId(3)),
        Some(&Money(0))
    );
    assert_eq!(
        report.household_balances.get(&HouseholdId(4)),
        Some(&Money(0))
    );

    assert!(report.duplicate_processing_is_idempotent);
    assert!(report.pre_settlement_continuation_equal);
    assert!(report.post_settlement_restore_equal);
    assert!(report.post_settlement_continuation_equal);
    assert!(report.work_state_valid);
    assert!(report.economy_state_valid);
}

#[test]
fn career_economy_alpha_is_deterministic_for_equal_seeds() {
    let first = run_career_economy_alpha_scenario(42).unwrap();
    let second = run_career_economy_alpha_scenario(42).unwrap();

    assert_eq!(first, second);
}
