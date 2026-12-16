use crate::{
    retire_sim, retirement_work_block, validate_households, DeathCause, LifecycleApplyResult,
    RetirementWorkBlock, SimId, SimulationContext, SimulationTrace, WorldState,
};
use serde::{Deserialize, Serialize};

pub const ESTATE_DECISION_CAPACITY: usize = 4_096;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum EstateDisposition {
    RetainHouseholdAssets,
    RetainEmptyHousehold,
    ActiveWork,
    PendingIncome,
    /// Retained for serialized/API compatibility. The planner no longer
    /// emits it: settled terminal work is reclaimable at death, so the
    /// household disposition governs the decision instead.
    SettledWork,
    SoleMemberEconomy,
    SoleMemberUnsupported,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct EstateDecision {
    pub deceased: SimId,
    pub household: crate::HouseholdId,
    pub beneficiary: Option<SimId>,
    pub disposition: EstateDisposition,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EstatePlanError {
    UnknownSim(SimId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EstateApplyError {
    UnknownSim(SimId),
    ConflictingDecision,
    CapacityExceeded,
    InvalidHouseholdState,
    Rejected(EstateDisposition),
    Lifecycle(crate::LifecycleError),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EstateApplyResult {
    Applied,
    AlreadyApplied,
}

/// Validates persisted estate decisions against stable application-time
/// facts only (policy choice for beneficiary exit).
///
/// A decision records who the beneficiary was when `apply_estate` ran.
/// Later lifecycle transitions of that beneficiary — a second death, or a
/// household split/join that moves them to another household — must not
/// retroactively invalidate the decision or permanently block saving, so
/// the validator does not require the beneficiary to still be active or
/// still in the deceased's household. It requires only facts that cannot
/// change after application: a known household, a terminal deceased Sim
/// with a lifecycle record, and a beneficiary distinct from the deceased
/// who is known from stable evidence (an active Sim or a lifecycle
/// record, which a deceased beneficiary retains). The stronger
/// application-time facts (beneficiary active in the same household;
/// empty household for `RetainEmptyHousehold`) are enforced by
/// `plan_estate`/`apply_estate` before a decision is recorded.
pub fn validate_estate_decisions(
    world: &WorldState,
    context: &SimulationContext,
) -> Result<(), &'static str> {
    if context.estate_decisions.len() > ESTATE_DECISION_CAPACITY {
        return Err("estate decision state exceeds its bound");
    }
    for (deceased, decision) in &context.estate_decisions {
        if deceased != &decision.deceased {
            return Err("estate decision map key does not match deceased identity");
        }
        if !matches!(
            decision.disposition,
            EstateDisposition::RetainHouseholdAssets | EstateDisposition::RetainEmptyHousehold
        ) {
            return Err("persisted estate decision has a rejected disposition");
        }
        if world.sims.iter().any(|sim| sim.id == *deceased) {
            return Err("estate decision deceased Sim remains active");
        }
        if !world
            .households
            .iter()
            .any(|household| household.id == decision.household)
        {
            return Err("estate decision references an unknown household");
        }
        let Some(record) = context.lifecycle.records.get(deceased) else {
            return Err("estate decision references an unknown lifecycle record");
        };
        if record.death_tick.is_none() {
            return Err("estate decision deceased Sim is not terminal");
        }
        match decision.disposition {
            EstateDisposition::RetainHouseholdAssets => {
                let Some(beneficiary) = decision.beneficiary else {
                    return Err("estate decision is missing a beneficiary");
                };
                if beneficiary == *deceased {
                    return Err("estate decision beneficiary has an invalid identity");
                }
                let beneficiary_is_known = world.sims.iter().any(|sim| sim.id == beneficiary)
                    || context.lifecycle.records.contains_key(&beneficiary);
                if !beneficiary_is_known {
                    return Err("estate decision references an unknown beneficiary");
                }
            }
            EstateDisposition::RetainEmptyHousehold => {
                if decision.beneficiary.is_some() {
                    return Err("empty-household estate decision has a beneficiary");
                }
            }
            _ => unreachable!("rejected dispositions are handled above"),
        }
    }
    Ok(())
}

/// Builds a deterministic, read-only estate decision for an active Sim.
pub fn plan_estate(
    world: &WorldState,
    context: &SimulationContext,
    deceased: SimId,
) -> Result<EstateDecision, EstatePlanError> {
    let sim = world
        .sims
        .iter()
        .find(|sim| sim.id == deceased)
        .ok_or(EstatePlanError::UnknownSim(deceased))?;
    let household = sim.household;
    let mut members = world
        .sims
        .iter()
        .filter(|member| member.household == household && member.id != deceased)
        .map(|member| member.id)
        .collect::<Vec<_>>();
    members.sort_unstable();

    // Terminal schedules are reclaimable at death and never block the
    // estate path; only active work and unsettled pending income do. The
    // classification covers every schedule of the deceased (via the same
    // helper `retire_sim` uses), not just the first one found.
    let disposition = match retirement_work_block(context, deceased) {
        Some(RetirementWorkBlock::Active) => EstateDisposition::ActiveWork,
        Some(RetirementWorkBlock::PendingIncome) => EstateDisposition::PendingIncome,
        None => {
            if members.is_empty() {
                let economy_reference = context.economy.accounts.contains_key(&household)
                    || context
                        .economy
                        .ownership
                        .values()
                        .any(|owner| *owner == household);
                if economy_reference {
                    EstateDisposition::SoleMemberEconomy
                } else {
                    EstateDisposition::RetainEmptyHousehold
                }
            } else {
                EstateDisposition::RetainHouseholdAssets
            }
        }
    };

    Ok(EstateDecision {
        deceased,
        household,
        beneficiary: members.first().copied(),
        disposition,
    })
}

/// Applies a previously planned estate decision through the canonical lifecycle owner.
pub fn apply_estate(
    world: &mut WorldState,
    context: &mut SimulationContext,
    decision: EstateDecision,
    cause: DeathCause,
    death_tick: crate::Tick,
    trace: &mut SimulationTrace,
) -> Result<EstateApplyResult, EstateApplyError> {
    if validate_households(world, &context.household_homes, None).is_err() {
        return Err(EstateApplyError::InvalidHouseholdState);
    }
    if let Some(existing) = context.estate_decisions.get(&decision.deceased) {
        return if *existing == decision {
            Ok(EstateApplyResult::AlreadyApplied)
        } else {
            Err(EstateApplyError::ConflictingDecision)
        };
    }
    if context.estate_decisions.len() >= ESTATE_DECISION_CAPACITY {
        return Err(EstateApplyError::CapacityExceeded);
    }
    let planned = plan_estate(world, context, decision.deceased).map_err(|error| match error {
        EstatePlanError::UnknownSim(sim_id) => EstateApplyError::UnknownSim(sim_id),
    })?;
    if planned != decision {
        return Err(EstateApplyError::ConflictingDecision);
    }
    if !matches!(
        decision.disposition,
        EstateDisposition::RetainHouseholdAssets | EstateDisposition::RetainEmptyHousehold
    ) {
        return Err(EstateApplyError::Rejected(decision.disposition));
    }
    match retire_sim(world, context, decision.deceased, cause, death_tick, trace) {
        Ok(LifecycleApplyResult::Applied) => {}
        Ok(LifecycleApplyResult::AlreadyApplied) => return Ok(EstateApplyResult::AlreadyApplied),
        Err(error) => return Err(EstateApplyError::Lifecycle(error)),
    }
    context.estate_decisions.insert(decision.deceased, decision);
    Ok(EstateApplyResult::Applied)
}
