use super::story_progression::{
    run_story_progression_characterization, story_progression_has_repeated_chain,
    CharacterizationDisposition, StoryProgressionManifest, STORY_PROGRESSION_SCHEMA_VERSION,
};
use replatform_simulation::SimId;

#[test]
fn story_progression_report_is_bounded_deterministic_and_classifies_deferred_domains() {
    let report = run_story_progression_characterization(Default::default()).unwrap();

    assert_eq!(
        report.manifest.schema_version,
        STORY_PROGRESSION_SCHEMA_VERSION
    );
    assert_eq!(report.manifest.century.sims, 500);
    assert_eq!(report.manifest.century.years, 100);
    assert_eq!(report.manifest.century.checkpoint_count, 100);
    assert_eq!(report.checkpoints.len(), 100);
    assert!(report.births_observed > 0);
    assert_eq!(report.deaths_observed, 0);
    assert_eq!(report.estate_outcomes_observed, 0);
    assert!(report.career_assignments_observed >= 2);
    assert_eq!(report.preconditions.len(), 1);
    assert_eq!(
        report.preconditions[0].label,
        "near-positive-relationship-pair"
    );
    assert_eq!(report.preconditions[0].subjects, (SimId(1), SimId(2)));
    assert!(report.preconditions[0].excluded_from_runtime_provenance);
    assert!(report.repeated_equal);
    assert!(report.continuation_equal);
    assert!(story_progression_has_repeated_chain(&report));
    assert_eq!(report.invariant_violations, 0);
    assert!(report.provenance.len() <= report.manifest.provenance_capacity);
    assert!(report
        .checkpoints
        .windows(2)
        .all(|window| window[1].births_applied >= window[0].births_applied));

    let death_estate = report
        .decisions
        .iter()
        .find(|decision| decision.dimension == "death-estate")
        .unwrap();
    assert_eq!(
        death_estate.disposition,
        CharacterizationDisposition::Deferred
    );
}

#[test]
fn story_progression_manifest_rejects_unbounded_or_wrong_schema_inputs() {
    let manifest = StoryProgressionManifest {
        schema_version: STORY_PROGRESSION_SCHEMA_VERSION + 1,
        ..Default::default()
    };
    assert!(run_story_progression_characterization(manifest).is_err());

    let manifest = StoryProgressionManifest {
        provenance_capacity: 0,
        ..Default::default()
    };
    assert!(run_story_progression_characterization(manifest).is_err());

    let manifest = StoryProgressionManifest {
        declared_preconditions: 2,
        ..Default::default()
    };
    assert!(run_story_progression_characterization(manifest).is_err());
}
