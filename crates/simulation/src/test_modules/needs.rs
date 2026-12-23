use super::*;

const VALUES: [f32; 7] = [0.0, 0.001, 0.25, 0.5, 0.75, 0.999, 1.0];
const ELAPSED: [u64; 4] = [0, 1, 10, 10_000];

#[test]
fn each_need_decays_monotonically_and_clamps() {
    for kind in NeedKind::ALL {
        let rate = kind.profile().decay_per_tick;
        for value in VALUES {
            let motive = Motive::new(value, rate, GameTime::new(Tick(0)));
            let mut previous = motive.value_at(GameTime::new(Tick(0)));
            for elapsed in ELAPSED {
                let current = motive.value_at(GameTime::new(Tick(elapsed)));
                assert!(current <= previous + f32::EPSILON);
                assert!((0.0..=1.0).contains(&current));
                previous = current;
            }
        }
    }
}

#[test]
fn restore_is_monotonic_clamped_and_kind_isolated() {
    for kind in NeedKind::ALL {
        let mut needs = Needs::full_at(GameTime::new(Tick(0)));
        needs.get_mut(kind).value = 0.2;
        let before = needs.values_at(GameTime::new(Tick(0)));
        needs.restore(kind, GameTime::new(Tick(0)), 0.5);
        let after = needs.values_at(GameTime::new(Tick(0)));
        assert!((after[kind.index()] - 0.7).abs() < f32::EPSILON);
        for other in NeedKind::ALL {
            if other != kind {
                assert_eq!(after[other.index()], before[other.index()]);
            }
        }
        needs.restore(kind, GameTime::new(Tick(0)), 10.0);
        assert_eq!(needs.value(kind, GameTime::new(Tick(0))), 1.0);
    }
}

#[test]
fn urgency_uses_explicit_direction_per_kind() {
    let time = GameTime::new(Tick(0));
    for kind in NeedKind::ALL {
        let profile = kind.profile();
        assert_eq!(profile.direction, NeedDirection::HigherIsBetter);
        let mut needs = Needs::full_at(time);
        needs.get_mut(kind).value = profile.urgency_threshold + 0.01;
        assert!(!needs.is_urgent(kind, time));
        assert!(needs.meets_threshold(kind, time, profile.urgency_threshold));
        needs.get_mut(kind).value = profile.urgency_threshold - 0.01;
        assert!(needs.is_urgent(kind, time));
        assert!(!needs.meets_threshold(kind, time, profile.urgency_threshold));
    }
    // The inverted direction is explicit data, not an inferred comparison.
    assert!(NeedDirection::LowerIsBetter.is_urgent(0.9, 0.6));
    assert!(!NeedDirection::LowerIsBetter.is_urgent(0.2, 0.6));
    assert!(NeedDirection::LowerIsBetter.is_satisfied(0.2, 0.6));
}

#[test]
fn validation_rejects_non_finite_out_of_range_and_future_motives() {
    let tick = Tick(10);
    let mut needs = Needs::full_at(GameTime::new(tick));
    assert_eq!(validate_needs(&needs, tick), Ok(()));

    needs.energy.value = f32::NAN;
    assert!(validate_needs(&needs, tick).is_err());
    needs.energy.value = 1.5;
    assert!(validate_needs(&needs, tick).is_err());
    needs.energy.value = 0.5;
    needs.energy.rate_per_tick = f32::INFINITY;
    assert!(validate_needs(&needs, tick).is_err());
    needs.energy.rate_per_tick = -0.00002;
    needs.energy.updated_at = GameTime::new(Tick(11));
    assert!(validate_needs(&needs, tick).is_err());
}

fn three_sim_world() -> WorldState {
    WorldState {
        time: GameTime::new(Tick(0)),
        sims: (1..=3)
            .map(|id| Sim {
                id: SimId(id),
                household: HouseholdId(1),
                needs: Needs::full_at(GameTime::new(Tick(0))),
                actions: ActionQueue::new(),
                next_action_id: 1,
            })
            .collect(),
        households: vec![Household { id: HouseholdId(1) }],
        ..WorldState::default()
    }
}

#[test]
fn motives_phase_matches_per_tick_scan_for_active_and_stays_bounded() {
    let world = three_sim_world();
    let mut context = SimulationContext::new(SimulationSeed(1));
    let mut trace = SimulationTrace::default();
    set_activity_level(
        &world,
        &mut context,
        &mut trace,
        SimId(2),
        ActivityLevel::NearBackground,
        ActivityTransitionReason::Scenario,
    );
    set_activity_level(
        &world,
        &mut context,
        &mut trace,
        SimId(3),
        ActivityLevel::Background,
        ActivityTransitionReason::Scenario,
    );

    let mut bounded_world = world.clone();
    let mut scanned_world = world.clone();
    for _ in 0..30 {
        advance_needs_system(&mut bounded_world, &mut context, &mut trace);
        // Production order: Motives runs before the Background phase that
        // consumes due activity entries and schedules the next cadence.
        advance_activity_system(&mut bounded_world, &mut context, &mut trace);
        for sim in &mut scanned_world.sims {
            sim.needs.sync_all(scanned_world.time);
        }
        let time = bounded_world.time;
        // Active Sim (no activity record) is materialized every tick: exact.
        assert_eq!(
            bounded_world.sims[0].needs, scanned_world.sims[0].needs,
            "active Sim must match the per-tick scan exactly"
        );
        // NearBackground is materialized only when its activity is due (tick 10).
        let near = &bounded_world.sims[1].needs;
        let near_scan = &scanned_world.sims[1].needs;
        for kind in NeedKind::ALL {
            assert!(
                (near.value(kind, time) - near_scan.value(kind, time)).abs() <= 1e-5,
                "near-background value must stay semantically equal"
            );
        }
        // Background has no due event in this fixture and is never touched.
        assert_eq!(bounded_world.sims[2].needs.energy.updated_at.tick, Tick(0));
        bounded_world.time.tick = Tick(time.tick.0 + 1);
        scanned_world.time.tick = Tick(time.tick.0 + 1);
    }
    // The near-background Sim was materialized at its 10-tick cadence.
    assert_eq!(bounded_world.sims[1].needs.energy.updated_at.tick, Tick(20));
}

#[test]
fn sleep_completion_restores_energy_only() {
    let mut world = WorldState {
        sims: vec![Sim {
            id: SimId(1),
            household: HouseholdId(1),
            needs: Needs::full_at(GameTime::new(Tick(0))),
            actions: VecDeque::from([Action::new(ActionId(1), ActionKind::Sleep, 1)]),
            next_action_id: 2,
        }],
        ..WorldState::default()
    };
    world.sims[0].needs.energy.value = 0.1;
    let hunger_before = world.sims[0].needs.hunger;
    let mut context = SimulationContext::new(SimulationSeed(1));
    let mut trace = SimulationTrace::default();

    advance_action_queues(&mut world, &mut context, &mut trace);

    assert_eq!(world.sims[0].needs.energy.value, 1.0);
    assert_eq!(world.sims[0].needs.hunger, hunger_before);
    assert!(trace.events().any(|event| event.name == "sleep_completed"));
}
