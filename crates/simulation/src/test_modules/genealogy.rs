use super::*;

#[test]
fn parent_aware_birth_preserves_edges_after_parent_retirement() {
    let mut world = demo_world();
    world.sims.clear();
    let mut context = SimulationContext::new(SimulationSeed(42));
    let parent = demo_world().sims[0].clone();
    register_birth(&mut world, &mut context, parent, Tick(0)).unwrap();

    let mut child = demo_world().sims[0].clone();
    child.id = SimId(2);
    assert_eq!(
        register_birth_with_parents(&mut world, &mut context, child, Tick(0), &[SimId(1)]).unwrap(),
        LifecycleApplyResult::Applied
    );
    assert_eq!(parents_of(&context, SimId(2)), vec![SimId(1)]);
    assert_eq!(children_of(&context, SimId(1)), vec![SimId(2)]);

    let mut trace = SimulationTrace::default();
    retire_sim(
        &mut world,
        &mut context,
        SimId(1),
        DeathCause::Scenario,
        Tick(0),
        &mut trace,
    )
    .unwrap();
    assert!(!world.sims.iter().any(|sim| sim.id == SimId(1)));
    assert_eq!(parents_of(&context, SimId(2)), vec![SimId(1)]);
    assert!(validate_genealogy_state(&world, &context).is_ok());
}

#[test]
fn genealogy_rejects_cycles_and_unknown_edges() {
    let mut world = demo_world();
    let mut second = world.sims[0].clone();
    second.id = SimId(2);
    world.sims.push(second);
    let mut context = SimulationContext::new(SimulationSeed(42));
    context.genealogy.edges.insert(GenealogyEdge {
        parent: SimId(1),
        child: SimId(2),
    });
    context.genealogy.edges.insert(GenealogyEdge {
        parent: SimId(2),
        child: SimId(1),
    });
    assert_eq!(
        validate_genealogy_state(&world, &context),
        Err("genealogy contains a cycle")
    );

    context.genealogy.edges.clear();
    context.genealogy.edges.insert(GenealogyEdge {
        parent: SimId(1),
        child: SimId(900),
    });
    assert_eq!(
        validate_genealogy_state(&world, &context),
        Err("genealogy edge references unknown Sim")
    );
}

#[test]
fn genealogy_edge_insertion_is_idempotent_and_rejects_self_reference() {
    let world = demo_world();
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut child = world.sims[0].clone();
    child.id = SimId(2);
    let mut world = world;
    world.sims.push(child);

    assert_eq!(
        register_parent_child(&world, &mut context, SimId(1), SimId(2)).unwrap(),
        GenealogyApplyResult::Applied
    );
    assert_eq!(
        register_parent_child(&world, &mut context, SimId(1), SimId(2)).unwrap(),
        GenealogyApplyResult::AlreadyApplied
    );
    assert_eq!(
        register_parent_child(&world, &mut context, SimId(1), SimId(1)),
        Err(GenealogyError::SelfReference(SimId(1)))
    );
}

#[test]
fn genealogy_capacity_rejection_does_not_mutate_edges() {
    let mut world = demo_world();
    for id in 2..=200 {
        let mut sim = world.sims[0].clone();
        sim.id = SimId(id);
        world.sims.push(sim);
    }
    let mut context = SimulationContext::new(SimulationSeed(42));
    let target = GenealogyEdge {
        parent: SimId(1),
        child: SimId(200),
    };
    'fill: for parent in 1..=200 {
        for child in 1..=200 {
            let edge = GenealogyEdge {
                parent: SimId(parent),
                child: SimId(child),
            };
            if edge != target && edge.parent != edge.child {
                context.genealogy.edges.insert(edge);
                if context.genealogy.edges.len() == GENEALOGY_EDGE_CAPACITY {
                    break 'fill;
                }
            }
        }
    }
    let before = context.genealogy.edges.clone();

    assert_eq!(
        register_parent_child(&world, &mut context, target.parent, target.child),
        Err(GenealogyError::CapacityExceeded)
    );
    assert_eq!(context.genealogy.edges, before);
}

#[test]
fn failed_parent_aware_birth_is_atomic() {
    let world = demo_world();
    let mut attempted_world = world.clone();
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut child = world.sims[0].clone();
    child.id = SimId(2);
    let before_context = context.snapshot();

    assert_eq!(
        register_birth_with_parents(
            &mut attempted_world,
            &mut context,
            child,
            Tick(0),
            &[SimId(999)],
        ),
        Err(GenealogyError::UnknownSim(SimId(999)))
    );
    assert_eq!(attempted_world, world);
    assert_eq!(context.snapshot(), before_context);
}
