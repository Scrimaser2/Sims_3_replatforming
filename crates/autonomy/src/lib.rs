//! Autonomy boundary; Utility AI and GOAP are implemented in a later task.
#![forbid(unsafe_code)]

use replatform_simulation::{
    affordances_for_need, affordances_for_object, Action, ActionId, ActionKind, ActionStatus,
    ActivityLevel, AffordanceDefinition, DailyPhase, EmotionKind, HouseholdId, LotId, NeedKind,
    ObjectId, ObjectSlotTable, SimId, SimulationContext, SimulationTrace, SocialInteractionKind,
    TraceEvent, WorldObjectKind, WorldState, SOCIAL_NEED_INTENT_THRESHOLD,
};

pub const HUNGER_PLAN_THRESHOLD: f32 = NeedKind::Hunger.profile().urgency_threshold;
pub const MAX_PLAN_LENGTH: usize = 3;
pub const MAX_ACTION_QUEUE_LENGTH: usize = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DecisionReason {
    ContinueAction,
    RecoverInterruptedAction,
    ContinueMovement,
    ReturnHome,
    HungerNeed,
    RestNeed,
    NeedAffordance,
    SocialNeed,
    NoEligibleAction,
    NoFoodObject,
    ActionQueueFull,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CandidateRejectionReason {
    NoFoodObject,
}

/// Typed rejection when a previously produced plan can no longer execute
/// against the current world (M-A-01). Revalidation never mutates state.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum PlanRevalidationFailure {
    MissingSim,
    MissingFoodObject,
    MissingBedObject,
    MissingTargetObject,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DailyDecisionDiagnostic {
    pub sim_id: SimId,
    pub tick: replatform_simulation::Tick,
    pub reason: DecisionReason,
    pub hunger_milli: u16,
    pub social_need_milli: u16,
    pub sociability: i8,
    pub emotion_pressure: i16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExplainedDailyDecision {
    pub decision: DailyDecision,
    pub diagnostic: DailyDecisionDiagnostic,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Goal {
    SatisfyHunger,
    Rest,
    /// Need served by a content-backed affordance.
    SatisfyNeed(NeedKind),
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
    pub typed_rejection_reasons: Vec<CandidateRejectionReason>,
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
    RecoverInterrupted {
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

#[derive(Clone, Copy)]
struct DecisionThresholds {
    hunger_priority: f32,
    social_need: f32,
}

/// Per-kind maxima over non-expired emotions; the single aggregation shared
/// by decision thresholds and the diagnostic pressure (M-A-02).
#[derive(Clone, Copy, Debug, Default)]
struct EmotionComponents {
    anger: i16,
    fear: i16,
    joy: i16,
}

fn emotion_components(
    context: &SimulationContext,
    sim_id: SimId,
    tick: replatform_simulation::Tick,
) -> EmotionComponents {
    let mut components = EmotionComponents::default();
    for emotion in context.emotions.get(&sim_id).into_iter().flatten() {
        if emotion.expires_at.is_some_and(|expires| expires <= tick) {
            continue;
        }
        match emotion.kind {
            EmotionKind::Anger => components.anger = components.anger.max(emotion.intensity.max(0)),
            EmotionKind::Fear => components.fear = components.fear.max(emotion.intensity.max(0)),
            EmotionKind::Joy => components.joy = components.joy.max(emotion.intensity.max(0)),
            EmotionKind::Sadness | EmotionKind::Embarrassment => {}
        }
    }
    components
}

/// Net pressure: capped Anger+Fear maxima offset by the Joy maximum. This is
/// both the hunger-threshold input and the reported diagnostic value.
fn emotion_pressure(components: EmotionComponents) -> i16 {
    components
        .anger
        .saturating_add(components.fear)
        .min(100)
        .saturating_sub(components.joy)
        .clamp(-100, 100)
}

fn decision_thresholds(
    context: &SimulationContext,
    sim_id: SimId,
    tick: replatform_simulation::Tick,
) -> DecisionThresholds {
    let traits = context.traits.get(&sim_id).copied().unwrap_or_default();
    let sociability = f32::from(traits.sociability) / 100.0;
    let temper = f32::from(traits.temper) / 100.0;
    let components = emotion_components(context, sim_id, tick);
    let pressure = emotion_pressure(components);
    DecisionThresholds {
        hunger_priority: (HUNGER_PLAN_THRESHOLD
            + f32::from(pressure) / 1_000.0
            + temper.max(0.0) * 0.05)
            .clamp(HUNGER_PLAN_THRESHOLD, 0.55),
        social_need: (SOCIAL_NEED_INTENT_THRESHOLD
            + sociability * 0.1
            + f32::from(components.joy) / 2_000.0)
            .clamp(0.35, 0.75),
    }
}

fn explained(
    world: &WorldState,
    context: &SimulationContext,
    sim_id: SimId,
    reason: DecisionReason,
    decision: DailyDecision,
) -> ExplainedDailyDecision {
    let sim = world.sims.iter().find(|sim| sim.id == sim_id);
    let to_milli = |value: f32| (value.clamp(0.0, 1.0) * 1_000.0).round() as u16;
    let traits = context.traits.get(&sim_id).copied().unwrap_or_default();
    let diagnostic_pressure =
        emotion_pressure(emotion_components(context, sim_id, world.time.tick));
    ExplainedDailyDecision {
        decision,
        diagnostic: DailyDecisionDiagnostic {
            sim_id,
            tick: world.time.tick,
            reason,
            hunger_milli: sim.map_or(0, |sim| {
                to_milli(sim.needs.value(NeedKind::Hunger, world.time))
            }),
            social_need_milli: sim.map_or(0, |sim| {
                to_milli(sim.needs.value(NeedKind::Social, world.time))
            }),
            sociability: traits.sociability,
            emotion_pressure: diagnostic_pressure,
        },
    }
}

impl Planner {
    pub fn choose_daily_decision(
        &self,
        world: &WorldState,
        sim_id: SimId,
        context: &SimulationContext,
    ) -> Option<DailyDecision> {
        self.choose_daily_decision_internal(world, sim_id, context, false)
            .map(|result| result.decision)
    }

    pub fn choose_daily_decision_with_diagnostic(
        &self,
        world: &WorldState,
        sim_id: SimId,
        context: &SimulationContext,
    ) -> Option<ExplainedDailyDecision> {
        self.choose_daily_decision_internal(world, sim_id, context, true)
    }

    fn choose_daily_decision_internal(
        &self,
        world: &WorldState,
        sim_id: SimId,
        context: &SimulationContext,
        use_trait_emotion_priority: bool,
    ) -> Option<ExplainedDailyDecision> {
        let sim = world.sims.iter().find(|sim| sim.id == sim_id)?;
        let phase = DailyPhase::at(world.time);
        // Recovery and the queue bound are unconditional guards (I-18): the
        // trait/emotion flag only selects thresholds below, never these.
        if sim
            .actions
            .front()
            .is_some_and(|action| action.status == ActionStatus::Interrupted)
        {
            return Some(explained(
                world,
                context,
                sim_id,
                DecisionReason::RecoverInterruptedAction,
                DailyDecision::RecoverInterrupted { phase },
            ));
        }
        let current_action = sim.actions.front().is_some_and(|action| {
            matches!(action.status, ActionStatus::Queued | ActionStatus::Running)
        });
        if current_action || world.movements.contains_key(&sim_id) {
            let reason = if current_action {
                DecisionReason::ContinueAction
            } else {
                DecisionReason::ContinueMovement
            };
            return Some(explained(
                world,
                context,
                sim_id,
                reason,
                DailyDecision::ContinueCurrent { phase },
            ));
        }
        if let (Some(home_lot), Some(current_lot)) = (
            context.household_homes.get(&sim.household).copied(),
            context.sim_lots.get(&sim_id).copied(),
        ) {
            if home_lot != current_lot {
                return Some(explained(
                    world,
                    context,
                    sim_id,
                    DecisionReason::ReturnHome,
                    DailyDecision::ReturnHome {
                        phase,
                        household: sim.household,
                        from: current_lot,
                        target: home_lot,
                    },
                ));
            }
        }
        let thresholds = if use_trait_emotion_priority {
            decision_thresholds(context, sim_id, world.time.tick)
        } else {
            DecisionThresholds {
                hunger_priority: HUNGER_PLAN_THRESHOLD,
                social_need: SOCIAL_NEED_INTENT_THRESHOLD,
            }
        };
        if sim
            .needs
            .meets_threshold(NeedKind::Hunger, world.time, thresholds.hunger_priority)
        {
            if let Some(intent) = self.choose_social_intent_at_threshold(
                world,
                context,
                sim_id,
                thresholds.social_need,
            ) {
                return Some(explained(
                    world,
                    context,
                    sim_id,
                    DecisionReason::SocialNeed,
                    DailyDecision::Social { phase, intent },
                ));
            }
        }
        if sim.actions.len() >= MAX_ACTION_QUEUE_LENGTH {
            return Some(explained(
                world,
                context,
                sim_id,
                DecisionReason::ActionQueueFull,
                DailyDecision::Idle { phase },
            ));
        }
        if let Some(plan) =
            self.choose_plan_with_priority(world, sim_id, context, use_trait_emotion_priority)
        {
            if sim.actions.len().saturating_add(plan.actions.len()) > MAX_ACTION_QUEUE_LENGTH {
                return Some(explained(
                    world,
                    context,
                    sim_id,
                    DecisionReason::ActionQueueFull,
                    DailyDecision::Idle { phase },
                ));
            }
            let reason = match plan.explanation.selected_goal {
                Some(Goal::SatisfyHunger) => DecisionReason::HungerNeed,
                Some(Goal::Rest) => DecisionReason::RestNeed,
                Some(Goal::SatisfyNeed(_)) => DecisionReason::NeedAffordance,
                None if plan
                    .explanation
                    .typed_rejection_reasons
                    .contains(&CandidateRejectionReason::NoFoodObject) =>
                {
                    DecisionReason::NoFoodObject
                }
                None => DecisionReason::NoEligibleAction,
            };
            return Some(explained(
                world,
                context,
                sim_id,
                reason,
                DailyDecision::Action { phase, plan },
            ));
        }
        let decision = self
            .choose_social_intent_at_threshold(world, context, sim_id, thresholds.social_need)
            .map(|intent| {
                (
                    DecisionReason::SocialNeed,
                    DailyDecision::Social { phase, intent },
                )
            })
            .unwrap_or((
                DecisionReason::NoEligibleAction,
                DailyDecision::Idle { phase },
            ));
        Some(explained(world, context, sim_id, decision.0, decision.1))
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
            | DailyDecision::RecoverInterrupted { .. }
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
        self.choose_social_intent_at_threshold(
            world,
            context,
            actor_id,
            SOCIAL_NEED_INTENT_THRESHOLD,
        )
    }

    fn choose_social_intent_at_threshold(
        &self,
        world: &WorldState,
        context: &SimulationContext,
        actor_id: SimId,
        social_need_threshold: f32,
    ) -> Option<SocialInteractionIntent> {
        let actor = world.sims.iter().find(|sim| sim.id == actor_id)?;
        if actor
            .needs
            .meets_threshold(NeedKind::Social, world.time, social_need_threshold)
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
        context: &SimulationContext,
    ) -> Option<ActionPlan> {
        self.choose_plan_with_priority(world, sim_id, context, false)
    }

    fn choose_plan_with_priority(
        &self,
        world: &WorldState,
        sim_id: SimId,
        context: &SimulationContext,
        use_trait_emotion_priority: bool,
    ) -> Option<ActionPlan> {
        let sim = world.sims.iter().find(|sim| sim.id == sim_id)?;

        let hunger = sim.needs.value(NeedKind::Hunger, world.time);
        let hunger_threshold = if use_trait_emotion_priority {
            decision_thresholds(context, sim_id, world.time.tick).hunger_priority
        } else {
            HUNGER_PLAN_THRESHOLD
        };
        // Any object with a Hunger affordance can back the legacy food plan;
        // the Fridge remains the canonical one.
        let has_food_object = world.objects.iter().any(|object| {
            object.kind == WorldObjectKind::Fridge
                || affordances_for_object(object.kind)
                    .any(|definition| definition.serves(NeedKind::Hunger))
        });
        let mut explanation = DecisionExplanation {
            candidates: vec![ScoreFactor {
                name: "hunger_deficit",
                value: 1.0 - hunger,
            }],
            selected_goal: None,
            rejection_reasons: Vec::new(),
            typed_rejection_reasons: Vec::new(),
        };

        if !sim
            .needs
            .meets_threshold(NeedKind::Hunger, world.time, hunger_threshold)
        {
            if !has_food_object {
                explanation.rejection_reasons.push("no_food_object");
                explanation
                    .typed_rejection_reasons
                    .push(CandidateRejectionReason::NoFoodObject);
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

        // Content-backed affordances: the most urgent need wins, with a
        // deterministic tie-break by need order and the lowest free object id.
        // Legacy hunger GOAP above stays intact until TASK-124 arbitrates it.
        let slots = ObjectSlotTable::from_world(world);
        let mut urgent = NeedKind::ALL
            .into_iter()
            .filter(|kind| sim.needs.is_urgent(*kind, world.time))
            .collect::<Vec<_>>();
        urgent.sort_by(|left, right| {
            sim.needs
                .value(*left, world.time)
                .total_cmp(&sim.needs.value(*right, world.time))
                .then_with(|| left.index().cmp(&right.index()))
        });
        for need in urgent {
            let Some((definition, object_id)) = available_affordance(world, &slots, need) else {
                continue;
            };
            explanation.selected_goal = Some(if need == NeedKind::Energy {
                Goal::Rest
            } else {
                Goal::SatisfyNeed(need)
            });
            return Some(ActionPlan {
                actions: vec![Action::new_targeted(
                    ActionId(0),
                    ActionKind::Interact(definition.id),
                    object_id,
                    definition.duration_ticks,
                )],
                explanation,
            });
        }

        None
    }
}

/// Revalidates a plan produced earlier against the current world (M-A-01).
///
/// Execution seams call this immediately before enqueueing: a plan whose Sim
/// or required objects have disappeared since planning is rejected typed and
/// without any mutation of `world`.
pub fn revalidate_action_plan(
    world: &WorldState,
    sim_id: SimId,
    plan: &ActionPlan,
) -> Result<(), PlanRevalidationFailure> {
    if !world.sims.iter().any(|sim| sim.id == sim_id) {
        return Err(PlanRevalidationFailure::MissingSim);
    }
    for action in &plan.actions {
        if matches!(action.kind, ActionKind::UseObject | ActionKind::Interact(_))
            && !action
                .target
                .is_some_and(|target| world.objects.iter().any(|object| object.id == target))
        {
            return Err(PlanRevalidationFailure::MissingTargetObject);
        }
    }
    match plan.explanation.selected_goal {
        Some(Goal::SatisfyHunger) => {
            if !world
                .objects
                .iter()
                .any(|object| object.kind == WorldObjectKind::Fridge)
            {
                return Err(PlanRevalidationFailure::MissingFoodObject);
            }
        }
        Some(Goal::SatisfyNeed(_)) => {}
        Some(Goal::Rest) => {
            let bed_target = plan
                .actions
                .iter()
                .find(|action| {
                    matches!(action.kind, ActionKind::UseObject | ActionKind::Interact(_))
                })
                .and_then(|action| action.target);
            let bed_present = bed_target.is_some_and(|target| {
                world
                    .objects
                    .iter()
                    .any(|object| object.id == target && object.kind == WorldObjectKind::Bed)
            });
            if !bed_present {
                return Err(PlanRevalidationFailure::MissingBedObject);
            }
        }
        None => {}
    }
    Ok(())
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

/// First catalog affordance serving `need` whose object kind exists and has
/// a free static slot. Catalog order and `ObjectId` order are deterministic.
fn available_affordance(
    world: &WorldState,
    slots: &ObjectSlotTable,
    need: NeedKind,
) -> Option<(&'static AffordanceDefinition, ObjectId)> {
    for definition in affordances_for_need(need) {
        let object = world
            .objects
            .iter()
            .filter(|object| object.kind == definition.object_kind)
            .filter(|object| slots.is_free(object))
            .min_by_key(|object| object.id);
        if let Some(object) = object {
            return Some((definition, object.id));
        }
    }
    None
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
                Goal::SatisfyNeed(kind) => 10 + kind.index() as u64,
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
                needs: replatform_simulation::Needs {
                    hunger: Motive::new(value, 0.0, GameTime::new(replatform_simulation::Tick(0))),
                    ..replatform_simulation::Needs::default()
                },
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
    fn bed_object_gets_sleep_affordance_plan() {
        let mut world = world_with_hunger(0.9, false);
        world.sims[0].needs.energy = Motive::new(0.1, 0.0, world.time);
        world.objects.push(WorldObject {
            id: ObjectId(2),
            kind: WorldObjectKind::Bed,
        });
        let context = SimulationContext::new(replatform_simulation::SimulationSeed(42));

        let plan = Planner
            .choose_plan(&world, SimId(1), &context)
            .expect("bed should provide a rest plan");

        assert_eq!(plan.explanation.selected_goal, Some(Goal::Rest));
        assert_eq!(
            plan.actions[0].kind,
            ActionKind::Interact(replatform_simulation::AFFORDANCE_BED_SLEEP)
        );
        assert_eq!(plan.actions[0].target, Some(ObjectId(2)));
        assert_eq!(plan.actions.len(), 1);
    }

    #[test]
    fn one_sim_completes_food_then_sleep_affordance_plan() {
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

        world.sims[0].needs.energy = Motive::new(0.1, 0.0, world.time);
        let rest_plan = Planner
            .choose_plan(&world, SimId(1), &context)
            .expect("tired Sim should receive a rest plan");
        replatform_simulation::enqueue_actions(&mut world.sims[0], rest_plan.actions);
        for _ in 0..21 {
            scheduler.step(&mut world, &mut context, &mut trace);
        }

        assert!(world.sims[0].actions.is_empty());
        assert_eq!(world.sims[0].needs.hunger.value, 1.0);
        assert_eq!(world.sims[0].needs.energy.value, 1.0);
        assert!(trace
            .events()
            .any(|event| event.name == "affordance_effect"));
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

    #[test]
    fn urgent_bladder_selects_toilet_affordance() {
        let mut world = world_with_hunger(0.9, false);
        world.sims[0].needs.bladder = Motive::new(0.1, 0.0, world.time);
        world.objects.push(WorldObject {
            id: ObjectId(7),
            kind: WorldObjectKind::Toilet,
        });
        let context = SimulationContext::new(replatform_simulation::SimulationSeed(42));

        let plan = Planner
            .choose_plan(&world, SimId(1), &context)
            .expect("urgent bladder should produce a toilet plan");

        assert_eq!(plan.actions.len(), 1);
        assert_eq!(
            plan.actions[0].kind,
            ActionKind::Interact(replatform_simulation::AFFORDANCE_TOILET_USE)
        );
        assert_eq!(plan.actions[0].target, Some(ObjectId(7)));
        assert_eq!(
            plan.explanation.selected_goal,
            Some(Goal::SatisfyNeed(NeedKind::Bladder))
        );
    }

    #[test]
    fn occupied_object_is_skipped_for_a_free_one() {
        let mut world = world_with_hunger(0.9, false);
        world.sims[0].needs.bladder = Motive::new(0.1, 0.0, world.time);
        world.objects = vec![
            WorldObject {
                id: ObjectId(1),
                kind: WorldObjectKind::Toilet,
            },
            WorldObject {
                id: ObjectId(2),
                kind: WorldObjectKind::Toilet,
            },
        ];
        let mut busy = Action::new_targeted(
            ActionId(1),
            ActionKind::Interact(replatform_simulation::AFFORDANCE_TOILET_USE),
            ObjectId(1),
            5,
        );
        busy.status = ActionStatus::Running;
        let mut actions = ActionQueue::new();
        actions.push_back(busy);
        world.sims.push(Sim {
            id: SimId(2),
            household: HouseholdId(1),
            needs: replatform_simulation::Needs::default(),
            actions,
            next_action_id: 2,
        });
        let context = SimulationContext::new(replatform_simulation::SimulationSeed(42));

        let plan = Planner
            .choose_plan(&world, SimId(1), &context)
            .expect("the free toilet should be selected");

        assert_eq!(plan.actions[0].target, Some(ObjectId(2)));
    }

    #[test]
    fn affordance_plan_is_revalidated_against_the_current_world() {
        let mut world = world_with_hunger(0.9, false);
        world.sims[0].needs.bladder = Motive::new(0.1, 0.0, world.time);
        world.objects.push(WorldObject {
            id: ObjectId(7),
            kind: WorldObjectKind::Toilet,
        });
        let context = SimulationContext::new(replatform_simulation::SimulationSeed(42));
        let plan = Planner
            .choose_plan(&world, SimId(1), &context)
            .expect("toilet plan");
        world.objects.clear();

        assert_eq!(
            revalidate_action_plan(&world, SimId(1), &plan),
            Err(PlanRevalidationFailure::MissingTargetObject)
        );
    }
}

#[cfg(test)]
#[path = "test_modules/daily_life.rs"]
mod daily_life_tests;
#[cfg(test)]
#[path = "test_modules/social.rs"]
mod social_tests;
