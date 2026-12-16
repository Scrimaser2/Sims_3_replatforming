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

#[test]
fn already_applied_birth_does_not_insert_new_parent_edges() {
    let mut world = demo_world();
    world.sims.clear();
    let mut context = SimulationContext::new(SimulationSeed(42));
    for id in [1u64, 2] {
        let mut sim = demo_world().sims[0].clone();
        sim.id = SimId(id);
        register_birth(&mut world, &mut context, sim, Tick(0)).unwrap();
    }
    let mut child = demo_world().sims[0].clone();
    child.id = SimId(3);
    assert_eq!(
        register_birth_with_parents(
            &mut world,
            &mut context,
            child.clone(),
            Tick(0),
            &[SimId(1)]
        )
        .unwrap(),
        LifecycleApplyResult::Applied
    );
    let edges_after_birth = context.genealogy.edges.clone();

    // Positive control: replaying the same birth is idempotent.
    assert_eq!(
        register_birth_with_parents(
            &mut world,
            &mut context,
            child.clone(),
            Tick(0),
            &[SimId(1)]
        )
        .unwrap(),
        LifecycleApplyResult::AlreadyApplied
    );
    assert_eq!(context.genealogy.edges, edges_after_birth);

    // Negative control: a different parent set on replay inserts nothing.
    assert_eq!(
        register_birth_with_parents(
            &mut world,
            &mut context,
            child.clone(),
            Tick(0),
            &[SimId(2)]
        )
        .unwrap(),
        LifecycleApplyResult::AlreadyApplied
    );
    assert_eq!(
        register_birth_with_parents(
            &mut world,
            &mut context,
            child,
            Tick(0),
            &[SimId(1), SimId(2)],
        )
        .unwrap(),
        LifecycleApplyResult::AlreadyApplied
    );
    assert_eq!(context.genealogy.edges, edges_after_birth);
    assert_eq!(parents_of(&context, SimId(3)), vec![SimId(1)]);
    assert!(children_of(&context, SimId(2)).is_empty());
}

#[test]
fn parent_aware_birth_diagnoses_non_canonical_order_and_restores_it() {
    // Negative control: a non-canonical world is a typed error, no mutation.
    let mut world = demo_world();
    let mut second = world.sims[0].clone();
    second.id = SimId(2);
    world.sims = vec![second, world.sims[0].clone()];
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut child = demo_world().sims[0].clone();
    child.id = SimId(3);
    let world_before = world.clone();
    assert_eq!(
        register_birth_with_parents(
            &mut world,
            &mut context,
            child.clone(),
            Tick(0),
            &[SimId(1)]
        ),
        Err(GenealogyError::NonCanonicalSimOrder)
    );
    assert_eq!(world, world_before);
    assert!(context.genealogy.edges.is_empty());
    assert!(context.lifecycle.records.is_empty());
    assert_eq!(
        ensure_canonical_sim_order(&world),
        Err(GenealogyError::NonCanonicalSimOrder)
    );

    // Positive control: canonical input applies, and a child id below the
    // existing maximum is placed back into canonical order deterministically.
    let mut world = demo_world();
    let mut parent = world.sims[0].clone();
    parent.id = SimId(2);
    world.sims = vec![parent];
    let mut context = SimulationContext::new(SimulationSeed(42));
    let mut child = demo_world().sims[0].clone();
    child.id = SimId(1);
    assert_eq!(
        register_birth_with_parents(&mut world, &mut context, child, Tick(0), &[SimId(2)]).unwrap(),
        LifecycleApplyResult::Applied
    );
    let ids = world.sims.iter().map(|sim| sim.id).collect::<Vec<_>>();
    assert_eq!(ids, vec![SimId(1), SimId(2)]);
    assert!(has_canonical_sim_order(&world));
    assert_eq!(parents_of(&context, SimId(1)), vec![SimId(2)]);
    assert!(validate_genealogy_state(&world, &context).is_ok());
}

#[test]
fn genealogy_validation_handles_long_chains_diamonds_and_cycles() {
    let mut world = demo_world();
    for id in 2..=200u64 {
        let mut sim = world.sims[0].clone();
        sim.id = SimId(id);
        world.sims.push(sim);
    }
    let mut context = SimulationContext::new(SimulationSeed(42));
    for id in 1..200u64 {
        context.genealogy.edges.insert(GenealogyEdge {
            parent: SimId(id),
            child: SimId(id + 1),
        });
    }
    // A long acyclic chain is valid (single-pass check).
    assert!(validate_genealogy_state(&world, &context).is_ok());

    // Negative control: closing the chain into a cycle is rejected, and
    // single-edge insertion on the chain agrees.
    assert_eq!(
        register_parent_child(&world, &mut context, SimId(200), SimId(1)),
        Err(GenealogyError::CycleDetected {
            parent: SimId(200),
            child: SimId(1),
        })
    );
    context.genealogy.edges.insert(GenealogyEdge {
        parent: SimId(200),
        child: SimId(1),
    });
    assert_eq!(
        validate_genealogy_state(&world, &context),
        Err("genealogy contains a cycle")
    );

    // Positive control: a diamond (shared child, indegree two) is acyclic.
    context.genealogy.edges.clear();
    for (parent, child) in [(1, 2), (1, 3), (2, 4), (3, 4)] {
        context.genealogy.edges.insert(GenealogyEdge {
            parent: SimId(parent),
            child: SimId(child),
        });
    }
    assert!(validate_genealogy_state(&world, &context).is_ok());
}
