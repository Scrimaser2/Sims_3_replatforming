//! Integration: autonomy selects a catalog affordance and the action
//! executor applies its typed need effect exactly through the owner path.

use replatform_app::{advance_daily_step_with_scheduler, InteractionCoordinator};
use replatform_navigation::ReservationTable;
use replatform_simulation::{
    advance_action_queues, GameTime, Household, HouseholdId, Motive, Needs, ObjectId, Scheduler,
    Sim, SimId, SimulationContext, SimulationPhase, SimulationSeed, SimulationTrace, Tick,
    WorldObject, WorldObjectKind, WorldState,
};

#[test]
fn autonomy_uses_toilet_and_restores_bladder() {
    let start = GameTime::new(Tick(0));
    let mut world = WorldState {
        time: start,
        sims: vec![Sim {
            id: SimId(1),
            household: HouseholdId(1),
            needs: Needs {
                bladder: Motive::new(0.1, 0.0, start),
                ..Needs::default()
            },
            actions: Default::default(),
            next_action_id: 1,
        }],
        households: vec![Household { id: HouseholdId(1) }],
        objects: vec![WorldObject {
            id: ObjectId(1),
            kind: WorldObjectKind::Toilet,
        }],
        ..WorldState::default()
    };
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut reservations = ReservationTable::default();
    let mut interactions = InteractionCoordinator::new();
    let mut trace = SimulationTrace::default();
    let scheduler =
        Scheduler::default().with_phase_system(SimulationPhase::Actions, advance_action_queues);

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
    assert!(report.actions_enqueued >= 1);
    for _ in 0..10 {
        scheduler.step(&mut world, &mut context, &mut trace);
    }

    assert!(world.sims[0].needs.bladder.value > 0.1);
    assert!(world.sims[0].actions.is_empty());
    assert!(trace
        .events()
        .any(|event| event.name == "affordance_effect"));
    assert_eq!(
        trace
            .events()
            .filter(|event| event.name == "affordance_effect")
            .count(),
        1
    );
}
