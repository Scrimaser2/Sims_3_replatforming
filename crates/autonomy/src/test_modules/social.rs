use super::*;
use replatform_simulation::{
    Action, ActionId, ActionKind, ActionQueue, CellId, GameTime, Household, HouseholdId, LotId,
    Motive, Portal, PortalId, Sim, SimulationSeed, Tick,
};

fn social_world() -> (WorldState, SimulationContext) {
    let mut world = WorldState {
        time: GameTime::new(Tick(0)),
        sims: vec![
            Sim {
                id: SimId(1),
                household: HouseholdId(1),
                hunger: Motive::default(),
                social_need: Motive::new(0.2, 0.0, GameTime::new(Tick(0))),
                actions: ActionQueue::new(),
                next_action_id: 1,
            },
            Sim {
                id: SimId(2),
                household: HouseholdId(1),
                hunger: Motive::default(),
                social_need: Motive::default(),
                actions: ActionQueue::new(),
                next_action_id: 1,
            },
        ],
        households: vec![Household { id: HouseholdId(1) }],
        sim_positions: [(SimId(1), CellId(1)), (SimId(2), CellId(2))]
            .into_iter()
            .collect(),
        ..WorldState::default()
    };
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.sim_lots.insert(SimId(1), LotId(1));
    context.sim_lots.insert(SimId(2), LotId(1));
    world.layout.portals.push(Portal {
        id: PortalId(1),
        from: CellId(1),
        to: CellId(2),
        traversal_ticks: 1,
        open: true,
        bidirectional: true,
    });
    (world, context)
}

#[test]
fn low_social_need_selects_lowest_id_same_lot_target_deterministically() {
    let (mut world, context) = social_world();
    world.sims.push(Sim {
        id: SimId(3),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    world.sim_positions.insert(SimId(3), CellId(2));
    let mut context = context;
    context.sim_lots.insert(SimId(3), LotId(1));

    assert_eq!(
        Planner.choose_social_intent(&world, &context, SimId(1)),
        Some(SocialInteractionIntent {
            actor: SimId(1),
            target: SimId(2),
            kind: SocialInteractionKind::Greet,
        })
    );
}

#[test]
fn satisfied_social_need_does_not_select_an_intent() {
    let (world, context) = social_world();
    let mut world = world;
    world.sims[0].social_need = Motive::default();
    assert_eq!(
        Planner.choose_social_intent(&world, &context, SimId(1)),
        None
    );
}

#[test]
fn co_located_target_is_a_valid_deterministic_choice() {
    let (mut world, context) = social_world();
    world.sim_positions.insert(SimId(2), CellId(1));

    assert_eq!(
        Planner.choose_social_intent(&world, &context, SimId(1)),
        Some(SocialInteractionIntent {
            actor: SimId(1),
            target: SimId(2),
            kind: SocialInteractionKind::Greet,
        })
    );
}

#[test]
fn busy_lowest_id_target_is_skipped_for_next_valid_candidate() {
    let (mut world, mut context) = social_world();
    world.sims[1]
        .actions
        .push_back(Action::new(ActionId(1), ActionKind::Sleep, 3));
    world.sims.push(Sim {
        id: SimId(3),
        household: HouseholdId(1),
        hunger: Motive::default(),
        social_need: Motive::default(),
        actions: ActionQueue::new(),
        next_action_id: 1,
    });
    world.sim_positions.insert(SimId(3), CellId(2));
    context.sim_lots.insert(SimId(3), LotId(1));

    assert_eq!(
        Planner.choose_social_intent(&world, &context, SimId(1)),
        Some(SocialInteractionIntent {
            actor: SimId(1),
            target: SimId(3),
            kind: SocialInteractionKind::Greet,
        })
    );
}
