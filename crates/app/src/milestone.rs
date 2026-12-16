use replatform_persistence::{decode, encode, restore, snapshot, SaveError};
use replatform_simulation::{
    advance_action_queues, advance_activity_system, advance_movement, advance_population_system,
    advance_work_system, allocate_event_id, apply_social_interaction, assign_career,
    begin_movement, demo_world, enqueue_event, open_account, register_parent_child,
    register_work_definition, schedule_work, set_activity_level, ActivityLevel,
    ActivityTransitionReason, CareerId, DeathCause, GameTime, Household, HouseholdId,
    InteractionId, Money, PopulationDomain, PopulationEvent, PopulationEventKind, PopulationPolicy,
    Scheduler, SimId, SimulationContext, SimulationPhase, SimulationSeed, SimulationTrace,
    SocialContext, SocialInteractionKind, SocialInteractionRequest, Tick, Traits, WorkDefinition,
    WorkSchedule, WorkUnitId, WorldState, TICKS_PER_DAY,
};
use replatform_world::{
    DistrictId, DistrictLayout, Lot, LotId, RegionId, RegionSnapshot, StreamingState, Zone, ZoneId,
    ZoneKind,
};
use serde::{Deserialize, Serialize};

pub const MILESTONE_SCHEMA_VERSION: u16 = 1;
pub const DEFAULT_MILESTONE_SIMS: u64 = 500;
pub const DEFAULT_MILESTONE_HOUSEHOLDS: u64 = 100;
pub const DEFAULT_MILESTONE_YEARS: u64 = 100;
pub const MAX_MILESTONE_CHECKPOINTS: u32 = 256;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DistrictMilestoneManifest {
    pub schema_version: u16,
    pub seed: u64,
    pub sims: u64,
    pub households: u64,
    pub years: u64,
    pub checkpoint_count: u32,
}

impl Default for DistrictMilestoneManifest {
    fn default() -> Self {
        Self {
            schema_version: MILESTONE_SCHEMA_VERSION,
            seed: 42,
            sims: DEFAULT_MILESTONE_SIMS,
            households: DEFAULT_MILESTONE_HOUSEHOLDS,
            years: DEFAULT_MILESTONE_YEARS,
            checkpoint_count: 1,
        }
    }
}

#[derive(Debug)]
pub enum MilestoneError {
    InvalidManifest(&'static str),
    Save(SaveError),
    ContinuationMismatch,
    TimeAdvance,
    DomainSetup,
    InvariantViolation(u64),
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DistrictMilestoneReport {
    pub manifest: DistrictMilestoneManifest,
    pub final_tick: Tick,
    pub sim_count: u64,
    pub household_count: u64,
    pub replay_hash: u64,
    pub checkpoint_count: u32,
    pub save_bytes: usize,
    pub peak_save_bytes: usize,
    pub population_pending: usize,
    pub population_applied: usize,
    pub population_failed: usize,
    pub invariant_violations: u64,
    pub deferred_population_domains: u64,
    pub domain_transitions: u64,
    pub streaming_transitions: u64,
    pub streaming_failures: u64,
    pub household_one_home: Option<LotId>,
}

pub fn build_milestone_fixture(
    manifest: DistrictMilestoneManifest,
) -> Result<
    (
        WorldState,
        SimulationContext,
        DistrictLayout,
        StreamingState,
    ),
    MilestoneError,
> {
    validate_manifest(manifest)?;
    let template = demo_world().sims[0].clone();
    let mut world = demo_world();
    world.sims.clear();
    world.households = (0..manifest.households)
        .map(|index| Household {
            id: HouseholdId(index + 1),
        })
        .collect();
    for index in 0..manifest.sims {
        let mut sim = template.clone();
        sim.id = SimId(index + 1);
        sim.household = HouseholdId(index % manifest.households + 1);
        world.sims.push(sim);
    }
    let mut context = SimulationContext::new(SimulationSeed(manifest.seed));
    // One distinct home lot per household (I-7 uniqueness invariant).
    let home_lots: Vec<LotId> = (0..manifest.households.max(2))
        .map(|index| LotId(u32::try_from(index + 1).unwrap_or(u32::MAX)))
        .collect();
    context.population.policy = PopulationPolicy {
        max_active_sims: Some(manifest.sims as usize),
        max_households: Some(manifest.households as usize),
        known_lots: Some(home_lots.iter().copied().collect()),
        topology_epoch: Some(1),
        ..PopulationPolicy::default()
    };
    let region = RegionId(1);
    let lot = LotId(1);
    let zone = ZoneId(1);
    let district = DistrictLayout {
        id: Some(DistrictId(1)),
        regions: [(
            region,
            RegionSnapshot {
                id: region,
                lot_ids: home_lots.clone(),
                macro_link_ids: vec![],
            },
        )]
        .into_iter()
        .collect(),
        lots: home_lots
            .iter()
            .map(|lot_id| {
                (
                    *lot_id,
                    Lot {
                        id: *lot_id,
                        region_id: region,
                        building_id: None,
                        public_place_id: None,
                        zone_id: zone,
                    },
                )
            })
            .collect(),
        zones: [(
            zone,
            Zone {
                id: zone,
                kind: ZoneKind::Residential,
            },
        )]
        .into_iter()
        .collect(),
        ..DistrictLayout::default()
    };
    let mut streaming = StreamingState {
        budget: 1,
        ..StreamingState::default()
    };
    streaming
        .acquire_interest(&district, region, 0)
        .map_err(|_| MilestoneError::DomainSetup)?;
    for (index, household) in world.households.iter().enumerate() {
        context
            .household_homes
            .insert(household.id, home_lots[index % home_lots.len()]);
    }
    for sim in &world.sims {
        context.sim_lots.insert(sim.id, lot);
        // Canonical placement (TASK-089): Sims are physically present in
        // their lot cell so relationship selection can observe positioned
        // local targets in ordinary workloads.
        world
            .sim_positions
            .insert(sim.id, replatform_simulation::CellId(1));
        context.traits.insert(sim.id, Traits::default());
        set_activity_level(
            &world,
            &mut context,
            &mut SimulationTrace::default(),
            sim.id,
            ActivityLevel::Active,
            ActivityTransitionReason::Scenario,
        );
    }
    Ok((world, context, district, streaming))
}

pub fn run_district_milestone(
    manifest: DistrictMilestoneManifest,
) -> Result<DistrictMilestoneReport, MilestoneError> {
    let (mut world, mut context, mut district, mut streaming) = build_milestone_fixture(manifest)?;
    // The scenario temporarily admits one deterministic newborn; the final active
    // population returns to the manifest shape after the scheduled retirement.
    context.population.policy.max_active_sims = Some(manifest.sims as usize + 1);
    let mut trace = SimulationTrace::default();
    let first = world
        .sims
        .first()
        .map(|sim| sim.id)
        .ok_or(MilestoneError::DomainSetup)?;
    let second = world
        .sims
        .get(1)
        .map(|sim| sim.id)
        .ok_or(MilestoneError::DomainSetup)?;
    register_parent_child(&world, &mut context, first, second)
        .map_err(|_| MilestoneError::DomainSetup)?;
    apply_social_interaction(
        &world,
        &mut context,
        &mut trace,
        SocialInteractionRequest {
            interaction_id: InteractionId(1),
            actor: first,
            target: second,
            kind: SocialInteractionKind::Greet,
            context: SocialContext {
                tick: world.time.tick,
                lot_id: Some(LotId(1)),
            },
        },
    )
    .map_err(|_| MilestoneError::DomainSetup)?;
    begin_movement(
        &mut world,
        first,
        vec![
            replatform_simulation::CellId(0),
            replatform_simulation::CellId(1),
        ],
    );
    let career = CareerId(1);
    let work_unit = WorkUnitId(1);
    register_work_definition(
        &mut context,
        WorkDefinition {
            career_id: career,
            work_unit_id: work_unit,
        },
    )
    .map_err(|_| MilestoneError::DomainSetup)?;
    assign_career(&world, &mut context, first, career).map_err(|_| MilestoneError::DomainSetup)?;
    schedule_work(
        &world,
        &mut context,
        WorkSchedule::new(
            replatform_simulation::ScheduleId(1),
            first,
            career,
            work_unit,
            Tick(1),
            Tick(2),
        ),
    )
    .map_err(|_| MilestoneError::DomainSetup)?;
    open_account(&world, &mut context, HouseholdId(1), Money(1_000))
        .map_err(|_| MilestoneError::DomainSetup)?;
    let child_id = SimId(manifest.sims + 1);
    let mut child = world.sims[0].clone();
    child.id = child_id;
    child.household = HouseholdId(1);
    let birth_id =
        allocate_event_id(&mut context.population).map_err(|_| MilestoneError::DomainSetup)?;
    enqueue_event(
        &mut context.population,
        PopulationEvent {
            id: birth_id,
            due_tick: Tick(1),
            kind: PopulationEventKind::Birth {
                sim: child,
                birth_tick: Tick(1),
                parents: vec![first, second],
            },
        },
    )
    .map_err(|_| MilestoneError::DomainSetup)?;
    let death_id =
        allocate_event_id(&mut context.population).map_err(|_| MilestoneError::DomainSetup)?;
    enqueue_event(
        &mut context.population,
        PopulationEvent {
            id: death_id,
            due_tick: Tick(2),
            kind: PopulationEventKind::Death {
                sim_id: child_id,
                cause: DeathCause::Natural,
                death_tick: Tick(2),
            },
        },
    )
    .map_err(|_| MilestoneError::DomainSetup)?;
    let move_id =
        allocate_event_id(&mut context.population).map_err(|_| MilestoneError::DomainSetup)?;
    enqueue_event(
        &mut context.population,
        PopulationEvent {
            id: move_id,
            due_tick: Tick(1),
            kind: PopulationEventKind::MoveHomeAtEpoch {
                household_id: HouseholdId(1),
                lot_id: LotId(2),
                topology_epoch: Some(1),
            },
        },
    )
    .map_err(|_| MilestoneError::DomainSetup)?;
    let deferred_id =
        allocate_event_id(&mut context.population).map_err(|_| MilestoneError::DomainSetup)?;
    enqueue_event(
        &mut context.population,
        PopulationEvent {
            id: deferred_id,
            due_tick: Tick(1),
            kind: PopulationEventKind::Deferred {
                subject_id: first,
                domain: PopulationDomain::Career,
            },
        },
    )
    .map_err(|_| MilestoneError::DomainSetup)?;
    let scheduler = Scheduler::default()
        .with_phase_system(SimulationPhase::Background, advance_population_system)
        .with_phase_system(SimulationPhase::Background, advance_activity_system)
        .with_phase_system(SimulationPhase::Background, advance_work_system)
        .with_phase_system(SimulationPhase::Actions, advance_action_queues);
    let total_ticks = manifest
        .years
        .saturating_mul(365)
        .saturating_mul(TICKS_PER_DAY);
    let mut save_bytes = 0;
    let mut peak_save_bytes = 0;
    let mut domain_transitions = context.activities.len() as u64
        + context.relationships.len() as u64
        + context.genealogy.edges.len() as u64
        + context.work_assignments.len() as u64
        + context.economy.accounts.len() as u64;
    let mut previous_population_outcomes = 0usize;
    let mut streaming_transitions: u64 = 0;
    let mut streaming_failures: u64 = 0;
    for checkpoint in 1..=manifest.checkpoint_count {
        let target_tick = total_ticks.saturating_mul(u64::from(checkpoint))
            / u64::from(manifest.checkpoint_count);
        scheduler
            .advance_to(
                &mut world,
                &mut context,
                &mut trace,
                GameTime::new(Tick(target_tick)),
            )
            .map_err(|_| MilestoneError::TimeAdvance)?;
        if advance_movement(&mut world, first, &mut trace).is_some() {
            domain_transitions = domain_transitions.saturating_add(1);
        }
        let stream_tick = target_tick;
        let _ = streaming.release_interest(RegionId(1), stream_tick);
        streaming_transitions = streaming_transitions.saturating_add(1);
        let began_eviction = match streaming.begin_eviction(RegionId(1)) {
            Ok(()) => {
                streaming_transitions = streaming_transitions.saturating_add(1);
                true
            }
            Err(_) => {
                streaming_failures = streaming_failures.saturating_add(1);
                false
            }
        };
        if began_eviction {
            match streaming.complete_eviction(RegionId(1), stream_tick) {
                Ok(()) => streaming_transitions = streaming_transitions.saturating_add(1),
                Err(_) => streaming_failures = streaming_failures.saturating_add(1),
            }
        }
        match streaming.acquire_interest(&district, RegionId(1), stream_tick) {
            Ok(()) => streaming_transitions = streaming_transitions.saturating_add(1),
            Err(_) => streaming_failures = streaming_failures.saturating_add(1),
        }
        let payload = snapshot(
            &world,
            &context,
            Some(district.clone()),
            Some(streaming.clone()),
        );
        let bytes = encode(payload).map_err(MilestoneError::Save)?;
        save_bytes = bytes.len();
        peak_save_bytes = peak_save_bytes.max(save_bytes);
        let population_outcomes =
            context.population.applied.len() + context.population.failed.len();
        domain_transitions = domain_transitions.saturating_add(
            population_outcomes.saturating_sub(previous_population_outcomes) as u64,
        );
        previous_population_outcomes = population_outcomes;
        let restored =
            restore(decode(&bytes).map_err(MilestoneError::Save)?).map_err(MilestoneError::Save)?;
        if restored.world != world || restored.context.snapshot() != context.snapshot() {
            return Err(MilestoneError::ContinuationMismatch);
        }
        world = restored.world;
        context = restored.context;
        district = restored
            .district
            .ok_or(MilestoneError::ContinuationMismatch)?;
        streaming = restored
            .streaming
            .ok_or(MilestoneError::ContinuationMismatch)?;
    }
    Ok(DistrictMilestoneReport {
        manifest,
        final_tick: world.time.tick,
        sim_count: world.sims.len() as u64,
        household_count: world.households.len() as u64,
        replay_hash: trace.replay_hash(),
        checkpoint_count: manifest.checkpoint_count,
        save_bytes,
        population_pending: context.population.pending.len(),
        population_applied: context.population.applied.len(),
        population_failed: context.population.failed.len(),
        invariant_violations: count_invariant_violations(&world, &context, &district),
        deferred_population_domains: context
            .population
            .failed
            .values()
            .filter(|failure| {
                matches!(
                    failure.code,
                    replatform_simulation::PopulationFailureCode::UnsupportedTransition
                )
            })
            .count() as u64,
        peak_save_bytes,
        domain_transitions,
        streaming_transitions,
        streaming_failures,
        household_one_home: context.household_homes.get(&HouseholdId(1)).copied(),
    })
    .and_then(|report| {
        if report.invariant_violations > 0 {
            Err(MilestoneError::InvariantViolation(
                report.invariant_violations,
            ))
        } else {
            Ok(report)
        }
    })
}

fn validate_manifest(manifest: DistrictMilestoneManifest) -> Result<(), MilestoneError> {
    if manifest.schema_version != MILESTONE_SCHEMA_VERSION {
        return Err(MilestoneError::InvalidManifest(
            "unsupported milestone schema",
        ));
    }
    if manifest.sims == 0 || manifest.households == 0 || manifest.sims < manifest.households {
        return Err(MilestoneError::InvalidManifest("invalid population shape"));
    }
    if manifest.checkpoint_count == 0 {
        return Err(MilestoneError::InvalidManifest(
            "checkpoint count must be positive",
        ));
    }
    if manifest.checkpoint_count > MAX_MILESTONE_CHECKPOINTS {
        return Err(MilestoneError::InvalidManifest(
            "checkpoint count exceeds milestone bound",
        ));
    }
    Ok(())
}

fn count_invariant_violations(
    world: &WorldState,
    context: &SimulationContext,
    district: &DistrictLayout,
) -> u64 {
    [
        replatform_simulation::validate_households(
            world,
            &context.household_homes,
            Some(&district.lots.keys().copied().collect()),
        )
        .is_err(),
        replatform_simulation::validate_genealogy_state(world, context).is_err(),
        replatform_simulation::validate_work_state(world, context).is_err(),
        replatform_simulation::validate_economy_state(world, context).is_err(),
        replatform_simulation::validate_population(world, context).is_err(),
        replatform_simulation::validate_lifecycle_state(world, context).is_err(),
    ]
    .into_iter()
    .filter(|invalid| *invalid)
    .count() as u64
}
