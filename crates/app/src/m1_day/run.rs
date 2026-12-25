//! M1 playable-day execution through the shared `GameSession`.
//!
//! The harness builds the new game exactly like the GUI binary (starter shell
//! plus canonical setup transaction), then advances one fixed tick at a time
//! and samples observable state. It never jumps semantically and never
//! injects runtime events.

use std::collections::BTreeSet;

use replatform_autonomy::AutonomyManifestError;
use replatform_presentation::AdvanceError;
use replatform_simulation::{
    validate_economy_state, validate_genealogy_state, validate_households, validate_identity_state,
    validate_lifecycle_state, validate_needs, validate_population_with_known_lots,
    validate_work_state, ActionKind, ActionStatus, NeedKind, ObjectSlotTable, Traits,
};
use replatform_world::{validate_district_layout, LotId};

use crate::session::{GameSession, SemanticProjection};
use crate::setup::{
    apply_new_game, build_new_game_session, free_residential_lots, HouseholdChoice, NewGameRequest,
    SetupError, SimDraft, StarterNeighborhoodManifest, STARTER_HOUSEHOLD_FUNDS,
};
use crate::DailyRuntime;

use super::audit::{audit_setup, SetupAuditReport};
use super::manifest::{M1DayManifest, M1ManifestError, M1_DAY_SCHEMA_VERSION};
use super::metrics::{DaySampler, M1Phase};
use super::report::{
    routine_phase_flip_pinned, GuiDisposition, GuiEvidence, InvariantCounters, M1DayReport,
    OrphanCounters, StuckCounters,
};

/// Negative-control switches; the acceptance run uses the defaults.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct M1DayControls {
    /// Removes every object (and its location/slots) after setup.
    pub strip_affordances: bool,
    /// Installs a no-op external adapter, disabling the daily autonomy loop.
    pub disable_autonomy: bool,
}

/// Typed failure of the M1 harness.
#[derive(Debug)]
pub enum M1DayError {
    Manifest(M1ManifestError),
    Autonomy(AutonomyManifestError),
    Setup(SetupError),
    Advance(AdvanceError),
    MissingHomeLot,
}

/// Runs the default M1 acceptance day.
pub fn run_m1_day(manifest: M1DayManifest) -> Result<M1DayReport, M1DayError> {
    run_m1_day_with_controls(manifest, M1DayControls::default())
}

/// Builds the M1 session: starter shell, daily runtime manifest, then the
/// canonical new-game transaction (the same constructor the GUI uses).
pub fn build_m1_session(manifest: &M1DayManifest) -> Result<GameSession, M1DayError> {
    let starter = StarterNeighborhoodManifest {
        seed: manifest.seed,
        ..StarterNeighborhoodManifest::default()
    };
    let mut session = build_new_game_session(starter).map_err(M1DayError::Setup)?;
    session.transients_mut().daily =
        DailyRuntime::new(manifest.autonomy.clone()).map_err(M1DayError::Autonomy)?;
    let home_lot = free_residential_lots(session.state())
        .first()
        .copied()
        .ok_or(M1DayError::MissingHomeLot)?;
    let request = NewGameRequest {
        household: HouseholdChoice::New,
        home_lot: Some(home_lot),
        members: vec![SimDraft {
            display_name: "M1 Founder".to_owned(),
            traits: Traits::default(),
            career: None,
        }],
        starting_money: STARTER_HOUSEHOLD_FUNDS,
        controlled: Some(0),
        background_households: 0,
    };
    apply_new_game(&mut session, request).map_err(M1DayError::Setup)?;
    Ok(session)
}

/// Runs one M1 day with explicit controls (negative controls use this).
pub fn run_m1_day_with_controls(
    manifest: M1DayManifest,
    controls: M1DayControls,
) -> Result<M1DayReport, M1DayError> {
    manifest.validate().map_err(M1DayError::Manifest)?;
    let mut session = build_m1_session(&manifest)?;
    let setup_audit: SetupAuditReport = audit_setup(session.state());
    if controls.strip_affordances {
        strip_affordances(&mut session);
    }
    if controls.disable_autonomy {
        session.replace_external(Box::new(|_| {}));
    }

    let mut sampler = DaySampler::new(&manifest);
    let mut invariants = InvariantCounters::default();
    let mut orphans = OrphanCounters::default();
    for index in 0..manifest.ticks {
        session.advance_ticks(1).map_err(M1DayError::Advance)?;
        sampler.observe(&session.state().world);
        let elapsed = index + 1;
        if elapsed % manifest.checkpoint_interval_ticks == 0 || elapsed == manifest.ticks {
            check_invariants(&mut invariants, session.state());
            check_orphans(&mut orphans, &session, elapsed == manifest.ticks);
        }
    }
    // Final boundary: macro-link leases must be released.
    if !session.transients().macro_reservations.is_empty() {
        orphans.macro_reservation_orphans = orphans.macro_reservation_orphans.saturating_add(1);
    }
    let sampler_result = sampler.finish();
    let gui = gui_evidence(&session);
    let phase_flip = routine_phase_flip_pinned(&manifest);
    let final_tick = session.state().world.time.tick;
    Ok(M1DayReport {
        schema_version: M1_DAY_SCHEMA_VERSION,
        manifest,
        seed: session.state().context.seed.0,
        ticks: sampler_result.samples,
        final_tick,
        replay_hash: session.trace().replay_hash(),
        projection: SemanticProjection::capture(&session),
        needs: sampler_result.needs,
        allocation: sampler_result.allocation,
        phase_activity: sampler_result.phase_activity,
        phase_starts: sampler_result.phase_starts,
        contested: sampler_result.contested,
        routine_phase_flip: phase_flip,
        actions: sampler_result.actions,
        recovered_after_interruption: sampler_result.recovered_after_interruption,
        daily_decision_counters: session.transients().daily.counters(),
        queue_peak: sampler_result.queue_peak,
        invariants,
        orphans,
        stuck: StuckCounters {
            episodes: sampler_result.stuck_episodes,
            resolved: sampler_result.stuck_resolved,
            unresolved: sampler_result.unresolved_stuck,
        },
        provenance: sampler_result.provenance,
        setup_audit,
        gui,
        sampler_samples: sampler_result.samples,
        sampler_sim_samples: sampler_result.sim_samples,
    })
}

/// Removes all objects from the session world and topology for the
/// affordance-negative control.
fn strip_affordances(session: &mut GameSession) {
    let state = session.state_mut();
    state.world.objects.clear();
    state.district.object_locations.clear();
    for building in state.district.buildings.values_mut() {
        building.layout.object_cells.clear();
    }
    // Ownership without objects would be an orphan invariant, not a
    // meaningful affordance removal: drop the owner records with them.
    state.context.economy.ownership.clear();
    state.context.group_sessions = Default::default();
}

fn gui_evidence(session: &GameSession) -> GuiEvidence {
    let frame = session.frame();
    let needs_complete = frame.snapshot.sims.iter().all(|sim| {
        NeedKind::ALL
            .into_iter()
            .all(|need| sim.needs.get(need).is_some_and(f32::is_finite))
    });
    let automated_projection_passed = frame.snapshot.tick == session.state().world.time.tick
        && frame.time_control == session.time_control()
        && frame.controlled_sim == session.controlled_sim()
        && frame.controlled_household == session.controlled_household()
        && needs_complete
        && !frame.sims.is_empty();
    GuiEvidence {
        automated_projection_passed,
        hud_fields: GuiEvidence::AUTOMATED_HUD_FIELDS.to_vec(),
        manual_disposition: GuiDisposition::Blocked,
        manual_receipt: None,
        blocked_reason: Some("host without GPU/observer; manual receipt not recorded"),
    }
}

fn check_invariants(counters: &mut InvariantCounters, state: &crate::session::SessionState) {
    counters.checkpoints = counters.checkpoints.saturating_add(1);
    let known: BTreeSet<LotId> = state.district.lots.keys().copied().collect();
    let world = &state.world;
    let context = &state.context;
    counters.record(
        "households",
        validate_households(world, &context.household_homes, Some(&known)).is_ok(),
    );
    counters.record(
        "genealogy",
        validate_genealogy_state(world, context).is_ok(),
    );
    counters.record("work", validate_work_state(world, context).is_ok());
    counters.record("economy", validate_economy_state(world, context).is_ok());
    counters.record(
        "population",
        validate_population_with_known_lots(world, context, Some(&known)).is_ok(),
    );
    counters.record(
        "lifecycle",
        validate_lifecycle_state(world, context).is_ok(),
    );
    counters.record("identity", validate_identity_state(world, context).is_ok());
    counters.record(
        "district",
        validate_district_layout(&state.district).is_ok(),
    );
    counters.record(
        "object_slots",
        ObjectSlotTable::from_world(world).validate(world).is_ok(),
    );
    counters.record(
        "group_sessions",
        context.group_sessions.validate(world).is_ok(),
    );
    counters.record(
        "needs",
        world
            .sims
            .iter()
            .all(|sim| validate_needs(&sim.needs, world.time.tick).is_ok()),
    );
}

fn check_orphans(counters: &mut OrphanCounters, session: &GameSession, final_checkpoint: bool) {
    counters.checkpoints = counters.checkpoints.saturating_add(1);
    let world = &session.state().world;
    for reservation in session.transients().reservations.reservations() {
        let known = world.sims.iter().any(|sim| sim.id == reservation.sim_id);
        let moving = world.movements.contains_key(&reservation.sim_id);
        if !known || !moving {
            counters.reservation_orphans = counters.reservation_orphans.saturating_add(1);
        }
    }
    for sim_id in world.movements.keys() {
        if !world.sims.iter().any(|sim| sim.id == *sim_id) {
            counters.movement_orphans = counters.movement_orphans.saturating_add(1);
        }
    }
    for group in session.state().context.group_sessions.sessions.values() {
        for sim_id in &group.participants {
            let matches = world
                .sims
                .iter()
                .find(|sim| sim.id == *sim_id)
                .is_some_and(|sim| {
                    sim.actions.front().is_some_and(|action| {
                        action.status == ActionStatus::Running
                            && action.kind == ActionKind::Interact(group.affordance)
                            && action.target == Some(group.object)
                    })
                });
            if !matches {
                counters.group_member_orphans = counters.group_member_orphans.saturating_add(1);
            }
        }
    }
    if final_checkpoint && !session.transients().macro_reservations.is_empty() {
        counters.macro_reservation_orphans = counters.macro_reservation_orphans.saturating_add(1);
    }
}

/// Phase labels used by receipts.
pub fn phase_label(phase: M1Phase) -> &'static str {
    phase.label()
}
