use super::*;
use replatform_simulation::{
    account_balance, open_account, EconomicDirection, EconomicEventKey, EconomicFailureCode,
    EconomicSource, EconomicState, EconomicTransaction, EconomicTransactionId, Money, WageRevision,
    WorkDefinition, WorkUnitId,
};

#[test]
fn save_and_compaction_roundtrip_preserve_economy_state() {
    let (mut world, mut context) = fixture();
    // Future-dated transactions are rejected (I-6); advance world time to the
    // transaction tick first.
    world.time = replatform_simulation::GameTime::new(Tick(1));
    world.objects.push(WorldObject {
        id: ObjectId(1),
        kind: WorldObjectKind::Bed,
    });
    open_account(&world, &mut context, HouseholdId(1), Money(100)).unwrap();
    context
        .economy
        .ownership
        .insert(ObjectId(1), HouseholdId(1));
    let transaction = EconomicTransaction {
        id: EconomicTransactionId(1),
        tick: Tick(1),
        household: HouseholdId(1),
        direction: EconomicDirection::Income,
        amount: Money(25),
        source: EconomicSource::External,
        event_key: EconomicEventKey::External(EconomicTransactionId(1)),
    };
    replatform_simulation::apply_transaction(&world, &mut context, transaction).unwrap();
    let payload = snapshot(&world, &context, None, None);

    let restored = restore(decode(&encode(payload.clone()).unwrap()).unwrap()).unwrap();
    assert_eq!(restored.context.economy, context.economy);
    assert_eq!(
        account_balance(&restored.context, HouseholdId(1)),
        Money(125)
    );

    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let materialized =
        materialize_compacted(&decode_compacted(&encode_compacted(&compacted).unwrap()).unwrap())
            .unwrap();
    assert_eq!(materialized.context.economy, context.economy);
}

#[test]
fn legacy_context_without_economy_defaults_to_empty_state() {
    let (world, context) = fixture();
    let mut value = serde_json::to_value(snapshot(&world, &context, None, None)).unwrap();
    value["context"].as_object_mut().unwrap().remove("economy");
    let decoded: SavePayload = serde_json::from_value(value).unwrap();
    assert_eq!(decoded.context.economy, EconomicState::default());
}

#[test]
fn save_and_compaction_roundtrip_preserve_failure_ledger_and_income_definitions() {
    let (world, mut context) = fixture();
    context.work_definitions.insert(
        WorkUnitId(11),
        WorkDefinition {
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(11),
        },
    );
    let key = EconomicEventKey::External(EconomicTransactionId(7));
    context
        .economy
        .failed_events
        .insert(key, EconomicFailureCode::UnknownAccount);
    context
        .economy
        .work_income
        .insert(WorkUnitId(11), Money(75));
    context.economy.wage_revisions.insert(
        WorkUnitId(11),
        vec![WageRevision {
            revision: 1,
            effective_tick: Tick(0),
            amount: Money(90),
        }],
    );
    let payload = snapshot(&world, &context, None, None);

    let restored = restore(decode(&encode(payload.clone()).unwrap()).unwrap()).unwrap();
    assert_eq!(restored.context.economy, context.economy);

    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let materialized =
        materialize_compacted(&decode_compacted(&encode_compacted(&compacted).unwrap()).unwrap())
            .unwrap();
    assert_eq!(materialized.context.economy, context.economy);
}

#[test]
fn restore_rejects_duplicate_persisted_wage_effective_ticks() {
    let (world, mut context) = fixture();
    context.work_definitions.insert(
        WorkUnitId(11),
        WorkDefinition {
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(11),
        },
    );
    context.economy.wage_revisions.insert(
        WorkUnitId(11),
        vec![
            WageRevision {
                revision: 1,
                effective_tick: Tick(0),
                amount: Money(50),
            },
            WageRevision {
                revision: 2,
                effective_tick: Tick(0),
                amount: Money(75),
            },
        ],
    );
    let payload = snapshot(&world, &context, None, None);

    assert!(encode(payload).is_err());
}
