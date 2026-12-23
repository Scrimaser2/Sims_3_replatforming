use super::*;

fn event(id: u64, due_tick: u64, kind: PopulationEventKind) -> PopulationEvent {
    PopulationEvent {
        id: PopulationEventId(id),
        due_tick: Tick(due_tick),
        kind,
    }
}

/// Drives bounded Death retries by advancing world time until no pending
/// events remain, accumulating report totals across attempts. Used by
/// tests whose Death is rejected on every attempt (terminal failure).
fn process_until_population_settled(
    world: &mut WorldState,
    context: &mut SimulationContext,
    trace: &mut SimulationTrace,
) -> PopulationProcessReport {
    let mut total = PopulationProcessReport::default();
    for _ in 0..8 {
        let step = process_due_events(world, context, trace).unwrap();
        total.processed += step.processed;
        total.applied += step.applied;
        total.failed += step.failed;
        total.retried += step.retried;
        total.failed_overflow += step.failed_overflow;
        if context.population.pending.is_empty() {
            break;
        }
        world.time = GameTime::new(Tick(world.time.tick.0.saturating_add(1)));
    }
    total
}

fn child(id: u64) -> Sim {
    Sim {
        id: SimId(id),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    }
}

#[test]
fn population_due_processing_is_deterministic_and_idempotent() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(7));
    let first = event(
        2,
        0,
        PopulationEventKind::Birth {
            sim: child(3),
            birth_tick: Tick(0),
            parents: vec![SimId(1)],
        },
    );
    let second = event(
        1,
        0,
        PopulationEventKind::Birth {
            sim: child(2),
            birth_tick: Tick(0),
            parents: vec![SimId(1)],
        },
    );
    assert_eq!(
        enqueue_event(&mut context.population, first.clone()),
        Ok(PopulationEnqueueResult::Queued)
    );
    assert_eq!(
        enqueue_event(&mut context.population, second.clone()),
        Ok(PopulationEnqueueResult::Queued)
    );
    let mut trace = SimulationTrace::default();
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(report.applied, 2);
    assert_eq!(
        world.sims.iter().map(|sim| sim.id).collect::<Vec<_>>(),
        vec![SimId(1), SimId(2), SimId(3)]
    );
    assert_eq!(children_of(&context, SimId(1)), vec![SimId(2), SimId(3)]);
    assert_eq!(
        enqueue_event(&mut context.population, second),
        Ok(PopulationEnqueueResult::AlreadyApplied)
    );
}

#[test]
fn population_death_rejections_preserve_canonical_state_and_record_typed_failures() {
    let death = |id| {
        event(
            id,
            0,
            PopulationEventKind::Death {
                sim_id: SimId(1),
                cause: DeathCause::Natural,
                death_tick: Tick(0),
            },
        )
    };

    let mut active_world = demo_world();
    let mut active_context = SimulationContext::new(SimulationSeed(60));
    active_context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    active_context.work_schedules.insert(
        ScheduleId(1),
        WorkSchedule {
            id: ScheduleId(1),
            sim_id: SimId(1),
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
            start_tick: Tick(0),
            completion_tick: Tick(10),
            status: WorkStatus::Scheduled,
        },
    );
    let active_before = active_world.clone();
    enqueue_event(&mut active_context.population, death(1)).unwrap();
    let mut trace = SimulationTrace::default();
    // Transient estate block (active work): the death retries with backoff
    // and stays pending instead of reaching a terminal failure by attempt
    // count (TASK-105 N1). Canonical state is unchanged throughout.
    let active_report =
        process_until_population_settled(&mut active_world, &mut active_context, &mut trace);
    active_world.time = active_before.time;
    assert_eq!(active_report.failed, 0);
    assert_eq!(active_report.retried, 4);
    assert_eq!(active_context.population.pending.len(), 1);
    assert!(active_context.population.failed.is_empty());
    assert_eq!(active_world, active_before);
    assert!(active_context.estate_decisions.is_empty());
    assert_eq!(active_context.lifecycle.records.len(), 1);

    let mut economy_world = demo_world();
    let mut economy_context = SimulationContext::new(SimulationSeed(61));
    economy_context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    open_account(
        &economy_world,
        &mut economy_context,
        HouseholdId(1),
        Money(10),
    )
    .unwrap();
    let economy_before = economy_world.clone();
    enqueue_event(&mut economy_context.population, death(1)).unwrap();
    let economy_report =
        process_until_population_settled(&mut economy_world, &mut economy_context, &mut trace);
    economy_world.time = economy_before.time;
    // Sole-member economy requires an explicit policy (not a transient
    // block): terminal InvalidEvent on the first attempt (N7 tightening).
    assert_eq!(economy_report.failed, 1);
    assert_eq!(economy_report.retried, 0);
    assert!(economy_context.population.pending.is_empty());
    assert_eq!(
        economy_context.population.failed[&PopulationEventId(1)].code,
        PopulationFailureCode::InvalidEvent
    );
    assert_eq!(economy_world, economy_before);
    assert!(economy_context.estate_decisions.is_empty());

    let mut beneficiary_world = demo_world();
    beneficiary_world.sims.push(child(2));
    let mut beneficiary_context = SimulationContext::new(SimulationSeed(62));
    for sim_id in [SimId(1), SimId(2)] {
        beneficiary_context.lifecycle.records.insert(
            sim_id,
            SimLifecycle {
                birth_tick: Tick(0),
                stage: LifeStage::Adult,
                death_tick: None,
                death_cause: None,
            },
        );
    }
    enqueue_event(&mut beneficiary_context.population, death(1)).unwrap();
    let beneficiary_report =
        process_due_events(&mut beneficiary_world, &mut beneficiary_context, &mut trace).unwrap();
    assert_eq!(beneficiary_report.applied, 1);
    assert_eq!(beneficiary_world.sims.len(), 1);
    assert_eq!(
        beneficiary_context.estate_decisions[&SimId(1)].disposition,
        EstateDisposition::RetainHouseholdAssets
    );
    assert!(matches!(
        enqueue_event(&mut beneficiary_context.population, death(1)),
        Ok(PopulationEnqueueResult::AlreadyApplied)
    ));

    let mut pending_income_world = demo_world();
    let mut pending_income_context = SimulationContext::new(SimulationSeed(63));
    pending_income_context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    pending_income_context.work_schedules.insert(
        ScheduleId(1),
        WorkSchedule {
            id: ScheduleId(1),
            sim_id: SimId(1),
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
            start_tick: Tick(0),
            completion_tick: Tick(0),
            status: WorkStatus::Completed,
        },
    );
    let pending_income_before = pending_income_world.clone();
    enqueue_event(&mut pending_income_context.population, death(1)).unwrap();
    let pending_income_report = process_until_population_settled(
        &mut pending_income_world,
        &mut pending_income_context,
        &mut trace,
    );
    pending_income_world.time = pending_income_before.time;
    // Pending income is a transient block: retry pending, no terminal
    // failure by attempt count (TASK-105 N1).
    assert_eq!(pending_income_report.failed, 0);
    assert_eq!(pending_income_context.population.pending.len(), 1);
    assert!(pending_income_context.population.failed.is_empty());
    assert_eq!(pending_income_world, pending_income_before);
    assert!(pending_income_context.estate_decisions.is_empty());

    let mut invalid_topology_world = demo_world();
    let mut invalid_topology_context = SimulationContext::new(SimulationSeed(64));
    invalid_topology_context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    invalid_topology_context
        .household_homes
        .insert(HouseholdId(99), LotId(1));
    let invalid_topology_before = invalid_topology_world.clone();
    enqueue_event(&mut invalid_topology_context.population, death(1)).unwrap();
    let invalid_topology_report = process_until_population_settled(
        &mut invalid_topology_world,
        &mut invalid_topology_context,
        &mut trace,
    );
    invalid_topology_world.time = invalid_topology_before.time;
    assert_eq!(invalid_topology_report.failed, 1);
    assert_eq!(invalid_topology_world, invalid_topology_before);
    assert!(invalid_topology_context.estate_decisions.is_empty());
}

#[test]
fn population_rejects_conflicting_delivery_and_bounds_pending_queue() {
    let mut context = SimulationContext::new(SimulationSeed(1));
    context.population.policy.event_capacity = 1;
    let first = event(
        10,
        4,
        PopulationEventKind::MoveHome {
            household_id: HouseholdId(1),
            lot_id: LotId(2),
        },
    );
    assert_eq!(
        enqueue_event(&mut context.population, first.clone()),
        Ok(PopulationEnqueueResult::Queued)
    );
    let conflict = event(
        10,
        4,
        PopulationEventKind::MoveHome {
            household_id: HouseholdId(1),
            lot_id: LotId(3),
        },
    );
    assert_eq!(
        enqueue_event(&mut context.population, conflict),
        Err(PopulationEnqueueError::ConflictingEvent(PopulationEventId(
            10
        )))
    );
    let overflow = event(
        11,
        4,
        PopulationEventKind::MoveHome {
            household_id: HouseholdId(1),
            lot_id: LotId(4),
        },
    );
    assert_eq!(
        enqueue_event(&mut context.population, overflow),
        Err(PopulationEnqueueError::CapacityExceeded)
    );
}

#[test]
fn population_does_not_process_future_events_and_records_terminal_failure() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(2));
    let future = event(
        1,
        5,
        PopulationEventKind::Death {
            sim_id: SimId(99),
            cause: DeathCause::Scenario,
            death_tick: Tick(5),
        },
    );
    enqueue_event(&mut context.population, future).unwrap();
    let mut trace = SimulationTrace::default();
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(report.processed, 0);
    assert_eq!(context.population.pending.len(), 1);
    world.time = GameTime::new(Tick(5));
    // UnknownSim is a permanent failure code: terminal on the first attempt
    // (only transient LifecycleRejected blocks retry).
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(report.processed, 1);
    assert_eq!(report.retried, 0);
    assert_eq!(report.failed, 1);
    assert!(context.population.pending.is_empty());
    assert!(context.population.retry_attempts.is_empty());
    assert_eq!(
        context.population.failed[&PopulationEventId(1)].code,
        PopulationFailureCode::UnknownSim
    );
    assert_eq!(world.sims.len(), 1);
}

#[test]
fn population_move_home_rolls_back_when_household_invariants_fail() {
    let mut world = demo_world();
    world.sims.push(child(2));
    world.sims[1].household = HouseholdId(999);
    let mut context = SimulationContext::new(SimulationSeed(3));
    context.household_homes.insert(HouseholdId(1), LotId(7));
    enqueue_event(
        &mut context.population,
        event(
            1,
            0,
            PopulationEventKind::MoveHome {
                household_id: HouseholdId(1),
                lot_id: LotId(8),
            },
        ),
    )
    .unwrap();
    let mut trace = SimulationTrace::default();
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(report.failed, 1);
    assert_eq!(
        context.household_homes.get(&HouseholdId(1)),
        Some(&LotId(7))
    );
    assert_eq!(
        context.population.failed[&PopulationEventId(1)].code,
        PopulationFailureCode::UnsupportedTransition
    );
}

#[test]
fn population_enforces_active_sim_bound_before_birth_mutation() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(5));
    context.population.policy.max_active_sims = Some(1);
    enqueue_event(
        &mut context.population,
        event(
            1,
            0,
            PopulationEventKind::Birth {
                sim: child(2),
                birth_tick: Tick(0),
                parents: vec![],
            },
        ),
    )
    .unwrap();
    let mut trace = SimulationTrace::default();
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(report.failed, 1);
    assert_eq!(
        context.population.failed[&PopulationEventId(1)].code,
        PopulationFailureCode::PolicyBoundExceeded
    );
    assert_eq!(world.sims.len(), 1);
}

#[test]
fn legacy_move_home_is_rejected_without_mutation() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(6));
    enqueue_event(
        &mut context.population,
        event(
            1,
            0,
            PopulationEventKind::MoveHome {
                household_id: HouseholdId(1),
                lot_id: LotId(8),
            },
        ),
    )
    .unwrap();
    let mut trace = SimulationTrace::default();
    let report = process_due_events_with_known_lots(
        &mut world,
        &mut context,
        &mut trace,
        Some(&BTreeSet::from([LotId(8)])),
    )
    .unwrap();
    assert_eq!(report.failed, 1);
    assert_eq!(context.household_homes.get(&HouseholdId(1)), None);
    assert_eq!(
        context.population.failed[&PopulationEventId(1)].code,
        PopulationFailureCode::UnsupportedTransition
    );
}

#[test]
fn population_deferred_domain_is_a_terminal_typed_failure() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(8));
    enqueue_event(
        &mut context.population,
        event(
            1,
            0,
            PopulationEventKind::Deferred {
                subject_id: SimId(1),
                domain: PopulationDomain::Career,
            },
        ),
    )
    .unwrap();
    let mut trace = SimulationTrace::default();
    process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(
        context.population.failed[&PopulationEventId(1)].code,
        PopulationFailureCode::UnsupportedTransition
    );
}

#[test]
fn scheduler_background_adapter_processes_population_event() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(9));
    enqueue_event(
        &mut context.population,
        event(
            1,
            0,
            PopulationEventKind::Birth {
                sim: child(2),
                birth_tick: Tick(0),
                parents: vec![],
            },
        ),
    )
    .unwrap();
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Background, advance_population_system);
    let mut trace = SimulationTrace::default();
    scheduler.step(&mut world, &mut context, &mut trace);
    assert!(world.sims.iter().any(|sim| sim.id == SimId(2)));
    assert!(context.population.pending.is_empty());
}

#[test]
fn population_validation_rejects_duplicate_ids_across_ledgers() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(10));
    let item = event(
        1,
        0,
        PopulationEventKind::Deferred {
            subject_id: SimId(1),
            domain: PopulationDomain::Story,
        },
    );
    context.population.next_event_id = 2;
    context.population.pending.insert(item.id, item.clone());
    context.population.applied.insert(item.id, item);
    assert_eq!(
        validate_population(&world, &context),
        Err(PopulationInvariantError::InvalidEventId)
    );
    world.time = GameTime::new(Tick(0));
}

#[test]
fn scheduler_adapter_uses_policy_owned_known_lots_for_move_home() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(11));
    context.population.policy.known_lots = Some(BTreeSet::from([LotId(12)]));
    enqueue_event(
        &mut context.population,
        event(
            1,
            0,
            PopulationEventKind::MoveHome {
                household_id: HouseholdId(1),
                lot_id: LotId(12),
            },
        ),
    )
    .unwrap();
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Background, advance_population_system);
    let mut trace = SimulationTrace::default();
    scheduler.step(&mut world, &mut context, &mut trace);
    assert_eq!(context.household_homes.get(&HouseholdId(1)), None);
    assert_eq!(
        context.population.failed[&PopulationEventId(1)].code,
        PopulationFailureCode::UnsupportedTransition
    );
}

#[test]
fn scheduler_adapter_preserves_processing_error_code_in_trace() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(12));
    context.population.policy.applied_capacity = 0;
    enqueue_event(
        &mut context.population,
        event(
            1,
            0,
            PopulationEventKind::Birth {
                sim: child(2),
                birth_tick: Tick(0),
                parents: vec![],
            },
        ),
    )
    .unwrap();
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Background, advance_population_system);
    let mut trace = SimulationTrace::default();
    scheduler.step(&mut world, &mut context, &mut trace);
    assert!(trace
        .events()
        .any(|event| event.name == "population_processing_blocked" && event.value == 1));
    assert!(context
        .population
        .pending
        .contains_key(&PopulationEventId(1)));
}

#[test]
fn population_event_id_allocation_has_typed_exhaustion() {
    let mut state = PopulationState {
        next_event_id: u64::MAX,
        ..PopulationState::default()
    };
    assert_eq!(
        allocate_event_id(&mut state),
        Err(PopulationEventIdError::Exhausted)
    );
    let terminal = event(
        u64::MAX,
        0,
        PopulationEventKind::Deferred {
            subject_id: SimId(1),
            domain: PopulationDomain::Story,
        },
    );
    assert_eq!(
        enqueue_event(&mut state, terminal),
        Err(PopulationEnqueueError::InvalidEvent)
    );
}

#[test]
fn population_move_home_at_epoch_applies_only_for_matching_topology() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(13));
    context.population.policy.known_lots = Some(BTreeSet::from([LotId(20)]));
    context.population.policy.topology_epoch = Some(7);
    enqueue_event(
        &mut context.population,
        event(
            1,
            0,
            PopulationEventKind::MoveHomeAtEpoch {
                household_id: HouseholdId(1),
                lot_id: LotId(20),
                topology_epoch: Some(7),
            },
        ),
    )
    .unwrap();
    let mut trace = SimulationTrace::default();
    process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(
        context.household_homes.get(&HouseholdId(1)),
        Some(&LotId(20))
    );
    assert!(context.population.failed.is_empty());
}

#[test]
fn population_split_household_is_atomic_and_idempotent() {
    let mut world = demo_world();
    world.sims.push(child(2));
    let mut context = SimulationContext::new(SimulationSeed(12));
    context.population.policy.known_lots = Some(BTreeSet::from([LotId(2)]));
    context.population.policy.topology_epoch = Some(7);
    let split = event(
        1,
        0,
        PopulationEventKind::SplitHousehold {
            source_household: HouseholdId(1),
            member_ids: vec![SimId(2)],
            destination_household: HouseholdId(2),
            destination_home: LotId(2),
            topology_epoch: Some(7),
        },
    );
    enqueue_event(&mut context.population, split.clone()).unwrap();
    let mut trace = SimulationTrace::default();

    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(report.applied, 1);
    assert_eq!(household_members(&world, HouseholdId(2)), vec![SimId(2)]);
    assert_eq!(
        context.household_homes.get(&HouseholdId(2)),
        Some(&LotId(2))
    );
    assert_eq!(
        enqueue_event(&mut context.population, split),
        Ok(PopulationEnqueueResult::AlreadyApplied)
    );
}

#[test]
fn population_split_household_rejects_capacity_without_mutation() {
    let mut world = demo_world();
    world.sims.push(child(2));
    let mut context = SimulationContext::new(SimulationSeed(12));
    context.population.policy.known_lots = Some(BTreeSet::from([LotId(2)]));
    context.population.policy.topology_epoch = Some(7);
    context.population.policy.max_households = Some(1);
    let split = event(
        1,
        0,
        PopulationEventKind::SplitHousehold {
            source_household: HouseholdId(1),
            member_ids: vec![SimId(2)],
            destination_household: HouseholdId(2),
            destination_home: LotId(2),
            topology_epoch: Some(7),
        },
    );
    enqueue_event(&mut context.population, split).unwrap();
    let before = world.clone();
    let mut trace = SimulationTrace::default();

    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(report.failed, 1);
    assert_eq!(
        context.population.failed[&PopulationEventId(1)].code,
        PopulationFailureCode::PolicyBoundExceeded
    );
    assert_eq!(world, before);
}

#[test]
fn stale_population_topology_rejects_move_without_mutation() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(14));
    context.population.policy.known_lots = Some(BTreeSet::from([LotId(21)]));
    context.population.policy.topology_epoch = Some(8);
    context.household_homes.insert(HouseholdId(1), LotId(19));
    enqueue_event(
        &mut context.population,
        event(
            1,
            0,
            PopulationEventKind::MoveHomeAtEpoch {
                household_id: HouseholdId(1),
                lot_id: LotId(21),
                topology_epoch: Some(7),
            },
        ),
    )
    .unwrap();
    let mut trace = SimulationTrace::default();
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(report.failed, 1);
    assert_eq!(
        context.household_homes.get(&HouseholdId(1)),
        Some(&LotId(19))
    );
    assert_eq!(
        context.population.failed[&PopulationEventId(1)].code,
        PopulationFailureCode::StaleTopology
    );
}

#[test]
fn topology_epoch_roundtrips_and_legacy_snapshot_defaults() {
    let mut context = SimulationContext::new(SimulationSeed(15));
    context.population.policy.known_lots = Some(BTreeSet::from([LotId(22)]));
    context.population.policy.topology_epoch = Some(9);
    let snapshot = context.snapshot();
    let restored = SimulationContext::from_snapshot(snapshot.clone());
    assert_eq!(restored.population.policy.topology_epoch, Some(9));
    assert_eq!(
        restored.population.policy.known_lots,
        Some(BTreeSet::from([LotId(22)]))
    );
    let mut value = serde_json::to_value(snapshot).unwrap();
    value
        .get_mut("population")
        .and_then(|population| population.get_mut("policy"))
        .and_then(|policy| policy.as_object_mut())
        .unwrap()
        .remove("topology_epoch");
    let legacy: SimulationContextSnapshot = serde_json::from_value(value).unwrap();
    assert_eq!(legacy.population.policy.topology_epoch, None);
}

#[test]
fn legacy_move_home_is_invalidated_when_topology_epoch_is_active() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(16));
    context.population.policy.known_lots = Some(BTreeSet::from([LotId(23)]));
    context.population.policy.topology_epoch = Some(10);
    context.household_homes.insert(HouseholdId(1), LotId(19));
    enqueue_event(
        &mut context.population,
        event(
            1,
            0,
            PopulationEventKind::MoveHome {
                household_id: HouseholdId(1),
                lot_id: LotId(23),
            },
        ),
    )
    .unwrap();
    let mut trace = SimulationTrace::default();
    process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(
        context.household_homes.get(&HouseholdId(1)),
        Some(&LotId(19))
    );
    assert_eq!(
        context.population.failed[&PopulationEventId(1)].code,
        PopulationFailureCode::UnsupportedTransition
    );
}

#[test]
fn topology_epoch_rollback_is_rejected_before_processing() {
    let world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(17));
    context.population.last_topology_epoch = Some(10);
    context.population.policy.topology_epoch = Some(9);
    assert_eq!(
        validate_population(&world, &context),
        Err(PopulationInvariantError::TopologyEpochRollback)
    );
}

#[test]
fn epoch_bound_move_requires_epoch_evidence() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(18));
    context.population.policy.known_lots = Some(BTreeSet::from([LotId(24)]));
    context.population.policy.topology_epoch = Some(11);
    enqueue_event(
        &mut context.population,
        event(
            1,
            0,
            PopulationEventKind::MoveHomeAtEpoch {
                household_id: HouseholdId(1),
                lot_id: LotId(24),
                topology_epoch: None,
            },
        ),
    )
    .unwrap();
    let mut trace = SimulationTrace::default();
    process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(
        context.population.failed[&PopulationEventId(1)].code,
        PopulationFailureCode::MissingTopologyEpoch
    );
    assert!(!context.household_homes.contains_key(&HouseholdId(1)));
}

#[test]
fn population_snapshot_legacy_payload_defaults_state() {
    let context = SimulationContext::new(SimulationSeed(4));
    let mut value = serde_json::to_value(context.snapshot()).unwrap();
    value.as_object_mut().unwrap().remove("population");
    let restored: SimulationContextSnapshot = serde_json::from_value(value).unwrap();
    assert_eq!(restored.population, PopulationState::default());
}

#[test]
fn rejected_enqueue_does_not_advance_event_allocator() {
    let mut state = PopulationState::default();
    state.policy.event_capacity = 1;
    let deferred = |id: u64, due_tick: u64| {
        event(
            id,
            due_tick,
            PopulationEventKind::Deferred {
                subject_id: SimId(1),
                domain: PopulationDomain::Story,
            },
        )
    };

    // Positive control: a freshly queued event advances the allocator.
    assert_eq!(
        enqueue_event(&mut state, deferred(10, 0)),
        Ok(PopulationEnqueueResult::Queued)
    );
    assert_eq!(state.next_event_id, 11);

    // Replays, conflicts, invalid events, and capacity rejections do not.
    assert_eq!(
        enqueue_event(&mut state, deferred(10, 0)),
        Ok(PopulationEnqueueResult::AlreadyQueued)
    );
    assert_eq!(state.next_event_id, 11);
    assert_eq!(
        enqueue_event(&mut state, deferred(10, 1)),
        Err(PopulationEnqueueError::ConflictingEvent(PopulationEventId(
            10
        )))
    );
    assert_eq!(state.next_event_id, 11);
    assert_eq!(
        enqueue_event(&mut state, deferred(99, u64::MAX)),
        Err(PopulationEnqueueError::InvalidEvent)
    );
    assert_eq!(state.next_event_id, 11);
    assert_eq!(
        enqueue_event(&mut state, deferred(u64::MAX, 0)),
        Err(PopulationEnqueueError::InvalidEvent)
    );
    assert_eq!(state.next_event_id, 11);
    assert_eq!(
        enqueue_event(&mut state, deferred(11, 0)),
        Err(PopulationEnqueueError::CapacityExceeded)
    );
    assert_eq!(state.next_event_id, 11);

    // Positive control again: once capacity frees, the next accepted event
    // advances the allocator from the un-consumed id.
    cancel_pending_event(&mut state, PopulationEventId(10)).unwrap();
    assert_eq!(
        enqueue_event(&mut state, deferred(11, 0)),
        Ok(PopulationEnqueueResult::Queued)
    );
    assert_eq!(state.next_event_id, 12);
}

#[test]
fn generated_death_requests_dedupe_by_subject_not_due_tick() {
    let death = |id: u64, due_tick: u64, sim_id: u64, cause: DeathCause, death_tick: u64| {
        event(
            id,
            due_tick,
            PopulationEventKind::Death {
                sim_id: SimId(sim_id),
                cause,
                death_tick: Tick(death_tick),
            },
        )
    };
    let mut state = PopulationState::default();
    assert_eq!(
        enqueue_event(&mut state, death(1, 5, 99, DeathCause::Natural, 5),),
        Ok(PopulationEnqueueResult::Queued)
    );
    assert_eq!(state.next_event_id, 2);

    // Same subject and kind with a different id, due tick, death tick, and
    // cause is a semantic duplicate: no second pending entry and no
    // allocator consumption for the high manual id.
    assert_eq!(
        enqueue_event(&mut state, death(50, 9, 99, DeathCause::Scenario, 9),),
        Ok(PopulationEnqueueResult::AlreadyQueued)
    );
    assert_eq!(state.pending.len(), 1);
    assert_eq!(state.next_event_id, 2);

    // Positive controls: a different subject queues and advances, and a
    // non-Death event for the same subject is unaffected by Death dedupe.
    assert_eq!(
        enqueue_event(&mut state, death(51, 9, 100, DeathCause::Natural, 9),),
        Ok(PopulationEnqueueResult::Queued)
    );
    assert_eq!(state.next_event_id, 52);
    assert_eq!(
        enqueue_event(
            &mut state,
            event(
                52,
                9,
                PopulationEventKind::Deferred {
                    subject_id: SimId(99),
                    domain: PopulationDomain::Story,
                },
            ),
        ),
        Ok(PopulationEnqueueResult::Queued)
    );
    assert_eq!(state.next_event_id, 53);
}

#[test]
fn failed_death_dedupes_regeneration_and_other_subjects_still_queue() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(21));
    let death99 = |id: u64, tick: u64| {
        event(
            id,
            tick,
            PopulationEventKind::Death {
                sim_id: SimId(99),
                cause: DeathCause::Natural,
                death_tick: Tick(tick),
            },
        )
    };
    enqueue_event(&mut context.population, death99(1, 0)).unwrap();
    let mut trace = SimulationTrace::default();
    let report = process_until_population_settled(&mut world, &mut context, &mut trace);
    assert_eq!(report.failed, 1);
    assert_eq!(context.population.failed.len(), 1);
    assert_eq!(context.population.next_event_id, 2);

    // Regenerated deaths for the terminally failed subject dedupe against
    // the failed ledger instead of filing a new failure every tick.
    assert_eq!(
        enqueue_event(&mut context.population, death99(77, 99)),
        Ok(PopulationEnqueueResult::AlreadyFailed)
    );
    assert_eq!(context.population.failed.len(), 1);
    assert!(context.population.pending.is_empty());
    assert_eq!(context.population.next_event_id, 2);

    // Positive control: another subject's death still queues.
    assert_eq!(
        enqueue_event(
            &mut context.population,
            event(
                78,
                99,
                PopulationEventKind::Death {
                    sim_id: SimId(100),
                    cause: DeathCause::Natural,
                    death_tick: Tick(99),
                },
            ),
        ),
        Ok(PopulationEnqueueResult::Queued)
    );
    assert_eq!(context.population.next_event_id, 79);
}

#[test]
fn failure_capacity_overflow_does_not_halt_other_population_events() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(22));
    context.population.policy.failure_capacity = 1;
    let deferred = |id: u64, subject: u64| {
        event(
            id,
            0,
            PopulationEventKind::Deferred {
                subject_id: SimId(subject),
                domain: PopulationDomain::Story,
            },
        )
    };
    let birth = |id: u64, child_id: u64| {
        event(
            id,
            0,
            PopulationEventKind::Birth {
                sim: child(child_id),
                birth_tick: Tick(0),
                parents: vec![],
            },
        )
    };
    for id in 1..=3 {
        enqueue_event(&mut context.population, deferred(id, id)).unwrap();
    }
    enqueue_event(&mut context.population, birth(4, 2)).unwrap();
    let mut trace = SimulationTrace::default();

    // Before the fix this returned FailureCapacityExceeded and re-queued
    // the overflowing event forever; now it returns a report, stores one
    // failure, drops the other two with diagnostics, and applies the birth.
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(report.processed, 4);
    assert_eq!(report.applied, 1);
    assert_eq!(report.failed, 3);
    assert_eq!(report.failed_overflow, 2);
    assert_eq!(report.retried, 0);
    assert_eq!(context.population.failed.len(), 1);
    assert!(context.population.pending.is_empty());
    assert!(world.sims.iter().any(|sim| sim.id == SimId(2)));
    assert_eq!(
        trace
            .events()
            .filter(|event| event.name == "population_failure_capacity_exceeded")
            .count(),
        2
    );

    // Negative control against permanent halt: a later failure/birth round
    // still processes (the overflow drops again) instead of erroring.
    enqueue_event(&mut context.population, deferred(5, 5)).unwrap();
    enqueue_event(&mut context.population, birth(6, 3)).unwrap();
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(report.applied, 1);
    assert_eq!(report.failed, 1);
    assert_eq!(report.failed_overflow, 1);
    assert_eq!(context.population.failed.len(), 1);
    assert!(world.sims.iter().any(|sim| sim.id == SimId(3)));
}

#[test]
fn transient_death_failure_succeeds_on_bounded_retry() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(23));
    context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    context.work_schedules.insert(
        ScheduleId(1),
        WorkSchedule {
            id: ScheduleId(1),
            sim_id: SimId(1),
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
            start_tick: Tick(0),
            completion_tick: Tick(10),
            status: WorkStatus::Scheduled,
        },
    );
    enqueue_event(
        &mut context.population,
        event(
            1,
            0,
            PopulationEventKind::Death {
                sim_id: SimId(1),
                cause: DeathCause::Natural,
                death_tick: Tick(0),
            },
        ),
    )
    .unwrap();
    let mut trace = SimulationTrace::default();
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(report.retried, 1);
    assert_eq!(report.failed, 0);
    assert!(world.sims.iter().any(|sim| sim.id == SimId(1)));

    // The blocking condition clears before the backoff elapses; the same
    // pending event then applies on retry with no failure recorded.
    context.work_schedules.remove(&ScheduleId(1));
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(report.processed, 0);
    world.time = GameTime::new(Tick(1));
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(report.applied, 1);
    assert_eq!(report.failed, 0);
    assert!(context.population.failed.is_empty());
    assert!(context.population.retry_attempts.is_empty());
    assert!(!world.sims.iter().any(|sim| sim.id == SimId(1)));
}

#[test]
fn permanent_invalid_death_tick_is_terminal_not_retried() {
    // TASK-109: a death_tick before the Sim's birth tick is permanent. It
    // must reach a terminal failed disposition instead of churning pending
    // forever with backoff.
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(30));
    context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: Tick(100),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    enqueue_event(
        &mut context.population,
        event(
            1,
            0,
            PopulationEventKind::Death {
                sim_id: SimId(1),
                cause: DeathCause::Natural,
                death_tick: Tick(0),
            },
        ),
    )
    .unwrap();
    let mut trace = SimulationTrace::default();
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();

    assert_eq!(report.retried, 0);
    assert_eq!(report.failed, 1);
    assert_eq!(
        context.population.failed[&PopulationEventId(1)].code,
        PopulationFailureCode::InvalidEvent
    );
    assert!(context.population.retry_attempts.is_empty());
    assert!(context.population.pending.is_empty());
    assert!(world.sims.iter().any(|sim| sim.id == SimId(1)));
}

#[test]
fn long_transient_death_block_retries_until_clear_and_applies() {
    // TASK-105 N1 regression: a death blocked longer than the former
    // three-attempt budget must not be permanently lost. It stays pending
    // with capped exponential backoff and applies once the block clears.
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(29));
    context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    context.work_schedules.insert(
        ScheduleId(1),
        WorkSchedule {
            id: ScheduleId(1),
            sim_id: SimId(1),
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
            start_tick: Tick(0),
            completion_tick: Tick(10),
            status: WorkStatus::Scheduled,
        },
    );
    enqueue_event(
        &mut context.population,
        event(
            1,
            0,
            PopulationEventKind::Death {
                sim_id: SimId(1),
                cause: DeathCause::Natural,
                death_tick: Tick(0),
            },
        ),
    )
    .unwrap();
    let mut trace = SimulationTrace::default();
    // Drive 30 ticks: backoff attempts fire at ticks 0, 1, 3, 7, 15 — well
    // past the former terminal attempt budget.
    for tick in 0..30u64 {
        world.time = GameTime::new(Tick(tick));
        let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();
        assert_eq!(
            report.failed, 0,
            "transient block must not fail at tick {tick}"
        );
        assert_eq!(report.applied, 0);
    }
    assert!(world.sims.iter().any(|sim| sim.id == SimId(1)));
    assert_eq!(context.population.pending.len(), 1);
    assert!(context.population.failed.is_empty());
    let attempts = context
        .population
        .retry_attempts
        .get(&PopulationEventId(1))
        .copied()
        .unwrap_or(0);
    assert!(attempts >= 5, "expected >=5 attempts, got {attempts}");
    // A fresh generated death dedupes against the pending retry instead of
    // refiling.
    assert_eq!(
        enqueue_event(
            &mut context.population,
            event(
                2,
                30,
                PopulationEventKind::Death {
                    sim_id: SimId(1),
                    cause: DeathCause::Natural,
                    death_tick: Tick(30),
                },
            ),
        ),
        Ok(PopulationEnqueueResult::AlreadyQueued)
    );

    // Block clears; the pending death applies at its backed-off due tick.
    context.work_schedules.remove(&ScheduleId(1));
    world.time = GameTime::new(Tick(31));
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(report.applied, 1);
    assert_eq!(report.failed, 0);
    assert!(!world.sims.iter().any(|sim| sim.id == SimId(1)));
    assert!(context.population.failed.is_empty());
    assert!(context.population.retry_attempts.is_empty());
    assert!(validate_population(&world, &context).is_ok());
}

#[test]
fn cancel_and_supersede_stale_pending_events_unblock_validation() {
    let lots = BTreeSet::from([LotId(20)]);
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(24));
    context.population.policy.known_lots = Some(lots.clone());
    context.population.policy.topology_epoch = Some(7);
    let move_home = |id: u64, epoch: Option<u64>| {
        event(
            id,
            0,
            PopulationEventKind::MoveHomeAtEpoch {
                household_id: HouseholdId(1),
                lot_id: LotId(20),
                topology_epoch: epoch,
            },
        )
    };
    enqueue_event(&mut context.population, move_home(1, Some(7))).unwrap();
    assert_eq!(
        validate_population_with_known_lots(&world, &context, Some(&lots)),
        Ok(())
    );

    // Positive control above; now the pending payload goes stale when the
    // topology epoch advances, which previously blocked save forever.
    context.population.policy.topology_epoch = Some(8);
    assert_eq!(
        validate_population_with_known_lots(&world, &context, Some(&lots)),
        Err(PopulationInvariantError::InvalidEventPayload)
    );

    let cancelled = cancel_pending_event(&mut context.population, PopulationEventId(1)).unwrap();
    assert_eq!(
        cancelled.disposition,
        PopulationCancellationDisposition::Cancelled
    );
    assert_eq!(cancelled.event, move_home(1, Some(7)));
    assert!(context.population.pending.is_empty());
    assert_eq!(
        validate_population_with_known_lots(&world, &context, Some(&lots)),
        Ok(())
    );

    // Negative controls: re-cancelling and id reuse are refused without
    // consuming the allocator or resurrecting the event.
    assert_eq!(
        cancel_pending_event(&mut context.population, PopulationEventId(1)),
        Err(PopulationCancelError::ConflictingEvent(PopulationEventId(
            1
        )))
    );
    assert_eq!(
        enqueue_event(&mut context.population, move_home(1, Some(8))),
        Err(PopulationEnqueueError::ConflictingEvent(PopulationEventId(
            1
        )))
    );
    assert_eq!(context.population.next_event_id, 2);
    assert!(context.population.pending.is_empty());

    // Supersede: a stale pending event is replaced atomically. Invalid
    // replacements roll back and leave the old event pending.
    enqueue_event(&mut context.population, move_home(4, Some(7))).unwrap();
    let invalid_replacement = event(
        9,
        u64::MAX,
        PopulationEventKind::MoveHomeAtEpoch {
            household_id: HouseholdId(1),
            lot_id: LotId(20),
            topology_epoch: Some(8),
        },
    );
    assert_eq!(
        supersede_pending_event(
            &mut context.population,
            PopulationEventId(4),
            invalid_replacement,
        ),
        Err(PopulationSupersedeError::Enqueue(
            PopulationEnqueueError::InvalidEvent
        ))
    );
    assert!(context
        .population
        .pending
        .contains_key(&PopulationEventId(4)));
    assert_eq!(context.population.cancelled.len(), 1);
    assert_eq!(context.population.next_event_id, 5);

    let superseded = supersede_pending_event(
        &mut context.population,
        PopulationEventId(4),
        move_home(5, Some(8)),
    )
    .unwrap();
    assert_eq!(
        superseded.disposition,
        PopulationCancellationDisposition::SupersededBy(PopulationEventId(5))
    );
    assert!(!context
        .population
        .pending
        .contains_key(&PopulationEventId(4)));
    assert!(context
        .population
        .pending
        .contains_key(&PopulationEventId(5)));
    assert_eq!(context.population.cancelled.len(), 2);
    assert_eq!(
        validate_population_with_known_lots(&world, &context, Some(&lots)),
        Ok(())
    );

    // The replacement applies normally; applied events cannot be cancelled.
    let mut trace = SimulationTrace::default();
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(report.applied, 1);
    assert_eq!(
        context.household_homes.get(&HouseholdId(1)),
        Some(&LotId(20))
    );
    assert_eq!(
        cancel_pending_event(&mut context.population, PopulationEventId(5)),
        Err(PopulationCancelError::NotPending(PopulationEventId(5)))
    );
    assert!(context
        .population
        .applied
        .contains_key(&PopulationEventId(5)));
}

#[test]
fn population_snapshot_roundtrips_cancelled_and_retry_state() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(25));
    // Transiently blocked death (active scheduled work) so the first attempt
    // retries and leaves observable retry state to roundtrip.
    context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    context.work_schedules.insert(
        ScheduleId(1),
        WorkSchedule {
            id: ScheduleId(1),
            sim_id: SimId(1),
            career_id: CareerId(1),
            work_unit_id: WorkUnitId(1),
            start_tick: Tick(0),
            completion_tick: Tick(10),
            status: WorkStatus::Scheduled,
        },
    );
    enqueue_event(
        &mut context.population,
        event(
            1,
            0,
            PopulationEventKind::Death {
                sim_id: SimId(1),
                cause: DeathCause::Natural,
                death_tick: Tick(0),
            },
        ),
    )
    .unwrap();
    enqueue_event(
        &mut context.population,
        event(
            2,
            0,
            PopulationEventKind::Deferred {
                subject_id: SimId(1),
                domain: PopulationDomain::Story,
            },
        ),
    )
    .unwrap();
    cancel_pending_event(&mut context.population, PopulationEventId(2)).unwrap();
    let mut trace = SimulationTrace::default();
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(report.retried, 1);

    let restored = SimulationContext::from_snapshot(context.snapshot());
    assert_eq!(restored.population.cancelled, context.population.cancelled);
    assert_eq!(
        restored.population.retry_attempts,
        context.population.retry_attempts
    );
    assert_eq!(restored.population.pending, context.population.pending);

    // Legacy payloads without the additive fields default to empty state.
    let mut value = serde_json::to_value(context.snapshot()).unwrap();
    let population = value
        .get_mut("population")
        .and_then(|population| population.as_object_mut())
        .unwrap();
    population.remove("cancelled");
    population.remove("retry_attempts");
    let legacy: SimulationContextSnapshot = serde_json::from_value(value).unwrap();
    assert!(legacy.population.cancelled.is_empty());
    assert!(legacy.population.retry_attempts.is_empty());
    assert_eq!(legacy.population.pending.len(), 1);
}

#[test]
fn next_sim_id_avoids_active_and_historical_ids_without_mutating() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(7));
    assert_eq!(next_sim_id(&world, &context), Some(SimId(2)));

    context.lifecycle.records.insert(
        SimId(5),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: Some(Tick(0)),
            death_cause: Some(DeathCause::Natural),
        },
    );
    assert_eq!(next_sim_id(&world, &context), Some(SimId(6)));

    context.population.next_sim_id = 9;
    assert_eq!(next_sim_id(&world, &context), Some(SimId(9)));
    assert_eq!(context.population.next_sim_id, 9);
    world.sims.push(child(9));
    assert_eq!(next_sim_id(&world, &context), Some(SimId(10)));
}
