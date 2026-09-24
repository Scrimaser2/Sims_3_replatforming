use super::*;

fn event(id: u64, due_tick: u64, kind: PopulationEventKind) -> PopulationEvent {
    PopulationEvent {
        id: PopulationEventId(id),
        due_tick: Tick(due_tick),
        kind,
    }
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
    let active_report =
        process_due_events(&mut active_world, &mut active_context, &mut trace).unwrap();
    assert_eq!(active_report.failed, 1);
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
        process_due_events(&mut economy_world, &mut economy_context, &mut trace).unwrap();
    assert_eq!(economy_report.failed, 1);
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
    let pending_income_report = process_due_events(
        &mut pending_income_world,
        &mut pending_income_context,
        &mut trace,
    )
    .unwrap();
    assert_eq!(pending_income_report.failed, 1);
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
    let invalid_topology_report = process_due_events(
        &mut invalid_topology_world,
        &mut invalid_topology_context,
        &mut trace,
    )
    .unwrap();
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
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(report.failed, 1);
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
