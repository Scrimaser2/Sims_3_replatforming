use replatform_app::{
    advance_daily_step, advance_daily_step_with_scheduler, resolve_daily_decision,
    DailyDecisionResolution, DailyNavigationFailure,
};
use replatform_autonomy::DailyDecision;
use replatform_navigation::ReservationTable;
use replatform_simulation::{
    advance_action_queues, demo_world, Action, ActionId, ActionKind, ActionQueue, ActionStatus,
    DailyPhase, GameTime, HouseholdId, Motive, Scheduler, Sim, SimId, SimulationContext,
    SimulationPhase, SimulationSeed, SimulationTrace, Tick, WorldObject, WorldObjectKind,
};
use replatform_world::{
    CellId, DistrictLayout, Lot, LotId, MacroLink, MacroLinkId, RegionId, RegionSnapshot,
    StreamingState, ZoneId,
};
use std::collections::BTreeMap;

fn district() -> DistrictLayout {
    DistrictLayout {
        regions: [
            (
                RegionId(1),
                RegionSnapshot {
                    id: RegionId(1),
                    lot_ids: vec![LotId(1)],
                    macro_link_ids: vec![MacroLinkId(1)],
                },
            ),
            (
                RegionId(2),
                RegionSnapshot {
                    id: RegionId(2),
                    lot_ids: vec![LotId(2)],
                    macro_link_ids: vec![MacroLinkId(1)],
                },
            ),
        ]
        .into_iter()
        .collect(),
        lots: [
            (
                LotId(1),
                Lot {
                    id: LotId(1),
                    region_id: RegionId(1),
                    building_id: None,
                    public_place_id: None,
                    zone_id: ZoneId(1),
                },
            ),
            (
                LotId(2),
                Lot {
                    id: LotId(2),
                    region_id: RegionId(2),
                    building_id: None,
                    public_place_id: None,
                    zone_id: ZoneId(1),
                },
            ),
        ]
        .into_iter()
        .collect(),
        macro_links: vec![MacroLink {
            id: MacroLinkId(1),
            from_lot: LotId(1),
            to_lot: LotId(2),
            traversal_ticks: 1,
            open: true,
            bidirectional: true,
            region_id: RegionId(1),
        }],
        lot_cells: BTreeMap::from([(LotId(1), vec![CellId(11)]), (LotId(2), vec![CellId(22)])]),
        ..DistrictLayout::default()
    }
}

fn decision() -> DailyDecision {
    DailyDecision::ReturnHome {
        phase: DailyPhase::Night,
        household: HouseholdId(1),
        from: LotId(2),
        target: LotId(1),
    }
}

fn run_repeated_daily_steps() -> (
    replatform_simulation::WorldState,
    replatform_simulation::SimulationContextSnapshot,
    SimulationTrace,
    u32,
) {
    let mut world = demo_world();
    world.sims[0].needs.hunger = Motive::new(0.1, 0.0, GameTime::new(Tick(0)));
    world.objects.push(WorldObject {
        id: replatform_simulation::ObjectId(1),
        kind: WorldObjectKind::Fridge,
    });
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        needs: replatform_simulation::Needs {
            hunger: Motive::new(0.1, 0.0, GameTime::new(Tick(0))),
            ..replatform_simulation::Needs::default()
        },
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut reservations = ReservationTable::default();
    let mut interactions = replatform_app::InteractionCoordinator::new();
    let mut trace = SimulationTrace::default();
    let scheduler =
        Scheduler::default().with_phase_system(SimulationPhase::Actions, advance_action_queues);
    let mut decisions = 0;

    for _ in 0..60 {
        let report = advance_daily_step_with_scheduler(
            &scheduler,
            &mut world,
            &mut context,
            None,
            None,
            &mut reservations,
            &mut interactions,
            &mut trace,
        );
        decisions += report.decisions;
        assert!(world.sims.iter().all(|sim| sim.actions.len() <= 3));
    }

    (world, context.snapshot(), trace, decisions)
}

#[test]
fn return_home_resolver_returns_validated_macro_route() {
    let world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.sim_lots.insert(SimId(1), LotId(2));
    let district = district();
    let mut streaming = StreamingState {
        budget: 2,
        ..StreamingState::default()
    };
    streaming
        .acquire_interest(&district, RegionId(1), 0)
        .unwrap();
    streaming
        .acquire_interest(&district, RegionId(2), 0)
        .unwrap();

    let result = resolve_daily_decision(
        &world,
        &context,
        Some(&district),
        Some(&streaming),
        SimId(1),
        &decision(),
    )
    .unwrap();

    let DailyDecisionResolution::ReturnHomeReady { sim_id, plan } = result else {
        panic!("return-home should produce a navigation plan");
    };
    assert_eq!(sim_id, SimId(1));
    assert_eq!(plan.lots, vec![LotId(2), LotId(1)]);
}

#[test]
fn return_home_resolver_rejects_unloaded_region_without_mutating_location() {
    let world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.sim_lots.insert(SimId(1), LotId(2));
    let district = district();
    let streaming = StreamingState::default();

    assert_eq!(
        resolve_daily_decision(
            &world,
            &context,
            Some(&district),
            Some(&streaming),
            SimId(1),
            &decision(),
        ),
        Err(DailyNavigationFailure::RegionUnavailable)
    );
    assert_eq!(context.sim_lots.get(&SimId(1)), Some(&LotId(2)));
}

#[test]
fn return_home_resolver_rejects_stale_current_lot() {
    let world = demo_world();
    let context = SimulationContext::new(SimulationSeed(42));
    let district = district();
    let streaming = StreamingState::default();

    assert_eq!(
        resolve_daily_decision(
            &world,
            &context,
            Some(&district),
            Some(&streaming),
            SimId(1),
            &decision(),
        ),
        Err(DailyNavigationFailure::CurrentLotMismatch)
    );
}

#[test]
fn daily_step_enqueues_plans_for_two_sims_in_stable_order() {
    let mut world = demo_world();
    world.sims[0].needs.hunger = Motive::new(0.1, 0.0, GameTime::new(Tick(0)));
    world.objects.push(WorldObject {
        id: replatform_simulation::ObjectId(1),
        kind: WorldObjectKind::Fridge,
    });
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        needs: replatform_simulation::Needs {
            hunger: Motive::new(0.1, 0.0, GameTime::new(Tick(0))),
            ..replatform_simulation::Needs::default()
        },
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut reservations = ReservationTable::default();
    let mut interactions = replatform_app::InteractionCoordinator::new();
    let mut trace = SimulationTrace::default();

    let report = advance_daily_step(
        &mut world,
        &mut context,
        None,
        None,
        &mut reservations,
        &mut interactions,
        &mut trace,
    );

    assert_eq!(report.decisions, 2);
    assert_eq!(report.actions_enqueued, 2);
    assert!(world.sims.iter().all(|sim| sim.actions.len() == 3));
}

#[test]
fn daily_step_advances_home_for_two_sims_without_unbounded_state() {
    let mut world = demo_world();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        needs: replatform_simulation::Needs::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.household_homes.insert(HouseholdId(1), LotId(1));
    context.sim_lots.insert(SimId(1), LotId(2));
    context.sim_lots.insert(SimId(2), LotId(2));
    let district = district();
    let mut streaming = StreamingState {
        budget: 2,
        ..StreamingState::default()
    };
    streaming
        .acquire_interest(&district, RegionId(1), 0)
        .unwrap();
    streaming
        .acquire_interest(&district, RegionId(2), 0)
        .unwrap();
    let mut reservations = ReservationTable::default();
    let mut interactions = replatform_app::InteractionCoordinator::new();
    let mut trace = SimulationTrace::default();

    let report = advance_daily_step(
        &mut world,
        &mut context,
        Some(&district),
        Some(&mut streaming),
        &mut reservations,
        &mut interactions,
        &mut trace,
    );

    assert_eq!(report.decisions, 2);
    assert_eq!(report.home_steps, 2);
    assert_eq!(report.failures, 0);
    assert_eq!(context.sim_lots.get(&SimId(1)), Some(&LotId(1)));
    assert_eq!(context.sim_lots.get(&SimId(2)), Some(&LotId(1)));
    // I-19: arrival must move the position onto the target lot's canonical
    // cell, not leave it on a cell of the origin lot.
    assert_eq!(world.sim_positions.get(&SimId(1)), Some(&CellId(11)));
    assert_eq!(world.sim_positions.get(&SimId(2)), Some(&CellId(11)));
}

#[test]
fn daily_step_recovers_interrupted_action_and_bounds_full_queue() {
    let mut world = demo_world();
    world.sims[0].needs.hunger = Motive::new(0.1, 0.0, GameTime::new(Tick(0)));
    world.objects.push(WorldObject {
        id: replatform_simulation::ObjectId(1),
        kind: WorldObjectKind::Fridge,
    });
    let mut interrupted = Action::new(ActionId(7), ActionKind::Eat, 2);
    interrupted.status = ActionStatus::Interrupted;
    world.sims[0].actions.push_back(interrupted);
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut reservations = ReservationTable::default();
    let mut interactions = replatform_app::InteractionCoordinator::new();
    let mut trace = SimulationTrace::default();

    let report = advance_daily_step(
        &mut world,
        &mut context,
        None,
        None,
        &mut reservations,
        &mut interactions,
        &mut trace,
    );

    // I-18: the daily path recovers the interrupted front action instead of
    // planning behind it, and the queue does not grow.
    assert_eq!(report.decisions, 1);
    assert_eq!(report.failures, 0);
    assert_eq!(report.actions_enqueued, 0);
    assert_eq!(world.sims[0].actions.len(), 1);
    assert_eq!(
        world.sims[0].actions.front().map(|action| action.status),
        Some(ActionStatus::Queued)
    );

    // Negative control: a full queue admits no further daily plan.
    let mut world = demo_world();
    world.sims[0].needs.hunger = Motive::new(0.1, 0.0, GameTime::new(Tick(0)));
    world.objects.push(WorldObject {
        id: replatform_simulation::ObjectId(1),
        kind: WorldObjectKind::Fridge,
    });
    world.sims[0].actions = (1..=3)
        .map(|id| {
            let mut action = Action::new(ActionId(id), ActionKind::Eat, 1);
            action.status = ActionStatus::Failed;
            action
        })
        .collect();
    let report = advance_daily_step(
        &mut world,
        &mut context,
        None,
        None,
        &mut reservations,
        &mut interactions,
        &mut trace,
    );
    assert_eq!(report.actions_enqueued, 0);
    assert_eq!(world.sims[0].actions.len(), 3);
}

#[test]
fn return_home_without_canonical_cell_rolls_lot_back_and_records_failure() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.household_homes.insert(HouseholdId(1), LotId(1));
    context.sim_lots.insert(SimId(1), LotId(2));
    world.sim_positions.insert(SimId(1), CellId(22));
    let mut district = district();
    district.lot_cells.clear();
    let mut streaming = StreamingState {
        budget: 2,
        ..StreamingState::default()
    };
    streaming
        .acquire_interest(&district, RegionId(1), 0)
        .unwrap();
    streaming
        .acquire_interest(&district, RegionId(2), 0)
        .unwrap();
    let mut reservations = ReservationTable::default();
    let mut interactions = replatform_app::InteractionCoordinator::new();
    let mut trace = SimulationTrace::default();

    let report = advance_daily_step(
        &mut world,
        &mut context,
        Some(&district),
        Some(&mut streaming),
        &mut reservations,
        &mut interactions,
        &mut trace,
    );

    assert_eq!(report.home_steps, 0);
    assert_eq!(report.failures, 1);
    assert_eq!(
        report
            .failure_kinds
            .get(&replatform_app::DailyFailureKind::ReturnHomeMovement),
        Some(&1)
    );
    assert_eq!(context.sim_lots.get(&SimId(1)), Some(&LotId(2)));
    assert_eq!(world.sim_positions.get(&SimId(1)), Some(&CellId(22)));
}

#[test]
fn repeated_scheduler_daily_steps_are_bounded_and_deterministic() {
    let first = run_repeated_daily_steps();
    let second = run_repeated_daily_steps();

    assert_eq!(first.0, second.0);
    assert_eq!(first.1, second.1);
    assert_eq!(first.2, second.2);
    assert_eq!(first.2.replay_hash(), second.2.replay_hash());
    assert!(first.3 > 0);
    assert_eq!(first.0.time.tick, Tick(60));
}
