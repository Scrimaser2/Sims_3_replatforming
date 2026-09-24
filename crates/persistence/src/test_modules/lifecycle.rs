use super::*;
use replatform_simulation::{register_birth, LifecycleState, SimId};

#[test]
fn lifecycle_state_roundtrips_and_legacy_payload_defaults() {
    let (mut world, mut context) = fixture();
    let mut newborn = world.sims[0].clone();
    newborn.id = SimId(2);
    register_birth(&mut world, &mut context, newborn, Tick(0)).unwrap();
    let payload = snapshot(&world, &context, None, None);
    let restored = restore(decode(&encode(payload.clone()).unwrap()).unwrap()).unwrap();
    assert_eq!(restored.context.lifecycle, context.lifecycle);

    let mut legacy = serde_json::to_value(payload).unwrap();
    legacy["context"]
        .as_object_mut()
        .unwrap()
        .remove("lifecycle");
    let decoded: SavePayload = serde_json::from_value(legacy).unwrap();
    assert_eq!(decoded.context.lifecycle, LifecycleState::default());
}
