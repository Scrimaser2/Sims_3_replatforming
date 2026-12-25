use crate::{
    session::{SessionPolicyConfig, SocietyPolicyPreset},
    society::{build_society_session, SocietySetup},
};
use replatform_simulation::{
    validate_economy_state, validate_genealogy_state, validate_households, validate_identity_state,
    validate_lifecycle_state, validate_population_with_known_lots, validate_work_state,
    ActivityLevel,
};

fn setup(background_households: u8) -> SocietySetup {
    SocietySetup {
        seed: 42,
        background_households,
        preset: SocietyPolicyPreset::M3,
        ..Default::default()
    }
}

#[test]
fn society_session_runs_background_social_work_and_policy() {
    let mut session = build_society_session(&setup(3)).expect("society session");
    {
        let state = session.state();
        assert_eq!(state.world.sims.len(), 7, "founder + 3 households x 2");
        assert_eq!(state.world.households.len(), 4);
        let background = state
            .world
            .sims
            .iter()
            .filter(|sim| {
                state
                    .context
                    .activities
                    .get(&sim.id)
                    .is_some_and(|activity| activity.level == ActivityLevel::Background)
            })
            .count();
        let near = state
            .world
            .sims
            .iter()
            .filter(|sim| {
                state
                    .context
                    .activities
                    .get(&sim.id)
                    .is_some_and(|activity| activity.level == ActivityLevel::NearBackground)
            })
            .count();
        assert!(
            background >= 2,
            "expected Background Sims, got {background}"
        );
        assert!(near >= 2, "expected NearBackground Sims, got {near}");
        // Policy preset is active and M3 stages are wired.
        assert!(session.transients().policy.enabled);
        assert!(session.transients().policy.relationship_enabled());
        assert!(session.transients().policy.household_enabled());
        assert!(state
            .context
            .autonomous_policy
            .enabled_stages
            .contains(&replatform_simulation::AutonomousPolicyStage::Household));
    }

    // 700k ticks: more than one 8-hour work block, multiple background
    // cadences and expenses, so background work settlement is observable.
    for _ in 0..700_000 {
        session.advance_ticks(1).expect("advance society tick");
    }

    let state = session.state();
    let known: std::collections::BTreeSet<replatform_world::LotId> =
        state.district.lots.keys().copied().collect();
    assert!(
        validate_households(&state.world, &state.context.household_homes, Some(&known)).is_ok()
    );
    assert!(
        validate_population_with_known_lots(&state.world, &state.context, Some(&known)).is_ok()
    );
    assert!(validate_work_state(&state.world, &state.context).is_ok());
    assert!(validate_economy_state(&state.world, &state.context).is_ok());
    assert!(validate_lifecycle_state(&state.world, &state.context).is_ok());
    assert!(validate_genealogy_state(&state.world, &state.context).is_ok());
    assert!(validate_identity_state(&state.world, &state.context).is_ok());

    let counters = session.transients().background_counters;
    assert!(
        counters.social_interactions > 0,
        "expected background social contacts, got {}",
        counters.social_interactions
    );
    assert!(
        counters.topology_transitions > 0,
        "expected topology-only background moves, got {}",
        counters.topology_transitions
    );

    // Background households must work and settle income through the owner.
    let work_completed = state
        .context
        .work_schedules
        .values()
        .filter(|schedule| schedule.status == replatform_simulation::WorkStatus::Completed)
        .count();
    assert!(
        work_completed > 0,
        "expected completed background work schedules"
    );
    let background_income = state
        .context
        .economy
        .transactions
        .values()
        .filter(|transaction| {
            transaction.direction == replatform_simulation::EconomicDirection::Income
                && matches!(
                    transaction.source,
                    replatform_simulation::EconomicSource::WorkCompletion { .. }
                )
        })
        .count();
    assert!(background_income > 0, "expected background work income");

    // No stale transients/orphans after the bounded run: an in-flight
    // coordinator is an E3 transient, but reservations/movements/group
    // sessions must stay consistent with the canonical world.
    let world = &state.world;
    assert!(
        session
            .transients()
            .reservations
            .reservations()
            .iter()
            .all(|reservation| {
                world.sims.iter().any(|sim| sim.id == reservation.sim_id)
                    && world.movements.contains_key(&reservation.sim_id)
            }),
        "reservation orphan"
    );
    assert!(
        world
            .movements
            .keys()
            .all(|sim_id| world.sims.iter().any(|sim| sim.id == *sim_id)),
        "movement orphan"
    );
    assert!(
        state.context.group_sessions.sessions.values().all(|group| {
            group.participants.iter().all(|sim_id| {
                world.sims.iter().any(|candidate| {
                    candidate.id == *sim_id
                        && candidate.actions.front().is_some_and(|action| {
                            action.status == replatform_simulation::ActionStatus::Running
                                && action.kind
                                    == replatform_simulation::ActionKind::Interact(group.affordance)
                                && action.target == Some(group.object)
                        })
                })
            })
        }),
        "group member orphan"
    );
}

#[test]
fn society_sessions_are_equal_seed_deterministic() {
    let run = |seed: u64| {
        let setup = SocietySetup {
            seed,
            background_households: 2,
            preset: SocietyPolicyPreset::M3,
            ..Default::default()
        };
        let mut session = build_society_session(&setup).expect("society session");
        for _ in 0..20_000 {
            session.advance_ticks(1).expect("advance");
        }
        session.state().context.snapshot()
    };
    assert_eq!(run(7), run(7));
}

#[test]
fn session_policy_presets_follow_the_milestone_matrix() {
    let m2 = SessionPolicyConfig::for_preset(SocietyPolicyPreset::M2);
    assert!(m2.career_enabled());
    assert!(!m2.relationship_enabled());
    assert!(!m2.household_enabled());
    assert!(m2.preset.policy_stages().is_empty());

    let m3 = SessionPolicyConfig::for_preset(SocietyPolicyPreset::M3);
    assert!(m3.career_enabled());
    assert!(m3.relationship_enabled());
    assert!(m3.household_enabled());
    assert!(m3
        .preset
        .policy_stages()
        .contains(&replatform_simulation::AutonomousPolicyStage::Household));
    assert!(!m3
        .preset
        .policy_stages()
        .contains(&replatform_simulation::AutonomousPolicyStage::Birth));

    let m1 = SessionPolicyConfig::for_preset(SocietyPolicyPreset::M1);
    assert!(!m1.career_enabled());
    assert!(!m1.relationship_enabled());
    assert!(!m1.household_enabled());
    assert!(m1.preset.policy_stages().is_empty());
}
