//! Autonomy boundary: utility arbitration, daily routine and bounded
//! interruption/stuck policy.
//!
//! Decision scoring lives here; domain mutation stays in `simulation` and is
//! executed by the app daily loop.
#![forbid(unsafe_code)]

use replatform_simulation::{
    Action, ActionId, ActionKind, DailyPhase, HouseholdId, LotId, NeedKind, SimId,
    SimulationContext, SimulationTrace, SocialInteractionKind, Tick, WorldObjectKind, WorldState,
    SOCIAL_NEED_INTENT_THRESHOLD,
};

mod arbitration;
mod planning;
use arbitration::decide;
pub use arbitration::{
    arbitrate_needs, critical_need, has_food_object, in_work_window, is_socially_active,
    need_decision_trace_name, social_intent_target, trace_decision_reason, ActionMemory,
    AutonomyManifest, AutonomyManifestError, GoalWeights, InterruptReason, NeedUtility,
    RoutineWeights, StageWeights, UtilitySelection, UtilitySource,
    AUTONOMY_MANIFEST_SCHEMA_VERSION, MAX_UTILITY_CANDIDATES, MAX_UTILITY_WEIGHT,
};
pub use planning::plan_for_need;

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
    InterruptStuckAction,
    AbandonStuckAction,
    AbandonInterruptedAction,
    PreemptCriticalNeed,
}

impl DecisionReason {
    /// Stable trace event name for this reason.
    pub const fn trace_name(self) -> &'static str {
        match self {
            Self::ContinueAction => "decision_reason_continue_action",
            Self::RecoverInterruptedAction => "decision_reason_recover_interrupted",
            Self::ContinueMovement => "decision_reason_continue_movement",
            Self::ReturnHome => "decision_reason_return_home",
            Self::HungerNeed => "decision_reason_hunger",
            Self::RestNeed => "decision_reason_rest",
            Self::NeedAffordance => "decision_reason_affordance",
            Self::SocialNeed => "decision_reason_social",
            Self::NoEligibleAction => "decision_reason_no_eligible",
            Self::NoFoodObject => "decision_reason_no_food",
            Self::ActionQueueFull => "decision_reason_queue_full",
            Self::InterruptStuckAction => "decision_reason_interrupt_stuck",
            Self::AbandonStuckAction => "decision_reason_abandon_stuck",
            Self::AbandonInterruptedAction => "decision_reason_abandon_interrupted",
            Self::PreemptCriticalNeed => "decision_reason_preempt_critical",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum CandidateRejectionReason {
    NoFoodObject,
    NoAffordance(NeedKind),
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
    pub tick: Tick,
    pub reason: DecisionReason,
    pub hunger_milli: u16,
    pub social_need_milli: u16,
    pub sociability: i8,
    pub emotion_pressure: i16,
    /// Need selected by utility arbitration, when one was considered.
    pub selected_need: Option<NeedKind>,
    /// Selected utility score in thousandths.
    pub utility_milli: u16,
    /// Routine weight of the selected need in thousandths.
    pub phase_weight_milli: u16,
    /// Bounded interruption attempts for the current front action.
    pub interrupt_attempts: u8,
    /// Ticks since observable progress of the current front action.
    pub stuck_ticks: u64,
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
    /// Bounded retry limit reached: the front interrupted action must fail.
    AbandonInterrupted {
        phase: DailyPhase,
        action: ActionId,
    },
    /// No progress within the stuck bound: interrupt for one bounded retry.
    InterruptStuck {
        phase: DailyPhase,
        action: ActionId,
    },
    /// Stuck retry limit reached: the front action must fail.
    AbandonStuck {
        phase: DailyPhase,
        action: ActionId,
    },
    /// A critical need replaces the current front action with a serving plan.
    Preempt {
        phase: DailyPhase,
        need: NeedKind,
        action: ActionId,
        plan: ActionPlan,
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
        self.choose_daily_decision_with_diagnostic(world, sim_id, context)
            .map(|result| result.decision)
    }

    pub fn choose_daily_decision_with_diagnostic(
        &self,
        world: &WorldState,
        sim_id: SimId,
        context: &SimulationContext,
    ) -> Option<ExplainedDailyDecision> {
        decide(world, sim_id, context, &AutonomyManifest::default(), None)
    }

    /// Plan-only entrypoint over the same utility arbitration.
    pub fn choose_plan(
        &self,
        world: &WorldState,
        sim_id: SimId,
        context: &SimulationContext,
    ) -> Option<ActionPlan> {
        let sim = world.sims.iter().find(|sim| sim.id == sim_id)?;
        let selection = arbitrate_needs(world, sim, context, &AutonomyManifest::default());
        planning::plan_for_selection(&selection).or_else(|| planning::no_food_fallback(&selection))
    }

    /// Runtime entry: applies the manifest and bounded cross-tick memory.
    ///
    /// The memory is observed and updated in place; the app owns its storage.
    /// The caller owns manifest validation (`DailyRuntime::new` validates in
    /// the app loop); this seam only reads it.
    pub fn choose_daily_decision_with_runtime(
        &self,
        world: &WorldState,
        sim_id: SimId,
        context: &SimulationContext,
        manifest: &AutonomyManifest,
        memory: &mut ActionMemory,
    ) -> Option<ExplainedDailyDecision> {
        decide(world, sim_id, context, manifest, Some(memory))
    }

    pub fn choose_daily_plan(
        &self,
        world: &WorldState,
        sim_id: SimId,
        context: &SimulationContext,
    ) -> Option<(DailyPhase, ActionPlan)> {
        match self.choose_daily_decision(world, sim_id, context)? {
            DailyDecision::Action { phase, plan } => Some((phase, plan)),
            _ => None,
        }
    }

    pub fn choose_social_intent(
        &self,
        world: &WorldState,
        context: &SimulationContext,
        actor_id: SimId,
    ) -> Option<SocialInteractionIntent> {
        let target = social_intent_target(world, context, actor_id, SOCIAL_NEED_INTENT_THRESHOLD)?;
        Some(SocialInteractionIntent {
            actor: actor_id,
            target,
            kind: SocialInteractionKind::Greet,
        })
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
        match action.kind {
            ActionKind::Interact(affordance) => {
                let Some(target) = action.target else {
                    return Err(PlanRevalidationFailure::MissingTargetObject);
                };
                let Some(object) = world.objects.iter().find(|object| object.id == target) else {
                    return Err(PlanRevalidationFailure::MissingTargetObject);
                };
                let Some(definition) = replatform_simulation::affordance_definition(affordance)
                else {
                    return Err(PlanRevalidationFailure::MissingTargetObject);
                };
                // The object must still match the affordance's object kind:
                // a bed re-authored as a fridge does not serve the plan.
                if object.kind != definition.object_kind {
                    return Err(PlanRevalidationFailure::MissingTargetObject);
                }
            }
            ActionKind::UseObject => {
                if !action
                    .target
                    .is_some_and(|target| world.objects.iter().any(|object| object.id == target))
                {
                    return Err(PlanRevalidationFailure::MissingTargetObject);
                }
            }
            ActionKind::SelectFood
            | ActionKind::PrepareEat
            | ActionKind::Eat
            | ActionKind::Sleep => {}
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
            // Legacy Sleep is not object-backed; a content-backed rest plan
            // (Bed/Crib affordances) was validated per action above.
            let legacy_sleep = plan
                .actions
                .iter()
                .any(|action| action.kind == ActionKind::Sleep);
            if legacy_sleep
                && !world
                    .objects
                    .iter()
                    .any(|object| object.kind == WorldObjectKind::Bed)
            {
                return Err(PlanRevalidationFailure::MissingBedObject);
            }
        }
        None => {}
    }
    Ok(())
}

pub fn trace_decision(
    trace: &mut SimulationTrace,
    tick: Tick,
    sim_id: SimId,
    explanation: &DecisionExplanation,
) {
    trace.push(replatform_simulation::TraceEvent {
        tick,
        name: "decision_selected",
        value: sim_id.0,
    });
    if let Some(goal) = explanation.selected_goal {
        trace.push(replatform_simulation::TraceEvent {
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
        trace.push(replatform_simulation::TraceEvent {
            tick,
            name: match *reason {
                "no_food_object" => "decision_rejected_no_food",
                _ => "decision_rejected",
            },
            value: sim_id.0,
        });
    }
    for factor in &explanation.candidates {
        trace.push(replatform_simulation::TraceEvent {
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
        ActionQueue, ActionStatus, GameTime, Household, HouseholdId, Motive, ObjectId, Sim, Tick,
        WorldObject, WorldState,
    };

    fn world_with_hunger(value: f32, has_fridge: bool) -> WorldState {
        WorldState {
            time: GameTime::new(Tick(0)),
            sims: vec![Sim {
                id: SimId(1),
                household: HouseholdId(1),
                needs: replatform_simulation::Needs {
                    hunger: Motive::new(value, 0.0, GameTime::new(Tick(0))),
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
#[path = "test_modules/arbitration.rs"]
mod arbitration_tests;
#[cfg(test)]
#[path = "test_modules/daily_life.rs"]
mod daily_life_tests;
#[cfg(test)]
#[path = "test_modules/social.rs"]
mod social_tests;
