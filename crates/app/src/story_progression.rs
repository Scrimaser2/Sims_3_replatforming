use crate::autonomous_century::{
    run_autonomous_century_scenario, AutonomousCenturyCheckpointReport, AutonomousCenturyManifest,
    AutonomousCenturyProvenance,
};
use replatform_simulation::SimId;

pub const STORY_PROGRESSION_SCHEMA_VERSION: u16 = 1;
pub const STORY_PROGRESSION_PROVENANCE_CAPACITY: usize = 4_096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CharacterizationDisposition {
    Verified,
    Deferred,
    Unverified,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StoryProgressionDecision {
    pub dimension: &'static str,
    pub disposition: CharacterizationDisposition,
    pub rationale: &'static str,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoryProgressionManifest {
    pub schema_version: u16,
    pub century: AutonomousCenturyManifest,
    pub provenance_capacity: usize,
    pub declared_preconditions: usize,
    pub preconditions: Vec<StoryProgressionPrecondition>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoryProgressionPrecondition {
    pub label: &'static str,
    pub subjects: (SimId, SimId),
    pub excluded_from_runtime_provenance: bool,
}

impl Default for StoryProgressionManifest {
    fn default() -> Self {
        Self {
            schema_version: STORY_PROGRESSION_SCHEMA_VERSION,
            century: AutonomousCenturyManifest::default(),
            provenance_capacity: STORY_PROGRESSION_PROVENANCE_CAPACITY,
            declared_preconditions: 1,
            preconditions: vec![StoryProgressionPrecondition {
                label: "near-positive-relationship-pair",
                subjects: (SimId(1), SimId(2)),
                excluded_from_runtime_provenance: true,
            }],
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoryProgressionReport {
    pub manifest: StoryProgressionManifest,
    pub checkpoints: Vec<AutonomousCenturyCheckpointReport>,
    pub provenance: Vec<AutonomousCenturyProvenance>,
    pub provenance_overflow: usize,
    pub repeated_equal: bool,
    pub continuation_equal: bool,
    pub births_observed: usize,
    pub deaths_observed: usize,
    pub estate_outcomes_observed: usize,
    pub career_assignments_observed: usize,
    pub relationship_transitions_observed: usize,
    pub preconditions: Vec<StoryProgressionPrecondition>,
    pub invariant_violations: usize,
    pub decisions: Vec<StoryProgressionDecision>,
}

pub fn run_story_progression_characterization(
    manifest: StoryProgressionManifest,
) -> Result<StoryProgressionReport, &'static str> {
    if manifest.schema_version != STORY_PROGRESSION_SCHEMA_VERSION
        || manifest.provenance_capacity == 0
        || manifest.provenance_capacity > STORY_PROGRESSION_PROVENANCE_CAPACITY
        || manifest.declared_preconditions != 1
        || manifest.preconditions.len() != manifest.declared_preconditions
        || manifest.preconditions.iter().any(|precondition| {
            precondition.label != "near-positive-relationship-pair"
                || precondition.subjects != (SimId(1), SimId(2))
                || !precondition.excluded_from_runtime_provenance
        })
    {
        return Err("invalid story-progression characterization manifest");
    }
    let century = run_autonomous_century_scenario(manifest.century)
        .map_err(|_| "story-progression characterization runner failed")?;
    let provenance_overflow = century
        .provenance
        .len()
        .saturating_sub(manifest.provenance_capacity);
    let provenance = century
        .provenance
        .iter()
        .take(manifest.provenance_capacity)
        .copied()
        .collect::<Vec<_>>();
    let last = century
        .checkpoint_reports
        .last()
        .ok_or("story-progression runner produced no checkpoints")?;
    let births_observed = last.births_applied;
    let deaths_observed = last.deaths_observed;
    let estate_outcomes_observed = last.estate_outcomes;
    let career_assignments_observed = last.career_assignments;
    let relationship_transitions_observed = last.relationship_transitions;
    let preconditions = manifest.preconditions.clone();
    let canonical_owner_transitions = century
        .provenance
        .iter()
        .filter(|event| event.owner_applied)
        .count();
    let decisions = vec![
        StoryProgressionDecision {
            dimension: "career-relationship-birth-chain",
            disposition: career_chain_disposition(canonical_owner_transitions),
            rationale: "At least two observed canonical owner transitions are required; declared setup is excluded from this count.",
        },
        StoryProgressionDecision {
            dimension: "death-estate",
            disposition: CharacterizationDisposition::Deferred,
            rationale: "The integrated century policy has no mortality/estate generator; TASK-044 owns explicit bounded evidence.",
        },
        StoryProgressionDecision {
            dimension: "production-scale",
            disposition: CharacterizationDisposition::Unverified,
            rationale: "The 500-Sim profile is local characterization, not a deployment SLA or universal workload proof.",
        },
    ];
    Ok(StoryProgressionReport {
        manifest,
        checkpoints: century.checkpoint_reports,
        provenance,
        provenance_overflow,
        repeated_equal: century.repeated_equal,
        continuation_equal: century.continuation_equal,
        births_observed,
        deaths_observed,
        estate_outcomes_observed,
        career_assignments_observed,
        relationship_transitions_observed,
        preconditions,
        invariant_violations: century.invariant_violations,
        decisions,
    })
}

pub fn story_progression_has_repeated_chain(report: &StoryProgressionReport) -> bool {
    (report.career_assignments_observed >= 2
        || report.relationship_transitions_observed >= 2
        || report.births_observed >= 2)
        && report.provenance.iter().any(|event| event.owner_applied)
        && report.repeated_equal
        && report.continuation_equal
}

fn career_chain_disposition(canonical_owner_transitions: usize) -> CharacterizationDisposition {
    if canonical_owner_transitions >= 2 {
        CharacterizationDisposition::Verified
    } else {
        CharacterizationDisposition::Deferred
    }
}

#[cfg(test)]
mod career_chain_disposition_tests {
    use super::*;

    #[test]
    fn career_chain_requires_two_owner_transitions() {
        assert_eq!(
            career_chain_disposition(0),
            CharacterizationDisposition::Deferred
        );
        assert_eq!(
            career_chain_disposition(1),
            CharacterizationDisposition::Deferred
        );
        assert_eq!(
            career_chain_disposition(2),
            CharacterizationDisposition::Verified
        );
    }
}
