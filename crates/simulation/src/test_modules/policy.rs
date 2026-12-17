use super::*;

fn career_config() -> AutonomousPolicyConfig {
    AutonomousPolicyConfig {
        enabled_stages: [AutonomousPolicyStage::Career].into_iter().collect(),
        ..AutonomousPolicyConfig::default()
    }
}

fn career_request(sim_id: u64, due_tick: u64) -> AutonomousPolicyRequest {
    AutonomousPolicyRequest {
        stage: AutonomousPolicyStage::Career,
        due_tick: Tick(due_tick),
        kind: PopulationEventKind::Deferred {
            subject_id: SimId(sim_id),
            domain: PopulationDomain::Career,
        },
    }
}

fn relationship_request(sim_id: u64, due_tick: u64) -> AutonomousPolicyRequest {
    AutonomousPolicyRequest {
        stage: AutonomousPolicyStage::Relationship,
        due_tick: Tick(due_tick),
        kind: PopulationEventKind::Deferred {
            subject_id: SimId(sim_id),
            domain: PopulationDomain::Social,
        },
    }
}

#[test]
fn policy_plan_is_stable_and_excludes_terminal_lifecycle_records() {
    let mut world = demo_world();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(7));
    context.lifecycle.records.insert(
        SimId(2),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: Some(Tick(1)),
            death_cause: Some(DeathCause::Scenario),
        },
    );
    let config = career_config();

    let first = build_autonomous_policy_plan(&world, &context, &config);
    let second = build_autonomous_policy_plan(&world, &context, &config);

    assert_eq!(first, second);
    assert_eq!(first.candidates[&AutonomousPolicyStage::Career], [SimId(1)]);
    assert_eq!(first.candidates_considered, 1);
}

#[test]
fn policy_plan_filters_explicit_newborn_but_keeps_legacy_and_adult_candidates() {
    let mut world = demo_world();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    world.sims.push(Sim {
        id: SimId(3),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    world.time = GameTime::new(Tick(10));
    let mut context = SimulationContext::new(SimulationSeed(10));
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 10,
        elder_ticks: 20,
    };
    context.lifecycle.records.insert(
        SimId(2),
        SimLifecycle {
            birth_tick: Tick(1),
            stage: LifeStage::Newborn,
            death_tick: None,
            death_cause: None,
        },
    );
    context.lifecycle.records.insert(
        SimId(3),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    let config = AutonomousPolicyConfig {
        enabled_stages: [AutonomousPolicyStage::Career, AutonomousPolicyStage::Birth]
            .into_iter()
            .collect(),
        ..AutonomousPolicyConfig::default()
    };

    let plan = build_autonomous_policy_plan(&world, &context, &config);

    assert_eq!(
        plan.candidates[&AutonomousPolicyStage::Career],
        [SimId(1), SimId(3)]
    );
    assert_eq!(
        plan.candidates[&AutonomousPolicyStage::Birth],
        [SimId(1), SimId(2), SimId(3)]
    );
}

#[test]
fn policy_executor_allocates_owner_ids_and_suppresses_semantic_duplicates() {
    let world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(8));
    let config = career_config();
    let plan = build_autonomous_policy_plan(&world, &context, &config);
    let request = career_request(1, 0);

    let first = enqueue_autonomous_policy_requests(
        &mut context,
        &config,
        &plan,
        std::slice::from_ref(&request),
    );
    assert_eq!(
        first.outcomes,
        [AutonomousPolicyRequestOutcome::Queued(PopulationEventId(0))]
    );
    assert_eq!(context.population.next_event_id, 1);
    assert!(context.work_assignments.is_empty());

    let second = enqueue_autonomous_policy_requests(
        &mut context,
        &config,
        &plan,
        std::slice::from_ref(&request),
    );
    assert_eq!(
        second.outcomes,
        [AutonomousPolicyRequestOutcome::AlreadyPresent]
    );
    assert_eq!(context.population.next_event_id, 1);
    assert_eq!(context.population.pending.len(), 1);
}

#[test]
fn policy_executor_returns_typed_stage_candidate_and_time_rejections() {
    let world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(9));
    let config = career_config();
    let plan = build_autonomous_policy_plan(&world, &context, &config);
    let requests = [career_request(99, 0), relationship_request(1, 0)];

    let report = enqueue_autonomous_policy_requests(&mut context, &config, &plan, &requests);
    assert_eq!(
        report.outcomes[0],
        AutonomousPolicyRequestOutcome::Rejected(AutonomousPolicyRequestError::CandidateNotInPlan)
    );
    assert_eq!(
        report.outcomes[1],
        AutonomousPolicyRequestOutcome::Rejected(AutonomousPolicyRequestError::DisabledStage)
    );
    assert!(context.population.pending.is_empty());

    let mut past_plan = plan;
    past_plan.tick = Tick(1);
    let report = enqueue_autonomous_policy_requests(
        &mut context,
        &config,
        &past_plan,
        std::slice::from_ref(&career_request(1, 0)),
    );
    assert_eq!(
        report.outcomes[0],
        AutonomousPolicyRequestOutcome::Rejected(AutonomousPolicyRequestError::PastDueTick)
    );
}

#[test]
fn policy_executor_rejects_invalid_stage_event_mapping() {
    let world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(10));
    let config = AutonomousPolicyConfig {
        enabled_stages: [AutonomousPolicyStage::Career].into_iter().collect(),
        ..AutonomousPolicyConfig::default()
    };
    let plan = build_autonomous_policy_plan(&world, &context, &config);
    let request = AutonomousPolicyRequest {
        stage: AutonomousPolicyStage::Career,
        due_tick: Tick(0),
        kind: PopulationEventKind::Deferred {
            subject_id: SimId(1),
            domain: PopulationDomain::Economy,
        },
    };
    let report = enqueue_autonomous_policy_requests(&mut context, &config, &plan, &[request]);
    assert_eq!(
        report.outcomes[0],
        AutonomousPolicyRequestOutcome::Rejected(AutonomousPolicyRequestError::InvalidStageEvent)
    );
}

#[test]
fn policy_executor_applies_request_budget_before_iterating_requests() {
    let world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(11));
    let mut config = career_config();
    config.max_requests_per_step = 1;
    let plan = build_autonomous_policy_plan(&world, &context, &config);
    let requests = [career_request(1, 0), career_request(1, 1)];

    let report = enqueue_autonomous_policy_requests(&mut context, &config, &plan, &requests);
    assert_eq!(report.requests_considered, 1);
    assert_eq!(report.queued, 1);
    assert_eq!(context.population.pending.len(), 1);
}

#[test]
fn scheduler_policy_adapter_reports_requests_without_mutating_domain_state() {
    let mut world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(12));
    let config = career_config();
    context.autonomous_policy = config;
    let request = career_request(1, world.time.tick.0);
    queue_autonomous_policy_request(&mut context, request).unwrap();
    queue_autonomous_policy_request(
        &mut context,
        AutonomousPolicyRequest {
            stage: AutonomousPolicyStage::Career,
            due_tick: world.time.tick,
            kind: PopulationEventKind::Deferred {
                subject_id: SimId(999),
                domain: PopulationDomain::Career,
            },
        },
    )
    .unwrap();
    let mut trace = SimulationTrace::default();

    advance_autonomous_policy_system(&mut world, &mut context, &mut trace);
    assert_eq!(context.population.pending.len(), 1);
    assert!(context.autonomous_policy_requests.is_empty());
    assert!(context.work_assignments.is_empty());
    let trace_events = trace.events().collect::<Vec<_>>();
    assert_eq!(trace_events.len(), 5);
    assert_eq!(trace_events[0].name, "autonomous_policy_queued");
    assert_eq!(trace_events[0].value, 1);
    assert_eq!(trace_events[2].name, "autonomous_policy_rejected");
    assert_eq!(trace_events[2].value, 1);
    assert_eq!(
        trace_events[4].name,
        "autonomous_policy_rejected_candidate_not_in_plan"
    );
    assert_eq!(trace_events[4].value, 1);
}

#[test]
fn policy_plan_applies_candidate_budget_before_collecting_candidates() {
    let mut world = demo_world();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let context = SimulationContext::new(SimulationSeed(13));
    let mut config = career_config();
    config.max_candidates_per_stage = 1;

    let plan = build_autonomous_policy_plan(&world, &context, &config);
    assert_eq!(plan.candidates[&AutonomousPolicyStage::Career], [SimId(1)]);
    assert_eq!(plan.candidates_considered, 1);
}

#[test]
fn policy_executor_reports_over_budget_requests_as_typed_capacity() {
    let world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(14));
    let mut config = career_config();
    config.max_requests_per_step = 1;
    let plan = build_autonomous_policy_plan(&world, &context, &config);
    let requests = [career_request(1, 0), career_request(1, 1)];

    let report = enqueue_autonomous_policy_requests(&mut context, &config, &plan, &requests);
    assert_eq!(report.budget_exceeded, 1);
    assert_eq!(report.rejected, 1);
    assert_eq!(
        report.outcomes.last(),
        Some(&AutonomousPolicyRequestOutcome::Rejected(
            AutonomousPolicyRequestError::RequestBudgetExceeded
        ))
    );
    assert_eq!(context.population.pending.len(), 1);
}

#[test]
fn policy_birth_requires_all_declared_parents_in_the_bounded_plan() {
    let mut world = demo_world();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(15));
    let config = AutonomousPolicyConfig {
        enabled_stages: [AutonomousPolicyStage::Birth].into_iter().collect(),
        ..AutonomousPolicyConfig::default()
    };
    let plan = build_autonomous_policy_plan(&world, &context, &config);
    let newborn = |parents| AutonomousPolicyRequest {
        stage: AutonomousPolicyStage::Birth,
        due_tick: Tick(0),
        kind: PopulationEventKind::Birth {
            sim: Sim {
                id: SimId(3),
                household: HouseholdId(1),
                hunger: Motive::default(),
                social_need: Motive::default(),
                actions: ActionQueue::new(),
                next_action_id: 1,
            },
            birth_tick: Tick(0),
            parents,
        },
    };
    let rejected = enqueue_autonomous_policy_requests(
        &mut context,
        &config,
        &plan,
        std::slice::from_ref(&newborn(vec![SimId(1), SimId(99)])),
    );
    assert_eq!(
        rejected.outcomes[0],
        AutonomousPolicyRequestOutcome::Rejected(AutonomousPolicyRequestError::CandidateNotInPlan)
    );
    let accepted = enqueue_autonomous_policy_requests(
        &mut context,
        &config,
        &plan,
        std::slice::from_ref(&newborn(vec![SimId(1), SimId(2)])),
    );
    assert_eq!(accepted.queued, 1);
}

#[test]
fn generic_birth_rejects_explicit_newborn_parent_before_mutation() {
    let mut world = demo_world();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(17));
    context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Newborn,
            death_tick: None,
            death_cause: None,
        },
    );
    context.lifecycle.records.insert(
        SimId(2),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    let event = PopulationEvent {
        id: PopulationEventId(0),
        due_tick: Tick(0),
        kind: PopulationEventKind::Birth {
            sim: Sim {
                id: SimId(3),
                household: HouseholdId(1),
                hunger: Motive::default(),
                social_need: Motive::default(),
                actions: ActionQueue::new(),
                next_action_id: 1,
            },
            birth_tick: Tick(0),
            parents: vec![SimId(1), SimId(2)],
        },
    };
    enqueue_event(&mut context.population, event).unwrap();
    let world_before = world.clone();
    let lifecycle_before = context.lifecycle.clone();
    let genealogy_before = context.genealogy.clone();
    let mut trace = SimulationTrace::default();

    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();

    assert_eq!(report.applied, 0);
    assert_eq!(report.failed, 1);
    assert_eq!(
        context.population.failed[&PopulationEventId(0)].code,
        PopulationFailureCode::Ineligible
    );
    assert_eq!(world, world_before);
    assert_eq!(context.lifecycle, lifecycle_before);
    assert_eq!(context.genealogy, genealogy_before);
    assert!(context.population.pending.is_empty());
}

#[test]
fn policy_config_and_pending_requests_roundtrip_additively() {
    let mut context = SimulationContext::new(SimulationSeed(16));
    context.autonomous_policy = career_config();
    queue_autonomous_policy_request(&mut context, career_request(1, 4)).unwrap();

    let restored = SimulationContext::from_snapshot(context.snapshot());
    assert_eq!(restored.autonomous_policy, career_config());
    assert_eq!(restored.autonomous_policy_requests.len(), 1);
    assert_eq!(restored.autonomous_policy_requests[0], career_request(1, 4));
}

#[test]
fn autonomous_birth_selects_sorted_adult_positive_same_household_pair() {
    let mut world = demo_world();
    world.time.tick = Tick(10);
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(36));
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 0,
        elder_ticks: u64::MAX,
    };
    for id in [SimId(1), SimId(2)] {
        context.lifecycle.records.insert(
            id,
            SimLifecycle {
                birth_tick: Tick(0),
                stage: LifeStage::Adult,
                death_tick: None,
                death_cause: None,
            },
        );
    }
    context.relationships.insert(
        RelationshipKey::new(SimId(1), SimId(2)).unwrap(),
        RelationshipState {
            affinity: SOCIAL_POSITIVE_THRESHOLD,
            ..RelationshipState::default()
        },
    );
    context
        .autonomous_policy
        .enabled_stages
        .insert(AutonomousPolicyStage::Birth);

    let requests = build_autonomous_birth_requests(&world, &context);
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].kind,
        PopulationEventKind::BirthRequest {
            parents: vec![SimId(1), SimId(2)],
            household_id: HouseholdId(1),
            birth_tick: Tick(10),
        }
    );
}

#[test]
fn birth_policy_skips_requests_that_capacity_guards_would_reject() {
    let mut world = demo_world();
    world.time.tick = Tick(10);
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(36));
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 0,
        elder_ticks: u64::MAX,
    };
    for id in [SimId(1), SimId(2)] {
        context.lifecycle.records.insert(
            id,
            SimLifecycle {
                birth_tick: Tick(0),
                stage: LifeStage::Adult,
                death_tick: None,
                death_cause: None,
            },
        );
    }
    context.relationships.insert(
        RelationshipKey::new(SimId(1), SimId(2)).unwrap(),
        RelationshipState {
            affinity: SOCIAL_POSITIVE_THRESHOLD,
            ..RelationshipState::default()
        },
    );
    context
        .autonomous_policy
        .enabled_stages
        .insert(AutonomousPolicyStage::Birth);

    // Control: no capacity limit -> one request.
    assert_eq!(build_autonomous_birth_requests(&world, &context).len(), 1);

    // Active-Sim cap reached: a birth would exceed it, so no request is
    // produced (the population owner would reject it deterministically).
    context.population.policy.max_active_sims = Some(world.sims.len());
    assert!(build_autonomous_birth_requests(&world, &context).is_empty());
    context.population.policy.max_active_sims = Some(world.sims.len() + 1);
    assert_eq!(build_autonomous_birth_requests(&world, &context).len(), 1);
    context.population.policy.max_active_sims = None;

    // Household-member cap reached for the parents' household.
    context.autonomous_birth.max_household_members = Some(2);
    assert!(build_autonomous_birth_requests(&world, &context).is_empty());
    context.autonomous_birth.max_household_members = Some(3);
    assert_eq!(build_autonomous_birth_requests(&world, &context).len(), 1);
}

#[test]
fn birth_policy_reserves_capacity_across_a_batch() {
    // Two positive pairs in one household must not both be emitted when only
    // one birth fits the configured cap (review finding on the per-request
    // pre-check).
    let mut world = demo_world();
    world.time.tick = Tick(10);
    for id in [2, 3] {
        world.sims.push(Sim {
            id: SimId(id),
            household: HouseholdId(1),
            hunger: Motive::default(),
            social_need: Motive::default(),
            actions: ActionQueue::new(),
            next_action_id: 1,
        });
    }
    let mut context = SimulationContext::new(SimulationSeed(37));
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 0,
        elder_ticks: u64::MAX,
    };
    for id in [SimId(1), SimId(2), SimId(3)] {
        context.lifecycle.records.insert(
            id,
            SimLifecycle {
                birth_tick: Tick(0),
                stage: LifeStage::Adult,
                death_tick: None,
                death_cause: None,
            },
        );
    }
    for pair in [(SimId(1), SimId(2)), (SimId(1), SimId(3))] {
        context.relationships.insert(
            RelationshipKey::new(pair.0, pair.1).unwrap(),
            RelationshipState {
                affinity: SOCIAL_POSITIVE_THRESHOLD,
                ..RelationshipState::default()
            },
        );
    }
    context
        .autonomous_policy
        .enabled_stages
        .insert(AutonomousPolicyStage::Birth);

    context.population.policy.max_active_sims = Some(world.sims.len() + 1);
    assert_eq!(build_autonomous_birth_requests(&world, &context).len(), 1);
    context.population.policy.max_active_sims = Some(world.sims.len() + 2);
    assert_eq!(build_autonomous_birth_requests(&world, &context).len(), 2);

    context.population.policy.max_active_sims = None;
    context.autonomous_birth.max_household_members = Some(world.sims.len() + 1);
    assert_eq!(build_autonomous_birth_requests(&world, &context).len(), 1);
}

#[test]
fn autonomous_mortality_selects_sorted_elders_with_a_bounded_budget() {
    let mut world = demo_world();
    world.time.tick = Tick(20);
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    world.sims.push(Sim {
        id: SimId(3),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(57));
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 0,
        elder_ticks: 10,
    };
    for id in [SimId(1), SimId(2), SimId(3)] {
        context.lifecycle.records.insert(
            id,
            SimLifecycle {
                birth_tick: if id == SimId(3) { Tick(15) } else { Tick(0) },
                stage: if id == SimId(3) {
                    LifeStage::Adult
                } else {
                    LifeStage::Elder
                },
                death_tick: None,
                death_cause: None,
            },
        );
    }
    context.autonomous_mortality.max_deaths_per_step = 1;
    context
        .autonomous_policy
        .enabled_stages
        .insert(AutonomousPolicyStage::Mortality);

    let plan = build_autonomous_policy_plan(&world, &context, &context.autonomous_policy.clone());
    assert_eq!(
        plan.candidates[&AutonomousPolicyStage::Mortality],
        [SimId(1), SimId(2)]
    );
    let requests = build_autonomous_mortality_requests(&world, &context);
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].kind,
        PopulationEventKind::Death {
            sim_id: SimId(1),
            cause: DeathCause::Natural,
            death_tick: Tick(20),
        }
    );
}

#[test]
fn autonomous_mortality_selects_sorted_elders_despite_non_canonical_world_order() {
    // TASK-111: this test previously inserted SimId(0) before SimId(1) --
    // already canonical -- and relied on the stage filter at tick 0, so it
    // proved neither non-canonical handling nor mortality. The builders now
    // sort by SimId (M-S-05); verify that a genuinely reversed stored order
    // selects the lowest elder id deterministically.
    let mut world = demo_world();
    world.time.tick = Tick(20);
    world.sims.insert(
        0,
        Sim {
            id: SimId(2),
            household: HouseholdId(1),
            hunger: Motive::default(),
            social_need: Motive::default(),
            actions: ActionQueue::new(),
            next_action_id: 1,
        },
    );
    assert_eq!(
        world.sims.iter().map(|sim| sim.id).collect::<Vec<_>>(),
        vec![SimId(2), SimId(1)]
    );
    let mut context = SimulationContext::new(SimulationSeed(59));
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 0,
        elder_ticks: 5,
    };
    for sim_id in [SimId(1), SimId(2)] {
        context.lifecycle.records.insert(
            sim_id,
            SimLifecycle {
                birth_tick: Tick(0),
                stage: LifeStage::Elder,
                death_tick: None,
                death_cause: None,
            },
        );
    }
    context.autonomous_mortality.max_deaths_per_step = 1;
    context
        .autonomous_policy
        .enabled_stages
        .insert(AutonomousPolicyStage::Mortality);

    let requests = build_autonomous_mortality_requests(&world, &context);
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].kind,
        PopulationEventKind::Death {
            sim_id: SimId(1),
            cause: DeathCause::Natural,
            death_tick: Tick(20),
        }
    );
}

#[test]
fn autonomous_mortality_commits_death_through_estate_and_lifecycle() {
    let mut world = demo_world();
    world.time.tick = Tick(10);
    let mut context = SimulationContext::new(SimulationSeed(58));
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 0,
        elder_ticks: 5,
    };
    context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Elder,
            death_tick: None,
            death_cause: None,
        },
    );
    context
        .autonomous_policy
        .enabled_stages
        .insert(AutonomousPolicyStage::Mortality);
    let mut trace = SimulationTrace::default();

    advance_autonomous_policy_system(&mut world, &mut context, &mut trace);
    assert_eq!(context.population.pending.len(), 1);
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();

    assert_eq!(report.applied, 1);
    assert!(world.sims.is_empty());
    assert_eq!(
        context.lifecycle.records[&SimId(1)].death_cause,
        Some(DeathCause::Natural)
    );
    assert_eq!(
        context.estate_decisions[&SimId(1)].disposition,
        EstateDisposition::RetainEmptyHousehold
    );
    assert!(context.population.failed.is_empty());
}

#[test]
fn autonomous_birth_applies_canonically_with_fresh_id_and_genealogy() {
    let mut world = demo_world();
    world.time.tick = Tick(10);
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(37));
    context.lifecycle.policy.newborn_ticks = 0;
    for id in [SimId(1), SimId(2)] {
        context.lifecycle.records.insert(
            id,
            SimLifecycle {
                birth_tick: Tick(0),
                stage: LifeStage::Adult,
                death_tick: None,
                death_cause: None,
            },
        );
    }
    context.relationships.insert(
        RelationshipKey::new(SimId(1), SimId(2)).unwrap(),
        RelationshipState {
            affinity: SOCIAL_POSITIVE_THRESHOLD,
            ..RelationshipState::default()
        },
    );
    context
        .autonomous_policy
        .enabled_stages
        .insert(AutonomousPolicyStage::Birth);
    context.population.policy.max_active_sims = Some(3);
    let mut trace = SimulationTrace::default();

    advance_autonomous_policy_system(&mut world, &mut context, &mut trace);
    assert_eq!(context.population.pending.len(), 1);
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();

    assert_eq!(report.applied, 1);
    assert_eq!(world.sims.last().map(|sim| sim.id), Some(SimId(3)));
    assert_eq!(
        world.sims.last().map(|sim| sim.household),
        Some(HouseholdId(1))
    );
    assert_eq!(world.sims.last().map(|sim| sim.next_action_id), Some(1));
    assert_eq!(context.population.next_sim_id, 4);
    assert!(context.genealogy.edges.contains(&GenealogyEdge {
        parent: SimId(1),
        child: SimId(3)
    }));
    assert!(context.genealogy.edges.contains(&GenealogyEdge {
        parent: SimId(2),
        child: SimId(3)
    }));
}

#[test]
fn birth_request_capacity_failure_is_atomic_and_cooldown_suppresses_repeat() {
    let mut world = demo_world();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(38));
    context.population.policy.max_active_sims = Some(2);
    let event = PopulationEvent {
        id: PopulationEventId(0),
        due_tick: Tick(0),
        kind: PopulationEventKind::BirthRequest {
            parents: vec![SimId(1), SimId(2)],
            household_id: HouseholdId(1),
            birth_tick: Tick(0),
        },
    };
    enqueue_event(&mut context.population, event).unwrap();
    let before = world.clone();
    let mut trace = SimulationTrace::default();
    let report = process_due_events(&mut world, &mut context, &mut trace).unwrap();

    assert_eq!(report.failed, 1);
    assert_eq!(world, before);
    assert!(context
        .population
        .failed
        .contains_key(&PopulationEventId(0)));
    assert_eq!(context.population.next_sim_id, 0);
}

#[test]
fn birth_policy_aligns_sorted_candidates_with_generic_budget() {
    let mut world = demo_world();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    world.time.tick = Tick(10);
    let mut context = SimulationContext::new(SimulationSeed(39));
    context.lifecycle.policy.newborn_ticks = 0;
    for id in [SimId(1), SimId(2)] {
        context.lifecycle.records.insert(
            id,
            SimLifecycle {
                birth_tick: Tick(0),
                stage: LifeStage::Adult,
                death_tick: None,
                death_cause: None,
            },
        );
    }
    context.relationships.insert(
        RelationshipKey::new(SimId(1), SimId(2)).unwrap(),
        RelationshipState {
            affinity: SOCIAL_POSITIVE_THRESHOLD,
            ..RelationshipState::default()
        },
    );
    context
        .autonomous_policy
        .enabled_stages
        .insert(AutonomousPolicyStage::Birth);
    context.autonomous_policy.max_candidates_per_stage = 2;
    let mut trace = SimulationTrace::default();
    advance_autonomous_policy_system(&mut world, &mut context, &mut trace);

    assert_eq!(context.population.pending.len(), 1);
    assert!(context.population.pending.values().any(|event| matches!(
        &event.kind,
        PopulationEventKind::BirthRequest { parents, .. }
            if parents == &vec![SimId(1), SimId(2)]
    )));
}

#[test]
fn birth_policy_is_deterministic_for_non_canonical_world_order() {
    // M-S-05: stored order must not silently disable policy; builders sort
    // a borrowed view by SimId, so reversed order yields the canonical plan.
    let mut world = demo_world();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let context = SimulationContext::new(SimulationSeed(42));
    let config = AutonomousPolicyConfig {
        enabled_stages: [AutonomousPolicyStage::Birth].into_iter().collect(),
        ..AutonomousPolicyConfig::default()
    };
    let canonical_plan = build_autonomous_policy_plan(&world, &context, &config);
    let canonical_births = build_autonomous_birth_requests(&world, &context);

    world.sims.swap(0, 1);
    let plan = build_autonomous_policy_plan(&world, &context, &config);
    assert_eq!(plan, canonical_plan);
    assert_eq!(
        build_autonomous_birth_requests(&world, &context),
        canonical_births
    );
}

#[test]
fn birth_request_rechecks_stage_and_relationship_at_apply_time() {
    let mut world = demo_world();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(40));
    context.lifecycle.records.insert(
        SimId(1),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Newborn,
            death_tick: None,
            death_cause: None,
        },
    );
    context.lifecycle.records.insert(
        SimId(2),
        SimLifecycle {
            birth_tick: Tick(0),
            stage: LifeStage::Adult,
            death_tick: None,
            death_cause: None,
        },
    );
    context.relationships.insert(
        RelationshipKey::new(SimId(1), SimId(2)).unwrap(),
        RelationshipState {
            affinity: SOCIAL_POSITIVE_THRESHOLD,
            ..RelationshipState::default()
        },
    );
    enqueue_event(
        &mut context.population,
        PopulationEvent {
            id: PopulationEventId(0),
            due_tick: Tick(0),
            kind: PopulationEventKind::BirthRequest {
                parents: vec![SimId(1), SimId(2)],
                household_id: HouseholdId(1),
                birth_tick: Tick(0),
            },
        },
    )
    .unwrap();
    let before = world.clone();
    let mut trace = SimulationTrace::default();
    process_due_events(&mut world, &mut context, &mut trace).unwrap();

    assert_eq!(world, before);
    assert_eq!(
        context.population.failed[&PopulationEventId(0)].code,
        PopulationFailureCode::Ineligible
    );
}

#[test]
fn successful_birth_records_cooldown_but_failed_birth_does_not() {
    let mut world = demo_world();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    world.time.tick = Tick(10);
    let mut context = SimulationContext::new(SimulationSeed(41));
    context.lifecycle.policy.newborn_ticks = 0;
    for id in [SimId(1), SimId(2)] {
        context.lifecycle.records.insert(
            id,
            SimLifecycle {
                birth_tick: Tick(0),
                stage: LifeStage::Adult,
                death_tick: None,
                death_cause: None,
            },
        );
    }
    context.relationships.insert(
        RelationshipKey::new(SimId(1), SimId(2)).unwrap(),
        RelationshipState {
            affinity: SOCIAL_POSITIVE_THRESHOLD,
            ..RelationshipState::default()
        },
    );
    context.autonomous_birth.cooldown_ticks = 100;
    context.population.policy.max_active_sims = Some(3);
    context
        .autonomous_policy
        .enabled_stages
        .insert(AutonomousPolicyStage::Birth);
    let mut trace = SimulationTrace::default();
    advance_autonomous_policy_system(&mut world, &mut context, &mut trace);
    process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(world.sims.len(), 3);
    assert_eq!(context.autonomous_birth_last.len(), 1);

    context.population.policy.max_active_sims = Some(4);
    world.time.tick = Tick(11);
    enqueue_event(
        &mut context.population,
        PopulationEvent {
            id: PopulationEventId(1),
            due_tick: Tick(11),
            kind: PopulationEventKind::BirthRequest {
                parents: vec![SimId(1), SimId(2)],
                household_id: HouseholdId(1),
                birth_tick: Tick(11),
            },
        },
    )
    .unwrap();
    process_due_events(&mut world, &mut context, &mut trace).unwrap();
    assert_eq!(world.sims.len(), 3);
    assert_eq!(
        context.population.failed[&PopulationEventId(1)].code,
        PopulationFailureCode::PolicyBoundExceeded
    );
}

fn birth_clamp_fixture(
    sim_count: u64,
    positive_pairs: &[(u64, u64)],
    max_parent_candidates: usize,
    max_pairs_per_step: usize,
    max_births_per_step: usize,
    max_candidates_per_stage: usize,
) -> (WorldState, SimulationContext) {
    let world = WorldState {
        time: GameTime::new(Tick(10)),
        sims: (1..=sim_count)
            .map(|id| Sim {
                id: SimId(id),
                household: HouseholdId(1),
                hunger: Motive::default(),
                social_need: Motive::default(),
                actions: ActionQueue::new(),
                next_action_id: 1,
            })
            .collect(),
        households: vec![Household { id: HouseholdId(1) }],
        ..WorldState::default()
    };
    let mut context = SimulationContext::new(SimulationSeed(99));
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 0,
        elder_ticks: u64::MAX,
    };
    for sim in &world.sims {
        context.lifecycle.records.insert(
            sim.id,
            SimLifecycle {
                birth_tick: Tick(0),
                stage: LifeStage::Adult,
                death_tick: None,
                death_cause: None,
            },
        );
    }
    for &(first, second) in positive_pairs {
        context.relationships.insert(
            RelationshipKey::new(SimId(first), SimId(second)).expect("distinct parents"),
            RelationshipState {
                affinity: SOCIAL_POSITIVE_THRESHOLD,
                ..RelationshipState::default()
            },
        );
    }
    context.autonomous_policy.max_candidates_per_stage = max_candidates_per_stage;
    context
        .autonomous_policy
        .enabled_stages
        .insert(AutonomousPolicyStage::Birth);
    context.autonomous_birth = AutonomousBirthConfig {
        max_parent_candidates,
        max_pairs_per_step,
        max_births_per_step,
        cooldown_ticks: 1,
        max_household_members: None,
    };
    (world, context)
}

#[test]
fn autonomous_birth_external_limits_are_clamped_to_canonical_caps() {
    // Generated-request cap: even (1, x) for every x plus (2, 3) yields
    // exactly the policy request capacity, not more.
    let mut abundant_pairs: Vec<(u64, u64)> = (2..=300).map(|second| (1, second)).collect();
    abundant_pairs.push((2, 3));
    let (world, context) = birth_clamp_fixture(
        300,
        &abundant_pairs,
        usize::MAX,
        usize::MAX,
        usize::MAX,
        usize::MAX,
    );
    let requests = build_autonomous_birth_requests(&world, &context);
    assert_eq!(requests.len(), AUTONOMOUS_POLICY_REQUEST_CAPACITY);
    assert_eq!(
        requests.last().map(|request| &request.kind),
        Some(&PopulationEventKind::BirthRequest {
            parents: vec![SimId(2), SimId(3)],
            household_id: HouseholdId(1),
            birth_tick: Tick(10),
        })
    );

    // Candidate-window cap: a pair wholly beyond the examined window is
    // invisible, while the same setup inside the window still works.
    let (world, context) = birth_clamp_fixture(
        300,
        &[(299, 300)],
        usize::MAX,
        usize::MAX,
        usize::MAX,
        usize::MAX,
    );
    assert!(build_autonomous_birth_requests(&world, &context).is_empty());
    let (world, context) = birth_clamp_fixture(
        300,
        &[(1, 2)],
        usize::MAX,
        usize::MAX,
        usize::MAX,
        usize::MAX,
    );
    assert_eq!(build_autonomous_birth_requests(&world, &context).len(), 1);

    // Pair-enumeration cap: the final pair of 100 candidates is the
    // 4_950th considered pair, beyond AUTONOMOUS_BIRTH_PAIR_CAPACITY, so
    // enumeration stops before reaching it.
    let (world, context) = birth_clamp_fixture(
        100,
        &[(99, 100)],
        usize::MAX,
        usize::MAX,
        usize::MAX,
        usize::MAX,
    );
    assert!(build_autonomous_birth_requests(&world, &context).is_empty());
    let (world, context) = birth_clamp_fixture(
        100,
        &[(1, 2)],
        usize::MAX,
        usize::MAX,
        usize::MAX,
        usize::MAX,
    );
    assert_eq!(build_autonomous_birth_requests(&world, &context).len(), 1);

    // Zero pair budget is a legitimate configuration yielding nothing.
    let (world, context) = birth_clamp_fixture(2, &[(1, 2)], usize::MAX, 0, usize::MAX, usize::MAX);
    assert!(build_autonomous_birth_requests(&world, &context).is_empty());
}

#[test]
fn cross_tick_death_duplicate_does_not_consume_event_id() {
    let mut world = demo_world();
    world.time.tick = Tick(20);
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let mut context = SimulationContext::new(SimulationSeed(61));
    context.lifecycle.policy = LifeStagePolicy {
        newborn_ticks: 0,
        elder_ticks: 10,
    };
    for id in [SimId(1), SimId(2)] {
        context.lifecycle.records.insert(
            id,
            SimLifecycle {
                birth_tick: Tick(0),
                stage: LifeStage::Elder,
                death_tick: None,
                death_cause: None,
            },
        );
    }
    let config = AutonomousPolicyConfig {
        enabled_stages: [AutonomousPolicyStage::Mortality].into_iter().collect(),
        ..AutonomousPolicyConfig::default()
    };
    let plan = build_autonomous_policy_plan(&world, &context, &config);
    let death = |sim_id: u64, tick: u64, cause: DeathCause| AutonomousPolicyRequest {
        stage: AutonomousPolicyStage::Mortality,
        due_tick: Tick(tick),
        kind: PopulationEventKind::Death {
            sim_id: SimId(sim_id),
            cause,
            death_tick: Tick(tick),
        },
    };

    let first = enqueue_autonomous_policy_requests(
        &mut context,
        &config,
        &plan,
        std::slice::from_ref(&death(1, 20, DeathCause::Natural)),
    );
    assert_eq!(
        first.outcomes,
        [AutonomousPolicyRequestOutcome::Queued(PopulationEventId(0))]
    );
    assert_eq!(context.population.next_event_id, 1);

    // Cross-tick, cross-cause duplicate for the same subject: already
    // present, and crucially no event id is burned.
    let duplicate = enqueue_autonomous_policy_requests(
        &mut context,
        &config,
        &plan,
        std::slice::from_ref(&death(1, 25, DeathCause::Scenario)),
    );
    assert_eq!(
        duplicate.outcomes,
        [AutonomousPolicyRequestOutcome::AlreadyPresent]
    );
    assert_eq!(context.population.next_event_id, 1);
    assert_eq!(context.population.pending.len(), 1);

    // Positive control: a fresh Death for another subject still allocates
    // the very next id.
    let fresh = enqueue_autonomous_policy_requests(
        &mut context,
        &config,
        &plan,
        std::slice::from_ref(&death(2, 25, DeathCause::Natural)),
    );
    assert_eq!(
        fresh.outcomes,
        [AutonomousPolicyRequestOutcome::Queued(PopulationEventId(1))]
    );
    assert_eq!(context.population.next_event_id, 2);
    assert_eq!(context.population.pending.len(), 2);
}

#[test]
fn policy_capacity_rejection_does_not_consume_event_id() {
    let world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(62));
    let config = career_config();
    let plan = build_autonomous_policy_plan(&world, &context, &config);
    context.population.policy.event_capacity = 0;

    let rejected = enqueue_autonomous_policy_requests(
        &mut context,
        &config,
        &plan,
        std::slice::from_ref(&career_request(1, 0)),
    );
    assert_eq!(
        rejected.outcomes,
        [AutonomousPolicyRequestOutcome::Rejected(
            AutonomousPolicyRequestError::Enqueue(PopulationEnqueueError::CapacityExceeded)
        )]
    );
    assert_eq!(context.population.next_event_id, 0);
    assert!(context.population.pending.is_empty());

    // Positive control: freed capacity queues with the unconsumed id 0.
    context.population.policy.event_capacity = 1;
    let queued = enqueue_autonomous_policy_requests(
        &mut context,
        &config,
        &plan,
        std::slice::from_ref(&career_request(1, 0)),
    );
    assert_eq!(
        queued.outcomes,
        [AutonomousPolicyRequestOutcome::Queued(PopulationEventId(0))]
    );
    assert_eq!(context.population.next_event_id, 1);
}

#[test]
fn policy_builders_are_deterministic_for_non_canonical_sim_order() {
    // M-S-05: reversed stored order must not silently disable policy.
    let mut world = demo_world();
    world.sims.push(Sim {
        id: SimId(2),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    let context = SimulationContext::new(SimulationSeed(7));
    let config = career_config();
    let canonical_plan = build_autonomous_policy_plan(&world, &context, &config);
    assert!(!canonical_plan.candidates.is_empty());
    let canonical_births = build_autonomous_birth_requests(&world, &context);
    let canonical_mortality = build_autonomous_mortality_requests(&world, &context);

    world.sims.reverse();
    let reversed_plan = build_autonomous_policy_plan(&world, &context, &config);
    assert_eq!(reversed_plan, canonical_plan);
    assert_eq!(
        build_autonomous_birth_requests(&world, &context),
        canonical_births
    );
    assert_eq!(
        build_autonomous_mortality_requests(&world, &context),
        canonical_mortality
    );
}
