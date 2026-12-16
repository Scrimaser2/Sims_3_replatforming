use super::*;
use replatform_simulation::{enqueue_actions, Action, ActionId, ActionKind};
use replatform_world::{RegionId, RegionLease, RegionResidency, RegionSnapshot};

#[path = "presentation_navigation_tests.rs"]
mod navigation_feedback;
#[path = "presentation_schedule_tests.rs"]
mod schedule;
#[path = "presentation_sync_tests.rs"]
mod sync;
#[path = "presentation_view_tests.rs"]
mod view_controls;

#[test]
fn projection_maps_canonical_sim_objects_actions_and_streaming() {
    let mut world = demo_world();
    world.sims[0].hunger.value = 0.25;
    enqueue_actions(
        &mut world.sims[0],
        [Action::new(ActionId(7), ActionKind::Sleep, 12)],
    );
    world.sim_positions.insert(SimId(1), CellId(4));
    world.objects.push(replatform_simulation::WorldObject {
        id: ObjectId(3),
        kind: WorldObjectKind::Fridge,
    });
    let district = DistrictLayout {
        regions: [(
            RegionId(1),
            RegionSnapshot {
                id: RegionId(1),
                lot_ids: Vec::new(),
                macro_link_ids: Vec::new(),
            },
        )]
        .into_iter()
        .collect(),
        ..DistrictLayout::default()
    };
    let streaming = StreamingState {
        budget: 1,
        regions: [(
            RegionId(1),
            RegionLease {
                status: RegionResidency::Loaded,
                lease_count: 0,
                last_interest_tick: 3,
            },
        )]
        .into_iter()
        .collect(),
    };
    let trace = SimulationTrace::default();
    let snapshot = project(&world, &trace, Some(&district), Some(&streaming));

    assert_eq!(snapshot.tick, Tick(0));
    assert_eq!(snapshot.sims.len(), 1);
    assert_eq!(snapshot.sims[0].id, SimId(1));
    assert_eq!(snapshot.sims[0].position, Some(CellId(4)));
    assert_eq!(snapshot.sims[0].action.as_ref().unwrap().id, 1);
    assert_eq!(
        snapshot.sims[0].action.as_ref().unwrap().status,
        ActionStatus::Queued
    );
    assert_eq!(
        snapshot.objects,
        vec![ObjectProjection {
            id: ObjectId(3),
            kind: WorldObjectKind::Fridge,
            location: None,
        }]
    );
    assert_eq!(
        snapshot.district,
        Some(DistrictProjection {
            region_count: 1,
            loaded_region_count: 1
        })
    );
}

#[test]
fn projection_is_deterministic_and_does_not_mutate_canonical_world() {
    let mut world = demo_world();
    world.sims[0].hunger.value = 0.4;
    let before = world.clone();
    let trace = SimulationTrace::default();
    let first = project(&world, &trace, None, None);
    let second = project(&world, &trace, None, None);

    assert_eq!(first, second);
    assert_eq!(world, before);
}

#[test]
fn presentation_clock_uses_simulation_fixed_tick_duration() {
    let tick_duration = Duration::from_secs_f64(1.0 / TICKS_PER_SECOND as f64);
    assert_eq!(tick_duration, Duration::from_millis(50));
}

#[test]
fn scene_mapping_follows_canonical_sim_and_object_locations() {
    assert_eq!(
        scene_position(Some(CellId(5)), 2.0),
        Vec3::new(-140.0, -20.0, 2.0)
    );
    assert_eq!(
        object_scene_position(
            Some(WorldLocation {
                region_id: RegionId(1),
                lot_id: replatform_world::LotId(7),
                building_id: None,
                cell_id: Some(CellId(3)),
            }),
            1.0,
        ),
        Vec3::new(-188.0, -20.0, 1.0)
    );
}

#[test]
fn entity_sync_accepts_sim_and_object_queries_without_access_conflict() {
    let snapshot = PresentationSnapshot {
        tick: Tick(0),
        replay_hash: 0,
        sims: vec![SimProjection {
            id: SimId(1),
            hunger: 0.5,
            position: Some(CellId(2)),
            action: None,
        }],
        objects: vec![ObjectProjection {
            id: ObjectId(3),
            kind: WorldObjectKind::Fridge,
            location: Some(WorldLocation {
                region_id: RegionId(1),
                lot_id: replatform_world::LotId(1),
                building_id: None,
                cell_id: Some(CellId(4)),
            }),
        }],
        district: None,
    };
    let mut app = App::new();
    app.insert_resource(CurrentPresentation {
        snapshot,
        sims: Vec::new(),
        version: 1,
    })
    .add_systems(Update, sync_entity_positions);
    app.world_mut()
        .spawn((PresentationSim(SimId(1)), Transform::default()));
    app.world_mut()
        .spawn((PresentationObject(ObjectId(3)), Transform::default()));

    app.update();
}

#[test]
fn generational_gui_boundary_is_versioned_and_explicitly_deferred() {
    let report = generational_gui_boundary_report();

    assert_eq!(report.schema_version, "generational-gui-boundary-v1");
    assert_eq!(report.source_task, "TASK-049");
    assert_eq!(
        report.fixture_id,
        "replatform-presentation-generational-gui-boundary-v1"
    );
    assert_eq!(
        report.disposition,
        GenerationalGuiBoundaryDisposition::Deferred
    );
    assert_eq!(report.missing_capabilities.len(), 3);
    assert!(report
        .missing_capabilities
        .contains(&"generational_lifecycle_projection"));
}

#[test]
fn generational_gui_boundary_preserves_fixed_tick_and_renderer_ownership() {
    let report = generational_gui_boundary_report();

    assert!(report.fixed_tick_authority);
    assert!(!report.renderer_authority);
    assert!(report.reason.contains("lifecycle"));
    assert!(report.reason.contains("provenance"));
}

#[test]
fn sim_inspection_projection_reads_traits_emotions_household_and_location_without_mutation() {
    let world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    let id = world.sims[0].id;
    let household = world.sims[0].household;
    let traits = Traits::new(1, 2, 3, 4, 5);
    context.traits.insert(id, traits);
    let emotion = EmotionState {
        kind: replatform_simulation::EmotionKind::Joy,
        intensity: 12,
        updated_at: Tick(0),
        expires_at: None,
    };
    context.emotions.insert(id, vec![emotion]);
    context.sim_lots.insert(id, replatform_world::LotId(7));
    let district = DistrictLayout {
        lots: [(
            replatform_world::LotId(7),
            replatform_world::Lot {
                id: replatform_world::LotId(7),
                region_id: RegionId(3),
                building_id: None,
                public_place_id: None,
                zone_id: replatform_world::ZoneId(1),
            },
        )]
        .into_iter()
        .collect(),
        ..DistrictLayout::default()
    };
    let before_world = world.clone();
    let before_context = context.snapshot();

    let projection = project_sim_inspection(&world, &context, &district);

    assert_eq!(projection.len(), 1);
    assert_eq!(projection[0].id, id);
    assert_eq!(projection[0].household, household);
    assert_eq!(projection[0].traits, traits);
    assert_eq!(projection[0].emotions, vec![emotion]);
    assert_eq!(
        projection[0].location.unwrap().lot_id,
        replatform_world::LotId(7)
    );
    assert_eq!(world, before_world);
    assert_eq!(context.snapshot(), before_context);
}

#[test]
fn typed_ui_commands_select_and_queue_existing_sim_actions() {
    let mut world = demo_world();
    // TASK-091 revalidation: Eat requires a Fridge in the world.
    world.objects.push(replatform_simulation::WorldObject {
        id: replatform_simulation::ObjectId(1),
        kind: replatform_world::WorldObjectKind::Fridge,
    });
    let sim_id = world.sims[0].id;
    let context = SimulationContext::new(SimulationSeed(42));
    let mut app = App::new();
    app.insert_resource(PendingCommands(vec![
        UiCommand::Select(sim_id),
        UiCommand::Queue(ActionKind::Eat),
    ]));
    app.insert_resource(Time::<Virtual>::default());
    app.insert_resource(ProjectionDirty::default());
    app.insert_resource(SelectedSim(None));
    app.insert_resource(CurrentPresentation {
        snapshot: project(&world, &SimulationTrace::default(), None, None),
        sims: project_sim_inspection(&world, &context, &DistrictLayout::default()),
        version: 1,
    });
    app.insert_resource(PresentationSimulation {
        world,
        context,
        trace: SimulationTrace::default(),
        scheduler: Scheduler::default(),
        district: DistrictLayout::default(),
        streaming: StreamingState::default(),
    });
    app.add_systems(Update, apply_pending_commands);

    app.world_mut().run_schedule(Update);

    let simulation = app.world().resource::<PresentationSimulation>();
    assert_eq!(app.world().resource::<SelectedSim>().0, Some(sim_id));
    assert_eq!(simulation.world.sims[0].actions.len(), 1);
    assert_eq!(simulation.world.sims[0].actions[0].kind, ActionKind::Eat);
    assert!(app.world().resource::<ProjectionDirty>().0);
}

#[test]
fn invalid_sim_selection_does_not_queue_or_mutate_simulation() {
    let world = demo_world();
    let before_world = world.clone();
    let context = SimulationContext::new(SimulationSeed(42));
    let mut app = App::new();
    app.insert_resource(PendingCommands(vec![
        UiCommand::Select(SimId(u64::MAX)),
        UiCommand::Queue(ActionKind::Sleep),
    ]));
    app.insert_resource(Time::<Virtual>::default());
    app.insert_resource(ProjectionDirty::default());
    app.insert_resource(SelectedSim(Some(SimId(u64::MAX))));
    app.insert_resource(CurrentPresentation {
        snapshot: project(&world, &SimulationTrace::default(), None, None),
        sims: project_sim_inspection(&world, &context, &DistrictLayout::default()),
        version: 1,
    });
    app.insert_resource(PresentationSimulation {
        world,
        context,
        trace: SimulationTrace::default(),
        scheduler: Scheduler::default(),
        district: DistrictLayout::default(),
        streaming: StreamingState::default(),
    });
    app.add_systems(Update, apply_pending_commands);

    app.world_mut().run_schedule(Update);

    assert_eq!(app.world().resource::<SelectedSim>().0, None);
    assert_eq!(
        app.world().resource::<PresentationSimulation>().world,
        before_world
    );
}

#[test]
fn story_projection_covers_completed_pending_and_failed_without_duplicates() {
    use replatform_simulation::{
        enqueue_event, LifeStage, PopulationEvent, PopulationEventId, PopulationEventKind,
        PopulationFailure, PopulationFailureCode, SimLifecycle, Tick as SimTick,
    };
    let mut world = replatform_simulation::demo_world();
    let mut context =
        replatform_simulation::SimulationContext::new(replatform_simulation::SimulationSeed(3));
    context.lifecycle.policy.newborn_ticks = 0;
    context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: SimTick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    // Pending death.
    enqueue_event(
        &mut context.population,
        PopulationEvent {
            id: PopulationEventId(10),
            due_tick: SimTick(5),
            kind: PopulationEventKind::Death {
                sim_id: SimId(1),
                cause: replatform_simulation::DeathCause::Natural,
                death_tick: SimTick(5),
            },
        },
    )
    .unwrap();
    // Failed birth.
    let failed_event = PopulationEvent {
        id: PopulationEventId(11),
        due_tick: SimTick(6),
        kind: PopulationEventKind::BirthRequest {
            parents: vec![SimId(1), SimId(2)],
            household_id: replatform_simulation::HouseholdId(1),
            birth_tick: SimTick(6),
        },
    };
    context.population.failed.insert(
        PopulationEventId(11),
        PopulationFailure {
            event: failed_event,
            code: PopulationFailureCode::UnknownSim,
        },
    );
    let _ = &mut world;

    let events = project_story_events(&world, &context);
    let death = events
        .iter()
        .find(|event| event.key == "death:10")
        .expect("pending death projected");
    assert_eq!(death.status, StoryEventStatus::Pending);
    assert_eq!(death.participants, vec![SimId(1)]);
    let birth = events
        .iter()
        .find(|event| event.key == "birth:11")
        .expect("failed birth projected");
    assert_eq!(
        birth.status,
        StoryEventStatus::Failed("UnknownSim".to_owned())
    );
    // Aging for the adult Sim1 is derived canonically.
    assert!(events
        .iter()
        .any(|event| event.kind == StoryEventKind::AgingTransition));
    // Keys unique.
    let mut keys: Vec<_> = events.iter().map(|event| event.key.as_str()).collect();
    let total = keys.len();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), total);
    // Deterministic rebuild (save/load-equivalent ledgers -> same events).
    assert_eq!(project_story_events(&world, &context), events);
}

#[test]
fn story_projection_completed_birth_estate_and_work_have_correct_participants() {
    use replatform_simulation::{
        DeathCause, EconomicDirection, EconomicEventKey, EconomicSource, EconomicTransaction,
        EconomicTransactionId, EstateDecision, EstateDisposition, LifeStage, Money,
        PopulationEvent, PopulationEventId, PopulationEventKind, ScheduleId, SimLifecycle,
        Tick as SimTick, WorkSchedule, WorkStatus,
    };
    let mut world = replatform_simulation::demo_world();
    let mut context =
        replatform_simulation::SimulationContext::new(replatform_simulation::SimulationSeed(4));
    context.lifecycle.policy.newborn_ticks = 0;
    context.lifecycle.records.insert(
        SimId(2),
        SimLifecycle {
            birth_tick: SimTick(0),
            stage: LifeStage::Adult,
            death_tick: Some(SimTick(3)),
            death_cause: Some(DeathCause::Natural),
        },
    );
    context.estate_decisions.insert(
        SimId(2),
        EstateDecision {
            deceased: SimId(2),
            household: replatform_simulation::HouseholdId(1),
            beneficiary: Some(SimId(1)),
            disposition: EstateDisposition::RetainHouseholdAssets,
        },
    );
    let mut child = world.sims[0].clone();
    child.id = SimId(9);
    context.population.applied.insert(
        PopulationEventId(20),
        PopulationEvent {
            id: PopulationEventId(20),
            due_tick: SimTick(2),
            kind: PopulationEventKind::Birth {
                sim: child,
                birth_tick: SimTick(2),
                parents: vec![SimId(1)],
            },
        },
    );
    context.work_schedules.insert(
        ScheduleId(7),
        WorkSchedule {
            id: ScheduleId(7),
            sim_id: SimId(1),
            career_id: replatform_simulation::CareerId(1),
            work_unit_id: replatform_simulation::WorkUnitId(1),
            start_tick: SimTick(0),
            completion_tick: SimTick(4),
            status: WorkStatus::Completed,
        },
    );
    let key = replatform_simulation::WorkTransitionKey {
        schedule_id: ScheduleId(7),
        transition: replatform_simulation::WorkTransition::WorkCompleted,
    };
    context.economy.transactions.insert(
        EconomicTransactionId(30),
        EconomicTransaction {
            id: EconomicTransactionId(30),
            tick: SimTick(4),
            household: replatform_simulation::HouseholdId(1),
            direction: EconomicDirection::Income,
            amount: Money(250),
            source: EconomicSource::WorkCompletion {
                schedule_id: ScheduleId(7),
            },
            event_key: EconomicEventKey::WorkCompletion(key),
        },
    );
    // Failed legacy move must surface as Unsupported, never vanish.
    context.population.failed.insert(
        PopulationEventId(40),
        replatform_simulation::PopulationFailure {
            event: PopulationEvent {
                id: PopulationEventId(40),
                due_tick: SimTick(1),
                kind: PopulationEventKind::MoveHome {
                    household_id: replatform_simulation::HouseholdId(1),
                    lot_id: replatform_simulation::LotId(2),
                },
            },
            code: replatform_simulation::PopulationFailureCode::UnsupportedTransition,
        },
    );

    let events = project_story_events(&world, &context);
    let birth = events
        .iter()
        .find(|event| event.key == "birth:20")
        .expect("applied birth projected");
    assert_eq!(birth.status, StoryEventStatus::Completed);
    assert_eq!(birth.participants, vec![SimId(1), SimId(9)]);
    let estate = events
        .iter()
        .find(|event| event.key == "estate:SimId(2)")
        .expect("estate projected");
    assert_eq!(estate.status, StoryEventStatus::Completed);
    assert_eq!(estate.participants, vec![SimId(2), SimId(1)]);
    assert_eq!(estate.tick, SimTick(3));
    let work = events
        .iter()
        .find(|event| event.key == "work:30")
        .expect("work projected");
    assert_eq!(work.participants, vec![SimId(1)]);
    assert!(work.summary.contains("250"));
    let income = events
        .iter()
        .find(|event| event.key == "income:30")
        .expect("income projected");
    assert_eq!(income.kind, StoryEventKind::IncomeSettled);
    let legacy_move = events
        .iter()
        .find(|event| event.key == "household:40")
        .expect("failed legacy move projected as unsupported");
    assert!(matches!(
        legacy_move.status,
        StoryEventStatus::Unsupported(_)
    ));
    let _ = &mut world;
}

#[test]
fn player_queue_front_priority_revalidation_and_cancel() {
    use replatform_simulation::{Action, ActionId, ActionKind, ActionStatus};
    let mut world = demo_world();
    // No fridge yet: Eat must be rejected without mutation.
    world.objects.clear();
    let before = world.sims[0].actions.len();
    assert_eq!(
        apply_player_queue(&mut world, SimId(1), ActionKind::Eat),
        Err(PlayerQueueRejection::MissingFoodObject)
    );
    assert_eq!(world.sims[0].actions.len(), before);

    world.objects.push(replatform_simulation::WorldObject {
        id: replatform_simulation::ObjectId(9),
        kind: replatform_world::WorldObjectKind::Fridge,
    });
    // Existing queued autonomy action: player action jumps to front.
    world.sims[0]
        .actions
        .push_back(Action::new(ActionId(50), ActionKind::Sleep, 10));
    let outcome = apply_player_queue(&mut world, SimId(1), ActionKind::Eat).unwrap();
    assert!(matches!(outcome, PlayerQueueOutcome::QueuedFront(_)));
    assert_eq!(world.sims[0].actions.front().unwrap().kind, ActionKind::Eat);

    // Cancel removes the front queued player action.
    let cancelled = apply_player_cancel_front_queued(&mut world, SimId(1)).unwrap();
    assert_eq!(world.sims[0].actions.front().unwrap().id.0, 50);
    assert!(cancelled != 50);

    // Running front: player action appends behind it.
    let sim = &mut world.sims[0];
    sim.actions.front_mut().unwrap().status = ActionStatus::Running;
    let outcome = apply_player_queue(&mut world, SimId(1), ActionKind::Eat).unwrap();
    assert!(matches!(
        outcome,
        PlayerQueueOutcome::QueuedBehindRunning(_)
    ));
    // Cancel skips the running front and removes the queued one behind it.
    let cancelled = apply_player_cancel_front_queued(&mut world, SimId(1)).unwrap();
    assert_eq!(world.sims[0].actions.len(), 1);
    assert!(cancelled != 50);
    // No queued actions left.
    assert_eq!(
        apply_player_cancel_front_queued(&mut world, SimId(1)),
        Err(PlayerCancelRejection::NoQueuedAction)
    );
    // Unknown Sim is typed in both commands.
    assert_eq!(
        apply_player_queue(&mut world, SimId(999), ActionKind::Eat),
        Err(PlayerQueueRejection::MissingSim)
    );
    assert_eq!(
        apply_player_cancel_front_queued(&mut world, SimId(999)),
        Err(PlayerCancelRejection::MissingSim)
    );

    // Sleep without a Bed is rejected; unsupported kinds are rejected
    // before allocation (next_action_id untouched in both cases).
    let next_before = world.sims[0].next_action_id;
    assert_eq!(
        apply_player_queue(&mut world, SimId(1), ActionKind::Sleep),
        Err(PlayerQueueRejection::MissingBedObject)
    );
    assert_eq!(
        apply_player_queue(&mut world, SimId(1), ActionKind::UseObject),
        Err(PlayerQueueRejection::UnsupportedKind)
    );
    assert_eq!(world.sims[0].next_action_id, next_before);

    // Full queue: canonical cap rejects without allocation.
    let sim = &mut world.sims[0];
    while sim.actions.len() < replatform_simulation::MAX_SIM_ACTION_QUEUE_LENGTH {
        sim.actions.push_back(Action::new(
            replatform_simulation::ActionId(10_000 + sim.actions.len() as u64),
            ActionKind::Sleep,
            5,
        ));
    }
    let next_before = world.sims[0].next_action_id;
    assert_eq!(
        apply_player_queue(&mut world, SimId(1), ActionKind::Eat),
        Err(PlayerQueueRejection::QueueFull)
    );
    assert_eq!(world.sims[0].next_action_id, next_before);
}

#[test]
fn sim_cue_colors_are_distinct_and_deterministic() {
    let colors: Vec<_> = (1..=10).map(|id| sim_cue_color(SimId(id))).collect();
    let unique: std::collections::HashSet<_> =
        colors.iter().map(|color| format!("{color:?}")).collect();
    assert_eq!(unique.len(), 10, "each of 10 Sims needs a distinct cue");
    for id in 1..=10u64 {
        assert_eq!(sim_cue_color(SimId(id)), sim_cue_color(SimId(id)));
    }
    // Wrap-around is explicit: id 11 reuses id 1's palette slot.
    assert_eq!(sim_cue_color(SimId(11)), sim_cue_color(SimId(1)));
}
