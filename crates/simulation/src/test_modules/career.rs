use super::*;

fn career_fixture() -> (WorldState, SimulationContext) {
    let mut world = demo_world();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(42));
    register_work_definition(
        &mut context,
        WorkDefinition {
            career_id: CareerId(7),
            work_unit_id: WorkUnitId(11),
        },
    )
    .unwrap();
    (world, context)
}

#[test]
fn autonomous_career_uses_canonical_order_and_assignment_budget() {
    let (world, mut context) = career_fixture();
    context.autonomous_career = AutonomousCareerConfig {
        enabled: true,
        max_candidates_per_step: 2,
        max_assignments_per_step: 1,
        schedule_duration_ticks: 5,
    };
    let config = context.autonomous_career.clone();

    let report = advance_autonomous_career_system_with_config(&world, &mut context, &config);

    assert_eq!(report.candidates_considered, 2);
    assert_eq!(report.assignment_attempts, 1);
    assert_eq!(report.assigned, 1);
    assert_eq!(context.work_assignments.get(&SimId(1)), Some(&CareerId(7)));
    assert_eq!(context.work_schedules.len(), 1);
    assert_eq!(
        context.work_schedules[&ScheduleId(1)].completion_tick,
        Tick(5)
    );
}

#[test]
fn autonomous_career_selects_lowest_id_for_non_canonical_world_order() {
    let (mut world, mut context) = career_fixture();
    context.autonomous_career = AutonomousCareerConfig {
        enabled: true,
        max_candidates_per_step: 1,
        max_assignments_per_step: 1,
        schedule_duration_ticks: 5,
    };
    let config = context.autonomous_career.clone();
    let canonical = advance_autonomous_career_system_with_config(&world, &mut context, &config);
    assert_eq!(
        canonical.outcomes,
        vec![AutonomousCareerOutcome::Assigned {
            sim_id: SimId(1),
            career_id: CareerId(7),
            work_unit_id: WorkUnitId(11),
            schedule_id: ScheduleId(1),
        }]
    );

    // Stored order is reversed; the policy window must still start at the
    // lowest SimId and produce the same outcome.
    world.sims.reverse();
    let mut reversed_context = SimulationContext::new(SimulationSeed(42));
    register_work_definition(
        &mut reversed_context,
        WorkDefinition {
            career_id: CareerId(7),
            work_unit_id: WorkUnitId(11),
        },
    )
    .unwrap();
    let reversed =
        advance_autonomous_career_system_with_config(&world, &mut reversed_context, &config);
    assert_eq!(reversed.outcomes, canonical.outcomes);
}

#[test]
fn autonomous_career_is_idempotent_and_skips_assigned_sims() {
    let (world, mut context) = career_fixture();
    context.autonomous_career.enabled = true;
    context.autonomous_career.max_candidates_per_step = 1;

    let config = context.autonomous_career.clone();
    let first = advance_autonomous_career_system_with_config(&world, &mut context, &config);
    let second = advance_autonomous_career_system_with_config(&world, &mut context, &config);

    assert_eq!(first.assigned, 1);
    assert_eq!(second.assigned, 0);
    assert_eq!(context.work_assignments.len(), 1);
    assert_eq!(context.work_schedules.len(), 1);
    assert_eq!(
        context.due_work.values().map(BTreeSet::len).sum::<usize>(),
        1
    );
}

#[test]
fn autonomous_career_uses_explicit_lifecycle_stage_without_breaking_legacy_sims() {
    let (mut world, mut context) = career_fixture();
    world.time = GameTime::new(Tick(25));
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 10,
        elder_ticks: 20,
    };
    context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: Tick(25),
            stage: LifeStage::Newborn,
            death_tick: None,
            death_cause: None,
        },
    );
    context.lifecycle.records.insert(
        SimId(2),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Elder,
            death_tick: None,
            death_cause: None,
        },
    );
    context.autonomous_career.enabled = true;
    context.autonomous_career.max_candidates_per_step = 2;

    let config = context.autonomous_career.clone();
    let report = advance_autonomous_career_system_with_config(&world, &mut context, &config);

    assert_eq!(report.candidates_considered, 2);
    assert_eq!(report.assigned, 1);
    assert_eq!(context.work_assignments.get(&SimId(2)), Some(&CareerId(7)));
    assert!(!context.work_assignments.contains_key(&SimId(1)));
}

#[test]
fn atomic_career_assignment_leaves_state_unchanged_when_definition_is_invalid() {
    let (world, mut context) = career_fixture();
    let assignments = context.work_assignments.clone();
    let schedules = context.work_schedules.clone();
    let due_work = context.due_work.clone();

    let result = assign_career_and_schedule(
        &world,
        &mut context,
        SimId(1),
        WorkDefinition {
            career_id: CareerId(999),
            work_unit_id: WorkUnitId(11),
        },
        Tick(0),
        Tick(1),
    );

    assert_eq!(result, Err(WorkScheduleError::WorkDefinitionMismatch));
    assert_eq!(context.work_assignments, assignments);
    assert_eq!(context.work_schedules, schedules);
    assert_eq!(context.due_work, due_work);
}

#[test]
fn active_and_fast_forward_career_decisions_use_the_same_origin_tick() {
    let (world, context) = career_fixture();
    let mut active_world = world.clone();
    let context_snapshot = context.snapshot();
    let mut active_context = SimulationContext::from_snapshot(context_snapshot.clone());
    let mut fast_forward_world = world;
    let mut fast_forward_context = SimulationContext::from_snapshot(context_snapshot);
    for runtime_context in [&mut active_context, &mut fast_forward_context] {
        runtime_context.autonomous_career = AutonomousCareerConfig {
            enabled: true,
            max_candidates_per_step: 1,
            max_assignments_per_step: 1,
            schedule_duration_ticks: 5,
        };
    }
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Autonomy, advance_autonomous_career_system)
        .with_phase_system(SimulationPhase::Background, advance_work_system);
    let mut active_trace = SimulationTrace::default();
    let mut fast_forward_trace = SimulationTrace::default();

    for _ in 0..3 {
        scheduler.step(&mut active_world, &mut active_context, &mut active_trace);
    }
    scheduler
        .advance_to(
            &mut fast_forward_world,
            &mut fast_forward_context,
            &mut fast_forward_trace,
            GameTime::new(Tick(3)),
        )
        .unwrap();

    assert_eq!(
        active_context.work_assignments,
        fast_forward_context.work_assignments
    );
    assert_eq!(
        active_context.work_schedules,
        fast_forward_context.work_schedules
    );
    assert_eq!(active_context.due_work, fast_forward_context.due_work);
    assert_eq!(fast_forward_context.autonomous_decision_tick, None);
}
