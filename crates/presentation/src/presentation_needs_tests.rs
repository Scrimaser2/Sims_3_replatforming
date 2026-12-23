use super::*;

use replatform_simulation::{
    ActionQueue, GameTime, Household, HouseholdId, NeedKind, Needs, Sim, SimId, SimulationContext,
    SimulationSeed, SimulationTrace, Tick, TraceEvent, WorldState,
};
use replatform_world::{DistrictLayout, StreamingState};

fn single_sim_world() -> WorldState {
    WorldState {
        time: GameTime::new(Tick(5)),
        sims: vec![Sim {
            id: SimId(1),
            household: HouseholdId(1),
            needs: Needs::full_at(GameTime::new(Tick(0))),
            actions: ActionQueue::new(),
            next_action_id: 1,
        }],
        households: vec![Household { id: HouseholdId(1) }],
        ..WorldState::default()
    }
}

#[test]
fn need_values_cover_every_kind_and_are_read_only() {
    let values = NeedValues::full(0.5);
    for kind in NeedKind::ALL {
        assert_eq!(values.get(kind), Some(0.5));
    }

    let world = single_sim_world();
    let context = SimulationContext::new(SimulationSeed(1));
    let trace = SimulationTrace::default();
    let before = world.clone();
    let snapshot = project(
        &world,
        &context,
        &trace,
        Some(&DistrictLayout::default()),
        Some(&StreamingState::default()),
    );
    for kind in NeedKind::ALL {
        assert_eq!(
            snapshot.sims[0].needs.get(kind),
            Some(world.sims[0].needs.value(kind, world.time))
        );
    }
    assert_eq!(world, before, "projection must not mutate canonical state");
}

#[test]
fn inspection_attributes_need_reasons_from_the_bounded_trace() {
    let world = single_sim_world();
    let context = SimulationContext::new(SimulationSeed(1));
    let mut trace = SimulationTrace::new(8);
    trace.push(TraceEvent {
        tick: Tick(1),
        name: "hunger_restored",
        value: 1,
    });
    trace.push(TraceEvent {
        tick: Tick(2),
        name: "sleep_completed",
        value: 1,
    });

    let sims = project_sim_inspection(
        &world,
        &context,
        &DistrictLayout::default(),
        &StreamingState::default(),
        &trace,
    );
    assert_eq!(
        sims[0].need_reasons.get(&NeedKind::Hunger),
        Some(&"hunger_restored")
    );
    assert_eq!(
        sims[0].need_reasons.get(&NeedKind::Energy),
        Some(&"sleep_completed")
    );
    assert_eq!(sims[0].need_reasons.get(&NeedKind::Fun), None);
}

#[test]
fn need_labels_and_threshold_colors_are_defined_for_every_kind() {
    let mut labels = Vec::new();
    for kind in NeedKind::ALL {
        let label = crate::hud::need_label(kind);
        assert!(!label.is_empty());
        assert!(!labels.contains(&label), "labels are distinct");
        labels.push(label);

        let threshold = kind.profile().urgency_threshold;
        let urgent = crate::hud::need_color(kind, threshold - 0.05);
        let near = crate::hud::need_color(kind, threshold + 0.05);
        let comfortable = crate::hud::need_color(kind, threshold + 0.20);
        assert_ne!(urgent, near);
        assert_ne!(near, comfortable);
        assert_ne!(urgent, comfortable);
    }
}

#[test]
fn need_reason_labels_map_known_events_and_fall_back_to_decay() {
    assert_eq!(
        crate::hud::need_reason_label(Some("hunger_restored")),
        "meal"
    );
    assert_eq!(
        crate::hud::need_reason_label(Some("relationship_changed")),
        "social"
    );
    assert_eq!(
        crate::hud::need_reason_label(Some("sleep_completed")),
        "sleep"
    );
    assert_eq!(crate::hud::need_reason_label(None), "decay");
}

#[test]
fn decision_need_trace_events_are_attributed_and_labelled() {
    let world = single_sim_world();
    let context = SimulationContext::new(SimulationSeed(1));
    let mut trace = SimulationTrace::new(8);
    trace.push(TraceEvent {
        tick: Tick(3),
        name: "decision_need_bladder",
        value: 1,
    });

    let sims = project_sim_inspection(
        &world,
        &context,
        &DistrictLayout::default(),
        &StreamingState::default(),
        &trace,
    );

    assert_eq!(
        sims[0].need_reasons.get(&NeedKind::Bladder),
        Some(&"decision_need_bladder")
    );
    assert_eq!(
        crate::hud::need_reason_label(Some("decision_need_bladder")),
        "autonomy"
    );
}
