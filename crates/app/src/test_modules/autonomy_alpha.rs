use crate::run_needs_traits_emotions_alpha;
use replatform_autonomy::DecisionReason;
use replatform_simulation::SimId;

#[test]
fn ten_sim_autonomy_scenario_repeats_decisions_and_owner_effects() {
    let first = run_needs_traits_emotions_alpha(42).expect("fixture should build");
    let repeated = run_needs_traits_emotions_alpha(42).expect("same fixture should build");

    assert_eq!(first.sims, 10);
    assert_eq!(first.decisions, 10);
    assert_eq!(first.diagnostics.len(), 10);
    assert_eq!(first, repeated);
    assert!(first.hunger_decisions > 0);
    assert!(first.social_decisions > 0);
    assert_eq!(first.completed_meals, first.hunger_decisions);
    assert_eq!(first.stuck_sims, 0);
    assert!(first.social_interactions > 0);
    let emotion_driven_social = first.diagnostics.iter().any(|diagnostic| {
        diagnostic.sim_id == SimId(1)
            && diagnostic.reason == DecisionReason::SocialNeed
            && diagnostic.emotion_pressure < 0
    });
    assert!(emotion_driven_social);
}
