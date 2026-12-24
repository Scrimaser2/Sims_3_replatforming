//! Read-only HUD, panels and player feedback.
//!
//! Presentation owns these Bevy UI entities and the panel-open state. All
//! content comes from `PresentationFrame`; nothing here mutates canonical
//! state, and `OpenPanel` intents never reach the session driver.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashSet};
use std::hash::{Hash, Hasher};

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::ButtonState;
use replatform_simulation::{career_catalog, NeedKind, ObjectId, SimId, TraitKind};
use replatform_world::{RegionId, RegionResidency};

use super::*;

const PANEL_TEXT_SIZE: f32 = 13.0;
const NEED_BAR_HEIGHT_PX: f32 = 10.0;

/// Presentation-only open/closed state of HUD sections.
///
/// Not persisted and never handed to the session. Empty `closed` means every
/// section starts open.
#[derive(Resource, Default)]
pub(crate) struct PanelState {
    closed: HashSet<PanelKind>,
}

impl PanelState {
    pub(crate) fn is_open(&self, kind: PanelKind) -> bool {
        !self.closed.contains(&kind)
    }

    pub(crate) fn toggle(&mut self, kind: PanelKind) {
        if !self.closed.remove(&kind) {
            self.closed.insert(kind);
        }
    }
}

/// Body node of one collapsible HUD section.
#[derive(Component)]
pub(crate) struct PanelBody(pub(crate) PanelKind);

/// Root of the side control panel.
#[derive(Component)]
pub(crate) struct ControlPanel;

#[derive(Component)]
pub(crate) struct SimDetails;

type SimDetailsTextQuery<'world, 'state> = Query<
    'world,
    'state,
    &'static mut Text,
    (
        With<SimDetails>,
        Without<ClockLabel>,
        Without<NavigationLabel>,
    ),
>;

#[derive(Component)]
pub(crate) struct ClockLabel;

type ClockLabelTextQuery<'world, 'state> = Query<
    'world,
    'state,
    &'static mut Text,
    (
        With<ClockLabel>,
        Without<SimDetails>,
        Without<NavigationLabel>,
    ),
>;

#[derive(Component)]
pub(crate) struct NavigationLabel;

type NavigationLabelTextQuery<'world, 'state> = Query<
    'world,
    'state,
    &'static mut Text,
    (
        With<NavigationLabel>,
        Without<SimDetails>,
        Without<ClockLabel>,
    ),
>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NavigationFeedback {
    AtLocation { lot: u32, cell: Option<u32> },
    Loading(RegionId),
    Unavailable,
}

/// Container whose children are rebuilt when the Sim set changes.
#[derive(Component)]
pub(crate) struct SimButtonList;

/// Container whose children are rebuilt when household/control state changes.
#[derive(Component)]
pub(crate) struct HouseholdButtonList;

#[derive(Component)]
pub(crate) struct NeedBarFill(NeedKind);

#[derive(Component)]
pub(crate) struct NeedBarText(NeedKind);

#[derive(Component)]
pub(crate) struct QueueLabel;

#[derive(Component)]
pub(crate) struct HouseholdLabel;

#[derive(Component)]
pub(crate) struct NotificationsLabel;

#[derive(Component)]
pub(crate) struct OverviewLabel;

#[derive(Component)]
pub(crate) struct FinancesLabel;

#[derive(Component)]
pub(crate) struct FinancesCareerLabel;

#[derive(Component)]
pub(crate) struct FinancesCareerList;

#[derive(Component)]
pub(crate) struct FinancesCatalogList;

/// Root of the new-game setup form; hidden once setup completes.
#[derive(Component)]
pub(crate) struct SetupSection;

/// One dynamic setup text slot (one query keeps mutable Text access disjoint).
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SetupText {
    Name,
    Trait(TraitKind),
    Household,
    Home,
    Career,
    Feedback,
}

/// Container whose children are rebuilt when household choices change.
#[derive(Component)]
pub(crate) struct SetupHouseholdList;

/// Container whose children are rebuilt when free lots change.
#[derive(Component)]
pub(crate) struct SetupHomeList;

/// Latest typed player-command outcome shown in the HUD.
///
/// Field `0` is the rendered message; field `1` is a change generation used
/// by the HUD cache so a rejection that does not bump the frame version is
/// still rendered (presentation-only state, never persisted).
#[derive(Resource, Default)]
pub(crate) struct CommandFeedback(pub(crate) Option<String>, pub(crate) u64);

pub(crate) fn set_feedback(feedback: &mut Option<ResMut<CommandFeedback>>, value: String) {
    if let Some(feedback) = feedback.as_mut() {
        feedback.0 = Some(value);
        feedback.1 = feedback.1.wrapping_add(1);
    }
}

pub(crate) fn format_intent_outcome(outcome: &IntentOutcome) -> String {
    match outcome {
        IntentOutcome::TimeControlChanged(control) => format!("Time control: {control}"),
        IntentOutcome::TimeControlRejected(error) => format!("Time rejected: {error:?}"),
        IntentOutcome::SelectionChanged(selection) => format!("Selected: {selection:?}"),
        IntentOutcome::QueueApplied(PlayerQueueOutcome::QueuedFront(action_id)) => {
            format!("Queued action {action_id} (front)")
        }
        IntentOutcome::QueueApplied(PlayerQueueOutcome::QueuedBehindRunning(action_id)) => {
            format!("Queued action {action_id} behind running")
        }
        IntentOutcome::QueueRejected(rejection) => format!("Queue rejected: {rejection:?}"),
        IntentOutcome::CancelApplied(action_id) => {
            format!("Cancelled queued action {action_id}")
        }
        IntentOutcome::CancelRejected(rejection) => format!("Cancel rejected: {rejection:?}"),
        IntentOutcome::HouseholdChanged(household) => format!("Household: {household:?}"),
        IntentOutcome::HouseholdRejected(rejection) => {
            format!("Household rejected: {rejection:?}")
        }
        IntentOutcome::CareerAssigned {
            sim,
            career,
            schedule_id,
        } => format!(
            "Career: {} for Sim {} (schedule {schedule_id:?})",
            replatform_simulation::career_definition(*career).map_or_else(
                || format!("Career({})", career.0),
                |definition| definition.name.to_string(),
            ),
            sim.0
        ),
        IntentOutcome::CareerRejected(error) => format!("Career rejected: {error:?}"),
        IntentOutcome::PurchaseApplied(outcome) => format!("Purchase: {outcome:?}"),
        IntentOutcome::PurchaseRejected(error) => format!("Purchase rejected: {error:?}"),
        IntentOutcome::SaveRejected(reason) => {
            format!("Save unavailable: {reason:?} (TASK-143)")
        }
        IntentOutcome::LoadRejected(reason) => {
            format!("Load unavailable: {reason:?} (TASK-143)")
        }
        IntentOutcome::SetupChanged => "Setup: draft updated".to_owned(),
        IntentOutcome::SetupCompleted {
            household,
            controlled,
        } => format!("New game: household {household:?}, controlling {controlled:?}"),
        IntentOutcome::SetupRejected(rejection) => format!("Setup rejected: {rejection:?}"),
        IntentOutcome::SetupCancelled => "Setup cancelled".to_owned(),
        IntentOutcome::PresentationOnly => "UI-only action".to_owned(),
    }
}

pub(crate) fn setup_ui(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(CONTROL_PANEL_MARGIN_PX),
                top: Val::Px(CONTROL_PANEL_MARGIN_PX),
                width: Val::Px(CONTROL_PANEL_WIDTH_PX),
                height: Val::Percent(96.0),
                padding: UiRect::all(Val::Px(14.0)),
                row_gap: Val::Px(8.0),
                flex_direction: FlexDirection::Column,
                overflow: Overflow::scroll_y(),
                ..default()
            },
            BackgroundColor(Color::srgba(0.035, 0.055, 0.09, 0.94)),
            ScrollPosition::default(),
            ControlPanel,
        ))
        .with_children(|panel| {
            panel.spawn((Text::new("REPLATFORM  •  ALPHA"), text_style(19.0)));
            panel.spawn((Text::new("Tick 0 | 1x"), text_style(15.0), ClockLabel));

            panel
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        width: Val::Percent(100.0),
                        ..default()
                    },
                    SetupSection,
                ))
                .with_children(|section| {
                    section.spawn((Text::new("New game setup"), text_style(16.0)));
                    section.spawn((
                        Text::new("Name: ▌"),
                        text_style(PANEL_TEXT_SIZE),
                        SetupText::Name,
                    ));
                    section
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: Val::Px(6.0),
                            ..default()
                        })
                        .with_children(|row| {
                            button(
                                row,
                                "Backspace",
                                UiIntent::Setup(SetupIntent::Name(SetupNameEdit::Backspace)),
                            );
                            button(
                                row,
                                "Clear",
                                UiIntent::Setup(SetupIntent::Name(SetupNameEdit::Clear)),
                            );
                        });
                    for kind in [
                        TraitKind::Empathy,
                        TraitKind::Assertiveness,
                        TraitKind::Sociability,
                        TraitKind::Honesty,
                        TraitKind::Temper,
                    ] {
                        section
                            .spawn(Node {
                                flex_direction: FlexDirection::Row,
                                column_gap: Val::Px(6.0),
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|row| {
                                row.spawn((
                                    Text::new(format!("{} 0", trait_label(kind))),
                                    text_style(PANEL_TEXT_SIZE),
                                    SetupText::Trait(kind),
                                ));
                                button(
                                    row,
                                    "-",
                                    UiIntent::Setup(SetupIntent::Trait { kind, delta: -10 }),
                                );
                                button(
                                    row,
                                    "+",
                                    UiIntent::Setup(SetupIntent::Trait { kind, delta: 10 }),
                                );
                            });
                    }
                    section.spawn((
                        Text::new("Career: -"),
                        text_style(PANEL_TEXT_SIZE),
                        SetupText::Career,
                    ));
                    section
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: Val::Px(6.0),
                            flex_wrap: bevy::ui::FlexWrap::Wrap,
                            ..default()
                        })
                        .with_children(|row| {
                            for definition in replatform_simulation::career_catalog() {
                                button(
                                    row,
                                    definition.name,
                                    UiIntent::Setup(SetupIntent::Career(definition.id)),
                                );
                            }
                        });
                    section.spawn((
                        Text::new("Household: new"),
                        text_style(PANEL_TEXT_SIZE),
                        SetupText::Household,
                    ));
                    section.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(4.0),
                            ..default()
                        },
                        SetupHouseholdList,
                    ));
                    section.spawn((
                        Text::new("Home lot: -"),
                        text_style(PANEL_TEXT_SIZE),
                        SetupText::Home,
                    ));
                    section.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(4.0),
                            ..default()
                        },
                        SetupHomeList,
                    ));
                    section
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: Val::Px(6.0),
                            ..default()
                        })
                        .with_children(|row| {
                            button(row, "Start game", UiIntent::Setup(SetupIntent::Start));
                            button(row, "Cancel", UiIntent::Setup(SetupIntent::Cancel));
                        });
                    section.spawn((Text::new(""), text_style(12.0), SetupText::Feedback));
                });

            panel.spawn((Text::new("Selected Sim"), text_style(15.0)));
            panel.spawn((Text::new("Loading…"), text_style(14.0), SimDetails));

            panel.spawn((Text::new("Time"), text_style(15.0)));
            button(panel, "Pause / Resume  [Space]", UiIntent::TogglePause);
            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|row| {
                    button(row, "1x", UiIntent::SetSpeed(1));
                    button(row, "2x", UiIntent::SetSpeed(2));
                    button(row, "4x", UiIntent::SetSpeed(4));
                    button(row, "FF 100", UiIntent::SetFastForward(100));
                });

            with_panel(panel, PanelKind::Needs, "Needs", |body| {
                for kind in NeedKind::ALL {
                    need_bar(body, kind);
                }
            });
            with_panel(panel, PanelKind::ActionQueue, "Action queue", |body| {
                body.spawn((
                    Text::new("Queue: empty"),
                    text_style(PANEL_TEXT_SIZE),
                    QueueLabel,
                ));
                body.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|row| {
                    button(row, "Queue Eat", UiIntent::Queue(ActionKind::Eat));
                    button(row, "Queue Sleep", UiIntent::Queue(ActionKind::Sleep));
                    button(row, "Cancel queued", UiIntent::CancelFrontQueued);
                });
            });
            with_panel(panel, PanelKind::Household, "Household", |body| {
                body.spawn((
                    Text::new("Household: unavailable"),
                    text_style(PANEL_TEXT_SIZE),
                    HouseholdLabel,
                ));
                body.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        ..default()
                    },
                    SimButtonList,
                ));
                body.spawn((Text::new("Switch household"), text_style(PANEL_TEXT_SIZE)));
                body.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        ..default()
                    },
                    HouseholdButtonList,
                ));
            });
            with_panel(panel, PanelKind::Relationships, "Relationships", |body| {
                body.spawn((
                    Text::new("M1: relationships off (TASK-130)"),
                    text_style(PANEL_TEXT_SIZE),
                ));
            });
            with_panel(panel, PanelKind::Finances, "Finances", |body| {
                body.spawn((
                    Text::new("Finances: unavailable"),
                    text_style(PANEL_TEXT_SIZE),
                    FinancesLabel,
                ));
                body.spawn((
                    Text::new("Career: -"),
                    text_style(PANEL_TEXT_SIZE),
                    FinancesCareerLabel,
                ));
                body.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        width: Val::Percent(100.0),
                        ..default()
                    },
                    FinancesCareerList,
                ));
                body.spawn((Text::new("Catalog:"), text_style(PANEL_TEXT_SIZE)));
                body.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        width: Val::Percent(100.0),
                        ..default()
                    },
                    FinancesCatalogList,
                ));
            });
            with_panel(panel, PanelKind::Notifications, "Notifications", |body| {
                body.spawn((
                    Text::new("No events yet"),
                    text_style(PANEL_TEXT_SIZE),
                    NotificationsLabel,
                ));
            });
            with_panel(panel, PanelKind::CityOverview, "City overview", |body| {
                body.spawn((
                    Text::new("No lots"),
                    text_style(PANEL_TEXT_SIZE),
                    OverviewLabel,
                ));
            });

            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|row| {
                    button(row, "Save", UiIntent::Save);
                    button(row, "Load", UiIntent::Load);
                });

            panel.spawn((Text::new("Camera: WASD pan, wheel zoom"), text_style(12.0)));
            panel.spawn((
                Text::new("Navigation: unavailable"),
                text_style(12.0),
                NavigationLabel,
            ));
        });
}

/// Section header button plus a collapsible body node.
fn with_panel(
    parent: &mut ChildBuilder,
    kind: PanelKind,
    title: &str,
    build: impl FnOnce(&mut ChildBuilder),
) {
    button(parent, title, UiIntent::OpenPanel(kind));
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                width: Val::Percent(100.0),
                ..default()
            },
            PanelBody(kind),
        ))
        .with_children(build);
}

fn need_bar(parent: &mut ChildBuilder, kind: NeedKind) {
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(2.0),
            width: Val::Percent(100.0),
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Text::new(format!("{} --", need_label(kind))),
                text_style(PANEL_TEXT_SIZE),
                NeedBarText(kind),
            ));
            row.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(NEED_BAR_HEIGHT_PX),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.10, 0.14, 0.20)),
            ))
            .with_children(|bar| {
                bar.spawn((
                    Node {
                        width: Val::Percent(0.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.30, 0.70, 0.45)),
                    NeedBarFill(kind),
                ));
            });
        });
}

pub(crate) fn need_label(kind: NeedKind) -> &'static str {
    match kind {
        NeedKind::Hunger => "Hunger",
        NeedKind::Social => "Social",
        NeedKind::Energy => "Energy",
        NeedKind::Hygiene => "Hygiene",
        NeedKind::Bladder => "Bladder",
        NeedKind::Fun => "Fun",
    }
}

/// Threshold bands for a need bar: urgent, near-urgent, comfortable.
pub(crate) fn need_color(kind: NeedKind, value: f32) -> Color {
    let threshold = kind.profile().urgency_threshold;
    if value < threshold {
        Color::srgb(0.80, 0.25, 0.25)
    } else if value < threshold + 0.10 {
        Color::srgb(0.85, 0.65, 0.20)
    } else {
        Color::srgb(0.30, 0.70, 0.45)
    }
}

pub(crate) fn need_reason_label(reason: Option<&'static str>) -> &'static str {
    match reason {
        Some("hunger_restored") => "meal",
        Some("relationship_changed") => "social",
        Some("sleep_completed") => "sleep",
        Some(name) if name.starts_with("decision_need_") => "autonomy",
        _ => "decay",
    }
}

pub(crate) fn text_style(font_size: f32) -> TextFont {
    TextFont {
        font_size,
        ..default()
    }
}

pub(crate) fn button(parent: &mut ChildBuilder, label: &str, command: UiIntent) {
    parent
        .spawn((
            Button,
            Node {
                min_height: Val::Px(28.0),
                padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.12, 0.22, 0.34)),
            command,
        ))
        .with_children(|button| {
            button.spawn((
                Text::new(label.to_owned()),
                text_style(13.0),
                TextColor(Color::WHITE),
            ));
        });
}

/// Shows/hides section bodies after `OpenPanel` toggles.
pub(crate) fn apply_panel_visibility(
    panels: Res<PanelState>,
    mut bodies: Query<(&PanelBody, &mut Node)>,
) {
    if !panels.is_changed() {
        return;
    }
    for (body, mut node) in &mut bodies {
        node.display = if panels.is_open(body.0) {
            Display::Flex
        } else {
            Display::None
        };
    }
}

fn selected_need_values(current: &CurrentPresentation) -> NeedValues {
    let Some(selected) = current.controlled_sim() else {
        return NeedValues::default();
    };
    current
        .sims()
        .iter()
        .find(|sim| sim.id == selected)
        .map(|sim| sim.needs.clone())
        .unwrap_or_default()
}

fn selected_need_reasons(current: &CurrentPresentation) -> BTreeMap<NeedKind, &'static str> {
    let Some(selected) = current.controlled_sim() else {
        return BTreeMap::new();
    };
    current
        .sims()
        .iter()
        .find(|sim| sim.id == selected)
        .map(|sim| sim.need_reasons.clone())
        .unwrap_or_default()
}

pub(crate) fn refresh_needs_panel(
    current: Res<CurrentPresentation>,
    mut texts: Query<(&NeedBarText, &mut Text)>,
    mut fills: Query<(&NeedBarFill, &mut Node, &mut BackgroundColor)>,
) {
    if !current.is_changed() {
        return;
    }
    let needs = selected_need_values(&current);
    let reasons = selected_need_reasons(&current);
    for (bar, mut text) in &mut texts {
        let kind = bar.0;
        text.0 = needs.get(kind).map_or_else(
            || format!("{} --", need_label(kind)),
            |value| {
                format!(
                    "{} {value:.2} · {}",
                    need_label(kind),
                    need_reason_label(reasons.get(&kind).copied())
                )
            },
        );
    }
    for (bar, mut node, mut color) in &mut fills {
        let kind = bar.0;
        let value = needs.get(kind).unwrap_or(0.0).clamp(0.0, 1.0);
        node.width = Val::Percent(value * 100.0);
        *color = BackgroundColor(need_color(kind, value));
    }
}

pub(crate) fn refresh_queue_panel(
    current: Res<CurrentPresentation>,
    mut labels: Query<&mut Text, With<QueueLabel>>,
) {
    if !current.is_changed() {
        return;
    }
    let actions = current
        .controlled_sim()
        .and_then(|id| current.sims().iter().find(|sim| sim.id == id))
        .map(|sim| &sim.actions);
    let text = match actions {
        None => "Queue: no Sim selected".to_owned(),
        Some(actions) if actions.is_empty() => "Queue: empty".to_owned(),
        Some(actions) => {
            let lines = actions
                .iter()
                .map(|action| {
                    format!(
                        "{:?} #{} ({} ticks left)",
                        action.status, action.id, action.remaining_ticks
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            format!("Queue:\n{lines}")
        }
    };
    for mut label in &mut labels {
        label.0 = text.clone();
    }
}

pub(crate) fn refresh_household_panel(
    current: Res<CurrentPresentation>,
    mut labels: Query<&mut Text, With<HouseholdLabel>>,
) {
    if !current.is_changed() {
        return;
    }
    let text = current.overview().map_or_else(
        || "Household: unavailable".to_owned(),
        |overview| {
            let controlled = current.controlled_household();
            let household = controlled.and_then(|id| {
                overview
                    .households
                    .iter()
                    .find(|household| household.id == id)
            });
            match household {
                Some(household) => format!(
                    "Household {} • home lot {:?}\nMembers: {}",
                    household.id.0,
                    household.home_lot.map(|lot| lot.0),
                    household
                        .members
                        .iter()
                        .map(|member| member.0.to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                None => "Household: none controlled".to_owned(),
            }
        },
    );
    for mut label in &mut labels {
        label.0 = text.clone();
    }
}

pub(crate) fn refresh_notifications_panel(
    current: Res<CurrentPresentation>,
    feedback: Option<Res<CommandFeedback>>,
    mut labels: Query<&mut Text, With<NotificationsLabel>>,
) {
    if !current.is_changed()
        && !feedback
            .as_ref()
            .is_some_and(|feedback| feedback.is_changed())
    {
        return;
    }
    let mut lines = Vec::new();
    if let Some(feedback) = feedback.as_ref().and_then(|feedback| feedback.0.as_ref()) {
        lines.push(format!("Last command: {feedback}"));
    }
    for event in current.notifications() {
        lines.push(format!(
            "[{}] {:?}: {}",
            event.tick.0, event.status, event.summary
        ));
    }
    if lines.is_empty() {
        lines.push("No events yet".to_owned());
    }
    let text = lines.join("\n");
    for mut label in &mut labels {
        label.0 = text.clone();
    }
}

fn controlled_finance(current: &CurrentPresentation) -> Option<&HouseholdFinancesProjection> {
    let household = current.controlled_household()?;
    current.finances()?.get(&household)
}

pub(crate) fn refresh_finances_panel(
    current: Res<CurrentPresentation>,
    mut labels: Query<&mut Text, With<FinancesLabel>>,
) {
    if !current.is_changed() {
        return;
    }
    let text = match controlled_finance(&current) {
        None => "Finances: unavailable".to_owned(),
        Some(finances) => {
            let recent = if finances.recent_transactions.is_empty() {
                "  (none)".to_owned()
            } else {
                finances
                    .recent_transactions
                    .iter()
                    .map(|transaction| {
                        format!(
                            "  #{} t{} {:?} {} ({:?})",
                            transaction.id,
                            transaction.tick,
                            transaction.direction,
                            transaction.amount,
                            transaction.source
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            format!(
                "Household {}\nBalance: {}  Debt: {}\nIncome: {}  Cash expenses: {}  Debt added: {}  Total charges: {}\nRecent:\n{}",
                finances.household,
                finances.balance,
                finances.debt,
                finances.income_total,
                finances.expense_total,
                finances.debt_increases,
                finances
                    .expense_total
                    .saturating_add(finances.debt_increases),
                recent
            )
        }
    };
    for mut label in &mut labels {
        label.0 = text.clone();
    }
}

pub(crate) fn refresh_finances_catalog(
    current: Res<CurrentPresentation>,
    mut commands: Commands,
    lists: Query<Entity, With<FinancesCatalogList>>,
    mut cached: Local<Option<u64>>,
) {
    if !current.is_changed() {
        return;
    }
    let Some(finances) = controlled_finance(&current) else {
        return;
    };
    let mut hasher = DefaultHasher::new();
    for item in &finances.catalog {
        item.object_id.hash(&mut hasher);
        item.price.hash(&mut hasher);
        item.owned.hash(&mut hasher);
        item.owner.hash(&mut hasher);
    }
    let signature = hasher.finish();
    if *cached == Some(signature) {
        return;
    }
    *cached = Some(signature);
    let Ok(list) = lists.get_single() else {
        return;
    };
    commands.entity(list).despawn_descendants();
    commands.entity(list).with_children(|parent| {
        if finances.catalog.is_empty() {
            parent.spawn((Text::new("(no catalog)"), text_style(12.0)));
            return;
        }
        for item in &finances.catalog {
            let title = format!(
                "{:?}  {}  {}",
                item.kind,
                if item.owned {
                    format!("owned by {}", item.owner.unwrap_or(0))
                } else {
                    format!("price {}", item.price)
                },
                item.object_id
            );
            if item.owned {
                parent.spawn((Text::new(title), text_style(12.0)));
            } else {
                button(
                    parent,
                    &format!("Buy {title}"),
                    UiIntent::PurchaseObject(ObjectId(item.object_id)),
                );
            }
        }
    });
}

pub(crate) fn refresh_finances_career(
    current: Res<CurrentPresentation>,
    mut commands: Commands,
    mut labels: Query<&mut Text, With<FinancesCareerLabel>>,
    lists: Query<Entity, With<FinancesCareerList>>,
    mut cached: Local<Option<u64>>,
) {
    if !current.is_changed() {
        return;
    }
    let controlled = current.controlled_sim();
    let career = controlled
        .and_then(|id| current.sims().iter().find(|sim| sim.id == id))
        .and_then(|sim| sim.career.clone());
    let mut hasher = DefaultHasher::new();
    career.as_ref().map(|career| career.id).hash(&mut hasher);
    for definition in career_catalog() {
        definition.id.0.hash(&mut hasher);
    }
    let signature = hasher.finish();
    if *cached == Some(signature) {
        return;
    }
    *cached = Some(signature);
    let text = career.as_ref().map_or_else(
        || "Career: -".to_owned(),
        |career| format!("Career: {} (wage {})", career.name, career.wage),
    );
    for mut label in &mut labels {
        label.0 = text.clone();
    }
    let Ok(list) = lists.get_single() else {
        return;
    };
    commands.entity(list).despawn_descendants();
    commands.entity(list).with_children(|parent| {
        for definition in career_catalog() {
            let marker = if career
                .as_ref()
                .is_some_and(|career| career.id == definition.id.0)
            {
                "• "
            } else {
                ""
            };
            button(
                parent,
                &format!("{marker}{}", definition.name),
                UiIntent::AssignCareer(definition.id),
            );
        }
    });
}

pub(crate) fn refresh_overview_panel(
    current: Res<CurrentPresentation>,
    mut labels: Query<&mut Text, With<OverviewLabel>>,
) {
    if !current.is_changed() {
        return;
    }
    let text = current.overview().map_or_else(
        || "No lots".to_owned(),
        |overview| {
            let lots = overview
                .lots
                .iter()
                .map(|lot| {
                    format!(
                        "Lot {} (region {}) household {:?}: sims {}",
                        lot.id.0,
                        lot.region_id.0,
                        lot.household.map(|household| household.0),
                        lot.residents
                            .iter()
                            .map(|sim| sim.0.to_string())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            let households = overview
                .households
                .iter()
                .map(|household| {
                    format!(
                        "Household {} home {:?}: members {}",
                        household.id.0,
                        household.home_lot.map(|lot| lot.0),
                        household
                            .members
                            .iter()
                            .map(|sim| sim.0.to_string())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            format!("Lots:\n{lots}\nHouseholds:\n{households}")
        },
    );
    for mut label in &mut labels {
        label.0 = text.clone();
    }
}

pub(crate) fn refresh_sim_buttons(
    mut commands: Commands,
    current: Res<CurrentPresentation>,
    lists: Query<Entity, With<SimButtonList>>,
    mut cached: Local<Option<u64>>,
) {
    if !current.is_changed() {
        return;
    }
    let mut hasher = DefaultHasher::new();
    for sim in current.sims() {
        sim.id.0.hash(&mut hasher);
        sim.household.0.hash(&mut hasher);
        sim.display_name.hash(&mut hasher);
    }
    let signature = hasher.finish();
    if *cached == Some(signature) {
        return;
    }
    let Ok(list) = lists.get_single() else {
        return;
    };
    *cached = Some(signature);
    commands.entity(list).despawn_descendants();
    let sims = current.sims().to_vec();
    commands.entity(list).with_children(|parent| {
        for sim in &sims {
            let identity = sim.display_name.as_deref().map_or_else(
                || format!("Sim {}", sim.id.0),
                |name| format!("{name}  •  Sim {}", sim.id.0),
            );
            button(
                parent,
                &format!("{identity}  •  Household {}", sim.household.0),
                UiIntent::Select(sim.id),
            );
        }
    });
}

pub(crate) fn refresh_household_buttons(
    mut commands: Commands,
    current: Res<CurrentPresentation>,
    lists: Query<Entity, With<HouseholdButtonList>>,
    mut cached: Local<Option<u64>>,
) {
    if !current.is_changed() {
        return;
    }
    let Some(overview) = current.overview() else {
        return;
    };
    let mut hasher = DefaultHasher::new();
    for household in &overview.households {
        household.id.0.hash(&mut hasher);
        household.home_lot.map(|lot| lot.0).hash(&mut hasher);
        for member in &household.members {
            member.0.hash(&mut hasher);
        }
        0_u64.hash(&mut hasher);
    }
    current
        .controlled_household()
        .map(|id| id.0)
        .hash(&mut hasher);
    let signature = hasher.finish();
    if *cached == Some(signature) {
        return;
    }
    let Ok(list) = lists.get_single() else {
        return;
    };
    *cached = Some(signature);
    commands.entity(list).despawn_descendants();
    let households = overview.households.clone();
    let controlled = current.controlled_household();
    commands.entity(list).with_children(|parent| {
        for household in households {
            let marker = if controlled == Some(household.id) {
                "  •  controlled"
            } else {
                ""
            };
            button(
                parent,
                &format!(
                    "Household {}  •  lot {:?}{marker}",
                    household.id.0,
                    household.home_lot.map(|lot| lot.0)
                ),
                UiIntent::SwitchHousehold(household.id),
            );
        }
    });
}

/// HUD text shared by the clock label and its change gate.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct HudKey {
    version: u64,
    selected: Option<SimId>,
    paused: bool,
    speed_bits: u64,
    fast_forward: u32,
    feedback_generation: u64,
    dropped_ticks: u64,
    navigation: NavigationFeedback,
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters are one per resource/query.
pub(crate) fn refresh_hud(
    current: Res<CurrentPresentation>,
    pacing: Res<SimulationPacing>,
    feedback: Option<Res<CommandFeedback>>,
    mut details: SimDetailsTextQuery<'_, '_>,
    mut labels: ClockLabelTextQuery<'_, '_>,
    mut navigation_labels: NavigationLabelTextQuery<'_, '_>,
    mut hud_cache: Local<Option<HudKey>>,
) {
    let frame = current.frame();
    let selected = current.controlled_sim();
    let control = current.time_control();
    let sim = frame.and_then(|frame| frame.sims.iter().find(|sim| Some(sim.id) == selected));
    let navigation = sim
        .and_then(|sim| Some((sim.location?, sim.region_residency)))
        .map_or(
            NavigationFeedback::Unavailable,
            |(location, residency)| match residency {
                Some(RegionResidency::Loaded) => NavigationFeedback::AtLocation {
                    lot: location.lot_id.0,
                    cell: location.cell_id.map(|cell| cell.0),
                },
                Some(RegionResidency::Requested | RegionResidency::Loading) => {
                    NavigationFeedback::Loading(location.region_id)
                }
                Some(RegionResidency::Unloaded | RegionResidency::Evicting) | None => {
                    NavigationFeedback::Unavailable
                }
            },
        );
    let key = HudKey {
        version: current.version,
        selected,
        paused: control.is_paused(),
        speed_bits: u64::from(control.speed_multiplier()),
        fast_forward: match control {
            TimeControl::FastForward { ticks_per_step } => ticks_per_step,
            _ => 0,
        },
        feedback_generation: feedback.as_ref().map_or(0, |feedback| feedback.1),
        dropped_ticks: pacing.debt(),
        navigation,
    };
    if *hud_cache == Some(key) {
        return;
    }
    *hud_cache = Some(key);
    for mut text in &mut details {
        text.0 = sim.map_or_else(
            || "No Sim selected".to_owned(),
            |sim| {
                let need = |kind: NeedKind| sim.needs.get(kind).unwrap_or(0.0);
                let traits = sim.traits;
                let emotions = sim
                    .emotions
                    .iter()
                    .map(|emotion| format!("{:?} {}", emotion.kind, emotion.intensity))
                    .collect::<Vec<_>>()
                    .join(", ");
                let actions = sim
                    .actions
                    .iter()
                    .map(|action| {
                        format!(
                            "{:?}#{} {:?}",
                            action.status, action.id, action.remaining_ticks
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" → ");
                let location = sim.location.map_or_else(
                    || "unknown".to_owned(),
                    |location| {
                        format!(
                            "lot {} / cell {:?}",
                            location.lot_id.0, location.cell_id
                        )
                    },
                );
                let identity = sim.display_name.as_deref().map_or_else(
                    || format!("Sim {}", sim.id.0),
                    |name| format!("{name} (Sim {})", sim.id.0),
                );
                format!(
                    "{identity}\nHousehold {}\nHunger {:.2}  Social {:.2}  Energy {:.2}  Hygiene {:.2}  Bladder {:.2}  Fun {:.2}\nTraits E{} A{} S{} H{} T{}\nEmotions {}\nQueue {}\nLocation {}",
                    sim.household.0,
                    need(NeedKind::Hunger),
                    need(NeedKind::Social),
                    need(NeedKind::Energy),
                    need(NeedKind::Hygiene),
                    need(NeedKind::Bladder),
                    need(NeedKind::Fun),
                    traits.empathy,
                    traits.assertiveness,
                    traits.sociability,
                    traits.honesty,
                    traits.temper,
                    if emotions.is_empty() { "none" } else { &emotions },
                    if actions.is_empty() { "empty" } else { &actions },
                    location
                )
            },
        );
    }
    let latest_story_summary = frame.and_then(|frame| frame.story_summary.as_deref());
    for mut text in &mut labels {
        let speed = match control {
            TimeControl::FastForward { ticks_per_step } => format!("FF {ticks_per_step}"),
            _ => format!("{}x", control.speed_multiplier()),
        };
        let mut label = format!(
            "Tick {} | {speed}",
            frame.map_or(0, |frame| frame.snapshot.tick.0)
        );
        if control.is_paused() {
            label.push_str("  •  PAUSED");
        }
        if pacing.debt() > 0 {
            label.push_str(&format!(" • debt clamped {}", pacing.debt()));
        }
        if let Some(summary) = latest_story_summary {
            label.push_str(&format!(" • {summary}"));
        }
        if let Some(outcome) = feedback.as_ref().and_then(|feedback| feedback.0.as_ref()) {
            label.push_str(&format!(" • {outcome}"));
        }
        text.0 = label;
    }
    for mut text in &mut navigation_labels {
        text.0 = match navigation {
            NavigationFeedback::AtLocation { lot, cell } => {
                format!("Navigation: at lot {lot}, cell {cell:?} (no player route command wired)")
            }
            NavigationFeedback::Loading(region) => {
                format!("Navigation: region {} is loading", region.0)
            }
            NavigationFeedback::Unavailable => "Navigation: location unavailable".to_owned(),
        };
    }
}

fn trait_label(kind: TraitKind) -> &'static str {
    match kind {
        TraitKind::Empathy => "Empathy",
        TraitKind::Assertiveness => "Assertiveness",
        TraitKind::Sociability => "Sociability",
        TraitKind::Honesty => "Honesty",
        TraitKind::Temper => "Temper",
    }
}

/// Renders the setup draft into the form, hides it after completion and
/// rebuilds the household/home button lists only when their content changes.
pub(crate) fn refresh_setup_panel(
    mut commands: Commands,
    current: Res<CurrentPresentation>,
    mut sections: Query<&mut Node, With<SetupSection>>,
    mut texts: Query<(&SetupText, &mut Text)>,
    household_lists: Query<Entity, With<SetupHouseholdList>>,
    home_lists: Query<Entity, With<SetupHomeList>>,
    mut cached: Local<Option<u64>>,
) {
    if !current.is_changed() {
        return;
    }
    let setup = current.setup().cloned();
    for mut node in &mut sections {
        node.display = if setup.is_some() {
            Display::Flex
        } else {
            Display::None
        };
    }
    let Some(setup) = setup else {
        *cached = None;
        return;
    };
    for (slot, mut text) in &mut texts {
        text.0 = match slot {
            SetupText::Name => format!("Name: {}▌", setup.display_name),
            SetupText::Trait(kind) => {
                format!("{} {}", trait_label(*kind), setup.traits.value(*kind))
            }
            SetupText::Household => match setup.household {
                None => "Household: new".to_owned(),
                Some(household) => format!("Household: {} (existing)", household.0),
            },
            SetupText::Home => setup.home_lot.map_or_else(
                || "Home lot: -".to_owned(),
                |lot| format!("Home lot: {}", lot.0),
            ),
            SetupText::Career => setup
                .career
                .map(|id| {
                    format!(
                        "Career: {}",
                        replatform_simulation::career_definition(id).map_or_else(
                            || format!("Career({})", id.0),
                            |definition| definition.name.to_string()
                        )
                    )
                })
                .unwrap_or_else(|| "Career: -".to_owned()),
            SetupText::Feedback => setup
                .last_rejection
                .map_or_else(String::new, |rejection| format!("{rejection:?}")),
        };
    }
    let mut hasher = DefaultHasher::new();
    setup.household.hash(&mut hasher);
    setup.existing_households.hash(&mut hasher);
    setup.home_lot.hash(&mut hasher);
    setup.career.hash(&mut hasher);
    setup.free_lots.hash(&mut hasher);
    let signature = hasher.finish();
    if *cached == Some(signature) {
        return;
    }
    *cached = Some(signature);
    if let Ok(list) = household_lists.get_single() {
        commands.entity(list).despawn_descendants();
        let households = setup.existing_households.clone();
        let selected = setup.household;
        commands.entity(list).with_children(|parent| {
            let marker = if selected.is_none() {
                "  •  selected"
            } else {
                ""
            };
            button(
                parent,
                &format!("New household{marker}"),
                UiIntent::Setup(SetupIntent::Household(None)),
            );
            for household in households {
                let marker = if selected == Some(household) {
                    "  •  selected"
                } else {
                    ""
                };
                button(
                    parent,
                    &format!("Household {}{marker}", household.0),
                    UiIntent::Setup(SetupIntent::Household(Some(household))),
                );
            }
        });
    }
    if let Ok(list) = home_lists.get_single() {
        commands.entity(list).despawn_descendants();
        let lots = setup.free_lots.clone();
        let selected = setup.home_lot;
        commands.entity(list).with_children(|parent| {
            for lot in lots {
                let marker = if selected == Some(lot) {
                    "  •  selected"
                } else {
                    ""
                };
                button(
                    parent,
                    &format!("Lot {}{marker}", lot.0),
                    UiIntent::Setup(SetupIntent::Home(lot)),
                );
            }
        });
    }
}

/// Bounded text input for the setup name field.
///
/// While setup is active, game hotkeys are suppressed by
/// `handle_keyboard_controls`; here Bevy's logical key events become the same
/// `Copy` setup intents as the buttons. The application owns the length bound.
pub(crate) fn handle_setup_text_input(
    mut keyboard: EventReader<KeyboardInput>,
    current: Res<CurrentPresentation>,
    mut pending: ResMut<PendingCommands>,
) {
    let setup_active = current.setup().is_some();
    for event in keyboard.read() {
        if !setup_active || event.state != ButtonState::Pressed || event.repeat {
            continue;
        }
        match &event.logical_key {
            Key::Character(text) => {
                for character in text.chars().filter(|character| !character.is_control()) {
                    pending
                        .0
                        .push(UiIntent::Setup(SetupIntent::Name(SetupNameEdit::Push(
                            character,
                        ))));
                }
            }
            Key::Backspace => pending
                .0
                .push(UiIntent::Setup(SetupIntent::Name(SetupNameEdit::Backspace))),
            Key::Enter => pending.0.push(UiIntent::Setup(SetupIntent::Start)),
            Key::Escape => pending.0.push(UiIntent::Setup(SetupIntent::Cancel)),
            _ => {}
        }
    }
}
