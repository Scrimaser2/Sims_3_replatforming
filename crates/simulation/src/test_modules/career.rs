use super::*;
use std::collections::BTreeSet;

fn career_fixture() -> (WorldState, SimulationContext) {
    let mut world = demo_world();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        needs: Needs::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(42));
    // Adult by default for fixture Sims; the newborn test narrows the policy.
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 0,
        elder_ticks: TICKS_PER_DAY * 365 * 70,
    };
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
        ..Default::default()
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
        ..Default::default()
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
            ..Default::default()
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

fn adult_record(_sim_id: SimId, birth_tick: Tick) -> SimLifecycle {
    SimLifecycle {
        birth_tick,
        stage: LifeStage::Adult,
        death_tick: None,
        death_cause: None,
    }
}

fn newborn_record(_sim_id: SimId, birth_tick: Tick) -> SimLifecycle {
    SimLifecycle {
        birth_tick,
        stage: LifeStage::Newborn,
        death_tick: None,
        death_cause: None,
    }
}

fn elder_record(_sim_id: SimId, birth_tick: Tick) -> SimLifecycle {
    SimLifecycle {
        birth_tick,
        stage: LifeStage::Elder,
        death_tick: None,
        death_cause: None,
    }
}

#[test]
fn catalog_is_bounded_and_uses_unique_work_units() {
    assert_eq!(career_catalog().len(), 3);
    let mut work_units = BTreeSet::new();
    for definition in career_catalog() {
        assert!(definition.wage.0 > 0);
        assert!(work_units.insert(definition.work_unit_id));
        assert_eq!(career_definition(definition.id), Some(*definition));
    }
}

#[test]
fn assign_career_definition_registers_definition_income_and_window() {
    let (world, mut context) = career_fixture();
    context
        .lifecycle
        .records
        .insert(SimId(1), adult_record(SimId(1), Tick(0)));
    let definition = career_definition(CareerId(3)).unwrap();
    let schedule_id = assign_career_definition(
        &world,
        &mut context,
        SimId(1),
        definition,
        Tick(10_800),
        Tick(20_400),
    )
    .unwrap();

    assert_eq!(context.work_assignments[&SimId(1)], CareerId(3));
    assert_eq!(
        context.work_definitions[&definition.work_unit_id],
        WorkDefinition {
            career_id: CareerId(3),
            work_unit_id: definition.work_unit_id,
        }
    );
    assert_eq!(
        context.economy.work_income[&definition.work_unit_id],
        definition.wage
    );
    assert_eq!(
        context.work_schedules[&schedule_id].start_tick,
        Tick(10_800)
    );
    assert_eq!(
        context.work_schedules[&schedule_id].completion_tick,
        Tick(20_400)
    );
    assert!(validate_work_state(&world, &context).is_ok());
}

#[test]
fn assign_career_definition_rejects_newborn_without_mutation() {
    let (world, mut context) = career_fixture();
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 100,
        elder_ticks: TICKS_PER_DAY * 365 * 70,
    };
    context
        .lifecycle
        .records
        .insert(SimId(1), newborn_record(SimId(1), Tick(0)));
    let assignments = context.work_assignments.clone();
    let schedules = context.work_schedules.clone();

    let error = assign_career_definition(
        &world,
        &mut context,
        SimId(1),
        career_definition(CareerId(1)).unwrap(),
        Tick(0),
        Tick(100),
    )
    .unwrap_err();

    assert_eq!(error, CareerError::StageNotWorkable(LifeStage::Newborn));
    assert_eq!(context.work_assignments, assignments);
    assert_eq!(context.work_schedules, schedules);
    assert!(!context.work_definitions.contains_key(&WorkUnitId(1)));
}

#[test]
fn change_career_interrupts_old_schedule_and_assigns_new_one() {
    let (world, mut context) = career_fixture();
    context
        .lifecycle
        .records
        .insert(SimId(1), adult_record(SimId(1), Tick(0)));
    let worker = career_definition(CareerId(1)).unwrap();
    assign_career_definition(&world, &mut context, SimId(1), worker, Tick(0), Tick(1_000)).unwrap();
    let old_schedule = context.work_assignments.get(&SimId(1)).map(|_| {
        context
            .work_schedules
            .values()
            .find(|schedule| {
                schedule.sim_id == SimId(1)
                    && matches!(schedule.status, WorkStatus::Scheduled | WorkStatus::Running)
            })
            .unwrap()
            .id
    });
    let mut trace = SimulationTrace::default();

    let new_id = change_career_definition(
        &world,
        &mut context,
        &mut trace,
        SimId(1),
        career_definition(CareerId(3)).unwrap(),
        Tick(2_000),
        Tick(3_000),
    )
    .unwrap();

    assert_eq!(context.work_assignments[&SimId(1)], CareerId(3));
    assert_eq!(context.work_schedules[&new_id].career_id, CareerId(3));
    assert_eq!(
        context
            .work_schedules
            .get(&old_schedule.unwrap())
            .unwrap()
            .status,
        WorkStatus::Interrupted
    );
    assert!(context
        .applied_work_transitions
        .contains(&WorkTransitionKey {
            schedule_id: old_schedule.unwrap(),
            transition: WorkTransition::WorkInterrupted
        }));
    assert_eq!(context.economy.work_income[&WorkUnitId(1)], Money(80));
    assert_eq!(context.economy.work_income[&WorkUnitId(3)], Money(200));
    assert!(trace
        .events()
        .any(|event| event.name == "career_changed" && event.value == SimId(1).0));
    assert!(validate_work_state(&world, &context).is_ok());
}

#[test]
fn change_career_rejects_schedule_capacity_before_mutating() {
    let (world, mut context) = career_fixture();
    context
        .lifecycle
        .records
        .insert(SimId(1), adult_record(SimId(1), Tick(0)));
    assign_career_definition(
        &world,
        &mut context,
        SimId(1),
        career_definition(CareerId(1)).unwrap(),
        Tick(0),
        Tick(1_000),
    )
    .unwrap();

    // Fill the schedule capacity; the pre-check must reject before touching
    // the old assignment/schedules (F-2).
    let mut next_id = context
        .work_schedules
        .keys()
        .next_back()
        .map_or(1, |schedule_id| schedule_id.0 + 1);
    while context.work_schedules.len() < crate::WORK_SCHEDULE_CAPACITY {
        let schedule_id = ScheduleId(next_id);
        context.work_schedules.insert(
            schedule_id,
            WorkSchedule::new(
                schedule_id,
                SimId(1),
                CareerId(1),
                WorkUnitId(1),
                Tick(0),
                Tick(100),
            ),
        );
        context
            .due_work
            .entry(Tick(0))
            .or_default()
            .insert(schedule_id);
        next_id += 1;
    }

    let assignments_before = context.work_assignments.clone();
    let schedules_before = context.work_schedules.clone();
    let due_before = context.due_work.clone();
    let definitions_before = context.work_definitions.clone();
    let income_before = context.economy.work_income.clone();

    let error = change_career_definition(
        &world,
        &mut context,
        &mut SimulationTrace::default(),
        SimId(1),
        career_definition(CareerId(3)).unwrap(),
        Tick(2_000),
        Tick(3_000),
    )
    .unwrap_err();

    assert_eq!(error, CareerError::ScheduleCapacityExceeded);
    assert_eq!(context.work_assignments, assignments_before);
    assert_eq!(context.work_schedules, schedules_before);
    assert_eq!(context.due_work, due_before);
    assert_eq!(context.work_definitions, definitions_before);
    assert_eq!(context.economy.work_income, income_before);
}

#[test]
fn autonomous_catalog_assigns_adults_once_per_day_and_skips_newborn() {
    let (mut world, mut context) = career_fixture();
    world.time = GameTime::new(Tick(0));
    context
        .lifecycle
        .records
        .insert(SimId(1), adult_record(SimId(1), Tick(0)));
    context
        .lifecycle
        .records
        .insert(SimId(2), adult_record(SimId(2), Tick(0)));
    context
        .lifecycle
        .records
        .insert(SimId(3), newborn_record(SimId(3), Tick(0)));
    context.autonomous_career = AutonomousCareerConfig {
        enabled: true,
        max_candidates_per_step: 8,
        max_assignments_per_step: 2,
        schedule_duration_ticks: 8 * 60 * 60 * 20,
        use_catalog: true,
        day_start_hour: 9,
    };
    let config = context.autonomous_career.clone();

    let first = advance_autonomous_career_system_with_config(&world, &mut context, &config);
    assert_eq!(first.assigned, 2);
    assert_eq!(first.rejected, 0);
    assert_eq!(context.work_assignments.len(), 2);
    assert!(!context.work_assignments.contains_key(&SimId(3)));
    for schedule in context.work_schedules.values() {
        assert_eq!(schedule.start_tick, Tick(9 * 60 * 60 * 20));
        assert_eq!(
            schedule.completion_tick,
            Tick(9 * 60 * 60 * 20 + 8 * 60 * 60 * 20)
        );
    }

    let second = advance_autonomous_career_system_with_config(&world, &mut context, &config);
    assert_eq!(second.assigned, 0);
    assert!(second
        .outcomes
        .iter()
        .all(|outcome| matches!(outcome, AutonomousCareerOutcome::AlreadyAssigned)));
    assert_eq!(context.work_schedules.len(), 2);
}

#[test]
fn autonomous_catalog_preserves_explicit_career_across_days() {
    let (mut world, mut context) = career_fixture();
    world.time = GameTime::new(Tick(0));
    context
        .lifecycle
        .records
        .insert(SimId(1), adult_record(SimId(1), Tick(0)));

    // Explicit Professional block for day 0, completed through the work
    // system; the assignment must survive into day 1.
    let professional = career_definition(CareerId(3)).unwrap();
    assign_career_definition(
        &world,
        &mut context,
        SimId(1),
        professional,
        Tick(9 * 60 * 60 * 20),
        Tick(9 * 60 * 60 * 20 + 8 * 60 * 60 * 20),
    )
    .unwrap();
    world.time = GameTime::new(Tick(9 * 60 * 60 * 20 + 8 * 60 * 60 * 20 + 1));
    let mut trace = SimulationTrace::default();
    advance_work_system(&mut world, &mut context, &mut trace);
    assert_eq!(context.work_assignments[&SimId(1)], CareerId(3));

    // Next day before 09:00: a fresh block is needed, but the catalog must
    // keep the explicit Professional instead of replacing it with the
    // per-Sim catalog pick (F-1 regression).
    world.time = GameTime::new(Tick(TICKS_PER_DAY + 9 * 60 * 60 * 20 - 1));
    context.autonomous_career = AutonomousCareerConfig {
        enabled: true,
        max_candidates_per_step: 8,
        max_assignments_per_step: 1,
        schedule_duration_ticks: 8 * 60 * 60 * 20,
        use_catalog: true,
        day_start_hour: 9,
    };
    let config = context.autonomous_career.clone();
    let report = advance_autonomous_career_system_with_config(&world, &mut context, &config);

    assert_eq!(report.assigned, 1);
    assert_eq!(context.work_assignments[&SimId(1)], CareerId(3));
    let next_day = context
        .work_schedules
        .values()
        .find(|schedule| {
            schedule.sim_id == SimId(1)
                && schedule.start_tick == Tick(TICKS_PER_DAY + 9 * 60 * 60 * 20)
        })
        .expect("day-1 schedule");
    assert_eq!(next_day.career_id, CareerId(3));
    assert_eq!(next_day.work_unit_id, WorkUnitId(3));
    assert!(validate_work_state(&world, &context).is_ok());
}

#[test]
fn autonomous_catalog_assigns_elder_and_skips_newborn() {
    let (mut world, mut context) = career_fixture();
    world.time = GameTime::new(Tick(0));
    context
        .lifecycle
        .records
        .insert(SimId(1), adult_record(SimId(1), Tick(0)));
    context
        .lifecycle
        .records
        .insert(SimId(2), elder_record(SimId(2), Tick(0)));
    context
        .lifecycle
        .records
        .insert(SimId(3), newborn_record(SimId(3), Tick(0)));
    context.autonomous_career = AutonomousCareerConfig {
        enabled: true,
        max_candidates_per_step: 8,
        max_assignments_per_step: 8,
        schedule_duration_ticks: 8 * 60 * 60 * 20,
        use_catalog: true,
        day_start_hour: 9,
    };
    let config = context.autonomous_career.clone();

    let report = advance_autonomous_career_system_with_config(&world, &mut context, &config);
    assert_eq!(report.assigned, 2);
    assert!(!context.work_assignments.contains_key(&SimId(3)));
    let elder_schedule = context
        .work_schedules
        .values()
        .find(|schedule| schedule.sim_id == SimId(2))
        .expect("Elder schedule");
    assert_eq!(
        elder_schedule.career_id,
        context.work_assignments[&SimId(2)]
    );
    assert!(validate_work_state(&world, &context).is_ok());
}

#[test]
fn autonomous_catalog_respects_assignment_budget_and_canonical_order() {
    let (mut world, mut context) = career_fixture();
    world.time = GameTime::new(Tick(0));
    for sim_id in [SimId(1), SimId(2), SimId(3), SimId(4), SimId(5)] {
        context
            .lifecycle
            .records
            .insert(sim_id, adult_record(sim_id, Tick(0)));
    }
    context.autonomous_career = AutonomousCareerConfig {
        enabled: true,
        max_candidates_per_step: 8,
        max_assignments_per_step: 2,
        schedule_duration_ticks: 100,
        use_catalog: true,
        day_start_hour: 9,
    };
    let config = context.autonomous_career.clone();

    let report = advance_autonomous_career_system_with_config(&world, &mut context, &config);
    assert_eq!(report.assigned, 2);
    assert_eq!(report.assignment_attempts, 2);
    let mut assigned: Vec<_> = context.work_assignments.keys().copied().collect();
    assigned.sort_unstable();
    assert_eq!(assigned, vec![SimId(1), SimId(2)]);
}

#[test]
fn next_work_window_start_wraps_at_midnight() {
    assert_eq!(next_work_window_start(Tick(0), 9), Tick(9 * 60 * 60 * 20));
    assert_eq!(
        next_work_window_start(Tick(9 * 60 * 60 * 20), 9),
        Tick(9 * 60 * 60 * 20)
    );
    assert_eq!(
        next_work_window_start(Tick(700_000), 9),
        Tick(TICKS_PER_DAY + 9 * 60 * 60 * 20)
    );
    assert_eq!(
        next_work_window_start(Tick(TICKS_PER_DAY - 1), 0),
        Tick(TICKS_PER_DAY)
    );
}
