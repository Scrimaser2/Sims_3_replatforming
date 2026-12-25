//! Session policy configuration and milestone presets (architecture §8.0).
//!
//! The preset is the single source of truth for which autonomous stages are
//! active in the main session runtime. M1 has no autonomous policy, M2 keeps
//! the controlled catalog career only, and M3 adds relationship/household
//! policy while birth/estate/mortality stay off until M5. Budgets and
//! cooldowns are fixed here and mirrored into the simulation context.

use std::collections::BTreeSet;

use replatform_simulation::{AutonomousCareerConfig, AutonomousPolicyStage, SimulationContext};

use crate::relationship_policy::AutonomousRelationshipConfig;

use serde::{Deserialize, Serialize};

/// Milestone policy preset from `docs/GAMEPLAY_PHASE_ARCHITECTURE.md` §8.0.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum SocietyPolicyPreset {
    M1,
    M2,
    M3,
}

/// Per-stage on/off flags for a preset.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SocietyStageMatrix {
    pub career: bool,
    pub relationship: bool,
    pub household: bool,
    pub birth: bool,
    pub estate: bool,
    pub mortality: bool,
}

impl SocietyPolicyPreset {
    pub fn matrix(self) -> SocietyStageMatrix {
        match self {
            Self::M1 => SocietyStageMatrix::default(),
            Self::M2 => SocietyStageMatrix {
                career: true,
                ..SocietyStageMatrix::default()
            },
            Self::M3 => SocietyStageMatrix {
                career: true,
                relationship: true,
                household: true,
                ..SocietyStageMatrix::default()
            },
        }
    }

    /// Stages handed to the bounded population policy pipeline. Career is a
    /// separate work-queue system; Relationship is the app coordinator; the
    /// rest are population events.
    pub fn policy_stages(self) -> BTreeSet<AutonomousPolicyStage> {
        let matrix = self.matrix();
        let mut stages = BTreeSet::new();
        if matrix.relationship {
            stages.insert(AutonomousPolicyStage::Relationship);
        }
        if matrix.household {
            stages.insert(AutonomousPolicyStage::Household);
        }
        if matrix.birth {
            stages.insert(AutonomousPolicyStage::Birth);
        }
        if matrix.estate {
            stages.insert(AutonomousPolicyStage::Estate);
        }
        if matrix.mortality {
            stages.insert(AutonomousPolicyStage::Mortality);
        }
        stages
    }
}

/// Bounded policy configuration owned by the session (runtime-only, not saved).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SessionPolicyConfig {
    pub enabled: bool,
    pub preset: SocietyPolicyPreset,
    pub max_candidates_per_stage: usize,
    pub max_requests_per_step: usize,
    pub relationship: AutonomousRelationshipConfig,
}

impl Default for SessionPolicyConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            preset: SocietyPolicyPreset::M2,
            max_candidates_per_stage: 64,
            max_requests_per_step: 256,
            relationship: AutonomousRelationshipConfig::default(),
        }
    }
}

impl SessionPolicyConfig {
    pub fn for_preset(preset: SocietyPolicyPreset) -> Self {
        Self {
            enabled: true,
            preset,
            ..Self::default()
        }
    }

    pub fn matrix(&self) -> SocietyStageMatrix {
        self.preset.matrix()
    }

    pub fn relationship_enabled(&self) -> bool {
        self.enabled && self.matrix().relationship
    }

    pub fn household_enabled(&self) -> bool {
        self.enabled && self.matrix().household
    }

    pub fn career_enabled(&self) -> bool {
        self.enabled && self.matrix().career
    }

    /// Copies the preset and budgets into the simulation context. The
    /// relationship coordinator config stays in the transient session runtime
    /// because it owns the live coordinator/reservations.
    pub fn apply_to(&self, context: &mut SimulationContext) {
        let matrix = self.matrix();
        context.autonomous_policy.enabled_stages = self.preset.policy_stages();
        context.autonomous_policy.max_candidates_per_stage = self.max_candidates_per_stage;
        context.autonomous_policy.max_requests_per_step = self.max_requests_per_step;
        context.autonomous_career = AutonomousCareerConfig {
            enabled: matrix.career,
            max_candidates_per_step: 64,
            max_assignments_per_step: 2,
            schedule_duration_ticks: 8 * 60 * 60 * 20,
            use_catalog: true,
            day_start_hour: 9,
        };
    }
}
