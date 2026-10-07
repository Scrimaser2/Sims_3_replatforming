use replatform_app::{
    advance_daily_step_with_scheduler, run_aging_story_household_continuation,
    run_autonomous_birth_risk_scenario, run_autonomous_career_risk_scenario,
    run_autonomous_century_scenario, run_autonomous_death_estate_scenario,
    run_autonomous_family_formation_scenario, run_autonomous_generational_scenario,
    run_autonomous_household_scenario, run_autonomous_joined_generational_scenario,
    run_autonomous_mortality_characterization, run_autonomous_relationship_scenario,
    run_autonomous_remote_social_scenario, run_autonomous_society_characterization,
    run_birth_residual_risk_scenario, run_career_economy_alpha_scenario,
    run_cross_lot_navigation_evidence, run_demographic_characterization_with_diagnostics,
    run_demographic_positive_cohort_fixture, run_gameplay_balance_characterization,
    run_generational_concurrency_evidence, run_generational_concurrency_worker,
    run_household_routine_alpha, run_integrated_alpha_day, run_needs_traits_emotions_alpha,
    run_playable_save_load_alpha, run_story_progression_characterization,
    story_progression_has_repeated_chain, AutonomousCenturyManifest,
    DemographicCharacterizationManifest, GameplayBalanceDisposition, GameplayBalanceManifest,
    GenerationalGuiBoundaryDisposition, IntegratedAlphaDayManifest, InteractionCoordinator,
    BIRTH_RISK_FIXTURE_SEED, CAREER_RISK_MAX_SIMS,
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

struct HeadlessRun {
    world: WorldState,
    context: SimulationContextSnapshot,
    district: DistrictLayout,
    streaming: StreamingState,
    fixture: ReplayFixture,
    digest: u64,
    trace_hash: u64,
}

fn digest_fixture(fixture: &ReplayFixture) -> u64 {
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

fn run_headless_scenario() -> HeadlessRun {
    let mut world = demo_world();
    let mut context = replatform_simulation::SimulationContext::new(SimulationSeed(42));
    let mut trace = SimulationTrace::default();
    world.sims[0].hunger.value = 0.2;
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
    while let Some(next_lot) = macro_movement.advance(&mut context, 1) {
        macro_lot = next_lot;
    }
    drop(macro_movement);
    let mut second_macro_movement = start_macro_movement(
        &district,
        &mut streaming,
        macro_route,
        SimId(2),
        2,
        &mut context,
    )
    .expect("second Sim macro route should be valid");
    while second_macro_movement.advance(&mut context, 3).is_some() {}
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
    let mut second_sim = world.sims[0].clone();
    second_sim.id = SimId(2);
    world.sims.push(second_sim);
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
    world.sims[0].social_need.value = 0.2;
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

    world.sims[0].social_need.value = 0.2;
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
                    advance_reserved_movement(world, &mut reservations, SimId(1), trace);
                    navigation_steps += 1;
                }
                if phase == SimulationPhase::FastForwardCleanup {
                    reservations.release_sim(SimId(1));
                    reservations.release_sim(SimId(2));
                }
                if phase == SimulationPhase::Streaming && navigation_steps == navigation_step_count
                {
                    streaming.release_interest(RegionId(1), world.time.tick.0);
                    streaming.release_interest(RegionId(2), world.time.tick.0);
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
        outcome: ReplayNavigationOutcome::Completed,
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
    for _ in 0..TICKS_PER_DAY {
        let report = advance_daily_step_with_scheduler(
            &scheduler,
            &mut world,
            &mut context,
            Some(&district),
            Some(&mut streaming),
            &mut reservations,
            &mut interaction_coordinator,
            &mut trace,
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

fn main() {
    tracing_subscriber::fmt::init();
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    if let Some(index) = arguments
        .iter()
        .position(|argument| argument == "--save-load-alpha")
    {
        let Some(root) = arguments.get(index + 1) else {
            eprintln!("usage: replatform-headless --save-load-alpha <save-root>");
            std::process::exit(2);
        };
        match run_playable_save_load_alpha(root, 42) {
            Ok(report) => {
                println!(
                    "Playable save/load alpha: seed={}, uninterrupted_equal={}, replay_equal={}, equal_seed_equal={}, recovered_from_previous={}, digest={}, transcript_events={}, transcript={:?}",
                    report.seed,
                    report.uninterrupted_equal,
                    report.replay_equal,
                    report.equal_seed_equal,
                    report.recovered_from_previous,
                    report.digest,
                    report.transcript_events,
                    report.transcript,
                );
                if !report.uninterrupted_equal || !report.replay_equal || !report.equal_seed_equal {
                    std::process::exit(1);
                }
            }
            Err(error) => {
                eprintln!("playable save/load alpha failed: {error:?}");
                std::process::exit(1);
            }
        }
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--autonomy-alpha")
    {
        let report =
            run_needs_traits_emotions_alpha(42).expect("autonomy alpha fixture should build");
        println!(
            "Autonomy alpha: sims={}, decisions={}, hunger={}, social={}, other={}, action_plans={}, completed_meals={}, social_interactions={}, interrupted_recovered={}, recovery_failures={}, stuck_sims={}, decision_digest={}, effect_digest={}, diagnostics={:?}",
            report.sims,
            report.decisions,
            report.hunger_decisions,
            report.social_decisions,
            report.other_decisions,
            report.actions_enqueued,
            report.completed_meals,
            report.social_interactions,
            report.interrupted_actions_recovered,
            report.action_recovery_failures,
            report.stuck_sims,
            report.decision_digest,
            report.effect_digest,
            report.diagnostics,
        );
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--autonomous-mortality")
    {
        let report = run_autonomous_mortality_characterization(&[42, 43, 44], 3)
            .expect("autonomous mortality characterization should complete");
        assert!(report.repeated_equal);
        assert!(report.checkpoint_continuation_equal);
        assert!(report.compact_continuation_equal);
        assert!(report.lifecycle_valid);
        assert!(report.estate_valid);
        assert!(report.population_valid);
        println!(
            "Autonomous mortality: schema={}, seeds={}, steps={}, candidates={}, requests={}, applied={}, failed={}, deferred={}, natural_deaths={}, retained_empty_households={}, repeated_equal={}, checkpoint_continuation_equal={}, compact_continuation_equal={}",
            report.schema_version,
            report.seeds,
            report.steps,
            report.candidates,
            report.requests,
            report.applied,
            report.failed,
            report.deferred,
            report.natural_deaths,
            report.retained_empty_households,
            report.repeated_equal,
            report.checkpoint_continuation_equal,
            report.compact_continuation_equal,
        );
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--joined-generational-risk")
    {
        let (_, _, report) = run_autonomous_joined_generational_scenario(42)
            .expect("joined generational-risk fixture should complete");
        assert!(report.join_applied);
        assert!(report.birth_applied);
        assert_eq!(report.birth_pair, Some((SimId(1), SimId(2))));
        assert_eq!(report.birth_household, Some(HouseholdId(1)));
        assert_eq!(report.child_id, Some(SimId(3)));
        assert_eq!(
            report.newborn_stage,
            Some(replatform_simulation::LifeStage::Newborn)
        );
        assert!(report.adult_transitioned);
        assert!(report.downstream_interaction.is_some());
        assert_eq!(report.genealogy_edges, 2);
        assert!(report.population_valid);
        assert!(report.save_load_continuation_equal);
        assert!(report.compact_continuation_equal);
        println!(
            "Joined generational risk completed: join={:?}, birth={:?}, household={:?}, child={:?}, newborn={:?}, adult_transitioned={}, downstream_interaction={:?}, save_load_equal={}, compact_equal={}, genealogy_edges={}",
            report.join_event,
            report.birth_event,
            report.birth_household,
            report.child_id,
            report.newborn_stage,
            report.adult_transitioned,
            report.downstream_interaction,
            report.save_load_continuation_equal,
            report.compact_continuation_equal,
            report.genealogy_edges,
        );
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--autonomous-society")
    {
        let report = run_autonomous_society_characterization(Default::default())
            .expect("autonomous society characterization should complete");
        println!(
            "Autonomous society: schema={}, fixture={}, seeds={}, steps={}, local_interactions={}, remote_attempts={}, remote_arrivals={}, relationships={}, households={}, births={}, next_generation={}, natural_deaths={}, estate_outcomes={}, applied={}, failed={}, pending={}, repeated_equal={}, checkpoint_continuation_equal={}, compact_continuation_equal={}, bottleneck={:?}, disposition={:?}",
            report.schema_version,
            report.fixture_id,
            report.seeds,
            report.steps,
            report.local_interactions,
            report.remote_attempts,
            report.remote_arrivals,
            report.relationship_transitions,
            report.household_transitions,
            report.births_applied,
            report.next_generation_participants,
            report.natural_deaths,
            report.estate_outcomes,
            report.applied_events,
            report.failed_events,
            report.pending_events,
            report.repeated_equal,
            report.checkpoint_continuation_equal,
            report.compact_continuation_equal,
            report.bottleneck,
            report.disposition,
        );
        assert!(report.setup_events_excluded);
        assert!(report.no_authored_future_events);
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--generational-gameplay-balance")
    {
        let report = run_gameplay_balance_characterization(GameplayBalanceManifest::default())
            .expect("gameplay balance characterization should complete");
        println!(
            "Gameplay balance: schema={}, source={}, fixture={}, disposition={:?}, seeds={}, horizons={}, observations={}, equal_seed_repeatable={}, checkpoint_continuation_equal={}, seed_sensitivity_observed={}, setup_events_excluded={}, starvation_metric={:?}, failure_cause_breakdown_available={}",
            report.schema_version,
            report.source_task,
            report.fixture_id,
            report.disposition,
            report.manifest.seeds.len(),
            report.manifest.horizons_years.len(),
            report.observations.len(),
            report.equal_seed_repeatable,
            report.checkpoint_continuation_equal,
            report.seed_sensitivity_observed,
            report.setup_events_excluded,
            report.starvation_metric,
            report.failure_cause_breakdown_available,
        );
        assert_eq!(report.disposition, GameplayBalanceDisposition::Verified);
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--cross-lot-navigation")
    {
        let report = run_cross_lot_navigation_evidence(42)
            .expect("cross-lot navigation evidence should complete");
        println!(
            "Cross-lot navigation: schema={}, source={}, fixture={}, disposition={:?}, child={:?}, genealogy_edges={}, route_found={}, route_lots={}, required_regions={}, actor_start={:?}, actor_arrival={:?}, target={:?}, interaction_completed={}, interaction_id={:?}, population_valid={}, leases_released={}, unloaded_region_rejected={}, closed_link_rejected={}, malformed_plan_rejected={}, interrupted_movement_released={}, cross_lot_social_rejected={}, cross_lot_social_no_mutation={}, local_arrival_failure_recovered={}, local_participant_moved_recovered={}, local_reservation_loss_recovered={}",
            report.schema_version,
            report.source_task,
            report.fixture_id,
            report.disposition,
            report.child_id,
            report.genealogy_edges,
            report.route_found,
            report.route_lots,
            report.required_regions,
            report.actor_started_lot,
            report.actor_arrived_lot,
            report.target_lot,
            report.interaction_completed,
            report.interaction_id,
            report.population_valid,
            report.leases_released,
            report.unloaded_region_rejected,
            report.closed_link_rejected,
            report.malformed_plan_rejected,
            report.interrupted_movement_released,
            report.cross_lot_social_rejected,
            report.cross_lot_social_no_mutation,
            report.local_arrival_failure_recovered,
            report.local_participant_moved_recovered,
            report.local_reservation_loss_recovered,
        );
        assert_eq!(
            report.disposition,
            replatform_app::CrossLotNavigationDisposition::Verified
        );
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--autonomous-remote-social")
    {
        let report = run_autonomous_remote_social_scenario(42)
            .expect("autonomous remote social scenario should complete");
        println!(
            "Autonomous remote social: schema={}, source={}, fixture={}, disposition={:?}, candidates={}, pairs={}, route_attempts={}, route_found={}, actor={:?}, target={:?}, route_lots={}, actor_start={:?}, actor_arrival={:?}, interaction_started={}, interaction_completed={}, interaction_id={:?}, failure={:?}, actor_restored_after_failure={}, transient_clean={}",
            report.schema_version,
            report.source_task,
            report.fixture_id,
            report.disposition,
            report.candidates_considered,
            report.remote_pairs_considered,
            report.route_attempts,
            report.route_found,
            report.selected_actor,
            report.selected_target,
            report.route_lots,
            report.actor_started_lot,
            report.actor_arrived_lot,
            report.interaction_started,
            report.interaction_completed,
            report.interaction_id,
            report.failure,
            report.actor_restored_after_failure,
            report.transient_clean,
        );
        assert_eq!(
            report.disposition,
            replatform_app::RemoteSocialDisposition::Verified
        );
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--generational-concurrency-worker")
    {
        let root = std::env::var("REPLATFORM_CONCURRENCY_ROOT")
            .expect("concurrency worker root should be provided");
        let seed = std::env::var("REPLATFORM_CONCURRENCY_SEED")
            .expect("concurrency worker seed should be provided")
            .parse()
            .expect("concurrency worker seed should parse");
        let tick = std::env::var("REPLATFORM_CONCURRENCY_TICK")
            .expect("concurrency worker tick should be provided")
            .parse()
            .expect("concurrency worker tick should parse");
        match run_generational_concurrency_worker(std::path::Path::new(&root), seed, tick) {
            Ok(()) => return,
            Err(replatform_persistence::StorageError::ConcurrentWriterUnsupported { .. }) => {
                std::process::exit(17)
            }
            Err(_) => std::process::exit(18),
        }
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--generational-concurrency")
    {
        let report = run_generational_concurrency_evidence(42)
            .expect("generational concurrency evidence should complete");
        println!(
            "Generational concurrency: schema={}, source={}, fixture={}, writer_policy={:?}, duplicate_commit={}, conflicting_commit={}, stale_temp_rejected={}, repair_succeeded={}, overlap={:?}, overlap_current_valid={}, overlap_previous_valid={}, overlap_temp_present={}, process={:?}, process_current_valid={}, process_previous_valid={}, process_temp_present={}, current_valid={}, previous_valid={}, temp_present={}, environment={}",
            report.schema_version,
            report.source_task,
            report.fixture_id,
            report.writer_policy.writer_coordination,
            report.sequential_duplicate_commits,
            report.sequential_conflicting_commit,
            report.stale_temp_rejected,
            report.explicit_repair_succeeded,
            report.overlap_outcome,
            report.overlap_current_generation_valid,
            report.overlap_previous_generation_valid,
            report.overlap_temp_present,
            report.process_outcome,
            report.process_current_generation_valid,
            report.process_previous_generation_valid,
            report.process_temp_present,
            report.current_generation_valid,
            report.previous_generation_valid,
            report.temp_present,
            report.environment,
        );
        assert!(report.stale_temp_rejected);
        assert!(report.explicit_repair_succeeded);
        assert!(report.current_generation_valid);
        assert!(report.previous_generation_valid);
        assert!(matches!(
            report.overlap_outcome,
            replatform_app::OverlapOutcome::TypedUnsupported
                | replatform_app::OverlapOutcome::BothCommitted
        ));
        assert!(report.overlap_current_generation_valid);
        assert!(!report.overlap_temp_present);
        assert!(matches!(
            report.process_outcome,
            replatform_app::ProcessOutcome::TypedUnsupported
                | replatform_app::ProcessOutcome::BothCommitted
        ));
        assert!(report.process_current_generation_valid);
        assert!(!report.process_temp_present);
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--generational-gui")
    {
        let report = replatform_app::generational_gui_boundary_report();
        println!(
            "Generational GUI boundary: schema={}, source={}, fixture={}, disposition={:?}, reason={}, missing_capabilities={:?}, fixed_tick_authority={}, renderer_authority={}",
            report.schema_version,
            report.source_task,
            report.fixture_id,
            report.disposition,
            report.reason,
            report.missing_capabilities,
            report.fixed_tick_authority,
            report.renderer_authority,
        );
        assert_eq!(
            report.disposition,
            GenerationalGuiBoundaryDisposition::Deferred
        );
        assert!(report.fixed_tick_authority);
        assert!(!report.renderer_authority);
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--demographic-positive-cohort")
    {
        let report = run_demographic_positive_cohort_fixture(42)
            .expect("positive demographic cohort fixture should complete");
        println!(
            "Demographic positive cohort fixture: evidence=bounded_fixture, fixture={}, seed={}, pair={:?}, interaction_id={:?}, interaction_tick={}, family_event_id={:?}, family_decision_tick={}, household_join_applied={}, birth_request_event_id={:?}, birth_tick={}, child_id={:?}, adult_transition_tick={}, downstream_interaction_id={:?}, downstream_interaction_tick={}, subsequent_birth_event_id={:?}, subsequent_birth_tick={}, subsequent_birth_child_id={:?}, subsequent_birth_participants={}, repeated_equal={}",
            report.fixture_id,
            report.seed,
            report.pair,
            report.interaction_id,
            report.interaction_tick.0,
            report.family_event_id,
            report.family_decision_tick.0,
            report.household_join_applied,
            report.birth_request_event_id,
            report.birth_tick.0,
            report.child_id,
            report.adult_transition_tick.0,
            report.downstream_interaction_id,
            report.downstream_interaction_tick.0,
            report.subsequent_birth_event_id,
            report.subsequent_birth_tick.0,
            report.subsequent_birth_child_id,
            report.subsequent_birth_participants,
            report.repeated_equal,
        );
        assert!(report.household_join_applied);
        assert!(report.subsequent_birth_participants > 0);
        assert!(report.repeated_equal);
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--demographic-characterization")
    {
        let diagnostics = run_demographic_characterization_with_diagnostics(
            DemographicCharacterizationManifest::default(),
        )
        .expect("demographic characterization should complete");
        let report = &diagnostics.characterization;
        let final_profile = report
            .profiles
            .last()
            .expect("demographic profile should exist");
        let final_selection = &diagnostics
            .selection_profiles
            .last()
            .expect("demographic selection profile should exist")
            .selection;
        let observed_shortfall = final_profile
            .bottleneck_candidates
            .first()
            .map(|candidate| candidate.stage)
            .unwrap_or("None");
        assert!(report.repeated_equal);
        assert!(report.continuation_equal);
        assert_eq!(report.invariant_violations, 0);
        for ((profile, selection_profile), reachability) in report
            .profiles
            .iter()
            .zip(&diagnostics.selection_profiles)
            .zip(&diagnostics.selection_reachability_profiles)
        {
            let selection = &selection_profile.selection;
            println!(
                "Demographic social selection: seed={}, years={}, steps={}, population_size_sum={}, prefix_visits={}, outside_prefix_population_sum={}, excluded_live_policy={}, excluded_inactive={}, excluded_need_satisfied={}, excluded_busy={}, candidate_visits={}, actors_with_target={}, actors_without_target={}, duplicate_pair_skips={}, unique_pairs={}, budget_unvisited={}, cooldown_skips={}, started={}, completed={}, failed={}, dispatch_attempted={}, dispatch_policy_revalidation_failed={}, start_rejected={}, pending={}, advance_failed={}, terminal_failed={}, start_failures={:?}, advance_failures={:?}",
                selection_profile.seed,
                selection_profile.years,
                selection.evaluated_policy_steps,
                selection.world_population_observation_total,
                selection.prefix_sim_visits,
                selection.outside_prefix_population_total,
                selection.excluded_live_policy_visits,
                selection.excluded_inactive_visits,
                selection.excluded_social_need_satisfied_visits,
                selection.excluded_busy_visits,
                selection.actor_candidate_visits,
                selection.actors_with_local_target,
                selection.actors_without_local_target,
                selection.actor_candidates_with_duplicate_pair,
                selection.unique_pairs_considered,
                selection.actor_candidates_unvisited_by_pair_budget,
                selection.cooldown_skips,
                selection.interactions_started,
                profile.relationship_interactions,
                selection.interactions_failed,
                selection.dispatch_attempted,
                selection.dispatch_policy_revalidation_failed,
                selection.dispatch_start_rejected,
                selection.dispatch_pending,
                selection.dispatch_advance_failed,
                selection.dispatch_terminal_failed,
                selection.dispatch_start_failures,
                selection.dispatch_advance_failures,
            );
            println!(
                "Demographic selection reachability: seed={}, years={}, evidence=read_only, ordinary_prefix={}, unique_eligible_actors_in_prefix={}, unique_actors_with_local_target_in_prefix={}, unique_eligible_targets_in_prefix={}, unique_selected_targets_in_prefix={}, unique_local_pairs_in_prefix={}, unique_eligible_actors_in_population={}, unique_eligible_actors_outside_prefix={}, unique_actors_with_local_target_outside_prefix={}, unique_actors_with_local_target_in_population={}, unique_eligible_targets_in_population={}, unique_eligible_targets_outside_prefix={}, unique_selected_targets_in_population={}, unique_selected_targets_outside_prefix={}, unique_local_pairs_in_population={}, unique_local_pairs_with_outside_prefix_endpoint={}, unique_population_sims_observed={}, unique_population_sims_with_lot_observed={}, unique_population_sims_with_position_observed={}, unique_population_sims_with_lot_without_position_observed={}, unique_position_ids_without_population_sim_observed={}, unique_actors_with_same_lot_target={}, unique_actors_with_positioned_target={}, unique_actors_with_stationary_target={}, unique_actors_with_live_policy_target={}, unique_actors_with_socially_active_target={}, unique_actors_with_unbusy_target={}, unique_eligible_local_edges={}, unique_eligible_local_pairs={}",
                reachability.seed,
                reachability.years,
                reachability.ordinary_prefix_limit,
                reachability.unique_eligible_actors_in_prefix,
                reachability.unique_actors_with_local_target_in_prefix,
                reachability.unique_eligible_targets_in_prefix,
                reachability.unique_selected_targets_in_prefix,
                reachability.unique_local_pairs_in_prefix,
                reachability.unique_eligible_actors_in_population,
                reachability.unique_eligible_actors_outside_prefix,
                reachability.unique_actors_with_local_target_outside_prefix,
                reachability.unique_actors_with_local_target_in_population,
                reachability.unique_eligible_targets_in_population,
                reachability.unique_eligible_targets_outside_prefix,
                reachability.unique_selected_targets_in_population,
                reachability.unique_selected_targets_outside_prefix,
                reachability.unique_local_pairs_in_population,
                reachability.unique_local_pairs_with_outside_prefix_endpoint,
                reachability.unique_population_sims_observed,
                reachability.unique_population_sims_with_lot_observed,
                reachability.unique_population_sims_with_position_observed,
                reachability.unique_population_sims_with_lot_without_position_observed,
                reachability.unique_position_ids_without_population_sim_observed,
                reachability.unique_actors_with_same_lot_target,
                reachability.unique_actors_with_positioned_target,
                reachability.unique_actors_with_stationary_target,
                reachability.unique_actors_with_live_policy_target,
                reachability.unique_actors_with_socially_active_target,
                reachability.unique_actors_with_unbusy_target,
                reachability.unique_eligible_local_edges,
                reachability.unique_eligible_local_pairs,
            );
            println!(
                "Demographic linked funnel: seed={}, years={}, first_missing_causal_stage={}, positive_interactions={}, positive_interactions_with_family_decision={}, positive_interactions_with_queued_household_join={}, positive_interactions_with_applied_household_join={}, positive_interactions_with_failed_household_join={}, positive_interactions_with_already_present_family_policy={}, positive_interactions_with_rejected_family_policy={}, family_policy_requests={}, family_policy_queued={}, family_policy_already_present={}, family_policy_rejected={}, family_policy_outcomes={:?}, runtime_born_policy_participants={}, participants_with_subsequent_birth={}, subsequent_births_from_participants={}, participants_with_subsequent_g2_birth={}, subsequent_g2_births_from_participants={}",
                profile.seed,
                profile.years,
                profile.first_missing_causal_stage,
                profile.funnel.positive_interaction_ids,
                profile.funnel.positive_interactions_with_family_decision,
                profile
                    .funnel
                    .positive_interactions_with_queued_household_join,
                profile
                    .funnel
                    .positive_interactions_with_applied_household_join,
                profile
                    .funnel
                    .positive_interactions_with_failed_household_join,
                profile
                    .funnel
                    .positive_interactions_with_already_present_family_policy,
                profile
                    .funnel
                    .positive_interactions_with_rejected_family_policy,
                profile.family_policy_requests,
                profile.family_policy_queued,
                profile.family_policy_already_present,
                profile.family_policy_rejected,
                profile.family_policy_outcomes,
                profile.funnel.runtime_born_policy_participant_ids,
                profile
                    .funnel
                    .runtime_born_participants_with_subsequent_birth,
                profile
                    .funnel
                    .subsequent_births_from_runtime_born_participants,
                profile
                    .funnel
                    .runtime_born_participants_with_subsequent_g2_birth,
                profile
                    .funnel
                    .subsequent_g2_births_from_runtime_born_participants,
            );
        }
        for expanded in &diagnostics.expanded_prefix_profiles {
            println!(
                "Demographic expanded-prefix execution: seed={}, years={}, candidate_scope={}, repeated_equal={}, continuation_equal={}, invariants={}, policy_steps={}, population_observations={}, candidate_visits={}, actors_with_target={}, unique_pairs_considered={}, started={}, completed={}, failed={}, dispatch_attempted={}, dispatch_completed={}, dispatch_pending={}, positive_interactions={}, family_policy_requests={}, household_joins_applied={}, runtime_born_policy_participants={}, participants_with_subsequent_birth={}, first_missing_causal_stage={}",
                expanded.seed,
                expanded.years,
                expanded.candidate_scope,
                report.repeated_equal,
                report.continuation_equal,
                expanded.profile.invariant_violations,
                expanded.selection.evaluated_policy_steps,
                expanded.selection.world_population_observation_total,
                expanded.selection.actor_candidate_visits,
                expanded.selection.actors_with_local_target,
                expanded.selection.unique_pairs_considered,
                expanded.selection.interactions_started,
                expanded.selection.dispatch_completed,
                expanded.selection.interactions_failed,
                expanded.selection.dispatch_attempted,
                expanded.selection.dispatch_completed,
                expanded.selection.dispatch_pending,
                expanded.profile.relationship_qualified,
                expanded.profile.family_policy_requests,
                expanded.profile.family_formation_applied,
                expanded.profile.runtime_born_policy_participants,
                expanded
                    .profile
                    .funnel
                    .runtime_born_participants_with_subsequent_birth,
                expanded.profile.first_missing_causal_stage,
            );
            println!(
                "Demographic expanded-prefix reachability: seed={}, years={}, ordinary_prefix={}, eligible_actors_outside_prefix={}, actors_with_local_target_outside_prefix={}, eligible_targets_outside_prefix={}, selected_targets_outside_prefix={}, pairs_with_outside_prefix_endpoint={}, selected_policy_pairs={}",
                expanded.reachability.seed,
                expanded.reachability.years,
                expanded.reachability.ordinary_prefix_limit,
                expanded.reachability.unique_eligible_actors_outside_prefix,
                expanded.reachability.unique_actors_with_local_target_outside_prefix,
                expanded.reachability.unique_eligible_targets_outside_prefix,
                expanded.reachability.unique_selected_targets_outside_prefix,
                expanded
                    .reachability
                    .unique_local_pairs_with_outside_prefix_endpoint,
                expanded.reachability.unique_local_pairs_in_population,
            );
        }
        println!(
            "Demographic characterization: profiles={}, repeated_equal={}, continuation_equal={}, invariants={}, g0={}, g1={}, g2_plus={}, runtime_born={}, runtime_born_policy_participants={}, generational_status={}, empty_households={}, empty_with_accounts={}, empty_with_objects={}, social_steps={}, social_population_observation_total={}, social_prefix_visits={}, social_outside_prefix_population_total={}, social_excluded_lifecycle={}, social_excluded_inactive={}, social_excluded_need_satisfied={}, social_excluded_busy={}, social_candidate_visits={}, social_actors_with_target={}, social_actors_without_target={}, social_duplicate_pair_skips={}, social_pairs={}, social_budget_unvisited={}, social_cooldown_skips={}, social_started={}, social_completed={}, social_failed={}, dispatch_attempted={}, dispatch_policy_revalidation_failed={}, dispatch_start_rejected={}, dispatch_pending={}, dispatch_advance_failed={}, dispatch_terminal_failed={}, dispatch_start_failures={:?}, dispatch_advance_failures={:?}, observed_shortfall={}",
            report.profiles.len(),
            report.repeated_equal,
            report.continuation_equal,
            report.invariant_violations,
            final_profile.genealogy_depth.g0,
            final_profile.genealogy_depth.g1,
            final_profile.genealogy_depth.g2_plus,
            final_profile.runtime_born_sims,
            final_profile.runtime_born_policy_participants,
            final_profile.generational_status,
            final_profile.household_structure.empty_households,
            final_profile
                .household_structure
                .empty_households_with_accounts,
            final_profile
                .household_structure
                .empty_households_with_owned_objects,
            final_selection.evaluated_policy_steps,
            final_selection.world_population_observation_total,
            final_selection.prefix_sim_visits,
            final_selection.outside_prefix_population_total,
            final_selection.excluded_live_policy_visits,
            final_selection.excluded_inactive_visits,
            final_selection.excluded_social_need_satisfied_visits,
            final_selection.excluded_busy_visits,
            final_selection.actor_candidate_visits,
            final_selection.actors_with_local_target,
            final_selection.actors_without_local_target,
            final_selection.actor_candidates_with_duplicate_pair,
            final_selection.unique_pairs_considered,
            final_selection.actor_candidates_unvisited_by_pair_budget,
            final_selection.cooldown_skips,
            final_selection.interactions_started,
            final_profile.relationship_interactions,
            final_selection.interactions_failed,
            final_selection.dispatch_attempted,
            final_selection.dispatch_policy_revalidation_failed,
            final_selection.dispatch_start_rejected,
            final_selection.dispatch_pending,
            final_selection.dispatch_advance_failed,
            final_selection.dispatch_terminal_failed,
            final_selection.dispatch_start_failures,
            final_selection.dispatch_advance_failures,
            observed_shortfall,
        );
        println!(
            "Demographic linked funnel summary: seed={}, years={}, positive_interactions={}, applied_household_join_cohort={}, family_policy_requests={}, family_policy_queued={}, family_policy_already_present={}, family_policy_rejected={}, runtime_born_policy_participants={}, participants_with_subsequent_birth={}, subsequent_births_from_participants={}, participants_with_subsequent_g2_birth={}, subsequent_g2_births_from_participants={}",
            final_profile.seed,
            final_profile.years,
            final_profile.funnel.positive_interaction_ids,
            final_profile
                .funnel
                .positive_interactions_with_applied_household_join,
            final_profile.family_policy_requests,
            final_profile.family_policy_queued,
            final_profile.family_policy_already_present,
            final_profile.family_policy_rejected,
            final_profile.funnel.runtime_born_policy_participant_ids,
            final_profile
                .funnel
                .runtime_born_participants_with_subsequent_birth,
            final_profile
                .funnel
                .subsequent_births_from_runtime_born_participants,
            final_profile
                .funnel
                .runtime_born_participants_with_subsequent_g2_birth,
            final_profile
                .funnel
                .subsequent_g2_births_from_runtime_born_participants,
        );
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--autonomous-century")
    {
        let report = run_autonomous_century_scenario(AutonomousCenturyManifest::default())
            .expect("autonomous century fixture should complete");
        assert_eq!(report.sim_count, 501);
        assert!(report.career_assignments > 0);
        assert!(report.relationship_transitions > 0);
        assert!(report.births_applied > 0);
        assert!(report.repeated_equal);
        assert!(report.continuation_equal);
        assert_eq!(report.invariant_violations, 0);
        println!(
            "Autonomous century completed: sims={}, tick={}, career={}, relationships={}, births={}, repeated_equal={}, continuation_equal={}, invariants={}",
            report.sim_count,
            report.final_tick.0,
            report.career_assignments,
            report.relationship_transitions,
            report.births_applied,
            report.repeated_equal,
            report.continuation_equal,
            report.invariant_violations
        );
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--story-progression-risk")
    {
        let report = run_story_progression_characterization(Default::default())
            .expect("story-progression characterization should complete");
        assert_eq!(report.manifest.century.sims, 500);
        assert_eq!(report.manifest.century.years, 100);
        assert_eq!(report.checkpoints.len(), 100);
        assert!(story_progression_has_repeated_chain(&report));
        assert_eq!(report.invariant_violations, 0);
        assert_eq!(report.deaths_observed, 0);
        assert_eq!(report.estate_outcomes_observed, 0);
        println!(
            "Story-progression characterization completed: schema={}, sims={}, years={}, checkpoints={}, births={}, deaths={}, estate_outcomes={}, provenance={}, overflow={}, repeated_equal={}, continuation_equal={}, invariants={}",
            report.manifest.schema_version,
            report.manifest.century.sims,
            report.manifest.century.years,
            report.checkpoints.len(),
            report.births_observed,
            report.deaths_observed,
            report.estate_outcomes_observed,
            report.provenance.len(),
            report.provenance_overflow,
            report.repeated_equal,
            report.continuation_equal,
            report.invariant_violations,
        );
        return;
    }
    if std::env::args().skip(1).any(|arg| arg == "--birth-risk") {
        let (_, _, report) = run_autonomous_birth_risk_scenario(BIRTH_RISK_FIXTURE_SEED)
            .expect("enabled birth-risk fixture should complete");
        assert_eq!(report.enabled_stages, 1);
        assert_eq!(report.candidates, 2);
        assert_eq!(report.requests, 1);
        assert_eq!(report.applied, 1);
        assert_eq!(report.failed, 0);
        assert_eq!(report.active_sims, 3);
        assert_eq!(report.child_id, Some(replatform_simulation::SimId(3)));
        assert_eq!(report.genealogy_edges, 2);
        assert!(report.canonical_sim_order);
        assert!(report.population_valid);
        println!(
            "Birth risk completed: candidates={}, requests={}, applied={}, child_id={:?}, genealogy_edges={}",
            report.candidates,
            report.requests,
            report.applied,
            report.child_id,
            report.genealogy_edges
        );
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--birth-residual-risk")
    {
        let (_, _, report) = run_birth_residual_risk_scenario(42)
            .expect("birth residual-risk fixture should complete");
        assert_eq!(report.births_requested, 3);
        assert_eq!(report.births_applied, 3);
        assert_eq!(report.children, vec![SimId(3), SimId(4), SimId(5)]);
        assert_eq!(report.genealogy_edges, 6);
        assert!(report.lifecycle_valid && report.population_valid);
        assert!(report.capacity_rejected);
        assert_eq!(
            report.capacity_failure,
            Some(replatform_simulation::PopulationFailureCode::PolicyBoundExceeded)
        );
        assert!(report.capacity_no_mutation);
        assert!(report.save_load_equal && report.compact_semantic_equal);
        assert!(report.deterministic);
        println!(
            "Birth residual risk completed: schema={}, requested={}, applied={}, children={:?}, genealogy_edges={}, capacity_rejected={}, capacity_failure={:?}, save_load_equal={}, compact_equal={}, allocator={}",
            report.schema_version,
            report.births_requested,
            report.births_applied,
            report.children,
            report.genealogy_edges,
            report.capacity_rejected,
            report.capacity_failure,
            report.save_load_equal,
            report.compact_semantic_equal,
            report.allocator_exhaustion,
        );
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--household-risk")
    {
        let (world, context, report) = run_autonomous_household_scenario(42)
            .expect("enabled household-risk fixture should complete");
        assert!(report.relationship_interaction.is_some());
        assert_eq!(report.queued_event.map(|id| id.0), Some(0));
        assert_eq!(
            replatform_simulation::household_members(&world, replatform_simulation::HouseholdId(2)),
            vec![replatform_simulation::SimId(2)]
        );
        assert_eq!(
            context
                .household_homes
                .get(&replatform_simulation::HouseholdId(2)),
            Some(&replatform_simulation::LotId(3))
        );
        assert!(context.population.failed.is_empty());
        println!(
            "Household risk completed: relationship_interaction={:?}, queued_event={:?}, households={}, destination_members={:?}",
            report.relationship_interaction,
            report.queued_event,
            world.households.len(),
            replatform_simulation::household_members(&world, replatform_simulation::HouseholdId(2))
        );
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--family-formation-risk")
    {
        let (world, context, report) = run_autonomous_family_formation_scenario(42)
            .expect("enabled family-formation-risk fixture should complete");
        assert!(report.relationship_interactions >= 2 || report.bottleneck.is_some());
        if report.bottleneck.is_none() {
            assert!(report.applied || report.already_present || report.rejected);
        }
        println!(
            "Family formation risk completed: relationship_steps={}, relationship_interactions={}, family_decisions={}, transition_attempts={}, queued_event={:?}, applied={}, bottleneck={:?}, households={}",
            report.relationship_steps,
            report.relationship_interactions,
            report.family_decisions,
            report.transition_attempts,
            report.queued_event,
            report.applied,
            report.bottleneck,
            world.households.len()
        );
        let _ = context;
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--generational-risk")
    {
        let (world, context, report) = run_autonomous_generational_scenario(42)
            .expect("enabled generational-risk fixture should complete");
        let residual = replatform_app::generational_residual_risk_report();
        assert!(report.parent_interaction.is_some());
        assert!(report.birth_event.is_some());
        assert_eq!(
            report.newborn_stage,
            Some(replatform_simulation::LifeStage::Newborn)
        );
        assert!(report.adult_transitioned);
        assert!(report.career_assigned);
        assert!(report.downstream_interaction.is_some());
        assert!(report.household_event.is_some());
        assert_eq!(report.applied_household_events, 1);
        assert_eq!(report.failed_household_events, 0);
        assert_eq!(
            report.child_household,
            Some(replatform_simulation::HouseholdId(2))
        );
        assert_eq!(report.child_home, Some(replatform_simulation::LotId(3)));
        assert_eq!(report.genealogy_edges, 2);
        assert!(report.population_valid);
        println!(
            "Generational risk completed: child={:?}, parent_interaction={:?}, birth_event={:?}, adult_transitioned={}, career_assigned={}, downstream_interaction={:?}, household_event={:?}, applied_household_events={}, genealogy_edges={}, risk_schema={}, risk_source={}, risk_fixture={}, residual_scale={:?}, residual_gui={:?}, residual_concurrency={:?}, residual_cross_lot={:?}, residual_balance={:?}",
            report.child_id,
            report.parent_interaction,
            report.birth_event,
            report.adult_transitioned,
            report.career_assigned,
            report.downstream_interaction,
            report.household_event,
            report.applied_household_events,
            report.genealogy_edges,
            residual.schema_version,
            residual.source_task,
            residual.fixture_id,
            residual.production_scale,
            residual.gui_runtime,
            residual.concurrency,
            residual.cross_lot_navigation,
            residual.gameplay_balance,
        );
        let _ = (world, context);
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--death-estate-risk")
    {
        let (_, _, report) = run_autonomous_death_estate_scenario(42)
            .expect("enabled death-estate-risk fixture should complete");
        assert!(report.applied);
        assert!(report.idempotent_reapply);
        assert_eq!(report.active_sims, 1);
        assert_eq!(report.historical_sims, 1);
        assert_eq!(
            report.disposition,
            replatform_simulation::EstateDisposition::RetainHouseholdAssets
        );
        assert!(report.lifecycle_valid && report.estate_valid && report.population_valid);
        println!(
            "Death-estate risk completed: deceased={:?}, beneficiary={:?}, disposition={:?}, applied={}, idempotent_reapply={}, active_sims={}, historical_sims={}, economy_balance={:?}",
            report.deceased,
            report.beneficiary,
            report.disposition,
            report.applied,
            report.idempotent_reapply,
            report.active_sims,
            report.historical_sims,
            report.economy_balance,
        );
        return;
    }
    if std::env::args().skip(1).any(|arg| arg == "--career-risk") {
        let report = run_autonomous_career_risk_scenario(CAREER_RISK_MAX_SIMS, 42)
            .expect("enabled career-risk fixture should complete");
        assert!(report.assigned > 0, "career-risk fixture must assign work");
        assert_eq!(report.completed, report.assigned);
        assert_eq!(report.income_events, report.completed);
        assert_eq!(report.due_entries, 0);
        assert!(report.continuation_equal);
        assert_eq!(report.invariant_violations, 0);
        println!(
            "Career risk completed: sims={}, assigned={}, completed={}, income_events={}, balance={:?}",
            report.sim_count,
            report.assigned,
            report.completed,
            report.income_events,
            report.balance
        );
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--career-economy-alpha")
    {
        let report = run_career_economy_alpha_scenario(42)
            .expect("career/economy alpha fixture should complete");
        let earning_households = report
            .income_transactions
            .iter()
            .map(|transaction| transaction.household)
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(report.sim_count, 10);
        assert_eq!(report.assigned_sims.len(), 4);
        assert!(earning_households.len() >= 2);
        assert_eq!(report.completed_schedules, 4);
        assert_eq!(report.interrupted_schedules, 1);
        assert_eq!(report.unavailable_schedules, 1);
        assert_eq!(report.income_events, 4);
        assert_eq!(report.income_transactions.len(), 4);
        assert_eq!(report.total_income, replatform_simulation::Money(1_000));
        assert!(report.duplicate_processing_is_idempotent);
        assert!(report.pre_settlement_continuation_equal);
        assert!(report.post_settlement_restore_equal);
        assert!(report.post_settlement_continuation_equal);
        assert!(report.work_state_valid && report.economy_state_valid);
        println!(
            "Career/economy alpha completed: sims={}, assigned={}, completed={}, interrupted={}, unavailable={}, income_events={}, total_income={:?}, balances={:?}, pre_settlement_continuation_equal={}, post_settlement_restore_equal={}, post_settlement_continuation_equal={}",
            report.sim_count,
            report.assigned_sims.len(),
            report.completed_schedules,
            report.interrupted_schedules,
            report.unavailable_schedules,
            report.income_events,
            report.total_income,
            report.household_balances,
            report.pre_settlement_continuation_equal,
            report.post_settlement_restore_equal,
            report.post_settlement_continuation_equal,
        );
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--aging-story-alpha")
    {
        let report = run_aging_story_household_continuation(42)
            .expect("aging/story alpha fixture should complete");
        assert!(report.repeated_equal);
        assert!(report.continuation_equal);
        assert!(report.lifecycle_valid && report.genealogy_valid && report.households_valid);
        assert_eq!(
            report.outcome,
            replatform_app::AgingStoryOutcome::HouseholdJoined
        );
        println!(
            "Aging/story alpha: child={:?}, parent={:?}, adult_tick={}, outcome={:?}, repeated_equal={}, continuation_equal={}, lifecycle_valid={}, genealogy_valid={}, households_valid={}",
            report.child_id,
            report.parent_id,
            report.adult_tick.0,
            report.outcome,
            report.repeated_equal,
            report.continuation_equal,
            report.lifecycle_valid,
            report.genealogy_valid,
            report.households_valid,
        );
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--integrated-alpha-day")
    {
        match run_integrated_alpha_day(IntegratedAlphaDayManifest::default()) {
            Ok(report) => {
                println!(
                    "Integrated alpha day: seed={}, sims={}/{}, ticks={}, decisions={}, work={}, income={}, trips={}, social={}, aging={}, checkpoint={}, restore_equal={}, replay_equal={}, event_evidence_equal={}, repeat_equal={}, valid={}, daily_failures={}, daily_failure_kinds={:?}, trace_failures={}, invariant_violations={}, stuck={}, stale_reservations={}, transient_leaks={}, final_digest={}, replay_digest={}, owner_event_count={}, owner_event_digest={}, owner_event_counts={:?}, owner_events_truncated={}, owner_events={:?}, branch_diagnostics={:?}",
                    report.seed, report.initial_sims, report.final_sims, report.ticks,
                    report.autonomy_decisions, report.work_completions, report.income.0,
                    report.completed_trips, report.social_events, report.aging_events,
                    report.checkpoint_tick.0, report.restore_equal, report.replay_equal,
                    report.event_evidence_equal, report.repeated_equal, report.valid,
                    report.daily_failures, report.daily_failure_kinds, report.trace_failures,
                    report.invariant_violations,
                    report.stuck_sims,
                    report.stale_reservations, report.leaked_transient_state,
                    report.final_digest, report.replay_digest, report.owner_event_count,
                    report.owner_event_digest, report.owner_event_counts,
                    report.owner_events_truncated, report.owner_events, report.branch_diagnostics,
                );
            }
            Err(error) => {
                eprintln!("integrated alpha day failed: {error:?}");
                std::process::exit(1);
            }
        }
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--household-routine-alpha")
    {
        let report = run_household_routine_alpha(Default::default())
            .expect("bounded household routine fixture should complete");
        assert_eq!(
            report.visited_lots,
            vec![report.home, report.public_lot, report.home]
        );
        assert!(report.movement_complete);
        assert!(report.reservations_released && report.leases_released);
        println!(
            "Household routine alpha: sim={:?}, home={:?}, public_lot={:?}, visited={:?}, complete={}, reservations_released={}, leases_released={}",
            report.sim_id,
            report.home,
            report.public_lot,
            report.visited_lots,
            report.movement_complete,
            report.reservations_released,
            report.leases_released,
        );
        return;
    }
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--relationship-risk")
    {
        let (world, context, report) = run_autonomous_relationship_scenario(42);
        assert_eq!(world.sims.len(), 2);
        assert_eq!(report.started, 1);
        assert_eq!(report.completed, 1);
        assert_eq!(report.failed, 0);
        assert_eq!(report.relationships, 1);
        assert!(context
            .relationships
            .values()
            .all(|relationship| relationship.interaction_count == 1));
        println!(
            "Relationship risk completed: candidates={}, pairs={}, started={}, completed={}, relationships={}",
            report.candidates_considered,
            report.pairs_considered,
            report.started,
            report.completed,
            report.relationships
        );
        return;
    }
    let capture = run_headless_scenario();
    let encoded = encode_replay_fixture(&capture.fixture).expect("capture fixture should encode");
    let decoded = decode_replay_fixture(&encoded).expect("capture fixture should decode");
    assert_eq!(
        decoded, capture.fixture,
        "fixture round-trip must preserve fields"
    );
    assert_eq!(digest_fixture(&decoded), capture.digest);

    let repeat = run_headless_scenario();
    assert_eq!(
        repeat.world, capture.world,
        "repeat run must preserve final world"
    );
    assert_eq!(
        repeat.context, capture.context,
        "repeat run must preserve final context"
    );
    assert_eq!(
        repeat.district, capture.district,
        "repeat run must preserve district"
    );
    assert_eq!(
        repeat.streaming, capture.streaming,
        "repeat run must preserve streaming"
    );
    assert_eq!(
        repeat.digest, capture.digest,
        "repeat run must preserve whole-run digest"
    );

    println!("Simulation completed");
    println!("Tick: {}", capture.world.time.tick.0);
    println!("Replay hash: {}", capture.trace_hash);
    println!("Replay digest: {}", capture.digest);
}
