pub fn set_sim_lot(context: &mut SimulationContext, sim_id: SimId, lot_id: LotId) {
    context.sim_lots.insert(sim_id, lot_id);
}

pub fn demo_world() -> WorldState {
    WorldState {
        sims: vec![Sim {
            id: SimId(1),
            household: HouseholdId(1),
            hunger: Motive::default(),
            social_need: Motive::new(1.0, -0.00005, GameTime::new(Tick(0))),
            actions: ActionQueue::new(),
            next_action_id: 1,
        }],
        households: vec![Household { id: HouseholdId(1) }],
        ..WorldState::default()
    }
}

pub fn run_demo(seed: SimulationSeed, ticks: u64) -> (WorldState, SimulationTrace) {
    let mut world = demo_world();
    let mut context = SimulationContext::new(seed);
    let mut trace = SimulationTrace::default();
    let scheduler = Scheduler::default().with_phase_system(SimulationPhase::Time, trace_tick);

    for _ in 0..ticks {
        scheduler.step(&mut world, &mut context, &mut trace);
    }

    (world, trace)
}
use super::*;
