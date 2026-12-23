use super::*;

#[test]
fn display_name_validation_is_bounded_and_trimmed() {
    assert_eq!(validate_display_name("  Ada  "), Ok(()));
    assert_eq!(validate_display_name("   "), Err(DisplayNameError::Empty));
    assert_eq!(
        validate_display_name("bad\nname"),
        Err(DisplayNameError::ControlCharacter)
    );
    let exact = "x".repeat(MAX_DISPLAY_NAME_CHARS);
    assert_eq!(validate_display_name(&exact), Ok(()));
    let long = "x".repeat(MAX_DISPLAY_NAME_CHARS + 1);
    assert_eq!(
        validate_display_name(&long),
        Err(DisplayNameError::TooLong {
            max: MAX_DISPLAY_NAME_CHARS
        })
    );
}

#[test]
fn identity_state_rejects_unknown_or_malformed_entries() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(1));
    context.identities.insert(
        SimId(1),
        SimIdentity {
            display_name: "Ada".to_owned(),
        },
    );
    assert_eq!(validate_identity_state(&world, &context), Ok(()));

    context.identities.insert(
        SimId(99),
        SimIdentity {
            display_name: "Ghost".to_owned(),
        },
    );
    assert_eq!(
        validate_identity_state(&world, &context),
        Err("identity references an unknown Sim")
    );
    context.identities.remove(&SimId(99));

    context.identities.insert(
        SimId(1),
        SimIdentity {
            display_name: "bad\nname".to_owned(),
        },
    );
    assert!(validate_identity_state(&world, &context).is_err());

    // Legacy artifacts may carry an empty identity.
    context.identities.insert(SimId(1), SimIdentity::default());
    assert_eq!(validate_identity_state(&world, &context), Ok(()));
    world.sims.clear();
    assert!(validate_identity_state(&world, &context).is_err());
}

#[test]
fn empty_identity_map_keeps_legacy_canonical_encoding() {
    let context = SimulationContext::new(SimulationSeed(1));
    let encoded = serde_json::to_value(context.snapshot()).unwrap();
    assert!(encoded.get("identities").is_none());
}
