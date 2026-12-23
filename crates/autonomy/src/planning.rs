//! Bounded per-need plan construction over the affordance catalog and the
//! legacy Hunger GOAP.

use crate::arbitration::{best_affordance, decision_thresholds, has_food_object, urgency};
use crate::{
    ActionPlan, AutonomyManifest, CandidateRejectionReason, DecisionExplanation, DecisionReason,
    Goal, NeedUtility, ScoreFactor, UtilitySelection, UtilitySource, MAX_PLAN_LENGTH,
};
use replatform_simulation::{
    affordance_definition, Action, ActionId, ActionKind, DailyPhase, NeedKind, ObjectSlotTable,
    Sim, SimulationContext, WorldState,
};

fn need_factor_name(need: NeedKind) -> &'static str {
    match need {
        NeedKind::Hunger => "hunger_deficit",
        NeedKind::Social => "social_deficit",
        NeedKind::Energy => "energy_deficit",
        NeedKind::Hygiene => "hygiene_deficit",
        NeedKind::Bladder => "bladder_deficit",
        NeedKind::Fun => "fun_deficit",
    }
}

pub(crate) fn decision_reason_for_need(need: NeedKind) -> DecisionReason {
    match need {
        NeedKind::Hunger => DecisionReason::HungerNeed,
        NeedKind::Social => DecisionReason::SocialNeed,
        NeedKind::Energy => DecisionReason::RestNeed,
        _ => DecisionReason::NeedAffordance,
    }
}

fn explanation_for(
    selection: &UtilitySelection,
    selected_goal: Option<Goal>,
) -> DecisionExplanation {
    DecisionExplanation {
        candidates: selection
            .candidates
            .iter()
            .map(|candidate| ScoreFactor {
                name: need_factor_name(candidate.need),
                value: candidate.score.max(0.0),
            })
            .collect(),
        selected_goal,
        rejection_reasons: Vec::new(),
        typed_rejection_reasons: selection
            .candidates
            .iter()
            .filter(|candidate| !candidate.availability)
            .map(|candidate| CandidateRejectionReason::NoAffordance(candidate.need))
            .collect(),
    }
}

/// Builds the selected candidate's plan, if it has an action-backed source.
pub(crate) fn plan_for_selection(selection: &UtilitySelection) -> Option<ActionPlan> {
    let selected = selection.selected?;
    match selected.source {
        Some(UtilitySource::SocialIntent { .. }) | None => None,
        Some(source) => plan_for_source(selected.need, source, selection),
    }
}

/// Legacy explained empty plan when Hunger is urgent but no food exists.
pub(crate) fn no_food_fallback(selection: &UtilitySelection) -> Option<ActionPlan> {
    let hunger_without_food = selection.candidates.iter().any(|candidate| {
        candidate.need == NeedKind::Hunger && !candidate.availability && candidate.source.is_none()
    });
    if !hunger_without_food {
        return None;
    }
    let mut explanation = explanation_for(selection, None);
    explanation.rejection_reasons.push("no_food_object");
    explanation
        .typed_rejection_reasons
        .push(CandidateRejectionReason::NoFoodObject);
    Some(ActionPlan {
        actions: Vec::new(),
        explanation,
    })
}

pub(crate) fn plan_for_source(
    need: NeedKind,
    source: UtilitySource,
    selection: &UtilitySelection,
) -> Option<ActionPlan> {
    match source {
        UtilitySource::HungerGoap => Some(ActionPlan {
            actions: search_plan(&[SELECT_FOOD, PREPARE_EAT, EAT]),
            explanation: explanation_for(selection, Some(Goal::SatisfyHunger)),
        }),
        UtilitySource::Affordance { affordance, object } => {
            let definition = affordance_definition(affordance)?;
            let goal = if need == NeedKind::Energy {
                Goal::Rest
            } else {
                Goal::SatisfyNeed(need)
            };
            Some(ActionPlan {
                actions: vec![Action::new_targeted(
                    ActionId(0),
                    ActionKind::Interact(affordance),
                    object,
                    definition.duration_ticks,
                )],
                explanation: explanation_for(selection, Some(goal)),
            })
        }
        UtilitySource::SocialIntent { .. } => None,
    }
}

/// Builds a plan for one need through the same bounded catalog search.
pub fn plan_for_need(
    world: &WorldState,
    sim: &Sim,
    context: &SimulationContext,
    need: NeedKind,
    manifest: &AutonomyManifest,
) -> Option<ActionPlan> {
    let slots = ObjectSlotTable::from_world(world);
    let thresholds = decision_thresholds(context, sim.id, world.time.tick);
    let threshold_urgent = match need {
        NeedKind::Hunger => {
            !sim.needs
                .meets_threshold(NeedKind::Hunger, world.time, thresholds.hunger_priority)
        }
        NeedKind::Social => {
            !sim.needs
                .meets_threshold(NeedKind::Social, world.time, thresholds.social_need)
        }
        _ => sim.needs.is_urgent(need, world.time),
    };
    let source = if need == NeedKind::Hunger && threshold_urgent && has_food_object(world) {
        Some(UtilitySource::HungerGoap)
    } else {
        best_affordance(world, &slots, need)
            .map(|(affordance, object)| UtilitySource::Affordance { affordance, object })
    }?;
    let selection = UtilitySelection {
        candidates: vec![NeedUtility {
            need,
            urgency: urgency(sim, need, world.time),
            routine_weight: manifest.routine_weight(DailyPhase::at(world.time), need),
            stage_weight: 1.0,
            trait_weight: 1.0,
            work_window_weight: 1.0,
            goal_weight: 1.0,
            availability: true,
            path_cost: 0.0,
            score: urgency(sim, need, world.time),
            source: Some(source),
        }],
        selected: None,
    };
    plan_for_source(need, source, &selection)
}

/// Legacy GOAP facts for the Hunger plan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Fact {
    FoodSelected,
    MealPrepared,
}

#[derive(Clone, Copy, Debug)]
struct ActionDefinition {
    kind: ActionKind,
    duration_ticks: u32,
    preconditions: &'static [Fact],
    effects: &'static [Fact],
    cost: u32,
}

const SELECT_FOOD: ActionDefinition = ActionDefinition {
    kind: ActionKind::SelectFood,
    duration_ticks: 1,
    preconditions: &[],
    effects: &[Fact::FoodSelected],
    cost: 1,
};
const PREPARE_EAT: ActionDefinition = ActionDefinition {
    kind: ActionKind::PrepareEat,
    duration_ticks: 1,
    preconditions: &[Fact::FoodSelected],
    effects: &[Fact::MealPrepared],
    cost: 1,
};
const EAT: ActionDefinition = ActionDefinition {
    kind: ActionKind::Eat,
    duration_ticks: 1,
    preconditions: &[Fact::MealPrepared],
    effects: &[],
    cost: 1,
};

fn search_plan(definitions: &[ActionDefinition]) -> Vec<Action> {
    let mut best: Option<(u32, Vec<&ActionDefinition>)> = None;
    search_plan_candidates(definitions, &[], &[], 0, &mut best);
    best.map(|(_, definitions)| {
        definitions
            .into_iter()
            .map(|definition| Action::new(ActionId(0), definition.kind, definition.duration_ticks))
            .collect()
    })
    .unwrap_or_default()
}

fn search_plan_candidates<'a>(
    definitions: &'a [ActionDefinition],
    facts: &[Fact],
    selected: &[&'a ActionDefinition],
    cost: u32,
    best: &mut Option<(u32, Vec<&'a ActionDefinition>)>,
) {
    if selected.len() >= MAX_PLAN_LENGTH {
        return;
    }
    for definition in definitions {
        if !definition
            .preconditions
            .iter()
            .all(|fact| facts.contains(fact))
        {
            continue;
        }
        let mut next_facts = facts.to_vec();
        next_facts.extend(definition.effects.iter().copied());
        let mut next_selected = selected.to_vec();
        next_selected.push(definition);
        let next_cost = cost + definition.cost;
        let goal_reached = definition.kind == ActionKind::Eat;
        if goal_reached
            && best
                .as_ref()
                .is_none_or(|(best_cost, _)| next_cost < *best_cost)
        {
            *best = Some((next_cost, next_selected.clone()));
        }
        if !goal_reached {
            search_plan_candidates(definitions, &next_facts, &next_selected, next_cost, best);
        }
    }
}
