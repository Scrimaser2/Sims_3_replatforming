use replatform_app::{
    run_cross_lot_navigation_evidence, CrossLotNavigationDisposition,
    CROSS_LOT_NAVIGATION_SCHEMA_VERSION,
};

#[test]
fn cross_lot_report_verifies_continuation_and_recovery_boundaries() {
    let report = run_cross_lot_navigation_evidence(42).expect("cross-lot report should run");

    assert_eq!(report.schema_version, CROSS_LOT_NAVIGATION_SCHEMA_VERSION);
    assert_eq!(report.source_task, "TASK-051");
    assert_eq!(report.genealogy_edges, 2);
    assert_eq!(report.route_lots, 2);
    assert_eq!(report.required_regions, 2);
    assert_eq!(report.actor_arrived_lot, report.target_lot);
    // I-19: macro arrival places the actor on the arrived lot's canonical
    // cell (distinct from the origin lot's cell in this fixture).
    assert!(report.actor_position_in_arrived_lot);
    assert!(report.interaction_completed);
    assert!(report.population_valid);
    assert!(report.leases_released);
    assert!(report.equal_seed_deterministic);
    assert!(report.checkpoint_continuation_matches);
    assert!(report.unloaded_region_rejected && report.unloaded_region_no_mutation);
    assert!(report.closed_link_rejected && report.closed_link_no_mutation);
    assert!(report.malformed_plan_rejected && report.malformed_plan_no_mutation);
    assert!(report.interrupted_movement_released && report.interrupted_movement_no_mutation);
    assert!(report.cross_lot_social_rejected && report.cross_lot_social_no_mutation);
    assert!(report.local_arrival_failure_recovered);
    assert!(report.local_participant_moved_recovered);
    assert!(report.local_reservation_loss_recovered);
    assert_eq!(report.disposition, CrossLotNavigationDisposition::Verified);
}
