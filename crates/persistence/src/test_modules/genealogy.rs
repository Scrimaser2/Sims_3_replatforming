use super::*;
use replatform_simulation::{
    register_birth, register_birth_with_parents, retire_sim, DeathCause, LifecycleState, SimId,
    SimulationTrace,
};

#[test]
fn genealogy_save_and_compaction_roundtrip_preserves_archived_parent_and_size_evidence() {
    let (mut world, mut context) = fixture();
    world.sims.clear();
    register_birth(
        &mut world,
        &mut context,
        replatform_simulation::Sim {
            id: SimId(1),
            household: replatform_simulation::HouseholdId(1),
            hunger: Motive::default(),
            social_need: Motive::default(),
            actions: VecDeque::new(),
            next_action_id: 1,
        },
        Tick(0),
    )
    .unwrap();
    let mut child = world.sims[0].clone();
    child.id = SimId(2);
    register_birth_with_parents(&mut world, &mut context, child, Tick(0), &[SimId(1)]).unwrap();
    retire_sim(
        &mut world,
        &mut context,
        SimId(1),
        DeathCause::Scenario,
        Tick(0),
        &mut SimulationTrace::default(),
    )
    .unwrap();

    let payload = snapshot(&world, &context, None, None);
    let restored = restore(decode(&encode(payload.clone()).unwrap()).unwrap()).unwrap();
    assert_eq!(restored.context.genealogy, context.genealogy);
    let genealogy_bytes = serde_json::to_vec(&restored.context.genealogy)
        .unwrap()
        .len();
    assert!(genealogy_bytes > 0);
    let mut transient_variant = restored.context.snapshot();
    transient_variant.activities.insert(
        SimId(2),
        ActivityState {
            level: ActivityLevel::Active,
            next_due_tick: Some(Tick(1)),
        },
    );
    transient_variant
        .due_activities
        .insert(Tick(1), std::collections::BTreeSet::from([SimId(2)]));
    assert_eq!(
        serde_json::to_vec(&transient_variant.genealogy)
            .unwrap()
            .len(),
        genealogy_bytes
    );

    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let materialized = materialize_compacted(&compacted).unwrap();
    assert_eq!(materialized.context.genealogy, context.genealogy);
    assert!(!materialized.world.sims.iter().any(|sim| sim.id == SimId(1)));
}

#[test]
fn legacy_payload_without_genealogy_uses_empty_state() {
    let (world, context) = fixture();
    let payload = snapshot(&world, &context, None, None);
    let mut legacy = serde_json::to_value(payload).unwrap();
    legacy["context"]
        .as_object_mut()
        .unwrap()
        .remove("genealogy");
    let decoded: SavePayload = serde_json::from_value(legacy).unwrap();
    assert_eq!(
        decoded.context.genealogy,
        replatform_simulation::GenealogyState::default()
    );
    assert_eq!(decoded.context.lifecycle, LifecycleState::default());
}
