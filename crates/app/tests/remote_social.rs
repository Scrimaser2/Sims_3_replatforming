use replatform_app::{
    advance_autonomous_remote_social_policy, autonomous_remote_social_fixture_layout,
    run_autonomous_generational_pre_adult_scenario, run_autonomous_generational_scenario,
    run_autonomous_remote_social_scenario, AutonomousRemoteSocialConfig, InteractionCoordinator,
    RemoteSocialDisposition, RemoteSocialFailure, RemoteSocialFaultInjection,
};
use replatform_navigation::ReservationTable;
use replatform_simulation::{
    set_sim_lot, CellId, Motive, SimId, SimulationTrace, SOCIAL_NEED_INTENT_THRESHOLD,
};
use replatform_world::{DistrictLayout, LotId, StreamingState};

#[test]
fn remote_social_policy_is_disabled_by_default_without_mutation() {
    let (mut world, mut context, generational) =
        run_autonomous_generational_pre_adult_scenario(42).expect("fixture should build");
    let actor = generational.child_id.expect("fixture should create child");
    let target = SimId(1);
    set_sim_lot(&mut context, actor, LotId(2));
    set_sim_lot(&mut context, target, LotId(3));
    world.sim_positions.insert(actor, CellId(1));
    world.sim_positions.insert(target, CellId(1));
    let before = context.snapshot();
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    let mut streaming = StreamingState::default();

    let report = advance_autonomous_remote_social_policy(
        &mut world,
        &mut context,
        &DistrictLayout::default(),
        &mut streaming,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRemoteSocialConfig::default(),
    );

    assert_eq!(report.disposition, RemoteSocialDisposition::Unavailable);
    assert_eq!(report.candidates_considered, 0);
    assert_eq!(context.snapshot(), before);
    assert!(report.transient_clean);
}

#[test]
fn autonomous_remote_social_scenario_completes_local_interaction_after_arrival() {
    let report = run_autonomous_remote_social_scenario(42).expect("scenario should run");

    assert_eq!(report.source_task, "TASK-053");
    assert_eq!(report.disposition, RemoteSocialDisposition::Verified);
    assert!(report.route_found);
    assert_eq!(report.route_lots, 2);
    assert_eq!(report.actor_started_lot, Some(LotId(2)));
    assert_eq!(report.actor_arrived_lot, Some(LotId(3)));
    assert!(report.interaction_started);
    assert!(report.interaction_completed);
    assert!(report.interaction_id.is_some());
    // A successful path must not carry a stale failure from earlier candidates.
    assert_eq!(report.failure, None);
    assert!(report.equal_seed_deterministic);
    assert!(report.checkpoint_continuation_matches);
    assert!(report.transient_clean);
}

#[test]
fn autonomous_remote_social_scenario_is_equal_seed_deterministic() {
    let first = run_autonomous_remote_social_scenario(42).expect("first run should run");
    let second = run_autonomous_remote_social_scenario(42).expect("second run should run");

    assert_eq!(first, second);
}

#[test]
fn remote_social_no_route_is_typed_and_preserves_canonical_state() {
    let (mut world, mut context, generational) =
        run_autonomous_generational_pre_adult_scenario(42).expect("fixture should build");
    let actor = generational.child_id.expect("fixture should create child");
    let target = SimId(1);
    set_sim_lot(&mut context, actor, LotId(2));
    set_sim_lot(&mut context, target, LotId(3));
    world.sim_positions.insert(actor, CellId(1));
    world.sim_positions.insert(target, CellId(1));
    for sim in &mut world.sims {
        sim.needs.social = Motive::new(0.2, 0.0, world.time);
    }
    let before_context = context.snapshot();
    let before_positions = world.sim_positions.clone();
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();
    let mut streaming = StreamingState::default();

    let report = advance_autonomous_remote_social_policy(
        &mut world,
        &mut context,
        &DistrictLayout::default(),
        &mut streaming,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRemoteSocialConfig {
            enabled: true,
            max_candidates: 8,
            max_attempts: 1,
            max_movement_steps: 8,
            fault_injection: None,
        },
    );

    assert_eq!(report.disposition, RemoteSocialDisposition::TypedFailure);
    assert_eq!(report.failure, Some(RemoteSocialFailure::InvalidOrigin));
    assert!(!report.route_found);
    assert_eq!(context.snapshot().sim_lots, before_context.sim_lots);
    assert_eq!(
        context.snapshot().relationships,
        before_context.relationships
    );
    assert_eq!(world.sim_positions, before_positions);
    assert!(report.transient_clean);
    assert!(world
        .sims
        .iter()
        .all(|sim| sim.needs.social.value_at(world.time) < SOCIAL_NEED_INTENT_THRESHOLD));
    assert!(report.canonical_state_unchanged_on_failure);
}

fn configured_remote_fixture() -> (
    replatform_simulation::WorldState,
    replatform_simulation::SimulationContext,
    replatform_world::DistrictLayout,
    StreamingState,
) {
    let (mut world, mut context, generational) =
        run_autonomous_generational_scenario(42).expect("fixture should build");
    let actor = generational.child_id.expect("fixture should create child");
    let target = SimId(1);
    set_sim_lot(&mut context, actor, LotId(2));
    set_sim_lot(&mut context, target, LotId(3));
    world.sim_positions.insert(actor, CellId(1));
    // Canonical cell of LotId(3) in the fixture layout (I-19).
    world.sim_positions.insert(target, CellId(2));
    world
        .sims
        .iter_mut()
        .find(|sim| sim.id == actor)
        .expect("actor should exist")
        .needs
        .social = Motive::new(0.2, 0.0, world.time);

    let district = autonomous_remote_social_fixture_layout();
    let mut streaming = StreamingState {
        budget: 2,
        ..StreamingState::default()
    };
    streaming
        .acquire_interest(
            &district,
            replatform_simulation::RegionId(1),
            world.time.tick.0,
        )
        .expect("actor region should load");
    streaming
        .acquire_interest(
            &district,
            replatform_simulation::RegionId(2),
            world.time.tick.0,
        )
        .expect("target region should load");
    (world, context, district, streaming)
}

#[test]
fn remote_social_unloaded_region_is_typed_and_preserves_state() {
    let (mut world, mut context, district, mut streaming) = configured_remote_fixture();
    let _ = streaming.release_interest(replatform_simulation::RegionId(2), world.time.tick.0);
    streaming
        .begin_eviction(replatform_simulation::RegionId(2))
        .expect("target region should begin eviction");
    streaming
        .complete_eviction(replatform_simulation::RegionId(2), world.time.tick.0)
        .expect("target region should unload");
    let before_context = context.snapshot();
    let before_sims = world.sims.clone();
    let before_positions = world.sim_positions.clone();
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();

    let report = advance_autonomous_remote_social_policy(
        &mut world,
        &mut context,
        &district,
        &mut streaming,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRemoteSocialConfig {
            enabled: true,
            max_candidates: 8,
            max_attempts: 1,
            max_movement_steps: 8,
            fault_injection: None,
        },
    );

    assert_eq!(report.disposition, RemoteSocialDisposition::TypedFailure);
    assert_eq!(report.failure, Some(RemoteSocialFailure::RegionUnavailable));
    assert!(!report.route_found);
    assert_eq!(world.sims, before_sims);
    assert_eq!(world.sim_positions, before_positions);
    assert_eq!(
        context.snapshot().relationships,
        before_context.relationships
    );
    assert_eq!(context.snapshot().sim_lots, before_context.sim_lots);
    assert!(report.canonical_state_unchanged_on_failure);
    assert!(report.transient_clean);
}

#[test]
fn remote_social_closed_topology_is_typed_and_preserves_state() {
    let (mut world, mut context, mut district, mut streaming) = configured_remote_fixture();
    district.macro_links[0].open = false;
    let before_context = context.snapshot();
    let before_sims = world.sims.clone();
    let before_positions = world.sim_positions.clone();
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();

    let report = advance_autonomous_remote_social_policy(
        &mut world,
        &mut context,
        &district,
        &mut streaming,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRemoteSocialConfig {
            enabled: true,
            max_candidates: 8,
            max_attempts: 1,
            max_movement_steps: 8,
            fault_injection: None,
        },
    );

    assert_eq!(report.disposition, RemoteSocialDisposition::TypedFailure);
    assert_eq!(report.failure, Some(RemoteSocialFailure::NoRoute));
    assert_eq!(world.sims, before_sims);
    assert_eq!(world.sim_positions, before_positions);
    assert_eq!(
        context.snapshot().relationships,
        before_context.relationships
    );
    assert_eq!(context.snapshot().sim_lots, before_context.sim_lots);
    assert!(report.canonical_state_unchanged_on_failure);
    assert!(report.transient_clean);
}

#[test]
fn remote_social_arrival_places_actor_on_target_lot_canonical_cell() {
    let (mut world, mut context, district, mut streaming) = configured_remote_fixture();
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();

    let report = advance_autonomous_remote_social_policy(
        &mut world,
        &mut context,
        &district,
        &mut streaming,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRemoteSocialConfig {
            enabled: true,
            max_candidates: 8,
            max_attempts: 1,
            max_movement_steps: 8,
            fault_injection: None,
        },
    );
    let actor = report.selected_actor.expect("policy must select an actor");

    assert_eq!(report.disposition, RemoteSocialDisposition::Verified);
    assert_eq!(report.actor_arrived_lot, Some(LotId(3)));
    // I-19: the position must belong to the arrived lot's canonical cell.
    assert_eq!(world.sim_positions.get(&actor), Some(&CellId(2)));
    assert_eq!(context.sim_lots.get(&actor), Some(&LotId(3)));
}

#[test]
fn remote_social_missing_canonical_cell_is_rejected_before_mutation() {
    let (mut world, mut context, mut district, mut streaming) = configured_remote_fixture();
    district.lot_cells.remove(&LotId(3));
    let before_positions = world.sim_positions.clone();
    let before_lots = context.snapshot().sim_lots;
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();

    let report = advance_autonomous_remote_social_policy(
        &mut world,
        &mut context,
        &district,
        &mut streaming,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRemoteSocialConfig {
            enabled: true,
            max_candidates: 8,
            max_attempts: 1,
            max_movement_steps: 8,
            fault_injection: None,
        },
    );

    let actor = report.selected_actor.expect("policy must select an actor");
    assert_eq!(report.disposition, RemoteSocialDisposition::TypedFailure);
    // The plan is validated before any movement starts, so a route whose
    // target lot has no canonical cell fails early instead of moving and
    // rolling back.
    assert_eq!(report.failure, Some(RemoteSocialFailure::InvalidRoute));
    assert_eq!(context.sim_lots.get(&actor), Some(&LotId(2)));
    assert_eq!(world.sim_positions.get(&actor), Some(&CellId(1)));
    assert_eq!(world.sim_positions, before_positions);
    assert_eq!(context.snapshot().sim_lots, before_lots);
    assert!(report.canonical_state_unchanged_on_failure);
}

#[test]
fn remote_social_retry_exhaustion_restores_location_and_cleans_transients() {
    let (mut world, mut context, district, mut streaming) = configured_remote_fixture();
    let before_context = context.snapshot();
    let before_sims = world.sims.clone();
    let before_positions = world.sim_positions.clone();
    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = ReservationTable::default();
    let mut trace = SimulationTrace::default();

    let report = advance_autonomous_remote_social_policy(
        &mut world,
        &mut context,
        &district,
        &mut streaming,
        &mut coordinator,
        &mut reservations,
        &mut trace,
        &AutonomousRemoteSocialConfig {
            enabled: true,
            max_candidates: 8,
            max_attempts: 1,
            max_movement_steps: 0,
            fault_injection: None,
        },
    );

    assert_eq!(report.disposition, RemoteSocialDisposition::TypedFailure);
    assert_eq!(report.failure, Some(RemoteSocialFailure::RetryExhausted));
    assert!(report.selected_actor.is_some());
    assert!(report.actor_restored_after_failure);
    assert_eq!(report.actor_arrived_lot, Some(LotId(2)));
    assert_eq!(world.sims, before_sims);
    assert_eq!(world.sim_positions, before_positions);
    assert_eq!(
        context.snapshot().relationships,
        before_context.relationships
    );
    assert_eq!(context.snapshot().sim_lots, before_context.sim_lots);
    assert!(report.canonical_state_unchanged_on_failure);
    assert!(report.transient_clean);
}

#[test]
fn remote_social_fault_injection_matrix_preserves_state_and_cleanup() {
    let cases = [
        (
            RemoteSocialFaultInjection::ParticipantMoved,
            RemoteSocialFailure::Interaction(replatform_app::InteractionFailure::ParticipantMoved),
        ),
        (
            RemoteSocialFaultInjection::ReservationLoss,
            RemoteSocialFailure::Interaction(replatform_app::InteractionFailure::LostReservation),
        ),
        (
            RemoteSocialFaultInjection::Interruption,
            RemoteSocialFailure::Interaction(replatform_app::InteractionFailure::Interrupted),
        ),
    ];

    for (fault, expected_failure) in cases {
        let (mut world, mut context, district, mut streaming) = configured_remote_fixture();
        let before_context = context.snapshot();
        let before_sims = world.sims.clone();
        let before_positions = world.sim_positions.clone();
        let mut coordinator = InteractionCoordinator::new();
        let mut reservations = ReservationTable::default();
        let mut trace = SimulationTrace::default();

        let report = advance_autonomous_remote_social_policy(
            &mut world,
            &mut context,
            &district,
            &mut streaming,
            &mut coordinator,
            &mut reservations,
            &mut trace,
            &AutonomousRemoteSocialConfig {
                enabled: true,
                max_candidates: 8,
                max_attempts: 1,
                max_movement_steps: 8,
                fault_injection: Some(fault),
            },
        );

        assert_eq!(report.disposition, RemoteSocialDisposition::TypedFailure);
        assert_eq!(report.failure, Some(expected_failure));
        assert!(report.route_found);
        assert!(report.interaction_started);
        assert!(report.actor_restored_after_failure);
        // Records the lot actually reached before rollback; canonical location
        // restoration to the origin is asserted against the snapshot below.
        assert_eq!(report.actor_arrived_lot, Some(LotId(3)));
        assert_eq!(world.sims, before_sims);
        assert_eq!(world.sim_positions, before_positions);
        assert_eq!(
            context.snapshot().relationships,
            before_context.relationships
        );
        assert_eq!(context.snapshot().sim_lots, before_context.sim_lots);
        assert!(report.canonical_state_unchanged_on_failure);
        assert!(report.transient_clean);
        assert!(!coordinator.is_active());
        assert!(reservations.reservations().is_empty());
    }
}
