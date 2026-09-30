use crate::{run_demographic_positive_cohort_fixture, DEMOGRAPHIC_FUNNEL_FIXTURE_ID};
use replatform_simulation::RelationshipKey;

#[test]
fn positive_cohort_fixture_tracks_runtime_born_sim_through_adulthood_and_later_birth() {
    let report = run_demographic_positive_cohort_fixture(42).unwrap();

    assert_eq!(report.fixture_id, DEMOGRAPHIC_FUNNEL_FIXTURE_ID);
    assert!(RelationshipKey::new(report.pair.0, report.pair.1).is_some());
    assert!(report.household_join_applied);
    assert_eq!(report.family_decision_tick, report.interaction_tick);
    assert!(report.birth_tick > report.family_decision_tick);
    assert_ne!(report.family_event_id, report.birth_request_event_id);

    // The first applied BirthRequest creates the runtime-born participant.
    assert_ne!(report.child_id, report.pair.0);
    assert_ne!(report.child_id, report.pair.1);
    assert_eq!(
        report.adult_transition_tick.0,
        report.birth_tick.0 + 2,
        "the fixture's lifecycle owner should advance the newborn to Adult"
    );
    assert!(report.downstream_interaction_tick > report.adult_transition_tick);
    assert_ne!(report.interaction_id, report.downstream_interaction_id);

    // That participant then appears in a distinct later owner-applied birth.
    assert_ne!(
        report.birth_request_event_id,
        report.subsequent_birth_event_id
    );
    assert!(report.subsequent_birth_tick > report.downstream_interaction_tick);
    assert_ne!(report.child_id, report.subsequent_birth_child_id);
    assert_eq!(report.subsequent_birth_participants, 1);
    assert!(report.repeated_equal);
}
