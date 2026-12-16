use replatform_app::{InteractionCoordinator, InteractionFailure, MAX_INTERACTION_ATTEMPTS};
use replatform_autonomy::SocialInteractionIntent;
use replatform_navigation::{find_route, ReservationTable, RouteRequest};
use replatform_simulation::{
    apply_social_interaction, demo_world, Action, ActionId, ActionKind, ActionQueue, GameTime,
    HouseholdId, LifeStage, Motive, ReplayExternalEvent, ReplayInteractionCleanup,
    ReplayInteractionOutcome, Sim, SimId, SimLifecycle, SimulationContext, SimulationPhase,
    SimulationSeed, SimulationTrace, SocialContext, SocialInteractionKind, Tick,
};
use replatform_world::{CellId, HouseLayout, LotId, Portal, PortalId};

fn fixture(with_route: bool) -> (replatform_simulation::WorldState, SimulationContext) {
    let mut world = demo_world();
    world.sims[0].social_need = Motive::new(0.2, 0.0, GameTime::new(Tick(0)));
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    world.sim_positions = [(SimId(1), CellId(1)), (SimId(2), CellId(2))]
        .into_iter()
        .collect();
    world.layout = HouseLayout {
        portals: with_route
            .then_some(Portal {
                id: PortalId(1),
                from: CellId(1),
                to: CellId(2),
                traversal_ticks: 1,
                open: true,
                bidirectional: true,
            })
            .into_iter()
            .collect(),
        ..HouseLayout::default()
    };
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.sim_lots.insert(SimId(1), LotId(1));
    context.sim_lots.insert(SimId(2), LotId(1));
    (world, context)
}

fn intent() -> SocialInteractionIntent {
    SocialInteractionIntent {
        actor: SimId(1),
        target: SimId(2),
        kind: SocialInteractionKind::Greet,
    }
}

fn reserve_target_path(
    world: &replatform_simulation::WorldState,
    reservations: &mut ReservationTable,
) {
    let request = RouteRequest {
        sim_id: SimId(2),
        origin: CellId(2),
        target: CellId(1),
        object_id: None,
        action_id: None,
        request_tick: Tick(0),
        request_sequence: 0,
    };
    let route = find_route(world, request).unwrap();
    reservations.try_reserve(request, &route, Tick(0)).unwrap();
}

#[test]
fn local_greet_executes_once_after_navigation_and_releases_claims() {
    let (mut world, mut context) = fixture(true);
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();

    coordinator
        .start(
            &mut world,
            &context,
            &mut reservations,
            &mut trace,
            intent(),
        )
        .unwrap();
    assert!(coordinator.is_active());
    assert!(coordinator
        .advance(&mut world, &mut context, &mut reservations, &mut trace)
        .unwrap()
        .is_some());

    assert!(!coordinator.is_active());
    assert!(reservations.reservations().is_empty());
    assert_eq!(world.sims[0].social_need.value, 1.0);
    assert!(context
        .relationships
        .values()
        .any(|relationship| relationship.interaction_count == 1));
    assert!(trace
        .events()
        .any(|event| event.name == "interaction_completed"));
}

#[test]
fn unreachable_target_has_bounded_retries_and_no_social_mutation() {
    let (mut world, context) = fixture(false);
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();

    for attempt in 1..=MAX_INTERACTION_ATTEMPTS {
        let result = coordinator.start(
            &mut world,
            &context,
            &mut reservations,
            &mut trace,
            intent(),
        );
        if attempt < MAX_INTERACTION_ATTEMPTS {
            assert_eq!(result, Err(InteractionFailure::NoRoute));
        } else {
            assert_eq!(result, Err(InteractionFailure::RepeatedFailureExhausted));
        }
        assert!(!coordinator.is_active());
        assert!(reservations.reservations().is_empty());
    }
    assert!(context.relationships.is_empty());
    assert_eq!(world.sims[0].social_need.value, 0.2);
}

#[test]
fn satisfied_social_need_is_rejected_before_claim_or_navigation() {
    let (mut world, context) = fixture(true);
    world.sims[0].social_need = Motive::default();
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();

    assert_eq!(
        coordinator.start(
            &mut world,
            &context,
            &mut reservations,
            &mut trace,
            intent(),
        ),
        Err(InteractionFailure::SocialNeedSatisfied)
    );
    assert!(!coordinator.is_active());
    assert!(reservations.reservations().is_empty());
}

#[test]
fn co_located_greet_completes_without_navigation() {
    let (mut world, mut context) = fixture(false);
    world.sim_positions.insert(SimId(2), CellId(1));
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();

    coordinator
        .start(
            &mut world,
            &context,
            &mut reservations,
            &mut trace,
            intent(),
        )
        .unwrap();
    let outcome = coordinator
        .advance(&mut world, &mut context, &mut reservations, &mut trace)
        .unwrap()
        .unwrap();

    assert_eq!(outcome.actor, SimId(1));
    assert_eq!(outcome.target, SimId(2));
    assert!(!coordinator.is_active());
    assert!(reservations.reservations().is_empty());
}

#[test]
fn removed_actor_is_reported_as_missing_actor_not_satisfied_need() {
    let (mut world, mut context) = fixture(true);
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();

    coordinator
        .start(
            &mut world,
            &context,
            &mut reservations,
            &mut trace,
            intent(),
        )
        .unwrap();
    world.sims.retain(|sim| sim.id != SimId(1));

    assert_eq!(
        coordinator.advance(&mut world, &mut context, &mut reservations, &mut trace),
        Err(InteractionFailure::MissingActor)
    );
    assert!(!coordinator.is_active());
    assert!(reservations.reservations().is_empty());
    assert!(context.relationships.is_empty());

    // Negative control: a present actor whose need becomes satisfied during
    // the approach is still classified as SocialNeedSatisfied.
    let (mut world, mut context) = fixture(true);
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();
    coordinator
        .start(
            &mut world,
            &context,
            &mut reservations,
            &mut trace,
            intent(),
        )
        .unwrap();
    world.sims[0].social_need = Motive::default();

    assert_eq!(
        coordinator.advance(&mut world, &mut context, &mut reservations, &mut trace),
        Err(InteractionFailure::SocialNeedSatisfied)
    );
    assert!(!coordinator.is_active());
}

#[test]
fn moved_target_aborts_and_releases_all_transient_state() {
    let (mut world, mut context) = fixture(true);
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();

    coordinator
        .start(
            &mut world,
            &context,
            &mut reservations,
            &mut trace,
            intent(),
        )
        .unwrap();
    world.sim_positions.insert(SimId(2), CellId(3));

    assert_eq!(
        coordinator.advance(&mut world, &mut context, &mut reservations, &mut trace),
        Err(InteractionFailure::ParticipantMoved)
    );
    assert!(!coordinator.is_active());
    assert!(reservations.reservations().is_empty());
    assert!(context.relationships.is_empty());
}

#[test]
fn interruption_aborts_and_releases_navigation_and_claims() {
    let (mut world, context) = fixture(true);
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();

    coordinator
        .start(
            &mut world,
            &context,
            &mut reservations,
            &mut trace,
            intent(),
        )
        .unwrap();

    assert_eq!(
        coordinator.interrupt(&mut world, Tick(1), &mut reservations, &mut trace),
        Some(InteractionFailure::Interrupted)
    );
    assert!(!coordinator.is_active());
    assert!(reservations.reservations().is_empty());
    assert!(!world.movements.contains_key(&SimId(1)));
    assert!(context.relationships.is_empty());
    let events = coordinator.drain_events();
    assert!(matches!(
        events.as_slice(),
        [
            ReplayExternalEvent::InteractionIntent { .. },
            ReplayExternalEvent::InteractionReservation { .. },
            ReplayExternalEvent::InteractionOutcome {
                outcome: ReplayInteractionOutcome::Interrupted,
                ..
            },
            ReplayExternalEvent::InteractionCleanup {
                reason: ReplayInteractionCleanup::Interrupted,
                ..
            }
        ]
    ));
}

#[test]
fn existing_target_reservation_is_rejected_before_pair_claim() {
    let (mut world, context) = fixture(true);
    let mut reservations = ReservationTable::default();
    reserve_target_path(&world, &mut reservations);
    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();

    assert_eq!(
        coordinator.start(
            &mut world,
            &context,
            &mut reservations,
            &mut trace,
            intent(),
        ),
        Err(InteractionFailure::ParticipantBusy)
    );
    assert!(!coordinator.is_active());
    assert!(reservations
        .reservations()
        .iter()
        .any(|reservation| reservation.sim_id == SimId(2)));
}

#[test]
fn lost_reservation_aborts_and_interrupts_stale_movement() {
    let (mut world, mut context) = fixture(true);
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();

    coordinator
        .start(
            &mut world,
            &context,
            &mut reservations,
            &mut trace,
            intent(),
        )
        .unwrap();
    reservations.release_sim(SimId(1));

    assert_eq!(
        coordinator.advance(&mut world, &mut context, &mut reservations, &mut trace),
        Err(InteractionFailure::LostReservation)
    );
    assert!(!coordinator.is_active());
    assert!(!world.movements.contains_key(&SimId(1)));
    assert!(reservations.reservations().is_empty());
}

#[test]
fn lifecycle_change_before_commit_aborts_without_social_mutation_and_records_cleanup() {
    let (mut world, mut context) = fixture(true);
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();

    coordinator
        .start(
            &mut world,
            &context,
            &mut reservations,
            &mut trace,
            intent(),
        )
        .unwrap();
    context.lifecycle.records.insert(
        SimId(2),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Newborn,
            death_tick: None,
            death_cause: None,
        },
    );
    world.time = GameTime::new(Tick(1));

    assert_eq!(
        coordinator.advance(&mut world, &mut context, &mut reservations, &mut trace),
        Err(InteractionFailure::NotLivePolicyEligible)
    );
    assert!(!coordinator.is_active());
    assert!(reservations.reservations().is_empty());
    assert!(world.movements.is_empty());
    assert!(context.relationships.is_empty());
    assert!(context.applied_interactions.is_empty());
    assert_eq!(context.snapshot().rng_draws, 0);
    let events = coordinator.drain_events();
    assert!(matches!(
        events.as_slice(),
        [
            ReplayExternalEvent::InteractionIntent { interaction_id: intent_id, .. },
            ReplayExternalEvent::InteractionReservation {
                interaction_id: reservation_id,
                ..
            },
            ReplayExternalEvent::InteractionOutcome {
                interaction_id: outcome_id,
                outcome: ReplayInteractionOutcome::Failed,
                ..
            },
            ReplayExternalEvent::InteractionCleanup {
                interaction_id: cleanup_id,
                reason: ReplayInteractionCleanup::Failed,
                ..
            }
        ] if intent_id == reservation_id
            && reservation_id == outcome_id
            && outcome_id == cleanup_id
    ));
}

#[test]
fn actor_action_added_during_approach_aborts_before_social_commit() {
    let (mut world, mut context) = fixture(true);
    world.layout.portals[0].traversal_ticks = 3;
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();

    coordinator
        .start(
            &mut world,
            &context,
            &mut reservations,
            &mut trace,
            intent(),
        )
        .unwrap();
    world.sims[0]
        .actions
        .push_back(Action::new(ActionId(1), ActionKind::Sleep, 2));
    world.time = GameTime::new(Tick(1));

    assert_eq!(
        coordinator.advance(&mut world, &mut context, &mut reservations, &mut trace),
        Err(InteractionFailure::ParticipantBusy)
    );
    assert!(!coordinator.is_active());
    assert!(reservations.reservations().is_empty());
    assert!(!world.movements.contains_key(&SimId(1)));
    assert!(context.relationships.is_empty());
    assert!(context.applied_interactions.is_empty());
    assert_eq!(context.snapshot().rng_draws, 0);
}

#[test]
fn completed_interaction_id_is_rejected_on_replay_without_second_effect() {
    let (mut world, mut context) = fixture(true);
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();

    coordinator
        .start(
            &mut world,
            &context,
            &mut reservations,
            &mut trace,
            intent(),
        )
        .unwrap();
    let outcome = coordinator
        .advance(&mut world, &mut context, &mut reservations, &mut trace)
        .unwrap()
        .unwrap();
    let relationship_before = context.relationships.clone();
    let social_before = world.sims[0].social_need;

    let replay = apply_social_interaction(
        &world,
        &mut context,
        &mut trace,
        replatform_simulation::SocialInteractionRequest {
            interaction_id: outcome.interaction_id,
            actor: SimId(1),
            target: SimId(2),
            kind: SocialInteractionKind::Greet,
            context: SocialContext {
                tick: world.time.tick,
                lot_id: Some(LotId(1)),
            },
        },
    );

    assert_eq!(
        replay,
        Err(replatform_simulation::SocialInteractionFailure::DuplicateInteraction)
    );
    assert_eq!(context.relationships, relationship_before);
    assert_eq!(world.sims[0].social_need, social_before);
}

#[test]
fn scheduler_movement_phase_drives_coordinator_to_completion() {
    let (mut world, mut context) = fixture(true);
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();
    coordinator
        .start(
            &mut world,
            &context,
            &mut reservations,
            &mut trace,
            intent(),
        )
        .unwrap();
    let scheduler = replatform_simulation::Scheduler::default();
    let mut completed = false;

    for _ in 0..4 {
        scheduler.step_with_external(
            &mut world,
            &mut context,
            &mut trace,
            &mut |phase, world, context, trace| {
                if phase == SimulationPhase::Movement {
                    completed |= coordinator
                        .advance(world, context, &mut reservations, trace)
                        .unwrap()
                        .is_some();
                }
            },
        );
        if !coordinator.is_active() {
            break;
        }
    }

    assert!(completed);
    assert!(!coordinator.is_active());
    assert!(world.movements.is_empty());
    assert!(reservations.reservations().is_empty());
    assert!(context
        .relationships
        .values()
        .any(|relationship| relationship.interaction_count == 1));
}

#[test]
fn fast_forward_cleanup_interrupts_active_coordinator() {
    let (mut world, mut context) = fixture(true);
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    let mut coordinator = InteractionCoordinator::new();
    coordinator
        .start(
            &mut world,
            &context,
            &mut reservations,
            &mut trace,
            intent(),
        )
        .unwrap();
    let scheduler = replatform_simulation::Scheduler::default();

    scheduler
        .advance_to_with_external(
            &mut world,
            &mut context,
            &mut trace,
            GameTime::new(Tick(10)),
            &mut |phase, world, _, trace| {
                if phase == SimulationPhase::FastForwardCleanup {
                    let _ = coordinator.interrupt(world, world.time.tick, &mut reservations, trace);
                }
            },
        )
        .unwrap();

    assert!(!coordinator.is_active());
    assert!(world.movements.is_empty());
    assert!(reservations.reservations().is_empty());
}
