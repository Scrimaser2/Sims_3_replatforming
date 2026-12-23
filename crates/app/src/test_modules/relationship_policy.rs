use super::*;

fn fresh_dispatch_fixture(
    seed: u64,
) -> (
    replatform_simulation::WorldState,
    replatform_simulation::SimulationContext,
) {
    let (mut world, _, _) = run_autonomous_relationship_scenario(seed);
    for sim in &mut world.sims {
        sim.needs.social = replatform_simulation::Motive::new(0.2, 0.0, world.time);
    }
    let mut context =
        replatform_simulation::SimulationContext::new(replatform_simulation::SimulationSeed(seed));
    context.sim_lots.insert(
        replatform_simulation::SimId(1),
        replatform_simulation::LotId(1),
    );
    context.sim_lots.insert(
        replatform_simulation::SimId(2),
        replatform_simulation::LotId(1),
    );
    (world, context)
}

#[test]
fn enabled_relationship_fixture_is_deterministic_and_completes_local_greet() {
    let first = run_autonomous_relationship_scenario(42);
    let second = run_autonomous_relationship_scenario(42);

    assert_eq!(first.0, second.0);
    assert_eq!(first.1.snapshot(), second.1.snapshot());
    assert_eq!(first.2, second.2);
    assert_eq!(first.2.candidates_considered, 2);
    assert_eq!(first.2.pairs_considered, 1);
    assert_eq!(first.2.started, 1);
    assert_eq!(first.2.completed, 1);
    assert_eq!(first.2.failed, 0);
    assert_eq!(first.2.relationships, 1);
    assert!(!first.2.coordinator_active);
    assert_eq!(first.2.reservations, 0);
    assert_eq!(first.2.movements, 0);
    assert_eq!(first.1.relationships.len(), 1);
    assert!(matches!(
        first.2.event_provenance.as_slice(),
        [
            replatform_simulation::ReplayExternalEvent::InteractionIntent { .. },
            replatform_simulation::ReplayExternalEvent::InteractionReservation { .. },
            replatform_simulation::ReplayExternalEvent::InteractionOutcome {
                outcome: replatform_simulation::ReplayInteractionOutcome::Completed,
                ..
            },
            replatform_simulation::ReplayExternalEvent::InteractionCleanup {
                reason: replatform_simulation::ReplayInteractionCleanup::Completed,
                ..
            }
        ]
    ));
}

#[test]
fn dispatch_diagnostics_separate_completion_and_preserve_legacy_policy_result() {
    let (mut legacy_world, mut legacy_context) = fresh_dispatch_fixture(42);
    let (mut diagnostic_world, mut diagnostic_context) = fresh_dispatch_fixture(42);
    let mut legacy_coordinator = InteractionCoordinator::new();
    let mut diagnostic_coordinator = InteractionCoordinator::new();
    let mut legacy_reservations = replatform_navigation::ReservationTable::default();
    let mut diagnostic_reservations = replatform_navigation::ReservationTable::default();
    let mut legacy_trace = replatform_simulation::SimulationTrace::default();
    let mut diagnostic_trace = replatform_simulation::SimulationTrace::default();
    let config = AutonomousRelationshipConfig {
        enabled: true,
        ..AutonomousRelationshipConfig::default()
    };

    let legacy = advance_autonomous_relationship_policy_with_diagnostics(
        &mut legacy_world,
        &mut legacy_context,
        &mut legacy_coordinator,
        &mut legacy_reservations,
        &mut legacy_trace,
        &config,
    );
    let (report, _, dispatch) = advance_autonomous_relationship_policy_with_dispatch_diagnostics(
        &mut diagnostic_world,
        &mut diagnostic_context,
        &mut diagnostic_coordinator,
        &mut diagnostic_reservations,
        &mut diagnostic_trace,
        &config,
    );

    assert_eq!(report, legacy.0);
    assert_eq!(diagnostic_world, legacy_world);
    assert_eq!(diagnostic_context.snapshot(), legacy_context.snapshot());
    assert_eq!(dispatch.attempted, 1);
    assert_eq!(dispatch.started, 1);
    assert_eq!(dispatch.completed, 1);
    assert_eq!(dispatch.pending, 0);
    assert_eq!(dispatch.terminal_failed, 0);
    assert!(dispatch.start_failures.is_empty());
    assert!(dispatch.advance_failures.is_empty());
}

#[test]
fn dispatch_diagnostics_keep_pending_separate_from_legacy_failed_counter() {
    let (mut world, mut context) = fresh_dispatch_fixture(42);
    world.sim_positions.insert(
        replatform_simulation::SimId(2),
        replatform_simulation::CellId(2),
    );
    world.layout = replatform_world::HouseLayout {
        portals: vec![replatform_world::Portal {
            id: replatform_world::PortalId(1),
            from: replatform_simulation::CellId(1),
            to: replatform_simulation::CellId(2),
            traversal_ticks: 5,
            open: true,
            bidirectional: true,
        }],
        ..replatform_world::HouseLayout::default()
    };
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = replatform_navigation::ReservationTable::default();
    let mut trace = replatform_simulation::SimulationTrace::default();

    let (report, _, dispatch) = advance_autonomous_relationship_policy_with_dispatch_diagnostics(
        &mut world,
        &mut context,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRelationshipConfig {
            enabled: true,
            ..AutonomousRelationshipConfig::default()
        },
    );

    assert_eq!(report.started, 1);
    assert_eq!(report.completed, 0);
    assert_eq!(report.failed, 1);
    assert_eq!(dispatch.attempted, 1);
    assert_eq!(dispatch.started, 1);
    assert_eq!(dispatch.pending, 1);
    assert_eq!(dispatch.advance_failed, 0);
    assert_eq!(dispatch.terminal_failed, 0);
    assert!(coordinator.is_active());
    assert_eq!(report.reservations, reservations.reservations().len());
    assert!(!reservations.reservations().is_empty());
    assert!(world
        .movements
        .contains_key(&replatform_simulation::SimId(1)));
    assert!(context.relationships.is_empty());
}

fn pending_dispatch_fixture(
    traversal_ticks: u32,
) -> (
    replatform_simulation::WorldState,
    replatform_simulation::SimulationContext,
) {
    let (mut world, mut context) = fresh_dispatch_fixture(42);
    let template = world.sims[0].clone();
    for id in [3, 4] {
        world.sims.push(replatform_simulation::Sim {
            id: replatform_simulation::SimId(id),
            ..template.clone()
        });
        world.sim_positions.insert(
            replatform_simulation::SimId(id),
            replatform_simulation::CellId(2),
        );
        context.sim_lots.insert(
            replatform_simulation::SimId(id),
            replatform_simulation::LotId(1),
        );
    }
    for sim in &mut world.sims {
        sim.needs.social = replatform_simulation::Motive::new(0.2, 0.0, world.time);
    }
    world.sim_positions.insert(
        replatform_simulation::SimId(1),
        replatform_simulation::CellId(1),
    );
    world.sim_positions.insert(
        replatform_simulation::SimId(2),
        replatform_simulation::CellId(2),
    );
    world.layout = replatform_world::HouseLayout {
        portals: vec![replatform_world::Portal {
            id: replatform_world::PortalId(1),
            from: replatform_simulation::CellId(1),
            to: replatform_simulation::CellId(2),
            traversal_ticks,
            open: true,
            bidirectional: true,
        }],
        ..replatform_world::HouseLayout::default()
    };
    (world, context)
}

#[test]
fn pending_interaction_stops_the_pass_without_inflating_failed_count() {
    // M-APP-04: with a slow first approach the interaction stays pending;
    // the policy must stop instead of counting a busy refusal per later pair.
    let (mut world, mut context) = pending_dispatch_fixture(5);
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = replatform_navigation::ReservationTable::default();
    let mut trace = replatform_simulation::SimulationTrace::default();

    let (report, _, dispatch) = advance_autonomous_relationship_policy_with_dispatch_diagnostics(
        &mut world,
        &mut context,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRelationshipConfig {
            enabled: true,
            ..AutonomousRelationshipConfig::default()
        },
    );

    assert_eq!(report.started, 1);
    assert_eq!(report.completed, 0);
    assert_eq!(report.failed, 1, "only the single pending pair counts once");
    assert_eq!(report.pairs_considered, 1);
    assert_eq!(dispatch.attempted, 1);
    assert_eq!(dispatch.pending, 1);
    assert_eq!(dispatch.start_rejected, 0);
    assert_eq!(dispatch.terminal_failed, 0);
    assert!(dispatch.start_failures.is_empty());
    assert!(coordinator.is_active());

    // Negative control: with a one-tick approach the first interaction
    // completes immediately and the pass proceeds to further pairs.
    let (mut world, mut context) = pending_dispatch_fixture(1);
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = replatform_navigation::ReservationTable::default();
    let mut trace = replatform_simulation::SimulationTrace::default();
    let (report, _, dispatch) = advance_autonomous_relationship_policy_with_dispatch_diagnostics(
        &mut world,
        &mut context,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRelationshipConfig {
            enabled: true,
            ..AutonomousRelationshipConfig::default()
        },
    );
    assert_eq!(dispatch.pending, 0);
    assert_eq!(report.failed, 0);
    assert!(report.completed >= 1);
    assert!(
        dispatch.attempted > 1,
        "completed pass must reach later pairs"
    );
}

#[test]
fn relationship_policy_resumes_pending_greet_and_receives_dyadic_insult_response() {
    let (mut world, mut context) = fresh_dispatch_fixture(42);
    world.sim_positions.insert(
        replatform_simulation::SimId(1),
        replatform_simulation::CellId(1),
    );
    world.sim_positions.insert(
        replatform_simulation::SimId(2),
        replatform_simulation::CellId(2),
    );
    world.layout = replatform_world::HouseLayout {
        portals: vec![replatform_world::Portal {
            id: replatform_world::PortalId(1),
            from: replatform_simulation::CellId(1),
            to: replatform_simulation::CellId(2),
            traversal_ticks: 3,
            open: true,
            bidirectional: true,
        }],
        ..replatform_world::HouseLayout::default()
    };
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = replatform_navigation::ReservationTable::default();
    let mut trace = replatform_simulation::SimulationTrace::default();
    let config = AutonomousRelationshipConfig {
        enabled: true,
        cooldown_ticks: 1,
        ..AutonomousRelationshipConfig::default()
    };

    let (started, _, dispatch) = advance_autonomous_relationship_policy_with_dispatch_diagnostics(
        &mut world,
        &mut context,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &config,
    );
    assert_eq!(started.started, 1);
    assert_eq!(dispatch.pending, 1);
    assert!(coordinator.is_active());
    assert!(matches!(
        started.event_provenance.as_slice(),
        [
            replatform_simulation::ReplayExternalEvent::InteractionIntent { .. },
            replatform_simulation::ReplayExternalEvent::InteractionReservation { .. }
        ]
    ));

    let mut completed = None;
    for tick in 1..=4 {
        world.time = replatform_simulation::GameTime::new(replatform_simulation::Tick(tick));
        let (report, _, dispatch) =
            advance_autonomous_relationship_policy_with_dispatch_diagnostics(
                &mut world,
                &mut context,
                &mut coordinator,
                &mut reservations,
                &mut trace,
                &config,
            );
        if report.completed == 1 {
            assert_eq!(dispatch.completed, 1);
            completed = Some(report);
            break;
        }
    }
    let completed = completed.expect("resumed interaction should reach owner-applied outcome");
    assert_eq!(
        completed.last_completed_kind,
        Some(replatform_simulation::SocialInteractionKind::Greet)
    );
    assert!(context
        .emotions
        .get(&replatform_simulation::SimId(1))
        .is_some_and(|emotions| emotions
            .iter()
            .any(|emotion| { emotion.kind == replatform_simulation::EmotionKind::Joy })));
    assert!(matches!(
        completed.event_provenance.as_slice(),
        [
            replatform_simulation::ReplayExternalEvent::InteractionOutcome {
                outcome: replatform_simulation::ReplayInteractionOutcome::Completed,
                ..
            },
            replatform_simulation::ReplayExternalEvent::InteractionCleanup {
                reason: replatform_simulation::ReplayInteractionCleanup::Completed,
                ..
            }
        ]
    ));
    assert_eq!(
        context
            .relationships
            .values()
            .next()
            .map(|state| state.interaction_count),
        Some(1)
    );

    world.time.tick.0 = world.time.tick.0.saturating_add(config.cooldown_ticks);
    for sim in &mut world.sims {
        sim.needs.social = replatform_simulation::Motive::new(0.2, 0.0, world.time);
    }
    let (response, _, response_dispatch) =
        advance_autonomous_relationship_policy_with_dispatch_diagnostics(
            &mut world,
            &mut context,
            &mut coordinator,
            &mut reservations,
            &mut trace,
            &config,
        );
    assert_eq!(response_dispatch.completed, 1);
    assert_eq!(response.negative_completed, 1);
    assert_eq!(
        response.last_completed_kind,
        Some(replatform_simulation::SocialInteractionKind::Insult)
    );
    assert_eq!(
        response.last_completed_pair,
        Some((
            replatform_simulation::SimId(2),
            replatform_simulation::SimId(1)
        ))
    );
    assert!(response.event_provenance.iter().any(|event| matches!(
        event,
        replatform_simulation::ReplayExternalEvent::InteractionOutcome {
            outcome: replatform_simulation::ReplayInteractionOutcome::Completed,
            ..
        }
    )));
    let relationship = context.relationships.values().next().unwrap();
    assert!(relationship.trust < 0);
    assert!(relationship.respect < 0);
    assert!(relationship.tension > 0);
    assert!(context
        .emotions
        .get(&replatform_simulation::SimId(2))
        .is_some_and(|emotions| emotions
            .iter()
            .any(|emotion| { emotion.kind == replatform_simulation::EmotionKind::Anger })));
    assert!(context
        .emotions
        .get(&replatform_simulation::SimId(1))
        .is_some_and(|emotions| emotions
            .iter()
            .any(|emotion| { emotion.kind == replatform_simulation::EmotionKind::Sadness })));
    assert!(!coordinator.is_active());
    assert!(reservations.reservations().is_empty());
}

#[test]
fn dispatch_diagnostics_attribute_no_route_to_coordinator_start_without_mutation() {
    let (mut world, mut context) = fresh_dispatch_fixture(42);
    world.sim_positions.insert(
        replatform_simulation::SimId(2),
        replatform_simulation::CellId(2),
    );
    world.layout = replatform_world::HouseLayout::default();
    let relationship_before = context.relationships.clone();
    let applied_before = context.applied_interactions.clone();
    let social_need_before = world.sims[0].needs.social;
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = replatform_navigation::ReservationTable::default();
    let mut trace = replatform_simulation::SimulationTrace::default();

    let (report, _, dispatch) = advance_autonomous_relationship_policy_with_dispatch_diagnostics(
        &mut world,
        &mut context,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRelationshipConfig {
            enabled: true,
            ..AutonomousRelationshipConfig::default()
        },
    );

    assert_eq!(report.started, 0);
    assert_eq!(report.failed, 1);
    assert_eq!(dispatch.attempted, 1);
    assert_eq!(dispatch.start_rejected, 1);
    assert_eq!(dispatch.terminal_failed, 1);
    assert_eq!(
        dispatch.start_failures.get(&InteractionFailure::NoRoute),
        Some(&1)
    );
    assert!(dispatch.advance_failures.is_empty());
    assert!(!coordinator.is_active());
    assert!(reservations.reservations().is_empty());
    assert!(world.movements.is_empty());
    assert_eq!(context.relationships, relationship_before);
    assert_eq!(context.applied_interactions, applied_before);
    assert_eq!(world.sims[0].needs.social, social_need_before);
}

#[test]
fn relationship_selection_diagnostics_count_local_pair_and_budget_visits() {
    let (mut world, mut context, _) = run_autonomous_relationship_scenario(42);
    for sim in &mut world.sims {
        sim.needs.social = replatform_simulation::Motive::new(0.2, 0.0, world.time);
    }
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = replatform_navigation::ReservationTable::default();
    let mut trace = replatform_simulation::SimulationTrace::default();

    let (report, selection) = advance_autonomous_relationship_policy_with_diagnostics(
        &mut world,
        &mut context,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRelationshipConfig {
            enabled: true,
            max_candidates: 1,
            max_pairs_per_step: 1,
            ..AutonomousRelationshipConfig::default()
        },
    );

    assert_eq!(report.candidates_considered, 1);
    assert_eq!(report.pairs_considered, 0);
    assert_eq!(selection.status, RelationshipSelectionStatus::Evaluated);
    assert_eq!(selection.world_population_size, 2);
    assert_eq!(selection.prefix_sim_visits, 1);
    assert_eq!(selection.outside_prefix_population, 1);
    assert_eq!(selection.actor_candidates, 1);
    assert_eq!(selection.excluded_live_policy, 0);
    assert_eq!(selection.excluded_inactive, 0);
    assert_eq!(selection.excluded_social_need_satisfied, 0);
    assert_eq!(selection.excluded_busy, 0);
    assert_eq!(selection.actors_without_local_target, 1);
    assert_eq!(selection.actor_candidates_unvisited_by_pair_budget, 0);
}

#[test]
fn relationship_selection_diagnostics_count_candidates_left_after_pair_budget() {
    let (mut world, mut context, _) = run_autonomous_relationship_scenario(42);
    for sim in &mut world.sims {
        sim.needs.social = replatform_simulation::Motive::new(0.2, 0.0, world.time);
    }
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = replatform_navigation::ReservationTable::default();
    let mut trace = replatform_simulation::SimulationTrace::default();

    let (report, selection) = advance_autonomous_relationship_policy_with_diagnostics(
        &mut world,
        &mut context,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRelationshipConfig {
            enabled: true,
            max_candidates: 2,
            max_pairs_per_step: 1,
            ..AutonomousRelationshipConfig::default()
        },
    );

    assert_eq!(report.pairs_considered, 1);
    assert_eq!(selection.actor_candidates, 2);
    assert_eq!(selection.actor_candidates_unvisited_by_pair_budget, 1);
}

#[test]
fn relationship_selection_diagnostics_count_inactive_exclusion() {
    let (mut world, mut context, _) = run_autonomous_relationship_scenario(42);
    for sim in &mut world.sims {
        sim.needs.social = replatform_simulation::Motive::new(0.2, 0.0, world.time);
    }
    context.activities.insert(
        replatform_simulation::SimId(1),
        replatform_simulation::ActivityState {
            level: replatform_simulation::ActivityLevel::Background,
            next_due_tick: None,
        },
    );
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = replatform_navigation::ReservationTable::default();
    let mut trace = replatform_simulation::SimulationTrace::default();

    let (report, selection) = advance_autonomous_relationship_policy_with_diagnostics(
        &mut world,
        &mut context,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRelationshipConfig {
            enabled: true,
            ..AutonomousRelationshipConfig::default()
        },
    );

    assert_eq!(selection.excluded_inactive, 1);
    assert_eq!(selection.excluded_busy, 0);
    assert_eq!(selection.actor_candidates, 1);
    assert_eq!(report.candidates_considered, 1);
}

#[test]
fn relationship_selection_diagnostics_count_queued_and_running_busy_exclusions() {
    for status in [
        replatform_simulation::ActionStatus::Queued,
        replatform_simulation::ActionStatus::Running,
    ] {
        let (mut world, mut context, _) = run_autonomous_relationship_scenario(42);
        for sim in &mut world.sims {
            sim.needs.social = replatform_simulation::Motive::new(0.2, 0.0, world.time);
        }
        let mut action = replatform_simulation::Action::new(
            replatform_simulation::ActionId(1),
            replatform_simulation::ActionKind::Sleep,
            1,
        );
        action.status = status;
        world.sims[0].actions.push_back(action);
        let mut coordinator = InteractionCoordinator::new();
        let mut reservations = replatform_navigation::ReservationTable::default();
        let mut trace = replatform_simulation::SimulationTrace::default();

        let (report, selection) = advance_autonomous_relationship_policy_with_diagnostics(
            &mut world,
            &mut context,
            &mut coordinator,
            &mut reservations,
            &mut trace,
            &AutonomousRelationshipConfig {
                enabled: true,
                ..AutonomousRelationshipConfig::default()
            },
        );

        assert_eq!(selection.excluded_inactive, 0, "status: {status:?}");
        assert_eq!(selection.excluded_busy, 1, "status: {status:?}");
        assert_eq!(selection.actor_candidates, 1, "status: {status:?}");
        assert_eq!(report.candidates_considered, 1, "status: {status:?}");
    }
}

#[test]
fn relationship_selection_diagnostics_apply_inactive_filter_before_busy_filter() {
    let (mut world, mut context, _) = run_autonomous_relationship_scenario(42);
    for sim in &mut world.sims {
        sim.needs.social = replatform_simulation::Motive::new(0.2, 0.0, world.time);
    }
    context.activities.insert(
        replatform_simulation::SimId(1),
        replatform_simulation::ActivityState {
            level: replatform_simulation::ActivityLevel::Historical,
            next_due_tick: None,
        },
    );
    for sim_id in [
        replatform_simulation::SimId(1),
        replatform_simulation::SimId(2),
    ] {
        world
            .sims
            .iter_mut()
            .find(|sim| sim.id == sim_id)
            .unwrap()
            .actions
            .push_back(replatform_simulation::Action::new(
                replatform_simulation::ActionId(sim_id.0),
                replatform_simulation::ActionKind::Sleep,
                1,
            ));
    }
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = replatform_navigation::ReservationTable::default();
    let mut trace = replatform_simulation::SimulationTrace::default();

    let (report, selection) = advance_autonomous_relationship_policy_with_diagnostics(
        &mut world,
        &mut context,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRelationshipConfig {
            enabled: true,
            ..AutonomousRelationshipConfig::default()
        },
    );

    assert_eq!(selection.excluded_inactive, 1);
    assert_eq!(selection.excluded_busy, 1);
    assert_eq!(selection.actor_candidates, 0);
    assert_eq!(report.candidates_considered, 0);
}

#[test]
fn relationship_policy_selects_insult_after_first_interaction_and_reports_causality() {
    let (mut world, mut context, _) = run_autonomous_relationship_scenario(42);
    world.time = replatform_simulation::GameTime::new(replatform_simulation::Tick(3));
    for sim in &mut world.sims {
        sim.needs.social = replatform_simulation::Motive::new(0.2, 0.0, world.time);
    }
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = replatform_navigation::ReservationTable::default();
    let mut trace = replatform_simulation::SimulationTrace::default();

    let report = advance_autonomous_relationship_policy(
        &mut world,
        &mut context,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRelationshipConfig {
            enabled: true,
            ..AutonomousRelationshipConfig::default()
        },
    );

    assert_eq!(report.negative_started, 1);
    assert_eq!(report.negative_completed, 1);
    assert_eq!(
        report.last_completed_kind,
        Some(replatform_simulation::SocialInteractionKind::Insult)
    );
    assert_eq!(
        report.last_completed_pair,
        Some((
            replatform_simulation::SimId(2),
            replatform_simulation::SimId(1)
        ))
    );
    assert!(report.last_completed_before.is_some());
    assert!(report.last_completed_after.is_some());
}

#[test]
fn relationship_policy_does_not_report_negative_start_when_coordinator_is_busy() {
    let (mut world, mut context, _) = run_autonomous_relationship_scenario(42);
    world.time = replatform_simulation::GameTime::new(replatform_simulation::Tick(3));
    for sim in &mut world.sims {
        sim.needs.social = replatform_simulation::Motive::new(0.2, 0.0, world.time);
    }
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = replatform_navigation::ReservationTable::default();
    let mut trace = replatform_simulation::SimulationTrace::default();
    coordinator
        .start(
            &mut world,
            &context,
            &mut reservations,
            &mut trace,
            replatform_autonomy::SocialInteractionIntent {
                actor: replatform_simulation::SimId(1),
                target: replatform_simulation::SimId(2),
                kind: replatform_simulation::SocialInteractionKind::Greet,
            },
        )
        .unwrap();

    let report = advance_autonomous_relationship_policy(
        &mut world,
        &mut context,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRelationshipConfig {
            enabled: true,
            ..AutonomousRelationshipConfig::default()
        },
    );

    assert_eq!(report.negative_started, 0);
    assert_eq!(report.negative_completed, 0);
    assert_eq!(report.started, 0);
}

#[test]
fn relationship_policy_rejects_unsorted_world_without_mutation() {
    let (mut world, mut context, _) = run_autonomous_relationship_scenario(42);
    world.sims.swap(0, 1);
    let before = context.snapshot();
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = replatform_navigation::ReservationTable::default();
    let mut trace = replatform_simulation::SimulationTrace::default();

    let report = advance_autonomous_relationship_policy(
        &mut world,
        &mut context,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRelationshipConfig {
            enabled: true,
            ..AutonomousRelationshipConfig::default()
        },
    );

    assert!(!report.canonical_order);
    assert_eq!(report.candidates_considered, 0);
    assert_eq!(report.started, 0);
    assert_eq!(context.snapshot(), before);
}

#[test]
fn relationship_policy_is_disabled_by_default() {
    let (mut world, mut context, initial_report) = run_autonomous_relationship_scenario(42);
    let before = context.snapshot();
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = replatform_navigation::ReservationTable::default();
    let mut trace = replatform_simulation::SimulationTrace::default();
    let report = advance_autonomous_relationship_policy(
        &mut world,
        &mut context,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRelationshipConfig::default(),
    );

    assert_eq!(report, AutonomousRelationshipReport::default());
    assert_eq!(context.snapshot().relationships, before.relationships);
    assert_eq!(initial_report.relationships, 1);

    let (mut diagnostic_world, mut diagnostic_context) = fresh_dispatch_fixture(42);
    let mut diagnostic_coordinator = InteractionCoordinator::new();
    let mut diagnostic_reservations = replatform_navigation::ReservationTable::default();
    let mut diagnostic_trace = replatform_simulation::SimulationTrace::default();
    let (diagnostic_report, selection, dispatch) =
        advance_autonomous_relationship_policy_with_dispatch_diagnostics(
            &mut diagnostic_world,
            &mut diagnostic_context,
            &mut diagnostic_coordinator,
            &mut diagnostic_reservations,
            &mut diagnostic_trace,
            &AutonomousRelationshipConfig::default(),
        );

    assert_eq!(diagnostic_report, AutonomousRelationshipReport::default());
    assert_eq!(selection, RelationshipSelectionDiagnostics::default());
    assert_eq!(dispatch, RelationshipDispatchDiagnostics::default());
}

#[test]
fn relationship_policy_rejects_explicit_newborns_without_mutation() {
    let (mut world, mut context, _) = run_autonomous_relationship_scenario(42);
    for sim_id in [
        replatform_simulation::SimId(1),
        replatform_simulation::SimId(2),
    ] {
        context.lifecycle.records.insert(
            sim_id,
            replatform_simulation::SimLifecycle {
                birth_tick: replatform_simulation::Tick(0),
                stage: replatform_simulation::LifeStage::Newborn,
                death_tick: None,
                death_cause: None,
            },
        );
    }
    let before = context.snapshot();
    let relationships_before = before.relationships.clone();
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = replatform_navigation::ReservationTable::default();
    let mut trace = replatform_simulation::SimulationTrace::default();

    let (report, selection) = advance_autonomous_relationship_policy_with_diagnostics(
        &mut world,
        &mut context,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRelationshipConfig {
            enabled: true,
            ..AutonomousRelationshipConfig::default()
        },
    );

    assert_eq!(report.candidates_considered, 0);
    assert_eq!(selection.excluded_live_policy, 2);
    assert_eq!(selection.actor_candidates, 0);
    assert_eq!(report.started, 0);
    assert_eq!(report.completed, 0);
    assert_eq!(context.snapshot().relationships, relationships_before);
    assert_eq!(
        context.snapshot().applied_interactions,
        before.applied_interactions
    );
}

#[test]
fn relationship_policy_cooldown_skips_existing_pair_without_mutation() {
    let (mut world, mut context, _) = run_autonomous_relationship_scenario(42);
    for sim in &mut world.sims {
        sim.needs.social = replatform_simulation::Motive::new(0.2, 0.0, world.time);
    }
    let before = context.snapshot();
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = replatform_navigation::ReservationTable::default();
    let mut trace = replatform_simulation::SimulationTrace::default();
    let (report, selection) = advance_autonomous_relationship_policy_with_diagnostics(
        &mut world,
        &mut context,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRelationshipConfig {
            enabled: true,
            ..AutonomousRelationshipConfig::default()
        },
    );

    assert_eq!(report.started, 0);
    assert_eq!(report.completed, 0);
    assert_eq!(report.failed, 0);
    assert_eq!(report.cooldown_skipped, 1);
    assert_eq!(selection.actor_candidates, 2);
    assert_eq!(selection.actors_with_local_target, 2);
    assert_eq!(selection.actor_candidates_with_duplicate_pair, 1);
    assert_eq!(report.pairs_considered, 1);
    assert_eq!(context.relationships.len(), 1);
    assert_eq!(context.snapshot().relationships, before.relationships);
}

#[test]
fn satisfied_social_need_does_not_consume_relationship_pair_budget() {
    let (mut world, mut context, _) = run_autonomous_relationship_scenario(42);
    context.relationships.clear();
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = replatform_navigation::ReservationTable::default();
    let mut trace = replatform_simulation::SimulationTrace::default();
    let (report, selection) = advance_autonomous_relationship_policy_with_diagnostics(
        &mut world,
        &mut context,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRelationshipConfig {
            enabled: true,
            ..AutonomousRelationshipConfig::default()
        },
    );

    assert_eq!(report.candidates_considered, 0);
    assert_eq!(selection.excluded_social_need_satisfied, 2);
    assert_eq!(report.pairs_considered, 0);
    assert_eq!(report.started, 0);
    assert_eq!(report.failed, 0);
}
