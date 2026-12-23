//! Opt-in 10-Sim needs/traits/emotions autonomy characterization.

use crate::alpha_neighborhood::{
    build_alpha_neighborhood, AlphaNeighborhoodError, AlphaNeighborhoodManifest,
};
use replatform_autonomy::{DecisionReason, Planner};
use replatform_simulation::{
    advance_action_queues, apply_social_interaction, recover_interrupted_action,
    try_enqueue_actions, GameTime, InteractionId, Motive, ObjectId, SimId, SimulationTrace,
    SocialContext, SocialInteractionRequest, Tick,
};
use replatform_world::{WorldObject, WorldObjectKind};

pub const AUTONOMY_ALPHA_SIM_COUNT: usize = 10;
const ACTION_SETTLEMENT_TICKS: usize = 4;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AutonomyAlphaReport {
    pub sims: usize,
    pub decisions: usize,
    pub hunger_decisions: usize,
    pub social_decisions: usize,
    pub other_decisions: usize,
    pub actions_enqueued: usize,
    pub actions_truncated: usize,
    pub completed_meals: usize,
    pub social_interactions: usize,
    pub interrupted_actions_recovered: usize,
    pub action_recovery_failures: usize,
    pub stuck_sims: usize,
    pub diagnostics: Vec<replatform_autonomy::DailyDecisionDiagnostic>,
    pub decision_digest: u64,
    pub effect_digest: u64,
}

pub fn run_needs_traits_emotions_alpha(
    seed: u64,
) -> Result<AutonomyAlphaReport, AlphaNeighborhoodError> {
    let mut fixture = build_alpha_neighborhood(AlphaNeighborhoodManifest {
        seed,
        ..AlphaNeighborhoodManifest::default()
    })?;
    fixture.world.objects.push(WorldObject {
        id: ObjectId(1),
        kind: WorldObjectKind::Fridge,
    });

    for sim in &mut fixture.world.sims {
        let hunger = match sim.id.0 {
            1 => 0.8,
            2 => 0.45,
            4 => 0.43,
            id if id % 2 == 1 => 0.15,
            _ => 0.8,
        };
        sim.needs.hunger = Motive::new(hunger, 0.0, GameTime::new(fixture.world.time.tick));
        let social_need = if sim.id == SimId(1) { 0.58 } else { 0.63 };
        sim.needs.social = Motive::new(social_need, 0.0, GameTime::new(fixture.world.time.tick));
        if let Some(traits) = fixture.context.traits.get_mut(&sim.id) {
            traits.sociability = if sim.id.0 % 3 == 0 { 80 } else { -20 };
            traits.temper = if sim.id.0 % 4 == 0 { 80 } else { 0 };
        }
    }

    let mut trace = SimulationTrace::default();
    let lot = fixture.context.sim_lots.get(&SimId(1)).copied();
    if let Some(lot_id) = lot {
        let _ = apply_social_interaction(
            &fixture.world,
            &mut fixture.context,
            &mut trace,
            SocialInteractionRequest {
                interaction_id: InteractionId(1),
                actor: SimId(1),
                target: SimId(2),
                kind: replatform_simulation::SocialInteractionKind::Compliment,
                context: SocialContext {
                    tick: fixture.world.time.tick,
                    lot_id: Some(lot_id),
                },
            },
        );
    }

    let mut report = AutonomyAlphaReport {
        sims: fixture.world.sims.len(),
        ..AutonomyAlphaReport::default()
    };
    let planner = Planner;
    let sim_ids = fixture
        .world
        .sims
        .iter()
        .map(|sim| sim.id)
        .collect::<Vec<_>>();
    for sim_id in sim_ids {
        let Some(explained) =
            planner.choose_daily_decision_with_diagnostic(&fixture.world, sim_id, &fixture.context)
        else {
            report.other_decisions += 1;
            continue;
        };
        report.decisions += 1;
        report.decision_digest = digest_decision(report.decision_digest, &explained.diagnostic);
        report.diagnostics.push(explained.diagnostic);
        match explained.diagnostic.reason {
            DecisionReason::HungerNeed => report.hunger_decisions += 1,
            DecisionReason::SocialNeed => report.social_decisions += 1,
            _ => report.other_decisions += 1,
        }
        match explained.decision {
            replatform_autonomy::DailyDecision::Action { plan, .. } => {
                if let Some(sim) = fixture.world.sims.iter_mut().find(|sim| sim.id == sim_id) {
                    if sim.actions.len().saturating_add(plan.actions.len())
                        <= replatform_autonomy::MAX_ACTION_QUEUE_LENGTH
                    {
                        report.actions_enqueued += 1;
                        let outcome = try_enqueue_actions(sim, plan.actions);
                        if outcome.truncated {
                            report.actions_truncated += 1;
                        }
                    }
                }
            }
            replatform_autonomy::DailyDecision::RecoverInterrupted { .. } => {
                if recover_interrupted_action(&mut fixture.world, sim_id, &mut trace) {
                    report.interrupted_actions_recovered += 1;
                } else {
                    report.action_recovery_failures += 1;
                }
            }
            replatform_autonomy::DailyDecision::Social { intent, .. } => {
                let lot_id = fixture.context.sim_lots.get(&intent.actor).copied();
                let interaction_id = InteractionId(2 + report.social_interactions as u64);
                let request = SocialInteractionRequest {
                    interaction_id,
                    actor: intent.actor,
                    target: intent.target,
                    kind: intent.kind,
                    context: SocialContext {
                        tick: fixture.world.time.tick,
                        lot_id,
                    },
                };
                if apply_social_interaction(
                    &fixture.world,
                    &mut fixture.context,
                    &mut trace,
                    request,
                )
                .is_ok()
                {
                    report.social_interactions += 1;
                    report.effect_digest = report
                        .effect_digest
                        .wrapping_mul(1_099_511_628_211)
                        .wrapping_add(interaction_id.0 ^ intent.actor.0 ^ intent.target.0);
                }
            }
            _ => {}
        }
    }

    for _ in 0..ACTION_SETTLEMENT_TICKS {
        advance_action_queues(&mut fixture.world, &mut fixture.context, &mut trace);
        fixture.world.time.tick = Tick(fixture.world.time.tick.0.saturating_add(1));
    }
    report.completed_meals = trace
        .events()
        .filter(|event| event.name == "hunger_restored")
        .count();
    report.effect_digest ^= trace.replay_hash();
    report.stuck_sims = fixture
        .world
        .sims
        .iter()
        .filter(|sim| !sim.actions.is_empty())
        .count();
    Ok(report)
}

fn digest_decision(digest: u64, diagnostic: &replatform_autonomy::DailyDecisionDiagnostic) -> u64 {
    let reason: u64 = match diagnostic.reason {
        DecisionReason::ContinueAction => 1,
        DecisionReason::RecoverInterruptedAction => 2,
        DecisionReason::ContinueMovement => 3,
        DecisionReason::ReturnHome => 4,
        DecisionReason::HungerNeed => 5,
        DecisionReason::RestNeed => 6,
        DecisionReason::SocialNeed => 7,
        DecisionReason::NoEligibleAction => 8,
        DecisionReason::NoFoodObject => 9,
        DecisionReason::ActionQueueFull => 10,
        DecisionReason::NeedAffordance => 11,
        DecisionReason::InterruptStuckAction => 12,
        DecisionReason::AbandonStuckAction => 13,
        DecisionReason::AbandonInterruptedAction => 14,
        DecisionReason::PreemptCriticalNeed => 15,
    };
    digest
        .wrapping_mul(1_099_511_628_211)
        .wrapping_add(diagnostic.sim_id.0 ^ (reason << 48))
        .wrapping_add(u64::from(diagnostic.hunger_milli))
        .wrapping_add(u64::from(diagnostic.social_need_milli) << 16)
}
