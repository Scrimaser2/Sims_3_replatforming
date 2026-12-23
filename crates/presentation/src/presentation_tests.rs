use super::*;
use crate::test_support::*;
use replatform_simulation::{
    demo_world, enqueue_actions, Action, ActionId, ActionKind, ActionStatus, EmotionState,
    Household, HouseholdId, SimulationContext, SimulationSeed, SimulationTrace, Tick, Traits,
    WorldState, TICKS_PER_SECOND,
};
use replatform_world::{
    CellId, Lot, LotId, RegionId, RegionLease, RegionResidency, RegionSnapshot, ZoneId,
};
use replatform_world::{DistrictLayout, StreamingState, WorldObjectKind};
use std::time::Duration;

#[path = "presentation_navigation_tests.rs"]
mod navigation_feedback;
#[path = "presentation_needs_tests.rs"]
mod needs;
#[path = "presentation_panel_tests.rs"]
mod panels;
#[path = "presentation_schedule_tests.rs"]
mod schedule;
#[path = "presentation_setup_tests.rs"]
mod setup;
#[path = "presentation_sync_tests.rs"]
mod sync;
#[path = "presentation_view_tests.rs"]
mod view_controls;

#[test]
fn projection_maps_canonical_sim_objects_actions_and_streaming() {
    let mut world = demo_world();
    world.sims[0].needs.hunger.value = 0.25;
    enqueue_actions(
        &mut world.sims[0],
        [Action::new(ActionId(7), ActionKind::Sleep, 12)],
    );
    world.sim_positions.insert(SimId(1), CellId(4));
    world.objects.push(replatform_simulation::WorldObject {
        id: ObjectId(3),
        kind: WorldObjectKind::Fridge,
    });
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.sim_lots.insert(SimId(1), LotId(1));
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
        lots: [(
            LotId(1),
            Lot {
                id: LotId(1),
                region_id: RegionId(1),
                building_id: None,
                public_place_id: None,
                zone_id: ZoneId(1),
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
    let snapshot = project(&world, &context, &trace, Some(&district), Some(&streaming));

    assert_eq!(snapshot.tick, Tick(0));
    assert_eq!(snapshot.sims.len(), 1);
    assert_eq!(snapshot.sims[0].id, SimId(1));
    assert_eq!(
        snapshot.sims[0].location,
        Some(WorldLocation {
            region_id: RegionId(1),
            lot_id: LotId(1),
            building_id: None,
            cell_id: Some(CellId(4)),
        })
    );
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
    world.sims[0].needs.hunger.value = 0.4;
    let before = world.clone();
    let trace = SimulationTrace::default();
    let context = SimulationContext::new(SimulationSeed(42));
    let first = project(&world, &context, &trace, None, None);
    let second = project(&world, &context, &trace, None, None);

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
    let location = |lot: u32, cell: u32| {
        Some(WorldLocation {
            region_id: RegionId(1),
            lot_id: LotId(lot),
            building_id: None,
            cell_id: Some(CellId(cell)),
        })
    };
    assert_eq!(
        scene_position(location(1, 5), 2.0),
        Vec3::new(884.0, -20.0, 2.0)
    );
    assert_eq!(
        scene_position(location(2, 5), 2.0),
        Vec3::new(1908.0, -20.0, 2.0)
    );
    assert_ne!(
        scene_position(location(1, 5), 2.0),
        scene_position(location(2, 5), 2.0)
    );
    assert_eq!(
        scene_position(location(1, 3), 1.0),
        Vec3::new(836.0, -20.0, 1.0)
    );
}

fn lot(id: u32) -> (LotId, Lot) {
    (
        LotId(id),
        Lot {
            id: LotId(id),
            region_id: RegionId(1),
            building_id: None,
            public_place_id: None,
            zone_id: ZoneId(1),
        },
    )
}

/// Two households with the same lot-local cell in different lots.
fn multi_lot_fixture() -> (WorldState, SimulationContext, DistrictLayout) {
    let mut world = demo_world();
    let mut second = world.sims[0].clone();
    second.id = SimId(2);
    second.household = HouseholdId(2);
    world.sims.push(second);
    world.households.push(Household { id: HouseholdId(2) });
    world.sim_positions.insert(SimId(1), CellId(0));
    world.sim_positions.insert(SimId(2), CellId(0));
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.sim_lots.insert(SimId(1), LotId(1));
    context.sim_lots.insert(SimId(2), LotId(2));
    context.household_homes.insert(HouseholdId(1), LotId(1));
    context.household_homes.insert(HouseholdId(2), LotId(2));
    let district = DistrictLayout {
        lots: [lot(1), lot(2)].into_iter().collect(),
        ..DistrictLayout::default()
    };
    (world, context, district)
}

#[test]
fn projection_keeps_lot_local_locations_distinct() {
    let (world, context, district) = multi_lot_fixture();
    let snapshot = project(
        &world,
        &context,
        &SimulationTrace::default(),
        Some(&district),
        None,
    );
    assert_eq!(snapshot.sims.len(), 2);
    let first = snapshot.sims[0].location.expect("first location");
    let second = snapshot.sims[1].location.expect("second location");
    assert_eq!(first.lot_id, LotId(1));
    assert_eq!(second.lot_id, LotId(2));
    assert_eq!(first.cell_id, second.cell_id);
    assert_ne!(
        scene_position(snapshot.sims[0].location, 0.0),
        scene_position(snapshot.sims[1].location, 0.0)
    );
    assert!(sim_in_lot(&snapshot.sims[0], Some(LotId(1))));
    assert!(!sim_in_lot(&snapshot.sims[1], Some(LotId(1))));
}

#[test]
fn overview_lists_canonical_lots_and_households() {
    let (world, context, district) = multi_lot_fixture();
    let overview = project_overview(&world, &context, &district);
    assert_eq!(
        overview.lots.iter().map(|lot| lot.id).collect::<Vec<_>>(),
        vec![LotId(1), LotId(2)]
    );
    assert_eq!(overview.lots[0].household, Some(HouseholdId(1)));
    assert_eq!(overview.lots[0].residents, vec![SimId(1)]);
    assert_eq!(overview.lots[1].household, Some(HouseholdId(2)));
    assert_eq!(overview.lots[1].residents, vec![SimId(2)]);
    assert_eq!(
        overview
            .households
            .iter()
            .map(|household| household.id)
            .collect::<Vec<_>>(),
        vec![HouseholdId(1), HouseholdId(2)]
    );
    assert_eq!(overview.households[0].home_lot, Some(LotId(1)));
    assert_eq!(overview.households[0].members, vec![SimId(1)]);
    assert_eq!(overview.households[1].members, vec![SimId(2)]);
}

#[test]
fn notifications_are_bounded_newest_first() {
    let events = (0..10_u64)
        .map(|index| StoryEvent {
            key: format!("event-{index}"),
            tick: Tick(index),
            kind: StoryEventKind::Birth,
            status: StoryEventStatus::Completed,
            participants: Vec::new(),
            summary: format!("event {index}"),
        })
        .collect();
    let bounded = bounded_notifications(events);
    assert_eq!(bounded.len(), MAX_NOTIFICATIONS);
    assert_eq!(bounded[0].key, "event-9");
    assert_eq!(bounded[MAX_NOTIFICATIONS - 1].key, "event-2");
}

#[test]
fn entity_sync_accepts_sim_and_object_queries_without_access_conflict() {
    let snapshot = PresentationSnapshot {
        tick: Tick(0),
        replay_hash: 0,
        sims: vec![SimProjection {
            id: SimId(1),
            needs: NeedValues::full(0.5),
            location: Some(WorldLocation {
                region_id: RegionId(1),
                lot_id: LotId(1),
                building_id: None,
                cell_id: Some(CellId(2)),
            }),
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
    app.insert_resource(current_with(
        frame_with(snapshot, Vec::new(), TimeControl::X1, None),
        1,
    ))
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

    let projection = project_sim_inspection(
        &world,
        &context,
        &district,
        &StreamingState::default(),
        &Default::default(),
    );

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
fn pending_intents_are_forwarded_to_driver_and_feedback_is_set() {
    let world = demo_world();
    let sim_id = world.sims[0].id;
    let context = SimulationContext::new(SimulationSeed(42));
    let (driver, handle) = TestDriver::new(world, context);
    let mut app = App::new();
    app.insert_resource(PendingCommands(vec![
        UiIntent::Select(sim_id),
        UiIntent::Queue(ActionKind::Eat),
    ]));
    app.insert_resource(ProjectionDirty::default());
    app.insert_resource(SessionDriverResource::new(driver));
    app.insert_resource(CommandFeedback::default());
    app.insert_resource(PanelState::default());
    app.add_systems(Update, apply_pending_commands);

    app.world_mut().run_schedule(Update);

    assert_eq!(
        handle.intents(),
        vec![UiIntent::Select(sim_id), UiIntent::Queue(ActionKind::Eat)]
    );
    assert!(app.world().resource::<ProjectionDirty>().0);
    assert!(app
        .world()
        .resource::<CommandFeedback>()
        .0
        .as_deref()
        .is_some_and(|feedback| feedback.contains("Queued")));
}

#[test]
fn stale_selection_intent_is_reported_without_owning_world_state() {
    let world = demo_world();
    let context = SimulationContext::new(SimulationSeed(42));
    let (driver, handle) = TestDriver::new(world, context);
    let mut app = App::new();
    app.insert_resource(PendingCommands(vec![UiIntent::Select(SimId(u64::MAX))]));
    app.insert_resource(ProjectionDirty::default());
    app.insert_resource(SessionDriverResource::new(driver));
    app.insert_resource(CommandFeedback::default());
    app.insert_resource(PanelState::default());
    app.add_systems(Update, apply_pending_commands);

    app.world_mut().run_schedule(Update);

    assert_eq!(handle.controlled_sim(), None);
    assert_eq!(handle.queue_len(SimId(1)), 0);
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
