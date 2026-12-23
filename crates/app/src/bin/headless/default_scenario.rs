//! Default deterministic headless scenario (extracted from the binary
//! root; behavior-preserving, REPO-05 step 2). The replay hash/digest of
//! this scenario is a golden contract verified by the binary tests.

use replatform_app::{
    advance_daily_step_with_scheduler_and_runtime, DailyRuntime, InteractionCoordinator,
};
use replatform_autonomy::Planner;
use replatform_navigation::{
    advance_reserved_movement, find_macro_route, find_route, start_macro_movement,
    start_reserved_movement, MacroRouteRequest, ReservationTable, RouteRequest,
};
use replatform_persistence::{
    decode_replay_fixture, encode_replay_fixture, ReplayFixture, CURRENT_REPLAY_FIXTURE_VERSION,
};
use replatform_simulation::WorldState;
use replatform_simulation::{
    advance_action_queues, demo_world, set_sim_position, trace_tick, HouseholdId, ReplayDigest,
    ReplayExternalEvent, ReplayInteractionCleanup, ReplayInteractionOutcome,
    ReplayNavigationOutcome, ReplayRecord, ReplayStreamingTransition, ReplayTerminalOutcome, SimId,
    SimulationContextSnapshot, SimulationPhase, SimulationSeed, SimulationTrace, Tick,
    SIMULATION_VERSION, TICKS_PER_DAY,
};
use replatform_world::{
    Building, BuildingId, CellId, DistrictLayout, HouseLayout, Lot, MacroLink, MacroLinkId,
    ObjectId, Portal, PortalId, PublicPlaceId, RegionId, RegionSnapshot, StreamingState,
    WorldObject, WorldObjectKind, Zone, ZoneId, ZoneKind,
};

pub(crate) struct HeadlessRun {
    pub(crate) world: WorldState,
    pub(crate) context: SimulationContextSnapshot,
    pub(crate) district: DistrictLayout,
    pub(crate) streaming: StreamingState,
    pub(crate) fixture: ReplayFixture,
    pub(crate) digest: u64,
    pub(crate) trace_hash: u64,
}

pub(crate) fn digest_fixture(fixture: &ReplayFixture) -> u64 {
    let mut digest = ReplayDigest::new();
    digest
        .record(&ReplayRecord::InitialState {
            schema_version: fixture.schema_version,
            simulation_version: fixture.simulation_version.clone(),
            world: fixture.world.clone(),
            context: fixture.context.clone(),
            district: fixture.district.clone(),
            streaming: fixture.streaming.clone(),
        })
        .expect("validated fixture initial state should be digestible");
    for event in &fixture.events {
        digest
            .record(&ReplayRecord::External(event.clone()))
            .expect("validated fixture event should be digestible");
    }
    digest
        .value()
        .expect("fixture digest should be initialized by its initial state")
}

pub(crate) fn run_headless_scenario() -> HeadlessRun {
    let mut world = demo_world();
    let mut context = replatform_simulation::SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();
    world.sims[0].needs.hunger.value = 0.2;
    let district = DistrictLayout {
        regions: [
            (
                RegionId(1),
                RegionSnapshot {
                    id: RegionId(1),
                    lot_ids: vec![replatform_world::LotId(1)],
                    macro_link_ids: vec![MacroLinkId(1)],
                },
            ),
            (
                RegionId(2),
                RegionSnapshot {
                    id: RegionId(2),
                    lot_ids: vec![replatform_world::LotId(2)],
                    macro_link_ids: vec![MacroLinkId(1)],
                },
            ),
        ]
        .into_iter()
        .collect(),
        lots: [
            (
                replatform_world::LotId(1),
                Lot {
                    id: replatform_world::LotId(1),
                    region_id: RegionId(1),
                    building_id: Some(BuildingId(1)),
                    public_place_id: None,
                    zone_id: ZoneId(1),
                },
            ),
            (
                replatform_world::LotId(2),
                Lot {
                    id: replatform_world::LotId(2),
                    region_id: RegionId(2),
                    building_id: None,
                    public_place_id: Some(PublicPlaceId(1)),
                    zone_id: ZoneId(2),
                },
            ),
        ]
        .into_iter()
        .collect(),
        zones: [
            (
                ZoneId(1),
                Zone {
                    id: ZoneId(1),
                    kind: ZoneKind::Residential,
                },
            ),
            (
                ZoneId(2),
                Zone {
                    id: ZoneId(2),
                    kind: ZoneKind::Public,
                },
            ),
        ]
        .into_iter()
        .collect(),
        macro_links: vec![MacroLink {
            id: MacroLinkId(1),
            from_lot: replatform_world::LotId(1),
            to_lot: replatform_world::LotId(2),
            traversal_ticks: 4,
            open: true,
            bidirectional: true,
            region_id: RegionId(1),
        }],
        // Canonical cell per lot: macro movement keeps `sim_positions` and
        // `sim_lots` consistent, so every routed lot needs a cell (I-19).
        lot_cells: [
            (
                replatform_world::LotId(1),
                vec![replatform_world::CellId(1)],
            ),
            (
                replatform_world::LotId(2),
                vec![replatform_world::CellId(2)],
            ),
        ]
        .into_iter()
        .collect(),
        buildings: [(
            BuildingId(1),
            Building {
                id: BuildingId(1),
                lot_id: replatform_world::LotId(1),
                layout: HouseLayout::default(),
            },
        )]
        .into_iter()
        .collect(),
        ..DistrictLayout::default()
    };
    let mut streaming = StreamingState {
        budget: 2,
        ..StreamingState::default()
    };
    let mut replay_events = Vec::new();
    streaming
        .acquire_interest(&district, RegionId(1), 0)
        .expect("origin region should load");
    replay_events.push(ReplayExternalEvent::StreamingTransition {
        tick: Tick(0),
        region_id: RegionId(1),
        transition: ReplayStreamingTransition::Loaded,
    });
    streaming
        .acquire_interest(&district, RegionId(2), 0)
        .expect("public-place region should load");
    replay_events.push(ReplayExternalEvent::StreamingTransition {
        tick: Tick(0),
        region_id: RegionId(2),
        transition: ReplayStreamingTransition::Loaded,
    });
    let initial_world = world.clone();
    let initial_context = context.snapshot();
    let initial_district = district.clone();
    let initial_streaming = streaming.clone();
    let macro_route = find_macro_route(
        &district,
        &streaming,
        MacroRouteRequest {
            origin: replatform_world::LotId(1),
            target: replatform_world::LotId(2),
            request_tick: Tick(0),
        },
    )
    .expect("headless macro route should reach public place");
    let macro_route_lots = macro_route.lots.len();
    let macro_route_cost = macro_route.total_cost;
    let mut macro_movement = start_macro_movement(
        &district,
        &mut streaming,
        macro_route.clone(),
        SimId(1),
        0,
        &mut context,
    )
    .expect("macro route should be a valid movement plan");
    let mut macro_lot = macro_movement.current_lot();
    while let Some(next_lot) = macro_movement.advance(&mut world, &mut context, 1) {
        macro_lot = next_lot;
    }
    drop(macro_movement);
    // The second Sim must exist before its macro movement starts, otherwise
    // `advance` silently no-ops (independent review finding). It is created
    // here instead of later so the demo actually exercises a second traveler.
    let mut second_sim = world.sims[0].clone();
    second_sim.id = SimId(2);
    world.sims.push(second_sim);
    let mut second_macro_movement = start_macro_movement(
        &district,
        &mut streaming,
        macro_route,
        SimId(2),
        2,
        &mut context,
    )
    .expect("second Sim macro route should be valid");
    while second_macro_movement
        .advance(&mut world, &mut context, 3)
        .is_some()
    {}
    let second_macro_lot = second_macro_movement.current_lot();
    drop(second_macro_movement);
    context
        .sim_lots
        .insert(SimId(1), replatform_world::LotId(2));
    context
        .sim_lots
        .insert(SimId(2), replatform_world::LotId(2));
    tracing::info!(
        macro_route_cost,
        macro_route_lots,
        first_macro_lot = macro_lot.0,
        second_macro_lot = second_macro_lot.0,
        "headless district route completed"
    );
    world.objects.push(WorldObject {
        id: ObjectId(1),
        kind: WorldObjectKind::Fridge,
    });
    world.objects.push(WorldObject {
        id: ObjectId(2),
        kind: WorldObjectKind::Bed,
    });
    world.layout = HouseLayout {
        portals: vec![
            Portal {
                id: PortalId(1),
                from: CellId(1),
                to: CellId(2),
                traversal_ticks: 1,
                open: true,
                bidirectional: true,
            },
            Portal {
                id: PortalId(2),
                from: CellId(2),
                to: CellId(3),
                traversal_ticks: 1,
                open: true,
                bidirectional: true,
            },
        ],
        object_cells: [(ObjectId(1), CellId(1)), (ObjectId(2), CellId(3))]
            .into_iter()
            .collect(),
    };
    context.traits.insert(
        SimId(1),
        replatform_simulation::Traits::new(70, 20, 60, 50, 10),
    );
    context.traits.insert(
        SimId(2),
        replatform_simulation::Traits::new(20, 70, 30, 40, 80),
    );
    for request in [
        replatform_simulation::SocialInteractionRequest {
            interaction_id: replatform_simulation::InteractionId(2),
            actor: SimId(1),
            target: SimId(2),
            kind: replatform_simulation::SocialInteractionKind::Help,
            context: replatform_simulation::SocialContext {
                tick: Tick(0),
                lot_id: Some(replatform_world::LotId(2)),
            },
        },
        replatform_simulation::SocialInteractionRequest {
            interaction_id: replatform_simulation::InteractionId(3),
            actor: SimId(2),
            target: SimId(1),
            kind: replatform_simulation::SocialInteractionKind::Insult,
            context: replatform_simulation::SocialContext {
                tick: Tick(0),
                lot_id: Some(replatform_world::LotId(2)),
            },
        },
    ] {
        let outcome = replatform_simulation::apply_social_interaction(
            &world,
            &mut context,
            &mut trace,
            request,
        )
        .expect("headless social interaction should be valid");
        tracing::info!(
            conflict = outcome.conflict,
            affinity = outcome.relationship.affinity,
            tension = outcome.relationship.tension,
            "headless social interaction completed"
        );
    }
    set_sim_position(&mut world, SimId(1), CellId(1));
    set_sim_position(&mut world, SimId(2), CellId(3));
    world.sims[0].needs.social.value = 0.2;
    let planner = Planner;
    let interaction_intent = planner
        .choose_social_intent(&world, &context, SimId(1))
        .expect("headless social intent should be selected");
    let interaction_id = replatform_simulation::InteractionId(1);
    replay_events.push(ReplayExternalEvent::InteractionIntent {
        tick: world.time.tick,
        interaction_id,
        actor: interaction_intent.actor,
        target: interaction_intent.target,
        kind: interaction_intent.kind,
    });
    let mut interaction_coordinator = InteractionCoordinator::new();
    let mut interaction_reservations = ReservationTable::default();
    interaction_coordinator
        .start(
            &mut world,
            &context,
            &mut interaction_reservations,
            &mut trace,
            interaction_intent,
        )
        .expect("headless coordinator should start local greet");
    replay_events.push(ReplayExternalEvent::InteractionReservation {
        tick: world.time.tick,
        interaction_id,
        actor: interaction_intent.actor,
        target: interaction_intent.target,
    });
    let interaction_scheduler = replatform_simulation::Scheduler::default()
        .with_phase_system(SimulationPhase::Time, trace_tick);
    let mut interaction_completed = false;
    for _ in 0..4 {
        interaction_scheduler.step_with_external(
            &mut world,
            &mut context,
            &mut trace,
            &mut |phase, world, context, trace| {
                if phase == SimulationPhase::Movement {
                    interaction_completed |= interaction_coordinator
                        .advance(world, context, &mut interaction_reservations, trace)
                        .expect("headless coordinator movement should be valid")
                        .is_some();
                }
            },
        );
        if !interaction_coordinator.is_active() {
            break;
        }
    }
    assert!(interaction_completed);
    assert!(!interaction_coordinator.is_active());
    assert!(interaction_reservations.reservations().is_empty());
    replay_events.push(ReplayExternalEvent::InteractionOutcome {
        tick: world.time.tick,
        interaction_id,
        actor: interaction_intent.actor,
        target: interaction_intent.target,
        outcome: ReplayInteractionOutcome::Completed,
    });
    replay_events.push(ReplayExternalEvent::InteractionCleanup {
        tick: world.time.tick,
        interaction_id,
        actor: interaction_intent.actor,
        target: interaction_intent.target,
        reason: ReplayInteractionCleanup::Completed,
    });

    world.sims[0].needs.social.value = 0.2;
    let cleanup_intent = planner
        .choose_social_intent(&world, &context, SimId(1))
        .expect("headless cleanup intent should be selected");
    interaction_coordinator
        .start(
            &mut world,
            &context,
            &mut interaction_reservations,
            &mut trace,
            cleanup_intent,
        )
        .expect("headless cleanup interaction should start");
    let cleanup_interaction_id = replatform_simulation::InteractionId(2);
    replay_events.push(ReplayExternalEvent::InteractionIntent {
        tick: world.time.tick,
        interaction_id: cleanup_interaction_id,
        actor: cleanup_intent.actor,
        target: cleanup_intent.target,
        kind: cleanup_intent.kind,
    });
    replay_events.push(ReplayExternalEvent::InteractionReservation {
        tick: world.time.tick,
        interaction_id: cleanup_interaction_id,
        actor: cleanup_intent.actor,
        target: cleanup_intent.target,
    });
    let cleanup_scheduler = replatform_simulation::Scheduler::default();
    let cleanup_target =
        replatform_simulation::GameTime::new(Tick(world.time.tick.0.saturating_add(10)));
    cleanup_scheduler
        .advance_to_with_external(
            &mut world,
            &mut context,
            &mut trace,
            cleanup_target,
            &mut |phase, world, _, trace| {
                if phase == SimulationPhase::FastForwardCleanup {
                    let _ = interaction_coordinator.interrupt(
                        world,
                        world.time.tick,
                        &mut interaction_reservations,
                        trace,
                    );
                }
            },
        )
        .expect("headless fast-forward cleanup should complete");
    assert!(!interaction_coordinator.is_active());
    assert!(interaction_reservations.reservations().is_empty());
    replay_events.push(ReplayExternalEvent::InteractionOutcome {
        tick: world.time.tick,
        interaction_id: cleanup_interaction_id,
        actor: cleanup_intent.actor,
        target: cleanup_intent.target,
        outcome: ReplayInteractionOutcome::Interrupted,
    });
    replay_events.push(ReplayExternalEvent::InteractionCleanup {
        tick: world.time.tick,
        interaction_id: cleanup_interaction_id,
        actor: cleanup_intent.actor,
        target: cleanup_intent.target,
        reason: ReplayInteractionCleanup::FastForward,
    });
    set_sim_position(&mut world, SimId(1), CellId(1));
    set_sim_position(&mut world, SimId(2), CellId(3));
    let route_request = RouteRequest {
        sim_id: SimId(1),
        origin: CellId(1),
        target: CellId(3),
        object_id: Some(ObjectId(2)),
        action_id: None,
        request_tick: world.time.tick,
        request_sequence: 0,
    };
    let route = find_route(&world, route_request).expect("headless route should exist");
    let mut reservations = ReservationTable::default();
    replay_events.push(ReplayExternalEvent::NavigationRequest {
        tick: world.time.tick,
        sim_id: route_request.sim_id,
        origin: route_request.origin,
        target: route_request.target,
        request_tick: route_request.request_tick,
        request_sequence: route_request.request_sequence,
        action_id: route_request.action_id,
    });
    let grant = start_reserved_movement(
        &mut world,
        &mut reservations,
        route_request,
        &route,
        &mut trace,
    )
    .expect("headless route should reserve");
    replay_events.push(ReplayExternalEvent::ReservationDecision {
        tick: world.time.tick,
        winner: route_request.sim_id,
        preempted: grant.preempted,
    });
    let conflict_request = RouteRequest {
        sim_id: SimId(2),
        origin: CellId(3),
        target: CellId(1),
        object_id: Some(ObjectId(1)),
        action_id: None,
        request_tick: world.time.tick,
        request_sequence: 0,
    };
    let conflict_route = find_route(&world, conflict_request).expect("conflict route should exist");
    replay_events.push(ReplayExternalEvent::NavigationRequest {
        tick: world.time.tick,
        sim_id: conflict_request.sim_id,
        origin: conflict_request.origin,
        target: conflict_request.target,
        request_tick: conflict_request.request_tick,
        request_sequence: conflict_request.request_sequence,
        action_id: conflict_request.action_id,
    });
    let conflict = start_reserved_movement(
        &mut world,
        &mut reservations,
        conflict_request,
        &conflict_route,
        &mut trace,
    );
    if conflict.is_err() {
        replay_events.push(ReplayExternalEvent::NavigationOutcome {
            tick: world.time.tick,
            sim_id: conflict_request.sim_id,
            outcome: ReplayNavigationOutcome::Failed,
        });
    }
    let navigation_step_count = route.cells.len().saturating_sub(1);
    let mut navigation_steps = 0;
    let mut navigation_outcome = if navigation_step_count == 0 {
        ReplayNavigationOutcome::Completed
    } else {
        ReplayNavigationOutcome::Failed
    };
    let mut evicted = Vec::new();
    let navigation_scheduler = replatform_simulation::Scheduler::default()
        .with_phase_system(SimulationPhase::Time, trace_tick);
    for _ in 0..navigation_step_count {
        navigation_scheduler.step_with_external(
            &mut world,
            &mut context,
            &mut trace,
            &mut |phase, world, _, trace| {
                if phase == SimulationPhase::Movement {
                    if advance_reserved_movement(world, &mut reservations, SimId(1), trace)
                        == Some(true)
                    {
                        navigation_outcome = ReplayNavigationOutcome::Completed;
                    }
                    navigation_steps += 1;
                }
                if phase == SimulationPhase::FastForwardCleanup {
                    reservations.release_sim(SimId(1));
                    reservations.release_sim(SimId(2));
                }
                if phase == SimulationPhase::Streaming && navigation_steps == navigation_step_count
                {
                    let _ = streaming.release_interest(RegionId(1), world.time.tick.0);
                    let _ = streaming.release_interest(RegionId(2), world.time.tick.0);
                    streaming.budget = 1;
                    evicted = streaming.evict_unused(world.time.tick.0);
                    for region_id in &evicted {
                        replay_events.push(ReplayExternalEvent::StreamingTransition {
                            tick: world.time.tick,
                            region_id: *region_id,
                            transition: ReplayStreamingTransition::Evicted,
                        });
                    }
                }
            },
        );
    }
    replay_events.push(ReplayExternalEvent::NavigationOutcome {
        tick: world.time.tick,
        sim_id: SimId(1),
        outcome: navigation_outcome,
    });
    tracing::info!(
        route_cost = route.total_cost,
        reservation_count = reservations.reservations().len(),
        macro_destination_lot = macro_lot.0,
        conflict = ?conflict,
        "headless navigation completed"
    );

    replatform_simulation::set_activity_level(
        &world,
        &mut context,
        &mut trace,
        SimId(1),
        replatform_simulation::ActivityLevel::NearBackground,
        replatform_simulation::ActivityTransitionReason::Travel,
    );
    replatform_simulation::set_activity_level(
        &world,
        &mut context,
        &mut trace,
        SimId(2),
        replatform_simulation::ActivityLevel::Background,
        replatform_simulation::ActivityTransitionReason::Interest,
    );
    replatform_simulation::schedule_background_event(
        &world,
        &mut context,
        SimId(2),
        world.time.tick,
    );
    context.population.policy.known_lots = Some(district.lots.keys().copied().collect());
    let background_scheduler = replatform_simulation::Scheduler::default()
        .with_phase_system(
            SimulationPhase::Background,
            replatform_simulation::advance_activity_system,
        )
        .with_phase_system(
            SimulationPhase::Background,
            replatform_simulation::advance_work_system,
        );
    let background_scheduler = background_scheduler.with_phase_system(
        SimulationPhase::Background,
        replatform_simulation::advance_population_system,
    );
    background_scheduler.step(&mut world, &mut context, &mut trace);
    tracing::info!(
        evicted_regions = evicted.len(),
        "headless streaming completed"
    );
    context
        .household_homes
        .insert(HouseholdId(1), replatform_world::LotId(1));
    streaming.budget = 2;
    streaming
        .acquire_interest(&district, RegionId(1), world.time.tick.0)
        .expect("daily home region should load");
    streaming
        .acquire_interest(&district, RegionId(2), world.time.tick.0)
        .expect("daily current region should load");
    set_sim_position(&mut world, SimId(2), CellId(1));
    replatform_simulation::set_activity_level(
        &world,
        &mut context,
        &mut trace,
        SimId(1),
        replatform_simulation::ActivityLevel::Active,
        replatform_simulation::ActivityTransitionReason::Scenario,
    );
    replatform_simulation::set_activity_level(
        &world,
        &mut context,
        &mut trace,
        SimId(2),
        replatform_simulation::ActivityLevel::Active,
        replatform_simulation::ActivityTransitionReason::Scenario,
    );
    let scheduler = replatform_simulation::Scheduler::default()
        .with_phase_system(SimulationPhase::Time, trace_tick)
        .with_phase_system(
            SimulationPhase::Autonomy,
            replatform_simulation::advance_autonomous_policy_system,
        )
        .with_phase_system(
            SimulationPhase::Autonomy,
            replatform_simulation::advance_autonomous_career_system,
        )
        .with_phase_system(
            SimulationPhase::Background,
            replatform_simulation::advance_activity_system,
        )
        .with_phase_system(
            SimulationPhase::Background,
            replatform_simulation::advance_work_system,
        )
        .with_phase_system(
            SimulationPhase::Background,
            replatform_simulation::advance_population_system,
        )
        .with_phase_system(SimulationPhase::Actions, advance_action_queues);
    let mut daily_decisions = 0_u32;
    let mut daily_actions = 0_u32;
    let mut daily_home_steps = 0_u32;
    let mut daily_social_started = 0_u32;
    let mut daily_failures = 0_u32;
    let mut daily_runtime = DailyRuntime::default();
    for _ in 0..TICKS_PER_DAY {
        let report = advance_daily_step_with_scheduler_and_runtime(
            &scheduler,
            &mut world,
            &mut context,
            Some(&district),
            Some(&mut streaming),
            &mut reservations,
            &mut interaction_coordinator,
            &mut trace,
            &mut daily_runtime,
        );
        daily_decisions = daily_decisions.saturating_add(report.decisions);
        daily_actions = daily_actions.saturating_add(report.actions_enqueued);
        daily_home_steps = daily_home_steps.saturating_add(report.home_steps);
        daily_social_started = daily_social_started.saturating_add(report.social_started);
        daily_failures = daily_failures.saturating_add(report.failures);
        assert!(world.sims.iter().all(|sim| sim.actions.len() <= 3));
    }
    assert!(
        !interaction_coordinator.is_active(),
        "daily interaction coordinator must be inactive after the bounded loop"
    );
    assert!(
        reservations.reservations().is_empty(),
        "daily reservations must be released after the bounded loop"
    );
    assert!(
        world.movements.is_empty(),
        "daily movement state must not remain stale after the bounded loop"
    );
    tracing::info!(
        daily_decisions,
        daily_actions,
        daily_home_steps,
        daily_social_started,
        daily_failures,
        "headless daily-life loop completed"
    );

    let final_tick = world.time.tick;
    replay_events.push(ReplayExternalEvent::TerminalOutcome {
        tick: final_tick,
        sim_id: SimId(1),
        outcome: ReplayTerminalOutcome::Success,
    });
    let fixture = ReplayFixture {
        schema_version: CURRENT_REPLAY_FIXTURE_VERSION,
        simulation_version: SIMULATION_VERSION.to_owned(),
        world: initial_world,
        context: initial_context,
        district: Some(initial_district),
        streaming: Some(initial_streaming),
        events: replay_events,
    };
    let encoded = encode_replay_fixture(&fixture).expect("headless fixture should encode");
    let fixture = decode_replay_fixture(&encoded).expect("headless fixture should decode");
    let digest = digest_fixture(&fixture);
    let trace_hash = trace.replay_hash();

    tracing::info!(
        tick = world.time.tick.0,
        replay_hash = trace_hash,
        replay_digest = digest,
        "headless simulation completed"
    );
    HeadlessRun {
        world,
        context: context.snapshot(),
        district,
        streaming,
        fixture,
        digest,
        trace_hash,
    }
}
