//! TASK-124 daily routine, interruption and recovery integration evidence.

use replatform_app::{
    advance_daily_step_with_runtime, advance_daily_step_with_scheduler_and_runtime, DailyRuntime,
    DailyRuntimeCounters, InteractionCoordinator,
};
use replatform_autonomy::AutonomyManifest;
use replatform_navigation::ReservationTable;
use replatform_simulation::WorldState;
use replatform_simulation::{
    advance_action_queues, affordance_definition, Action, ActionId, ActionKind, ActionQueue,
    ActionStatus, GameTime, Household, HouseholdId, Motive, Needs, ObjectId, ObjectSlotTable,
    Scheduler, Sim, SimId, SimulationContext, SimulationPhase, SimulationSeed, SimulationTrace,
    Tick, WorldObject, WorldObjectKind, AFFORDANCE_BED_SLEEP, AFFORDANCE_DINING_SHARE_MEAL,
    AFFORDANCE_TOILET_USE, TICKS_PER_SECOND,
};

fn object(id: u64, kind: WorldObjectKind) -> WorldObject {
    WorldObject {
        id: ObjectId(id),
        kind,
    }
}

fn world_with(needs: Needs, objects: Vec<WorldObject>) -> WorldState {
    WorldState {
        time: GameTime::new(Tick(0)),
        sims: vec![Sim {
            id: SimId(1),
            household: HouseholdId(1),
            needs,
            actions: ActionQueue::new(),
            next_action_id: 1,
        }],
        households: vec![Household { id: HouseholdId(1) }],
        objects,
        ..WorldState::default()
    }
}

fn running_action(id: u64, kind: ActionKind, target: ObjectId, duration: u32) -> Action {
    let mut action = Action::new_targeted(ActionId(id), kind, target, duration);
    action.status = ActionStatus::Running;
    action
}

fn step(
    world: &mut WorldState,
    context: &mut SimulationContext,
    runtime: &mut DailyRuntime,
) -> replatform_app::DailyStepReport {
    let mut reservations = ReservationTable::default();
    let mut interactions = InteractionCoordinator::new();
    let mut trace = SimulationTrace::default();
    advance_daily_step_with_runtime(
        world,
        context,
        None,
        None,
        &mut reservations,
        &mut interactions,
        &mut trace,
        runtime,
    )
}

fn bladder_critical_world() -> (WorldState, SimulationContext) {
    let time = GameTime::new(Tick(0));
    let needs = Needs {
        bladder: Motive::new(0.05, 0.0, time),
        ..Needs::default()
    };
    let mut world = world_with(
        needs,
        vec![
            object(1, WorldObjectKind::DiningTable),
            object(2, WorldObjectKind::Toilet),
        ],
    );
    world.sims[0].actions.push_back(running_action(
        7,
        ActionKind::Interact(AFFORDANCE_DINING_SHARE_MEAL),
        ObjectId(1),
        10,
    ));
    (world, SimulationContext::new(SimulationSeed(42)))
}

#[test]
fn daily_runtime_rejects_an_invalid_manifest() {
    let manifest = AutonomyManifest {
        stuck_ticks: 0,
        ..AutonomyManifest::default()
    };
    assert_eq!(
        DailyRuntime::new(manifest),
        Err(replatform_autonomy::AutonomyManifestError::ZeroBound {
            field: "stuck_ticks"
        })
    );
}

#[test]
fn critical_need_preempts_running_group_action_and_cleans_membership() {
    let (mut world, mut context) = bladder_critical_world();
    let definition = affordance_definition(AFFORDANCE_DINING_SHARE_MEAL).expect("catalog");
    context
        .group_sessions
        .start(definition, ObjectId(1), [SimId(1)])
        .expect("group session starts");
    let mut runtime = DailyRuntime::default();

    let report = step(&mut world, &mut context, &mut runtime);

    assert_eq!(report.preemptions, 1);
    assert_eq!(runtime.counters().preemptions, 1);
    assert_eq!(report.failures, 0);
    assert!(context
        .group_sessions
        .participant_session(SimId(1))
        .is_none());
    assert!(context.group_sessions.sessions.is_empty());
    assert_eq!(
        world.sims[0].actions.front().map(|action| action.status),
        Some(ActionStatus::Failed)
    );
    assert!(world.sims[0]
        .actions
        .iter()
        .any(|action| action.kind == ActionKind::Interact(AFFORDANCE_TOILET_USE)));
    // Slots are derived from running actions, so the failed front no longer
    // occupies the shared table.
    assert_eq!(
        ObjectSlotTable::from_world(&world)
            .occupants(ObjectId(1))
            .count(),
        0
    );
}

#[test]
fn action_serving_the_critical_need_is_not_preempted() {
    let time = GameTime::new(Tick(0));
    let needs = Needs {
        bladder: Motive::new(0.05, 0.0, time),
        ..Needs::default()
    };
    let mut world = world_with(needs, vec![object(2, WorldObjectKind::Toilet)]);
    world.sims[0].actions.push_back(running_action(
        7,
        ActionKind::Interact(AFFORDANCE_TOILET_USE),
        ObjectId(2),
        10,
    ));
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut runtime = DailyRuntime::default();

    let report = step(&mut world, &mut context, &mut runtime);

    assert_eq!(report.preemptions, 0);
    assert_eq!(
        world.sims[0].actions.front().map(|action| action.status),
        Some(ActionStatus::Running)
    );
}

#[test]
fn preemption_is_disabled_by_a_zero_critical_threshold_manifest() {
    let (mut world, mut context) = bladder_critical_world();
    let mut runtime = DailyRuntime::new(AutonomyManifest {
        critical_need_threshold: 0.0,
        ..AutonomyManifest::default()
    })
    .expect("valid manifest");

    let report = step(&mut world, &mut context, &mut runtime);

    assert_eq!(report.preemptions, 0);
    assert_eq!(
        world.sims[0].actions.front().map(|action| action.status),
        Some(ActionStatus::Running)
    );

    let (mut world, mut context) = bladder_critical_world();
    let mut runtime = DailyRuntime::new(AutonomyManifest {
        critical_need_threshold: 0.5,
        ..AutonomyManifest::default()
    })
    .expect("valid manifest");
    let report = step(&mut world, &mut context, &mut runtime);
    assert_eq!(report.preemptions, 1);
}

#[test]
fn stuck_action_interrupts_recovers_then_abandons_with_bounded_retries() {
    let mut world = world_with(Needs::default(), Vec::new());
    world.sims[0]
        .actions
        .push_back(Action::new(ActionId(5), ActionKind::Sleep, 10));
    world.sims[0].actions.front_mut().unwrap().status = ActionStatus::Running;
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut runtime = DailyRuntime::default();
    let manifest = runtime.manifest().clone();

    let mut interrupts = 0;
    let mut recoveries = 0;
    let mut abandoned = 0;
    for tick in 0..=(manifest.stuck_ticks + 2) {
        world.time = GameTime::new(Tick(tick));
        let report = step(&mut world, &mut context, &mut runtime);
        interrupts += report.interrupts;
        recoveries += report.recoveries;
        abandoned += report.abandoned;
        if tick == manifest.stuck_ticks {
            assert_eq!(report.interrupts, 1);
            assert_eq!(
                world.sims[0].actions.front().map(|action| action.status),
                Some(ActionStatus::Interrupted)
            );
        }
        if tick == manifest.stuck_ticks + 1 {
            assert_eq!(report.recoveries, 1);
            // Force the recovered action back to Running without progress.
            world.sims[0].actions.front_mut().unwrap().status = ActionStatus::Running;
        }
    }

    assert_eq!(interrupts, 1);
    assert_eq!(recoveries, 1);
    assert_eq!(abandoned, 1);
    assert_eq!(runtime.counters().abandoned, 1);
    assert_eq!(
        world.sims[0].actions.front().map(|action| action.status),
        Some(ActionStatus::Failed)
    );

    // After the typed abandon, the next decision is free to choose a new goal.
    world.objects.push(object(2, WorldObjectKind::Toilet));
    world.sims[0].needs.bladder = Motive::new(0.05, 0.0, world.time);
    let report = step(&mut world, &mut context, &mut runtime);
    assert_eq!(report.actions_enqueued, 1);
    assert!(world.sims[0]
        .actions
        .iter()
        .any(|action| action.kind == ActionKind::Interact(AFFORDANCE_TOILET_USE)));
}

#[test]
fn externally_interrupted_action_is_recovered_once() {
    let mut world = world_with(Needs::default(), Vec::new());
    let mut interrupted = Action::new(ActionId(3), ActionKind::Eat, 5);
    interrupted.status = ActionStatus::Interrupted;
    world.sims[0].actions.push_back(interrupted);
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut runtime = DailyRuntime::default();

    let report = step(&mut world, &mut context, &mut runtime);

    assert_eq!(report.recoveries, 1);
    assert_eq!(report.failures, 0);
    assert_eq!(
        world.sims[0].actions.front().map(|action| action.status),
        Some(ActionStatus::Queued)
    );
}

#[test]
fn nightly_routine_prefers_sleep_over_evening_leisure() {
    let night_tick = 2 * 60 * 60 * TICKS_PER_SECOND;
    let time = GameTime::new(Tick(night_tick));
    let mut needs = Needs::full_at(time);
    needs.energy = Motive::new(0.3, 0.0, time);
    needs.fun = Motive::new(0.3, 0.0, time);
    let mut world = world_with(
        needs,
        vec![
            object(1, WorldObjectKind::Bed),
            object(2, WorldObjectKind::Sofa),
        ],
    );
    world.time = time;
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut runtime = DailyRuntime::default();

    let report = step(&mut world, &mut context, &mut runtime);

    assert_eq!(report.actions_enqueued, 1);
    assert_eq!(
        world.sims[0].actions.front().map(|action| action.kind),
        Some(ActionKind::Interact(AFFORDANCE_BED_SLEEP))
    );
}

#[test]
fn runtime_memory_is_pruned_when_a_sim_leaves_the_world() {
    let mut world = world_with(Needs::default(), Vec::new());
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut runtime = DailyRuntime::default();
    step(&mut world, &mut context, &mut runtime);
    assert!(runtime.memory(SimId(1)).is_some());

    world.sims.clear();
    step(&mut world, &mut context, &mut runtime);
    assert!(runtime.memory(SimId(1)).is_none());
}

fn repeatable_run() -> (
    WorldState,
    replatform_simulation::SimulationContextSnapshot,
    u64,
    DailyRuntimeCounters,
) {
    let time = GameTime::new(Tick(0));
    let needs = Needs {
        hunger: Motive::new(0.3, 0.0, time),
        energy: Motive::new(0.25, 0.0, time),
        social: Motive::new(0.5, 0.0, time),
        fun: Motive::new(0.2, 0.0, time),
        ..Needs::default()
    };
    let mut world = world_with(
        needs,
        vec![
            object(1, WorldObjectKind::Fridge),
            object(2, WorldObjectKind::Bed),
            object(3, WorldObjectKind::Sofa),
            object(4, WorldObjectKind::Toilet),
        ],
    );
    world
        .sim_positions
        .insert(SimId(1), replatform_simulation::CellId(1));
    world
        .layout
        .object_cells
        .insert(ObjectId(1), replatform_simulation::CellId(1));
    world
        .layout
        .object_cells
        .insert(ObjectId(2), replatform_simulation::CellId(2));
    let mut context = SimulationContext::new(SimulationSeed(7));
    context
        .sim_lots
        .insert(SimId(1), replatform_world::LotId(1));
    let mut reservations = ReservationTable::default();
    let mut interactions = InteractionCoordinator::new();
    let mut trace = SimulationTrace::default();
    let scheduler =
        Scheduler::default().with_phase_system(SimulationPhase::Actions, advance_action_queues);
    let mut runtime = DailyRuntime::default();
    for _ in 0..120 {
        advance_daily_step_with_scheduler_and_runtime(
            &scheduler,
            &mut world,
            &mut context,
            None,
            None,
            &mut reservations,
            &mut interactions,
            &mut trace,
            &mut runtime,
        );
    }
    (
        world,
        context.snapshot(),
        trace.replay_hash(),
        runtime.counters(),
    )
}

#[test]
fn equal_seed_repeat_is_identical() {
    assert_eq!(repeatable_run(), repeatable_run());
}
