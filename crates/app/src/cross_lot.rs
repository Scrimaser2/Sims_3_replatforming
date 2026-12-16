use crate::{InteractionCoordinator, InteractionFailure};
use replatform_autonomy::SocialInteractionIntent;
use replatform_navigation::{
    find_macro_route, start_macro_movement, MacroRouteFailure, MacroRoutePlan, MacroRouteRequest,
};
use replatform_persistence::{decode, encode, restore, snapshot};
use replatform_simulation::{
    set_sim_position, validate_population, CellId, LotId, Motive, SimulationTrace,
};
use replatform_world::{
    DistrictLayout, Lot, MacroLink, MacroLinkId, Portal, PortalId, RegionId, RegionResidency,
    RegionSnapshot, StreamingState, Zone, ZoneId, ZoneKind,
};
use std::collections::BTreeMap;

pub const CROSS_LOT_NAVIGATION_SCHEMA_VERSION: &str = "generational-cross-lot-v1";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CrossLotNavigationDisposition {
    Verified,
    TypedFailure,
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CrossLotNavigationReport {
    pub schema_version: &'static str,
    pub source_task: &'static str,
    pub fixture_id: &'static str,
    pub child_id: replatform_simulation::SimId,
    pub genealogy_edges: usize,
    pub route_found: bool,
    pub route_lots: usize,
    pub required_regions: usize,
    pub actor_started_lot: LotId,
    pub actor_arrived_lot: LotId,
    pub actor_position_in_arrived_lot: bool,
    pub target_lot: LotId,
    pub interaction_completed: bool,
    pub interaction_id: Option<replatform_simulation::InteractionId>,
    pub population_valid: bool,
    pub leases_released: bool,
    pub unloaded_region_rejected: bool,
    pub closed_link_rejected: bool,
    pub malformed_plan_rejected: bool,
    pub interrupted_movement_released: bool,
    pub cross_lot_social_rejected: bool,
    pub cross_lot_social_no_mutation: bool,
    pub unloaded_region_no_mutation: bool,
    pub closed_link_no_mutation: bool,
    pub malformed_plan_no_mutation: bool,
    pub interrupted_movement_no_mutation: bool,
    pub local_arrival_failure_recovered: bool,
    pub local_participant_moved_recovered: bool,
    pub local_reservation_loss_recovered: bool,
    pub equal_seed_deterministic: bool,
    pub checkpoint_continuation_matches: bool,
    pub disposition: CrossLotNavigationDisposition,
}

/// Runs one bounded generational actor traversal across two loaded lots.
pub fn run_cross_lot_navigation_evidence(
    seed: u64,
) -> Result<CrossLotNavigationReport, &'static str> {
    let (world, context, generational) =
        crate::run_autonomous_generational_pre_adult_scenario(seed)?;
    let child_id = generational
        .child_id
        .ok_or("generational fixture has no child")?;
    // The continuous branch never passes through restore; it consumes the
    // in-memory state directly. Only the resumed branch is checkpoint-backed.
    // Snapshot first because SimulationContext is intentionally not Clone.
    let checkpoint_payload = snapshot(&world, &context, None, None);
    let checkpoint_bytes = encode(checkpoint_payload).map_err(|_| "failed to encode checkpoint")?;
    let (continuous, continuous_world, continuous_context) =
        run_cross_lot_navigation_execution(world, context, child_id)?;
    // Equal-seed branch is built independently from the same seed, then
    // checkpointed/restored, so determinism is not restore-of-same-bytes.
    let (seed_world, seed_context, seed_generational) =
        crate::run_autonomous_generational_pre_adult_scenario(seed)?;
    let seed_child = seed_generational
        .child_id
        .ok_or("equal-seed fixture has no child")?;
    let equal_seed_bytes = encode(snapshot(&seed_world, &seed_context, None, None))
        .map_err(|_| "failed to encode equal-seed checkpoint")?;
    let equal_seed_checkpoint =
        restore(decode(&equal_seed_bytes).map_err(|_| "failed to decode equal-seed checkpoint")?)
            .map_err(|_| "failed to restore equal-seed checkpoint")?;
    let resumed_checkpoint =
        restore(decode(&checkpoint_bytes).map_err(|_| "failed to decode resumed checkpoint")?)
            .map_err(|_| "failed to restore resumed checkpoint")?;
    let (equal_seed, equal_seed_world, equal_seed_context) = run_cross_lot_navigation_execution(
        equal_seed_checkpoint.world,
        equal_seed_checkpoint.context,
        seed_child,
    )?;
    let (resumed, resumed_world, resumed_context) = run_cross_lot_navigation_execution(
        resumed_checkpoint.world,
        resumed_checkpoint.context,
        child_id,
    )?;
    let equal_seed_deterministic = equal_seed == resumed
        && equal_seed_world == resumed_world
        && equal_seed_context == resumed_context;
    let checkpoint_continuation_matches = continuous == resumed
        && continuous_world == resumed_world
        && continuous_context == resumed_context;
    let mut report = continuous;
    report.equal_seed_deterministic = equal_seed_deterministic;
    report.checkpoint_continuation_matches = checkpoint_continuation_matches;
    report.disposition = if equal_seed_deterministic
        && checkpoint_continuation_matches
        && report.disposition == CrossLotNavigationDisposition::Verified
    {
        CrossLotNavigationDisposition::Verified
    } else {
        CrossLotNavigationDisposition::TypedFailure
    };
    Ok(report)
}

fn run_cross_lot_navigation_execution(
    mut world: replatform_simulation::WorldState,
    mut context: replatform_simulation::SimulationContext,
    child_id: replatform_simulation::SimId,
) -> Result<
    (
        CrossLotNavigationReport,
        replatform_simulation::WorldState,
        replatform_simulation::SimulationContextSnapshot,
    ),
    &'static str,
> {
    let actor_started_lot = LotId(2);
    let target_lot = LotId(3);
    let birth_tick = context
        .lifecycle
        .records
        .get(&child_id)
        .map(|record| record.birth_tick)
        .ok_or("generational child has no lifecycle record")?;
    let adult_tick = birth_tick
        .0
        .saturating_add(context.lifecycle.policy.newborn_ticks);
    world.time = replatform_simulation::GameTime::new(replatform_simulation::Tick(
        world.time.tick.0.max(adult_tick),
    ));
    replatform_simulation::advance_lifecycle(&world, &mut context, &mut SimulationTrace::default());
    if let Some(actor) = world.sims.iter_mut().find(|sim| sim.id == child_id) {
        actor.social_need = Motive::new(0.2, -0.00005, world.time);
    }
    context.sim_lots.insert(child_id, actor_started_lot);
    context
        .sim_lots
        .insert(replatform_simulation::SimId(1), target_lot);
    world.sim_positions.insert(child_id, CellId(1));
    // Target stands on LotId(3)'s canonical cell in cross_lot_layout (I-19).
    world
        .sim_positions
        .insert(replatform_simulation::SimId(1), CellId(2));

    let layout = cross_lot_layout();
    let request = MacroRouteRequest {
        origin: actor_started_lot,
        target: target_lot,
        request_tick: world.time.tick,
    };
    let mut trace = SimulationTrace::default();
    let actor_lot_before = context.sim_lots.get(&child_id).copied();
    let actor_position_before = world.sim_positions.get(&child_id).copied();
    let social_before = social_snapshot(&world, child_id);
    let cross_lot_social_rejected = matches!(
        InteractionCoordinator::new().start(
            &mut world,
            &context,
            &mut replatform_navigation::ReservationTable::default(),
            &mut trace,
            SocialInteractionIntent {
                actor: child_id,
                target: replatform_simulation::SimId(1),
                kind: replatform_simulation::SocialInteractionKind::Greet,
            },
        ),
        Err(InteractionFailure::LotMismatch)
    );
    let cross_lot_social_no_mutation = actor_lot_before == context.sim_lots.get(&child_id).copied()
        && actor_position_before == world.sim_positions.get(&child_id).copied()
        && social_before == social_snapshot(&world, child_id);
    let mut streaming = loaded_streaming(&layout, world.time.tick.0)?;
    let route = find_macro_route(&layout, &streaming, request)
        .map_err(|_| "cross-lot route was not found")?;
    let route_lots = route.lots.len();
    let required_regions = route.required_regions.len();
    {
        let mut movement = start_macro_movement(
            &layout,
            &mut streaming,
            route,
            child_id,
            world.time.tick.0,
            &mut context,
        )
        .map_err(|_| "cross-lot macro movement did not start")?;
        // Legacy macro movement only updates the lot (I-19); place the actor
        // on the canonical cell of the lot it entered.
        let arrived_lot = movement.advance(&mut context, world.time.tick.0.saturating_add(3));
        if let Some(lot) = arrived_lot {
            if !sync_position_to_lot(&mut world, &layout, child_id, lot) {
                return Err("cross-lot canonical cell missing for arrived lot");
            }
        }
    }
    release_baseline_interest(&mut streaming, world.time.tick.0.saturating_add(3));
    let leases_released = no_active_leases(&streaming);
    let actor_arrived_lot = context
        .sim_lots
        .get(&child_id)
        .copied()
        .ok_or("actor lot disappeared")?;
    let actor_position_in_arrived_lot = canonical_lot_cell(&layout, actor_arrived_lot)
        .is_some_and(|cell| world.sim_positions.get(&child_id) == Some(&cell));

    let (
        local_arrival_failure_recovered,
        local_participant_moved_recovered,
        local_reservation_loss_recovered,
    ) = local_interaction_recovery_probes(&mut world, &mut context, child_id)?;

    let mut coordinator = InteractionCoordinator::new();
    let mut reservations = replatform_navigation::ReservationTable::default();
    coordinator
        .start(
            &mut world,
            &context,
            &mut reservations,
            &mut trace,
            SocialInteractionIntent {
                actor: child_id,
                target: replatform_simulation::SimId(1),
                kind: replatform_simulation::SocialInteractionKind::Greet,
            },
        )
        .map_err(|_| "local interaction did not start after arrival")?;
    let interaction = coordinator
        .advance(&mut world, &mut context, &mut reservations, &mut trace)
        .map_err(|_| "local interaction did not complete after arrival")?;

    let (unloaded_region_rejected, unloaded_region_no_mutation) = {
        let actor_lot_before = context.sim_lots.get(&child_id).copied();
        let actor_position_before = world.sim_positions.get(&child_id).copied();
        let social_before = social_snapshot(&world, child_id);
        let mut partial = StreamingState {
            budget: 2,
            ..StreamingState::default()
        };
        partial
            .acquire_interest(&layout, RegionId(1), 0)
            .map_err(|_| "failed to load origin region")?;
        let rejected = matches!(
            find_macro_route(&layout, &partial, request),
            Err(MacroRouteFailure::RegionUnavailable)
        );
        release_baseline_interest(&mut partial, 0);
        let no_mutation = actor_lot_before == context.sim_lots.get(&child_id).copied()
            && actor_position_before == world.sim_positions.get(&child_id).copied()
            && social_before == social_snapshot(&world, child_id)
            && no_active_leases(&partial);
        (rejected, no_mutation)
    };
    let (closed_link_rejected, closed_link_no_mutation) = {
        let actor_lot_before = context.sim_lots.get(&child_id).copied();
        let actor_position_before = world.sim_positions.get(&child_id).copied();
        let social_before = social_snapshot(&world, child_id);
        let mut closed_layout = layout.clone();
        closed_layout.macro_links[0].open = false;
        let mut closed_streaming = loaded_streaming(&closed_layout, 0)?;
        let rejected = matches!(
            find_macro_route(&closed_layout, &closed_streaming, request),
            Err(MacroRouteFailure::NoRoute)
        );
        release_baseline_interest(&mut closed_streaming, 0);
        let no_mutation = actor_lot_before == context.sim_lots.get(&child_id).copied()
            && actor_position_before == world.sim_positions.get(&child_id).copied()
            && social_before == social_snapshot(&world, child_id)
            && no_active_leases(&closed_streaming);
        (rejected, no_mutation)
    };
    let (malformed_plan_rejected, malformed_plan_no_mutation) = {
        let actor_lot_before = context.sim_lots.get(&child_id).copied();
        let actor_position_before = world.sim_positions.get(&child_id).copied();
        let social_before = social_snapshot(&world, child_id);
        let mut malformed_streaming = loaded_streaming(&layout, 0)?;
        let malformed = MacroRoutePlan {
            lots: vec![actor_started_lot, target_lot],
            links: Vec::new(),
            required_regions: vec![RegionId(1), RegionId(2)],
            total_cost: 0,
            expanded_nodes: 0,
        };
        let result = start_macro_movement(
            &layout,
            &mut malformed_streaming,
            malformed,
            child_id,
            0,
            &mut context,
        );
        let rejected = matches!(result, Err(MacroRouteFailure::InvalidRoute));
        drop(result);
        let no_mutation = actor_lot_before == context.sim_lots.get(&child_id).copied()
            && actor_position_before == world.sim_positions.get(&child_id).copied()
            && social_before == social_snapshot(&world, child_id)
            && no_active_leases_after_baseline(&mut malformed_streaming, 0);
        (rejected, no_mutation)
    };
    let (interrupted_movement_released, interrupted_movement_no_mutation) = {
        context.sim_lots.insert(child_id, actor_started_lot);
        let _ = sync_position_to_lot(&mut world, &layout, child_id, actor_started_lot);
        let actor_lot_before = context.sim_lots.get(&child_id).copied();
        let actor_position_before = world.sim_positions.get(&child_id).copied();
        let social_before = social_snapshot(&world, child_id);
        let mut interrupted_streaming = loaded_streaming(&layout, 0)?;
        let interrupted_route = find_macro_route(&layout, &interrupted_streaming, request)
            .map_err(|_| "failed to prepare interruption route")?;
        let interrupted = start_macro_movement(
            &layout,
            &mut interrupted_streaming,
            interrupted_route,
            child_id,
            0,
            &mut context,
        )
        .map_err(|_| "interrupted movement did not start")?;
        drop(interrupted);
        let released = no_active_leases_after_baseline(&mut interrupted_streaming, 0);
        let no_mutation = actor_lot_before == context.sim_lots.get(&child_id).copied()
            && actor_position_before == world.sim_positions.get(&child_id).copied()
            && social_before == social_snapshot(&world, child_id)
            && released;
        (released, no_mutation)
    };
    context.sim_lots.insert(child_id, actor_arrived_lot);
    let population_valid = validate_population(&world, &context).is_ok();
    let disposition = if route_lots == 2
        && actor_arrived_lot == target_lot
        && actor_position_in_arrived_lot
        && interaction.is_some()
        && population_valid
        && leases_released
        && unloaded_region_rejected
        && closed_link_rejected
        && malformed_plan_rejected
        && interrupted_movement_released
        && unloaded_region_no_mutation
        && closed_link_no_mutation
        && malformed_plan_no_mutation
        && interrupted_movement_no_mutation
        && cross_lot_social_rejected
        && cross_lot_social_no_mutation
        && local_arrival_failure_recovered
        && local_participant_moved_recovered
        && local_reservation_loss_recovered
    {
        CrossLotNavigationDisposition::Verified
    } else {
        CrossLotNavigationDisposition::TypedFailure
    };

    let final_world = world.clone();
    let final_context = context.snapshot();
    Ok((
        CrossLotNavigationReport {
            schema_version: CROSS_LOT_NAVIGATION_SCHEMA_VERSION,
            source_task: "TASK-051",
            fixture_id: "replatform-app-generational-cross-lot-v1",
            child_id,
            genealogy_edges: context.genealogy.edges.len(),
            route_found: true,
            route_lots,
            required_regions,
            actor_started_lot,
            actor_arrived_lot,
            actor_position_in_arrived_lot,
            target_lot,
            interaction_completed: interaction.is_some(),
            interaction_id: interaction.map(|outcome| outcome.interaction_id),
            population_valid,
            leases_released,
            unloaded_region_rejected,
            closed_link_rejected,
            malformed_plan_rejected,
            interrupted_movement_released,
            cross_lot_social_rejected,
            cross_lot_social_no_mutation,
            local_arrival_failure_recovered,
            local_participant_moved_recovered,
            local_reservation_loss_recovered,
            unloaded_region_no_mutation,
            closed_link_no_mutation,
            malformed_plan_no_mutation,
            interrupted_movement_no_mutation,
            equal_seed_deterministic: false,
            checkpoint_continuation_matches: false,
            disposition,
        },
        final_world,
        final_context,
    ))
}

fn local_interaction_recovery_probes(
    world: &mut replatform_simulation::WorldState,
    context: &mut replatform_simulation::SimulationContext,
    child_id: replatform_simulation::SimId,
) -> Result<(bool, bool, bool), &'static str> {
    let target_id = replatform_simulation::SimId(1);
    let original_layout = world.layout.clone();
    let original_positions = world.sim_positions.clone();
    let mut trace = SimulationTrace::default();

    world.layout.portals.clear();
    world.sim_positions.insert(child_id, CellId(1));
    world.sim_positions.insert(target_id, CellId(2));
    let mut reservations = replatform_navigation::ReservationTable::default();
    let mut coordinator = InteractionCoordinator::new();
    let social_before = social_snapshot(world, child_id);
    let lots_before = context.sim_lots.clone();
    let positions_before = world.sim_positions.clone();
    let applied_before = context.applied_interactions.clone();
    let relationships_before = context.relationships.clone();
    let arrival_failure_recovered = matches!(
        coordinator.start(
            world,
            context,
            &mut reservations,
            &mut trace,
            SocialInteractionIntent {
                actor: child_id,
                target: target_id,
                kind: replatform_simulation::SocialInteractionKind::Greet,
            },
        ),
        Err(InteractionFailure::NoRoute)
    ) && !coordinator.is_active()
        && reservations.reservations().is_empty()
        && !world.movements.contains_key(&child_id)
        && social_before == social_snapshot(world, child_id)
        && lots_before == context.sim_lots
        && positions_before == world.sim_positions
        && applied_before == context.applied_interactions
        && relationships_before == context.relationships;

    world.sim_positions.insert(child_id, CellId(1));
    world.sim_positions.insert(target_id, CellId(1));
    let mut reservations = replatform_navigation::ReservationTable::default();
    let mut coordinator = InteractionCoordinator::new();
    coordinator
        .start(
            world,
            context,
            &mut reservations,
            &mut trace,
            SocialInteractionIntent {
                actor: child_id,
                target: target_id,
                kind: replatform_simulation::SocialInteractionKind::Greet,
            },
        )
        .map_err(|_| "participant-movement recovery probe did not start")?;
    world.sim_positions.insert(target_id, CellId(2));
    let social_before = social_snapshot(world, child_id);
    let lots_before = context.sim_lots.clone();
    let positions_before = world.sim_positions.clone();
    let applied_before = context.applied_interactions.clone();
    let relationships_before = context.relationships.clone();
    let participant_moved_recovered = matches!(
        coordinator.advance(world, context, &mut reservations, &mut trace),
        Err(InteractionFailure::ParticipantMoved)
    ) && !coordinator.is_active()
        && reservations.reservations().is_empty()
        && !world.movements.contains_key(&child_id)
        && social_before == social_snapshot(world, child_id)
        && lots_before == context.sim_lots
        && positions_before == world.sim_positions
        && applied_before == context.applied_interactions
        && relationships_before == context.relationships;

    world.layout.portals.push(Portal {
        id: PortalId(1),
        from: CellId(1),
        to: CellId(2),
        traversal_ticks: 1,
        open: true,
        bidirectional: true,
    });
    world.sim_positions.insert(child_id, CellId(1));
    world.sim_positions.insert(target_id, CellId(2));
    let mut reservations = replatform_navigation::ReservationTable::default();
    let mut coordinator = InteractionCoordinator::new();
    let social_before = social_snapshot(world, child_id);
    let lots_before = context.sim_lots.clone();
    let positions_before = world.sim_positions.clone();
    let applied_before = context.applied_interactions.clone();
    let relationships_before = context.relationships.clone();
    coordinator
        .start(
            world,
            context,
            &mut reservations,
            &mut trace,
            SocialInteractionIntent {
                actor: child_id,
                target: target_id,
                kind: replatform_simulation::SocialInteractionKind::Greet,
            },
        )
        .map_err(|_| "reservation-loss recovery probe did not start")?;
    reservations.release_sim(child_id);
    let reservation_loss_recovered = matches!(
        coordinator.advance(world, context, &mut reservations, &mut trace),
        Err(InteractionFailure::LostReservation)
    ) && !coordinator.is_active()
        && reservations.reservations().is_empty()
        && !world.movements.contains_key(&child_id)
        && social_before == social_snapshot(world, child_id)
        && lots_before == context.sim_lots
        && positions_before == world.sim_positions
        && applied_before == context.applied_interactions
        && relationships_before == context.relationships;

    world.layout = original_layout;
    world.sim_positions = original_positions;
    Ok((
        arrival_failure_recovered,
        participant_moved_recovered,
        reservation_loss_recovered,
    ))
}

/// Canonical cell of a lot: its smallest registered cell, matching the
/// `MacroRouteProgress` convention.
fn canonical_lot_cell(layout: &DistrictLayout, lot: LotId) -> Option<CellId> {
    layout
        .lot_cells
        .get(&lot)
        .and_then(|cells| cells.iter().min().copied())
}

fn sync_position_to_lot(
    world: &mut replatform_simulation::WorldState,
    layout: &DistrictLayout,
    sim_id: replatform_simulation::SimId,
    lot: LotId,
) -> bool {
    let Some(cell) = canonical_lot_cell(layout, lot) else {
        return false;
    };
    set_sim_position(world, sim_id, cell)
}

fn cross_lot_layout() -> DistrictLayout {
    DistrictLayout {
        regions: BTreeMap::from([
            (
                RegionId(1),
                RegionSnapshot {
                    id: RegionId(1),
                    lot_ids: vec![LotId(2)],
                    macro_link_ids: vec![MacroLinkId(1)],
                },
            ),
            (
                RegionId(2),
                RegionSnapshot {
                    id: RegionId(2),
                    lot_ids: vec![LotId(3)],
                    macro_link_ids: vec![MacroLinkId(1)],
                },
            ),
        ]),
        lots: BTreeMap::from([
            (
                LotId(2),
                Lot {
                    id: LotId(2),
                    region_id: RegionId(1),
                    building_id: None,
                    public_place_id: None,
                    zone_id: ZoneId(1),
                },
            ),
            (
                LotId(3),
                Lot {
                    id: LotId(3),
                    region_id: RegionId(2),
                    building_id: None,
                    public_place_id: None,
                    zone_id: ZoneId(1),
                },
            ),
        ]),
        zones: BTreeMap::from([(
            ZoneId(1),
            Zone {
                id: ZoneId(1),
                kind: ZoneKind::Road,
            },
        )]),
        macro_links: vec![MacroLink {
            id: MacroLinkId(1),
            from_lot: LotId(2),
            to_lot: LotId(3),
            traversal_ticks: 3,
            open: true,
            bidirectional: true,
            region_id: RegionId(1),
        }],
        // Distinct canonical cells per lot so arrival must move the
        // position as well as the lot (I-19).
        lot_cells: BTreeMap::from([(LotId(2), vec![CellId(1)]), (LotId(3), vec![CellId(2)])]),
        ..DistrictLayout::default()
    }
}

fn loaded_streaming(layout: &DistrictLayout, tick: u64) -> Result<StreamingState, &'static str> {
    let mut streaming = StreamingState {
        budget: 2,
        ..StreamingState::default()
    };
    streaming
        .acquire_interest(layout, RegionId(1), tick)
        .map_err(|_| "failed to load first region")?;
    streaming
        .acquire_interest(layout, RegionId(2), tick)
        .map_err(|_| "failed to load second region")?;
    Ok(streaming)
}

fn release_baseline_interest(streaming: &mut StreamingState, tick: u64) {
    let _ = streaming.release_interest(RegionId(1), tick);
    let _ = streaming.release_interest(RegionId(2), tick);
}

fn no_active_leases(streaming: &StreamingState) -> bool {
    streaming
        .regions
        .values()
        .all(|region| region.lease_count == 0 && region.status == RegionResidency::Loaded)
}

fn no_active_leases_after_baseline(streaming: &mut StreamingState, tick: u64) -> bool {
    release_baseline_interest(streaming, tick);
    no_active_leases(streaming)
}

fn social_snapshot(
    world: &replatform_simulation::WorldState,
    child_id: replatform_simulation::SimId,
) -> Option<(Motive, Motive)> {
    let child = world.sims.iter().find(|sim| sim.id == child_id)?;
    let target = world
        .sims
        .iter()
        .find(|sim| sim.id == replatform_simulation::SimId(1))?;
    Some((child.social_need, target.social_need))
}
