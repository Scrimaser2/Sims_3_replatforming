use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ReplayNavigationOutcome {
    Completed,
    Replanned,
    Failed,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ReplayStreamingTransition {
    Requested,
    Loaded,
    Evicted,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ReplayTerminalOutcome {
    Success,
    Failure,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ReplayInteractionOutcome {
    Completed,
    Interrupted,
    Failed,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ReplayInteractionCleanup {
    Completed,
    Interrupted,
    Failed,
    FastForward,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ReplayExternalEvent {
    InteractionIntent {
        tick: Tick,
        interaction_id: InteractionId,
        actor: SimId,
        target: SimId,
        kind: SocialInteractionKind,
    },
    InteractionReservation {
        tick: Tick,
        interaction_id: InteractionId,
        actor: SimId,
        target: SimId,
    },
    InteractionOutcome {
        tick: Tick,
        interaction_id: InteractionId,
        actor: SimId,
        target: SimId,
        outcome: ReplayInteractionOutcome,
    },
    InteractionCleanup {
        tick: Tick,
        interaction_id: InteractionId,
        actor: SimId,
        target: SimId,
        reason: ReplayInteractionCleanup,
    },
    NavigationRequest {
        tick: Tick,
        sim_id: SimId,
        origin: CellId,
        target: CellId,
        request_tick: Tick,
        request_sequence: u64,
        action_id: Option<ActionId>,
    },
    ReservationDecision {
        tick: Tick,
        winner: SimId,
        preempted: Vec<SimId>,
    },
    NavigationOutcome {
        tick: Tick,
        sim_id: SimId,
        outcome: ReplayNavigationOutcome,
    },
    StreamingTransition {
        tick: Tick,
        region_id: RegionId,
        transition: ReplayStreamingTransition,
    },
    TopologyChange {
        tick: Tick,
        revision: u64,
    },
    ContentEffect {
        tick: Tick,
        sim_id: SimId,
        action_id: ActionId,
        marker: String,
    },
    TerminalOutcome {
        tick: Tick,
        sim_id: SimId,
        outcome: ReplayTerminalOutcome,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
// The initial snapshot is intentionally inline: it is recorded once, and
// boxing its fields would change the Rust construction API without changing
// the serialized replay contract.
#[allow(clippy::large_enum_variant)]
pub enum ReplayRecord {
    InitialState {
        schema_version: u16,
        simulation_version: String,
        world: WorldState,
        context: SimulationContextSnapshot,
        district: Option<replatform_world::DistrictLayout>,
        streaming: Option<replatform_world::StreamingState>,
    },
    External(ReplayExternalEvent),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReplayDigestError {
    Serialization(String),
    InitialStateRequired,
    InitialStateAlreadyRecorded,
    NotInitialized,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReplayDigest {
    state: u64,
    record_count: u64,
    initialized: bool,
}

impl Default for ReplayDigest {
    fn default() -> Self {
        Self::new()
    }
}

impl ReplayDigest {
    const VERSION: &'static [u8] = b"replay-digest-v2";
    const OFFSET_BASIS: u64 = 14695981039346656037;
    const FNV_PRIME: u64 = 1099511628211;

    pub fn new() -> Self {
        let mut digest = Self {
            state: Self::OFFSET_BASIS,
            record_count: 0,
            initialized: false,
        };
        digest.absorb_bytes(Self::VERSION);
        digest
    }

    pub fn record(&mut self, record: &ReplayRecord) -> Result<(), ReplayDigestError> {
        match record {
            ReplayRecord::InitialState { .. } if self.initialized => {
                return Err(ReplayDigestError::InitialStateAlreadyRecorded)
            }
            ReplayRecord::External(_) if !self.initialized => {
                return Err(ReplayDigestError::InitialStateRequired)
            }
            ReplayRecord::InitialState { .. } | ReplayRecord::External(_) => {}
        }
        let bytes = serde_json::to_vec(record)
            .map_err(|error| ReplayDigestError::Serialization(error.to_string()))?;
        self.absorb_bytes(&(bytes.len() as u64).to_le_bytes());
        self.absorb_bytes(&bytes);
        self.record_count = self.record_count.saturating_add(1);
        if matches!(record, ReplayRecord::InitialState { .. }) {
            self.initialized = true;
        }
        Ok(())
    }

    pub fn value(&self) -> Result<u64, ReplayDigestError> {
        if !self.initialized {
            return Err(ReplayDigestError::NotInitialized);
        }
        Ok(self.state)
    }

    pub fn record_count(&self) -> u64 {
        self.record_count
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    fn absorb_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.state = (self.state ^ u64::from(*byte)).wrapping_mul(Self::FNV_PRIME);
        }
    }
}
