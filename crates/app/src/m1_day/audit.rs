//! Initial-state setup audit (§6.1).
//!
//! The audit enumerates every authored setup fact and proves that no
//! forbidden fact (queued future event, relationship, stage/partnership
//! record, pending birth/death/estate, pre-applied interaction or group
//! session) is present before the day starts. A mutation test injects a
//! forbidden fact and expects the audit to fail.

use replatform_simulation::LifecycleEventKey;
use std::collections::BTreeSet;

use crate::session::SessionState;

/// Schema version of the setup audit report.
pub const SETUP_AUDIT_SCHEMA_VERSION: u16 = 1;

/// Provenance class of one setup fact.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SetupFactClass {
    /// Authored by the M1 fixture or the canonical setup transaction.
    Authored,
    /// Carried from a previous milestone checkpoint. M1 is the first
    /// milestone, so this class is empty by contract.
    Carried,
}

impl SetupFactClass {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Authored => "authored",
            Self::Carried => "carried",
        }
    }
}

/// One audited setup fact.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SetupAuditFact {
    pub class: SetupFactClass,
    pub owner: &'static str,
    pub name: &'static str,
    pub count: u64,
}

/// A setup fact that must not exist before runtime starts.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ForbiddenSetupFact {
    QueuedActions(usize),
    ActiveMovements(usize),
    DueActivities(usize),
    BackgroundEvents(usize),
    Relationships(usize),
    SocialDecayEntries(usize),
    Emotions(usize),
    AppliedInteractions(usize),
    WorkAssignments(usize),
    WorkSchedules(usize),
    DueWork(usize),
    WorkEffects(usize),
    PendingPopulationEvents(usize),
    PopulationRetryAttempts(usize),
    EstateDecisions(usize),
    GenealogyEdges(usize),
    GroupSessions(usize),
    PolicyRequests(usize),
    AutonomousBirthHistory(usize),
    NonBirthLifecycleEvents(usize),
    DeadLifecycleRecords(usize),
    EconomicTransactions(usize),
}

impl ForbiddenSetupFact {
    pub const fn count(self) -> usize {
        match self {
            Self::QueuedActions(count)
            | Self::ActiveMovements(count)
            | Self::DueActivities(count)
            | Self::BackgroundEvents(count)
            | Self::Relationships(count)
            | Self::SocialDecayEntries(count)
            | Self::Emotions(count)
            | Self::AppliedInteractions(count)
            | Self::WorkAssignments(count)
            | Self::WorkSchedules(count)
            | Self::DueWork(count)
            | Self::WorkEffects(count)
            | Self::PendingPopulationEvents(count)
            | Self::PopulationRetryAttempts(count)
            | Self::EstateDecisions(count)
            | Self::GenealogyEdges(count)
            | Self::GroupSessions(count)
            | Self::PolicyRequests(count)
            | Self::AutonomousBirthHistory(count)
            | Self::NonBirthLifecycleEvents(count)
            | Self::DeadLifecycleRecords(count)
            | Self::EconomicTransactions(count) => count,
        }
    }
}

/// Versioned audit receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SetupAuditReport {
    pub schema_version: u16,
    pub seed: u64,
    pub facts: Vec<SetupAuditFact>,
    pub forbidden: Vec<ForbiddenSetupFact>,
}

impl SetupAuditReport {
    pub fn is_clean(&self) -> bool {
        self.forbidden.is_empty()
    }

    /// Number of Sims whose actions are audited as empty.
    pub fn queued_action_count(&self) -> usize {
        self.forbidden
            .iter()
            .find_map(|fact| match fact {
                ForbiddenSetupFact::QueuedActions(count) => Some(*count),
                _ => None,
            })
            .unwrap_or(0)
    }
}

fn fact(owner: &'static str, name: &'static str, count: usize) -> SetupAuditFact {
    SetupAuditFact {
        class: SetupFactClass::Authored,
        owner,
        name,
        count: count as u64,
    }
}

/// Audits one freshly set-up session state.
pub fn audit_setup(state: &SessionState) -> SetupAuditReport {
    let world = &state.world;
    let context = &state.context;
    let facts = vec![
        fact("world::district", "lots", state.district.lots.len()),
        fact("world::district", "regions", state.district.regions.len()),
        fact(
            "world::district",
            "buildings",
            state.district.buildings.len(),
        ),
        fact("world::district", "zones", state.district.zones.len()),
        fact(
            "world::streaming",
            "loaded_regions",
            state.streaming.regions.len(),
        ),
        fact(
            "simulation::household",
            "households",
            world.households.len(),
        ),
        fact(
            "simulation::household",
            "homes",
            context.household_homes.len(),
        ),
        fact("simulation::lifecycle", "sims", world.sims.len()),
        fact(
            "simulation::lifecycle",
            "records",
            context.lifecycle.records.len(),
        ),
        fact(
            "simulation::activity",
            "activities",
            context.activities.len(),
        ),
        fact(
            "simulation::identity",
            "identities",
            context.identities.len(),
        ),
        fact("simulation::needs", "trait_entries", context.traits.len()),
        fact("simulation::household", "sim_lots", context.sim_lots.len()),
        fact(
            "simulation::economy",
            "accounts",
            context.economy.accounts.len(),
        ),
        fact("world::object", "objects", world.objects.len()),
        fact("world::movement", "positions", world.sim_positions.len()),
    ];
    let mut forbidden = Vec::new();
    let queued: usize = world.sims.iter().map(|sim| sim.actions.len()).sum();
    push_if(&mut forbidden, queued, ForbiddenSetupFact::QueuedActions);
    push_if(
        &mut forbidden,
        world.movements.len(),
        ForbiddenSetupFact::ActiveMovements,
    );
    // Activity cadence entries are derived housekeeping for the authored
    // active level, not future main events: they are allowed only for known
    // Sims and only at the tick stored in their activity state.
    let known_sims: BTreeSet<_> = world.sims.iter().map(|sim| sim.id).collect();
    let invalid_due = context
        .due_activities
        .iter()
        .filter(|(tick, sims)| {
            sims.iter().any(|sim| {
                !known_sims.contains(sim)
                    || context
                        .activities
                        .get(sim)
                        .and_then(|state| state.next_due_tick)
                        != Some(**tick)
            })
        })
        .count();
    push_if(
        &mut forbidden,
        invalid_due,
        ForbiddenSetupFact::DueActivities,
    );
    push_if(
        &mut forbidden,
        context.background_events.len(),
        ForbiddenSetupFact::BackgroundEvents,
    );
    push_if(
        &mut forbidden,
        context.relationships.len(),
        ForbiddenSetupFact::Relationships,
    );
    push_if(
        &mut forbidden,
        context.social_decay_last.len(),
        ForbiddenSetupFact::SocialDecayEntries,
    );
    push_if(
        &mut forbidden,
        context.emotions.values().map(Vec::len).sum(),
        ForbiddenSetupFact::Emotions,
    );
    push_if(
        &mut forbidden,
        context.applied_interactions.len(),
        ForbiddenSetupFact::AppliedInteractions,
    );
    push_if(
        &mut forbidden,
        context.work_assignments.len(),
        ForbiddenSetupFact::WorkAssignments,
    );
    push_if(
        &mut forbidden,
        context.work_schedules.len(),
        ForbiddenSetupFact::WorkSchedules,
    );
    push_if(
        &mut forbidden,
        context.due_work.len(),
        ForbiddenSetupFact::DueWork,
    );
    push_if(
        &mut forbidden,
        context.work_effects.len(),
        ForbiddenSetupFact::WorkEffects,
    );
    push_if(
        &mut forbidden,
        context.population.pending.len(),
        ForbiddenSetupFact::PendingPopulationEvents,
    );
    push_if(
        &mut forbidden,
        context.population.retry_attempts.len(),
        ForbiddenSetupFact::PopulationRetryAttempts,
    );
    push_if(
        &mut forbidden,
        context.estate_decisions.len(),
        ForbiddenSetupFact::EstateDecisions,
    );
    push_if(
        &mut forbidden,
        context.genealogy.edges.len(),
        ForbiddenSetupFact::GenealogyEdges,
    );
    push_if(
        &mut forbidden,
        context.group_sessions.sessions.len(),
        ForbiddenSetupFact::GroupSessions,
    );
    push_if(
        &mut forbidden,
        context.autonomous_policy_requests.len(),
        ForbiddenSetupFact::PolicyRequests,
    );
    push_if(
        &mut forbidden,
        context.autonomous_birth_last.len(),
        ForbiddenSetupFact::AutonomousBirthHistory,
    );
    push_if(
        &mut forbidden,
        context
            .lifecycle
            .events
            .keys()
            .filter(|key| !matches!(key, LifecycleEventKey::Birth(_)))
            .count(),
        ForbiddenSetupFact::NonBirthLifecycleEvents,
    );
    push_if(
        &mut forbidden,
        context
            .lifecycle
            .records
            .values()
            .filter(|record| record.death_tick.is_some())
            .count(),
        ForbiddenSetupFact::DeadLifecycleRecords,
    );
    push_if(
        &mut forbidden,
        context.economy.transactions.len(),
        ForbiddenSetupFact::EconomicTransactions,
    );
    SetupAuditReport {
        schema_version: SETUP_AUDIT_SCHEMA_VERSION,
        seed: context.seed.0,
        facts,
        forbidden,
    }
}

fn push_if(
    forbidden: &mut Vec<ForbiddenSetupFact>,
    count: usize,
    make: fn(usize) -> ForbiddenSetupFact,
) {
    if count > 0 {
        forbidden.push(make(count));
    }
}
