use super::advance_autonomous_household_policy;
use super::generational::{
    continue_autonomous_generational_scenario,
    continue_autonomous_generational_to_downstream_checkpoint,
    run_autonomous_generational_pre_adult_scenario, run_autonomous_generational_scenario,
    run_autonomous_joined_generational_scenario,
};
use super::generational_risk::{generational_residual_risk_report, GenerationalRiskDisposition};
use replatform_persistence::{
    compact, decode, encode, materialize_compacted, restore, snapshot, CompactionPolicy,
};
use replatform_simulation::{
    enqueue_event, process_due_events, AutonomousPolicyStage, PopulationEvent, PopulationEventId,
    PopulationEventKind, PopulationFailureCode, SimulationContext, SimulationSeed, SimulationTrace,
    WorldState,
};

#[test]
fn generational_fixture_is_deterministic_and_proves_downstream_child_participation() {
    let first = run_autonomous_generational_scenario(42).unwrap();
    let second = run_autonomous_generational_scenario(42).unwrap();

    assert_eq!(first.0, second.0);
    assert_eq!(first.1.snapshot(), second.1.snapshot());
    assert_eq!(first.2, second.2);
    assert!(first.2.parent_interaction.is_some());
    assert!(first.2.birth_event.is_some());
    assert_eq!(
        first.2.newborn_stage,
        Some(replatform_simulation::LifeStage::Newborn)
    );
    assert!(first.2.adult_transitioned);
    assert!(first.2.career_assigned);
    assert!(first.2.downstream_interaction.is_some());
    assert!(first.2.household_event.is_some());
    assert_eq!(first.2.applied_household_events, 1);
    assert_eq!(first.2.failed_household_events, 0);
    assert_eq!(
        first.2.child_household,
        Some(replatform_simulation::HouseholdId(2))
    );
    assert_eq!(first.2.child_home, Some(replatform_simulation::LotId(3)));
    assert_eq!(first.2.genealogy_edges, 2);
    assert!(first.2.population_valid);
}

#[test]
fn generational_fixture_pre_adult_checkpoint_continues_identically_after_restore() {
    let (world, context, report) = run_autonomous_generational_pre_adult_scenario(42).unwrap();
    assert_eq!(
        report.newborn_stage,
        Some(replatform_simulation::LifeStage::Newborn)
    );
    let child_id = report.child_id.unwrap();
    assert_eq!(
        context.lifecycle.records[&child_id].stage,
        replatform_simulation::LifeStage::Newborn
    );
    let restored =
        restore(decode(&encode(snapshot(&world, &context, None, None)).unwrap()).unwrap()).unwrap();

    let continuous =
        continue_autonomous_generational_scenario(world, context, report.clone()).unwrap();
    let resumed =
        continue_autonomous_generational_scenario(restored.world, restored.context, report)
            .unwrap();

    assert_eq!(continuous.0, resumed.0);
    assert_eq!(continuous.1.snapshot(), resumed.1.snapshot());
    assert_eq!(continuous.2, resumed.2);
    assert_eq!(continuous.2.child_id, Some(child_id));
}

#[test]
fn generational_fixture_pre_adult_checkpoint_continues_after_compaction() {
    let (world, context, report) = run_autonomous_generational_pre_adult_scenario(42).unwrap();
    let payload = snapshot(&world, &context, None, None);
    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let materialized = materialize_compacted(&compacted).unwrap();
    let restored = restore(decode(&encode(materialized).unwrap()).unwrap()).unwrap();

    let resumed =
        continue_autonomous_generational_scenario(restored.world, restored.context, report.clone())
            .unwrap();
    let continuous = continue_autonomous_generational_scenario(world, context, report).unwrap();

    assert_eq!(continuous.0, resumed.0);
    assert_eq!(continuous.2, resumed.2);
    let child_id = continuous.2.child_id.unwrap();
    assert_eq!(
        continuous.1.lifecycle.records.get(&child_id),
        resumed.1.lifecycle.records.get(&child_id)
    );
    assert_eq!(continuous.1.genealogy, resumed.1.genealogy);
    assert_eq!(continuous.1.household_homes, resumed.1.household_homes);
    assert_eq!(continuous.1.population, resumed.1.population);
}

#[test]
fn generational_fixture_downstream_checkpoint_compacts_before_household_commit() {
    let (world, context, report) = run_autonomous_generational_pre_adult_scenario(42).unwrap();
    let (downstream_world, downstream_context, downstream_report) =
        continue_autonomous_generational_to_downstream_checkpoint(world, context, report).unwrap();
    assert!(downstream_report.adult_transitioned);
    assert!(downstream_report.career_assigned);
    assert!(downstream_report.downstream_interaction.is_some());
    assert!(downstream_report.household_event.is_none());

    let payload = snapshot(&downstream_world, &downstream_context, None, None);
    let compacted = compact(
        &payload,
        Vec::new(),
        Vec::new(),
        CompactionPolicy::default(),
    )
    .unwrap();
    let materialized = materialize_compacted(&compacted).unwrap();
    let restored = restore(decode(&encode(materialized).unwrap()).unwrap()).unwrap();

    let finish = |mut world: WorldState,
                  mut context: SimulationContext,
                  mut report: super::generational::AutonomousGenerationalReport| {
        let mut trace = SimulationTrace::default();
        context
            .autonomous_policy
            .enabled_stages
            .insert(AutonomousPolicyStage::Household);
        let queued = advance_autonomous_household_policy(&world, &mut context, &mut trace);
        report.household_event = queued.queued_event;
        let processed = process_due_events(&mut world, &mut context, &mut trace).unwrap();
        report.applied_household_events = processed.applied;
        report.failed_household_events = processed.failed;
        let child_id = report.child_id.unwrap();
        report.child_household = world
            .sims
            .iter()
            .find(|sim| sim.id == child_id)
            .map(|sim| sim.household);
        report.child_home = report
            .child_household
            .and_then(|household| context.household_homes.get(&household).copied());
        report.genealogy_edges = context.genealogy.edges.len();
        report.population_valid =
            replatform_simulation::validate_population(&world, &context).is_ok();
        (world, context, report)
    };
    let continuous = finish(
        downstream_world,
        downstream_context,
        downstream_report.clone(),
    );
    let resumed = finish(restored.world, restored.context, downstream_report);

    assert_eq!(continuous.0, resumed.0);
    assert_eq!(continuous.1.population, resumed.1.population);
    assert_eq!(continuous.1.lifecycle, resumed.1.lifecycle);
    assert_eq!(continuous.1.genealogy, resumed.1.genealogy);
    assert_eq!(continuous.1.household_homes, resumed.1.household_homes);
    assert_eq!(continuous.2, resumed.2);
    assert_eq!(continuous.2.applied_household_events, 1);
    assert_eq!(continuous.2.failed_household_events, 0);
}

#[test]
fn default_context_keeps_generational_policy_opt_in() {
    let context = SimulationContext::new(SimulationSeed(42));

    assert!(context.autonomous_policy.enabled_stages.is_empty());
    assert!(!context
        .autonomous_policy
        .enabled_stages
        .contains(&AutonomousPolicyStage::Birth));
    assert!(!context.autonomous_career.enabled);
}

#[test]
fn generational_residual_risk_report_keeps_explicit_boundaries() {
    let report = generational_residual_risk_report();

    assert_eq!(report.schema_version, "generational-risk-v1");
    assert_eq!(report.source_task, "TASK-043");
    assert_eq!(
        report.fixture_id,
        "replatform-headless-generational-risk-v1"
    );
    assert_eq!(
        report.production_scale,
        GenerationalRiskDisposition::CharacterizationOnly
    );
    assert_eq!(report.gui_runtime, GenerationalRiskDisposition::Deferred);
    assert_eq!(
        report.concurrency,
        GenerationalRiskDisposition::SerializedCallerOnly
    );
    assert_eq!(
        report.cross_lot_navigation,
        GenerationalRiskDisposition::Unsupported
    );
    assert_eq!(
        report.gameplay_balance,
        GenerationalRiskDisposition::ObservationOnly
    );
}

#[test]
fn joined_generational_runtime_proves_join_birth_and_n_plus_one_path() {
    let (_, context, report) = run_autonomous_joined_generational_scenario(42).unwrap();

    assert_eq!(
        report.join_pair,
        Some((
            replatform_simulation::SimId(1),
            replatform_simulation::SimId(2)
        ))
    );
    assert!(report.join_event.is_some());
    assert!(report.join_applied);
    assert_eq!(report.birth_pair, report.join_pair);
    assert_eq!(
        report.birth_household,
        Some(replatform_simulation::HouseholdId(1))
    );
    assert!(report.birth_event.is_some());
    assert!(report.birth_applied);
    assert_eq!(report.child_id, Some(replatform_simulation::SimId(3)));
    assert_eq!(
        report.newborn_stage,
        Some(replatform_simulation::LifeStage::Newborn)
    );
    assert!(report.adult_transitioned);
    assert!(report.downstream_interaction.is_some());
    assert_eq!(report.genealogy_edges, 2);
    assert!(report.save_load_continuation_equal);
    assert!(report.compact_continuation_equal);
    assert!(report.population_valid);
    assert!(context.population.failed.is_empty());
    assert_eq!(report.provenance.len(), 5);
    assert!(report.family_provenance.len() >= 5);
    assert_eq!(
        report.family_provenance[0].typed_stage,
        super::household_policy::AutonomousFamilyFormationProvenanceStage::RelationshipEvidence
    );
    assert_eq!(
        report.provenance[0].stage,
        super::generational::AutonomousJoinedGenerationalProvenanceStage::FamilyFormation
    );
    assert_eq!(
        report.provenance[2].stage,
        super::generational::AutonomousJoinedGenerationalProvenanceStage::BirthCommit
    );
}

#[test]
fn joined_generational_runtime_is_equal_seed_deterministic() {
    let first = run_autonomous_joined_generational_scenario(42).unwrap();
    let second = run_autonomous_joined_generational_scenario(42).unwrap();

    assert_eq!(first.0, second.0);
    assert_eq!(first.1.snapshot(), second.1.snapshot());
    assert_eq!(first.2, second.2);
}

#[test]
fn joined_birth_rejects_malformed_and_stale_requests_without_canonical_mutation() {
    let (mut world, mut context, report) = run_autonomous_joined_generational_scenario(42).unwrap();
    let child_id = report.child_id.unwrap();
    let mut trace = SimulationTrace::default();

    for (event_id, kind) in [
        (
            PopulationEventId(500),
            PopulationEventKind::BirthRequest {
                parents: vec![
                    replatform_simulation::SimId(2),
                    replatform_simulation::SimId(1),
                ],
                household_id: replatform_simulation::HouseholdId(1),
                birth_tick: world.time.tick,
            },
        ),
        (
            PopulationEventId(501),
            PopulationEventKind::BirthRequest {
                parents: vec![
                    replatform_simulation::SimId(1),
                    replatform_simulation::SimId(2),
                ],
                household_id: replatform_simulation::HouseholdId(2),
                birth_tick: world.time.tick,
            },
        ),
    ] {
        enqueue_event(
            &mut context.population,
            PopulationEvent {
                id: event_id,
                due_tick: world.time.tick,
                kind,
            },
        )
        .unwrap();
    }
    let world_before = world.clone();
    let lifecycle_before = context.lifecycle.clone();
    let genealogy_before = context.genealogy.clone();
    let households_before = world.households.clone();
    let relationships_before = context.relationships.clone();
    let economy_before = context.economy.clone();
    let population_policy_before = context.population.policy.clone();
    let next_sim_id_before = context.population.next_sim_id;

    let processed = process_due_events(&mut world, &mut context, &mut trace).unwrap();

    assert_eq!(processed.applied, 0);
    assert_eq!(processed.failed, 2);
    assert_eq!(
        context.population.failed[&PopulationEventId(500)].code,
        PopulationFailureCode::InvalidEvent
    );
    assert_eq!(
        context.population.failed[&PopulationEventId(501)].code,
        PopulationFailureCode::UnknownHousehold
    );
    assert_eq!(world, world_before);
    assert_eq!(context.lifecycle, lifecycle_before);
    assert_eq!(context.genealogy, genealogy_before);
    assert_eq!(world.households, households_before);
    assert_eq!(context.relationships, relationships_before);
    assert_eq!(context.economy, economy_before);
    assert_eq!(context.population.policy, population_policy_before);
    assert_eq!(context.population.next_sim_id, next_sim_id_before);
    assert!(world.sims.iter().any(|sim| sim.id == child_id));
}
