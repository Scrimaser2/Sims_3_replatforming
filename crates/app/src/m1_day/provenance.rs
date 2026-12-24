//! Bounded runtime provenance for the M1 day.
//!
//! Every entry names the tick, the Sim, the owning subsystem, the action or
//! affordance event id and a typed outcome. The log is capped by the M1
//! manifest; dropped entries are counted instead of growing without bound.

use replatform_simulation::{ActionId, AffordanceId, NeedKind, ObjectId, SimId, Tick};

/// Typed lifecycle outcome of one provenance entry.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ProvenanceOutcome {
    Started,
    Completed,
    Interrupted,
    Recovered,
    Preempted,
    Failed,
}

impl ProvenanceOutcome {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::Completed => "completed",
            Self::Interrupted => "interrupted",
            Self::Recovered => "recovered",
            Self::Preempted => "preempted",
            Self::Failed => "failed",
        }
    }
}

/// One runtime transition with its owner and typed outcome.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ProvenanceEvent {
    pub tick: Tick,
    pub sim: SimId,
    /// Owning subsystem, e.g. `simulation::actions` or `simulation::affordance`.
    pub owner: &'static str,
    /// Action id (or group session id) that identifies the event.
    pub event_id: u64,
    pub need: Option<NeedKind>,
    pub affordance: Option<AffordanceId>,
    pub object: Option<ObjectId>,
    pub outcome: ProvenanceOutcome,
    /// Observed need value after the event in thousandths.
    pub need_value_milli: u16,
}

/// Capped provenance list.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ProvenanceLog {
    pub events: Vec<ProvenanceEvent>,
    pub dropped: u64,
}

impl ProvenanceLog {
    pub fn push(&mut self, event: ProvenanceEvent, capacity: usize) {
        if self.events.len() < capacity {
            self.events.push(event);
        } else {
            self.dropped = self.dropped.saturating_add(1);
        }
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }
}

/// Convenience constructor keeping every field explicit at the call site.
#[allow(clippy::too_many_arguments)]
pub fn provenance_event(
    tick: Tick,
    sim: SimId,
    owner: &'static str,
    event_id: ActionId,
    need: Option<NeedKind>,
    affordance: Option<AffordanceId>,
    object: Option<ObjectId>,
    outcome: ProvenanceOutcome,
    need_value_milli: u16,
) -> ProvenanceEvent {
    ProvenanceEvent {
        tick,
        sim,
        owner,
        event_id: event_id.0,
        need,
        affordance,
        object,
        outcome,
        need_value_milli,
    }
}
