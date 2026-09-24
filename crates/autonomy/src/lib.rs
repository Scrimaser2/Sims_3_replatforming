//! Autonomy boundary; Utility AI and GOAP are implemented in a later task.

use replatform_simulation::{
    Action, ActionKind, ActionStatus, ActivityLevel, DailyPhase, HouseholdId, LotId, SimId,
    SimulationContext, SimulationTrace, SocialInteractionKind, TraceEvent, WorldObjectKind,
    WorldState, SOCIAL_NEED_INTENT_THRESHOLD,
};

pub const HUNGER_PLAN_THRESHOLD: f32 = 0.4;
pub const MAX_PLAN_LENGTH: usize = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Goal {
    SatisfyHunger,
    Rest,
}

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

#[derive(Clone, Debug, PartialEq)]
pub struct ScoreFactor {
    pub name: &'static str,
    pub value: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DecisionExplanation {
    pub candidates: Vec<ScoreFactor>,
    pub selected_goal: Option<Goal>,
    pub rejection_reasons: Vec<&'static str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActionPlan {
    pub actions: Vec<Action>,
    pub explanation: DecisionExplanation,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DailyDecision {
    ContinueCurrent {
        phase: DailyPhase,
    },
    ReturnHome {
        phase: DailyPhase,
        household: HouseholdId,
        from: LotId,
        target: LotId,
    },
    Action {
        phase: DailyPhase,
        plan: ActionPlan,
    },
    Social {
        phase: DailyPhase,
        intent: SocialInteractionIntent,
    },
    Idle {
        phase: DailyPhase,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SocialInteractionIntent {
    pub actor: SimId,
    pub target: SimId,
    pub kind: SocialInteractionKind,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Planner;

impl Planner {
    pub fn choose_daily_decision(
        &self,
        world: &WorldState,
        sim_id: SimId,
        context: &SimulationContext,
    ) -> Option<DailyDecision> {
        let sim = world.sims.iter().find(|sim| sim.id == sim_id)?;
        let phase = DailyPhase::at(world.time);
        if sim.actions.front().is_some_and(|action| {
            matches!(action.status, ActionStatus::Queued | ActionStatus::Running)
        }) || world.movements.contains_key(&sim_id)
        {
            return Some(DailyDecision::ContinueCurrent { phase });
        }
        if let (Some(home_lot), Some(current_lot)) = (
            context.household_homes.get(&sim.household).copied(),
            context.sim_lots.get(&sim_id).copied(),
        ) {
            if home_lot != current_lot {
                return Some(DailyDecision::ReturnHome {
                    phase,
                    household: sim.household,
                    from: current_lot,
                    target: home_lot,
                });
            }
        }
        if sim.hunger.value_at(world.time) >= HUNGER_PLAN_THRESHOLD {
            if let Some(intent) = self.choose_social_intent(world, context, sim_id) {
                return Some(DailyDecision::Social { phase, intent });
            }
        }
        if let Some(plan) = self.choose_plan(world, sim_id, context) {
            return Some(DailyDecision::Action { phase, plan });
        }
        self.choose_social_intent(world, context, sim_id)
            .map(|intent| DailyDecision::Social { phase, intent })
            .or(Some(DailyDecision::Idle { phase }))
    }

    pub fn choose_daily_plan(
        &self,
        world: &WorldState,
        sim_id: SimId,
        context: &SimulationContext,
    ) -> Option<(DailyPhase, ActionPlan)> {
        match self.choose_daily_decision(world, sim_id, context)? {
            DailyDecision::Action { phase, plan } => Some((phase, plan)),
            DailyDecision::ContinueCurrent { .. }
            | DailyDecision::ReturnHome { .. }
            | DailyDecision::Social { .. }
            | DailyDecision::Idle { .. } => None,
        }
    }

    pub fn choose_social_intent(
        &self,
        world: &WorldState,
        context: &SimulationContext,
        actor_id: SimId,
    ) -> Option<SocialInteractionIntent> {
        let actor = world.sims.iter().find(|sim| sim.id == actor_id)?;
        if actor.social_need.value_at(world.time) >= SOCIAL_NEED_INTENT_THRESHOLD
            || !is_socially_active(context, actor_id)
        {
            return None;
        }
        let actor_lot = context.sim_lots.get(&actor_id)?;
        world
            .sims
            .iter()
            .filter(|candidate| candidate.id != actor_id)
            .filter(|candidate| is_socially_active(context, candidate.id))
            .filter(|candidate| context.sim_lots.get(&candidate.id) == Some(actor_lot))
            .filter(|candidate| world.sim_positions.contains_key(&candidate.id))
            .filter(|candidate| !world.movements.contains_key(&candidate.id))
            .filter(|candidate| {
                !candidate.actions.front().is_some_and(|action| {
                    matches!(
                        action.status,
                        replatform_simulation::ActionStatus::Queued
                            | replatform_simulation::ActionStatus::Running
                    )
                })
            })
            .min_by_key(|candidate| candidate.id)
            .map(|candidate| SocialInteractionIntent {
                actor: actor_id,
                target: candidate.id,
                kind: SocialInteractionKind::Greet,
            })
    }

    pub fn choose_plan(
        &self,
        world: &WorldState,
        sim_id: SimId,
        _context: &SimulationContext,
    ) -> Option<ActionPlan> {
        let sim = world.sims.iter().find(|sim| sim.id == sim_id)?;

        let hunger = sim.hunger.value_at(world.time);
        let has_food_object = world
            .objects
            .iter()
            .any(|object| object.kind == WorldObjectKind::Fridge);
        let mut explanation = DecisionExplanation {
            candidates: vec![ScoreFactor {
                name: "hunger_deficit",
                value: 1.0 - hunger,
            }],
            selected_goal: None,
            rejection_reasons: Vec::new(),
        };

        if hunger < HUNGER_PLAN_THRESHOLD {
            if !has_food_object {
                explanation.rejection_reasons.push("no_food_object");
                return Some(ActionPlan {
                    actions: Vec::new(),
                    explanation,
                });
            }
            explanation.selected_goal = Some(Goal::SatisfyHunger);
            return Some(ActionPlan {
                actions: search_plan(&[SELECT_FOOD, PREPARE_EAT, EAT]),
                explanation,
            });
        }

        if world
            .objects
            .iter()
            .any(|object| object.kind == WorldObjectKind::Bed)
        {
            explanation.selected_goal = Some(Goal::Rest);
            let bed_id = world
                .objects
                .iter()
                .find(|object| object.kind == WorldObjectKind::Bed)
                .map(|object| object.id)?;
            return Some(ActionPlan {
                actions: vec![
                    Action::new_targeted(
                        replatform_simulation::ActionId(0),
                        ActionKind::UseObject,
                        bed_id,
                        1,
                    ),
                    Action::new(replatform_simulation::ActionId(0), ActionKind::Sleep, 20),
                ],
                explanation,
            });
        }

        None
    }
}

fn is_socially_active(context: &SimulationContext, sim_id: SimId) -> bool {
    !matches!(
        context.activities.get(&sim_id).map(|state| state.level),
        Some(ActivityLevel::Background | ActivityLevel::Historical)
    )
}

fn search_plan(definitions: &[ActionDefinition]) -> Vec<Action> {
    let mut best: Option<(u32, Vec<&ActionDefinition>)> = None;
    search_plan_candidates(definitions, &[], &[], 0, &mut best);
    best.map(|(_, definitions)| {
        definitions
            .into_iter()
            .map(|definition| {
                Action::new(
                    replatform_simulation::ActionId(0),
                    definition.kind,
                    definition.duration_ticks,
                )
            })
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

pub fn trace_decision(
    trace: &mut SimulationTrace,
    tick: replatform_simulation::Tick,
    sim_id: SimId,
    explanation: &DecisionExplanation,
) {
    trace.push(TraceEvent {
        tick,
        name: "decision_selected",
        value: sim_id.0,
    });
    if let Some(goal) = explanation.selected_goal {
        trace.push(TraceEvent {
            tick,
            name: "decision_goal",
            value: match goal {
                Goal::SatisfyHunger => 1,
                Goal::Rest => 2,
            },
        });
    }
    for reason in &explanation.rejection_reasons {
        trace.push(TraceEvent {
            tick,
            name: match *reason {
                "no_food_object" => "decision_rejected_no_food",
                _ => "decision_rejected",
            },
            value: sim_id.0,
        });
    }
    for factor in &explanation.candidates {
        trace.push(TraceEvent {
            tick,
            name: factor.name,
            value: (factor.value.clamp(0.0, 1.0) * 1_000.0) as u64,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use replatform_simulation::{
        ActionQueue, GameTime, Household, HouseholdId, Motive, ObjectId, Sim, SimulationTrace,
        Tick, WorldObject, WorldState,
    };

    fn world_with_hunger(value: f32, has_fridge: bool) -> WorldState {
        WorldState {
            time: GameTime::new(replatform_simulation::Tick(0)),
            sims: vec![Sim {
                id: SimId(1),
                household: HouseholdId(1),
                hunger: Motive::new(value, 0.0, GameTime::new(replatform_simulation::Tick(0))),
                social_need: Motive::default(),
                actions: ActionQueue::new(),
                next_action_id: 1,
            }],
            households: vec![Household { id: HouseholdId(1) }],
            objects: has_fridge
                .then_some(WorldObject {
                    id: ObjectId(1),
                    kind: WorldObjectKind::Fridge,
                })
                .into_iter()
                .collect(),
            layout: Default::default(),
            sim_positions: Default::default(),
            movements: Default::default(),
        }
    }

    #[test]
    fn hungry_sim_gets_explainable_three_step_plan() {
        let context = SimulationContext::new(replatform_simulation::SimulationSeed(42));
        let plan = Planner.choose_plan(&world_with_hunger(0.1, true), SimId(1), &context);

        let plan = plan.expect("hungry Sim with fridge should receive a plan");
        assert_eq!(plan.actions.len(), MAX_PLAN_LENGTH);
        assert_eq!(plan.explanation.selected_goal, Some(Goal::SatisfyHunger));
        assert_eq!(plan.explanation.candidates[0].name, "hunger_deficit");
    }

    #[test]
    fn satisfied_sim_does_not_receive_hunger_plan() {
        let context = SimulationContext::new(replatform_simulation::SimulationSeed(42));
        let plan = Planner.choose_plan(&world_with_hunger(0.9, true), SimId(1), &context);

        assert!(plan.is_none());
    }

    #[test]
    fn missing_food_is_explained_without_actions() {
        let context = SimulationContext::new(replatform_simulation::SimulationSeed(42));
        let plan = Planner
            .choose_plan(&world_with_hunger(0.1, false), SimId(1), &context)
            .expect("planner should explain an unsatisfied goal");

        assert!(plan.actions.is_empty());
        assert_eq!(plan.explanation.rejection_reasons, vec!["no_food_object"]);
    }

    #[test]
    fn bed_object_gets_rest_plan_with_use_and_sleep_actions() {
        let mut world = world_with_hunger(0.9, false);
        world.objects.push(WorldObject {
            id: ObjectId(2),
            kind: WorldObjectKind::Bed,
        });
        let context = SimulationContext::new(replatform_simulation::SimulationSeed(42));

        let plan = Planner
            .choose_plan(&world, SimId(1), &context)
            .expect("bed should provide a rest plan");

        assert_eq!(plan.explanation.selected_goal, Some(Goal::Rest));
        assert_eq!(plan.actions[0].kind, ActionKind::UseObject);
        assert_eq!(plan.actions[0].target, Some(ObjectId(2)));
        assert_eq!(plan.actions[1].kind, ActionKind::Sleep);
    }

    #[test]
    fn one_sim_completes_food_then_bed_and_sleep_plan() {
        let mut world = world_with_hunger(0.1, true);
        world.objects.push(WorldObject {
            id: ObjectId(2),
            kind: WorldObjectKind::Bed,
        });
        let mut context = SimulationContext::new(replatform_simulation::SimulationSeed(42));
        let mut trace = SimulationTrace::default();
        let scheduler = replatform_simulation::Scheduler::default()
            .with_system(replatform_simulation::advance_action_queues);

        let food_plan = Planner
            .choose_plan(&world, SimId(1), &context)
            .expect("hungry Sim should receive a food plan");
        replatform_simulation::enqueue_actions(&mut world.sims[0], food_plan.actions);
        for _ in 0..3 {
            scheduler.step(&mut world, &mut context, &mut trace);
        }

        let rest_plan = Planner
            .choose_plan(&world, SimId(1), &context)
            .expect("fed Sim should receive a rest plan");
        replatform_simulation::enqueue_actions(&mut world.sims[0], rest_plan.actions);
        for _ in 0..21 {
            scheduler.step(&mut world, &mut context, &mut trace);
        }

        assert!(world.sims[0].actions.is_empty());
        assert_eq!(world.sims[0].hunger.value, 1.0);
        assert!(trace.events().any(|event| event.name == "object_used"));
        assert!(trace.events().any(|event| event.name == "sleep_completed"));
    }

    #[test]
    fn decision_explanation_is_serialized_into_trace_events() {
        let context = SimulationContext::new(replatform_simulation::SimulationSeed(42));
        let world = world_with_hunger(0.1, true);
        let plan = Planner
            .choose_plan(&world, SimId(1), &context)
            .expect("hungry Sim should receive a plan");
        let mut trace = SimulationTrace::default();

        trace_decision(&mut trace, Tick(7), SimId(1), &plan.explanation);

        assert_eq!(
            trace.events().next().map(|event| event.name),
            Some("decision_selected")
        );
        assert!(trace
            .events()
            .any(|event| { event.name == "decision_goal" && event.value == 1 }));
        assert!(trace.events().any(|event| event.name == "hunger_deficit"));
    }

    #[test]
    fn rejection_reason_is_recorded_in_trace() {
        let context = SimulationContext::new(replatform_simulation::SimulationSeed(42));
        let plan = Planner
            .choose_plan(&world_with_hunger(0.1, false), SimId(1), &context)
            .expect("planner should explain missing food");
        let mut trace = SimulationTrace::default();

        trace_decision(&mut trace, Tick(7), SimId(1), &plan.explanation);

        assert!(trace
            .events()
            .any(|event| { event.name == "decision_rejected_no_food" && event.value == 1 }));
    }
}

#[cfg(test)]
#[path = "test_modules/daily_life.rs"]
mod daily_life_tests;
#[cfg(test)]
#[path = "test_modules/social.rs"]
mod social_tests;
