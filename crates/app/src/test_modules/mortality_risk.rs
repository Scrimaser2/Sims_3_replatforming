use super::mortality_risk::run_autonomous_mortality_characterization;

#[test]
fn mortality_characterization_is_bounded_and_continues_identically() {
    let report = run_autonomous_mortality_characterization(&[42, 43, 44], 3).unwrap();

    assert_eq!(report.schema_version, 1);
    assert_eq!(report.seeds, 3);
    assert_eq!(report.steps, 3);
    assert_eq!(report.candidates, 9);
    assert_eq!(report.requests, 6);
    assert_eq!(report.applied, 6);
    assert_eq!(report.failed, 0);
    assert_eq!(report.deferred, 0);
    assert_eq!(report.natural_deaths, 6);
    assert_eq!(report.retained_empty_households, 2);
    assert!(report.repeated_equal);
    assert!(report.checkpoint_continuation_equal);
    assert!(report.compact_continuation_equal);
    assert!(report.lifecycle_valid);
    assert!(report.estate_valid);
    assert!(report.population_valid);
}
