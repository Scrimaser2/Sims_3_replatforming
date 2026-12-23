use super::*;
use replatform_world::{CellId, RegionId};

fn snapshot_with(sim_ids: &[u64], object_ids: &[u64]) -> PresentationSnapshot {
    PresentationSnapshot {
        tick: Tick(0),
        replay_hash: 0,
        sims: sim_ids
            .iter()
            .map(|id| SimProjection {
                id: SimId(*id),
                needs: NeedValues::full(0.5),
                location: Some(WorldLocation {
                    region_id: RegionId(1),
                    lot_id: LotId(1),
                    building_id: None,
                    cell_id: Some(CellId(0)),
                }),
                action: None,
            })
            .collect(),
        objects: object_ids
            .iter()
            .map(|id| ObjectProjection {
                id: ObjectId(*id),
                kind: WorldObjectKind::Fridge,
                location: None,
            })
            .collect(),
        district: None,
    }
}

fn reconcile_app(snapshot: PresentationSnapshot) -> App {
    let mut app = App::new();
    app.insert_resource(current_with(
        frame_with(snapshot, Vec::new(), TimeControl::X1, None),
        1,
    ))
    .add_systems(Update, reconcile_projection_entities);
    app
}

fn set_snapshot(app: &mut App, snapshot: PresentationSnapshot, version: u64) {
    let mut current = app.world_mut().resource_mut::<CurrentPresentation>();
    current.frame.as_mut().expect("frame").snapshot = snapshot;
    current.version = version;
}

fn sim_entity_ids(app: &mut App) -> Vec<u64> {
    let mut query = app
        .world_mut()
        .query_filtered::<&PresentationSim, With<PresentationSim>>();
    let mut ids: Vec<u64> = query.iter(app.world()).map(|sim| sim.0 .0).collect();
    ids.sort_unstable();
    ids
}

fn object_entity_ids(app: &mut App) -> Vec<u64> {
    let mut query = app
        .world_mut()
        .query_filtered::<&PresentationObject, With<PresentationObject>>();
    let mut ids: Vec<u64> = query.iter(app.world()).map(|object| object.0 .0).collect();
    ids.sort_unstable();
    ids
}

#[test]
fn reconcile_spawns_despawns_and_tolerates_reorder_by_stable_id() {
    let mut app = reconcile_app(snapshot_with(&[1], &[]));
    app.world_mut().run_schedule(Update);
    assert_eq!(sim_entity_ids(&mut app), vec![1]);
    assert!(object_entity_ids(&mut app).is_empty());

    set_snapshot(&mut app, snapshot_with(&[1, 2], &[5]), 2);
    app.world_mut().run_schedule(Update);
    assert_eq!(sim_entity_ids(&mut app), vec![1, 2]);
    assert_eq!(object_entity_ids(&mut app), vec![5]);

    // Removal of Sim 1 and the only object, plus reorder of what remains.
    set_snapshot(&mut app, snapshot_with(&[2], &[]), 3);
    app.world_mut().run_schedule(Update);
    assert_eq!(sim_entity_ids(&mut app), vec![2]);
    assert!(object_entity_ids(&mut app).is_empty());

    set_snapshot(&mut app, snapshot_with(&[2, 7], &[9]), 4);
    app.world_mut().run_schedule(Update);
    set_snapshot(&mut app, snapshot_with(&[7, 2], &[9]), 5);
    app.world_mut().run_schedule(Update);
    assert_eq!(sim_entity_ids(&mut app), vec![2, 7]);
    assert_eq!(object_entity_ids(&mut app), vec![9]);
}

#[test]
fn reconcile_is_gated_on_projection_version() {
    let mut app = reconcile_app(snapshot_with(&[1], &[]));
    app.world_mut().run_schedule(Update);
    assert_eq!(sim_entity_ids(&mut app), vec![1]);

    // A stray entity spawned behind reconciliation's back survives while
    // the version is unchanged, and is cleaned up on the next version.
    app.world_mut().spawn(PresentationSim(SimId(999)));
    app.world_mut().run_schedule(Update);
    assert_eq!(sim_entity_ids(&mut app), vec![1, 999]);

    set_snapshot(&mut app, snapshot_with(&[1], &[]), 2);
    app.world_mut().run_schedule(Update);
    assert_eq!(sim_entity_ids(&mut app), vec![1]);
}

#[test]
fn projection_refresh_without_dirty_flag_does_no_work() {
    let world = demo_world();
    let (driver, handle) = TestDriver::new(world, SimulationContext::new(SimulationSeed(42)));
    let mut app = App::new();
    app.insert_resource(SessionDriverResource::new(driver))
        .insert_resource(current_with(
            frame_with(
                PresentationSnapshot {
                    tick: Tick(0),
                    replay_hash: 0,
                    sims: Vec::new(),
                    objects: Vec::new(),
                    district: None,
                },
                Vec::new(),
                TimeControl::X1,
                None,
            ),
            1,
        ))
        .insert_resource(ProjectionDirty::default())
        .add_systems(Update, refresh_projection);

    // The driver's underlying state changes but its frame version does not:
    // the cache must not be pulled.
    handle.set_world_tick(Tick(7));
    app.world_mut().run_schedule(Update);
    assert_eq!(app.world().resource::<CurrentPresentation>().version, 1);
    assert_eq!(
        app.world()
            .resource::<CurrentPresentation>()
            .snapshot()
            .expect("frame")
            .tick,
        Tick(0)
    );

    app.world_mut().resource_mut::<ProjectionDirty>().0 = true;
    app.world_mut().run_schedule(Update);
    let current = app.world().resource::<CurrentPresentation>();
    assert_eq!(current.snapshot().expect("frame").tick, Tick(7));
    assert!(!current.sims().is_empty());
    assert!(!app.world().resource::<ProjectionDirty>().0);
}

fn hud_app() -> (App, Entity, Entity) {
    let world = demo_world();
    let sim_id = world.sims[0].id;
    let context = SimulationContext::new(SimulationSeed(42));
    let trace = SimulationTrace::default();
    let district = DistrictLayout::default();
    let streaming = StreamingState::default();
    let mut app = App::new();
    app.insert_resource(current_with(
        frame_with(
            project(&world, &context, &trace, Some(&district), Some(&streaming)),
            project_sim_inspection(&world, &context, &district, &streaming, &trace),
            TimeControl::X1,
            Some(sim_id),
        ),
        1,
    ))
    .insert_resource(SimulationPacing::default())
    .add_systems(Update, refresh_hud);
    let details = app.world_mut().spawn((Text::new(""), SimDetails)).id();
    let clock = app.world_mut().spawn((Text::new(""), ClockLabel)).id();
    let navigation = app.world_mut().spawn((Text::new(""), NavigationLabel)).id();
    let _ = navigation;
    (app, details, clock)
}

#[test]
fn hud_is_not_reformatted_when_inputs_are_unchanged() {
    let (mut app, details, clock) = hud_app();
    app.world_mut().run_schedule(Update);
    assert!(app
        .world()
        .get::<Text>(details)
        .unwrap()
        .0
        .contains("Sim 1"));
    assert_eq!(app.world().get::<Text>(clock).unwrap().0, "Tick 0 | 1x");

    // Sentinel proves the next frame does not touch the text at all.
    app.world_mut().get_mut::<Text>(details).unwrap().0 = "SENTINEL".to_owned();
    app.world_mut().get_mut::<Text>(clock).unwrap().0 = "SENTINEL".to_owned();
    app.world_mut().run_schedule(Update);
    assert_eq!(app.world().get::<Text>(details).unwrap().0, "SENTINEL");
    assert_eq!(app.world().get::<Text>(clock).unwrap().0, "SENTINEL");

    // A selection change is an input change: formatting resumes.
    app.world_mut()
        .resource_mut::<CurrentPresentation>()
        .frame
        .as_mut()
        .expect("frame")
        .controlled_sim = None;
    app.world_mut().run_schedule(Update);
    assert_eq!(
        app.world().get::<Text>(details).unwrap().0,
        "No Sim selected"
    );
}

#[test]
fn selection_scale_cue_applies_only_to_selected_sim() {
    let mut app = App::new();
    app.insert_resource(current_with(
        frame_with(
            snapshot_with(&[1, 2], &[]),
            Vec::new(),
            TimeControl::X1,
            Some(SimId(2)),
        ),
        1,
    ));
    app.world_mut()
        .spawn((PresentationSim(SimId(1)), Transform::default()));
    app.world_mut()
        .spawn((PresentationSim(SimId(2)), Transform::default()));
    app.add_systems(Update, sync_entity_positions);
    app.world_mut().run_schedule(Update);

    let mut query = app
        .world_mut()
        .query_filtered::<(&PresentationSim, &Transform), With<PresentationSim>>();
    let scales: Vec<(u64, f32)> = query
        .iter(app.world())
        .map(|(sim, transform)| (sim.0 .0, transform.scale.x))
        .collect();
    assert_eq!(scales, vec![(1, 1.0), (2, 1.4)]);

    // Selection change alone (same projection version) re-runs the cue.
    app.world_mut()
        .resource_mut::<CurrentPresentation>()
        .frame
        .as_mut()
        .expect("frame")
        .controlled_sim = Some(SimId(1));
    app.world_mut().run_schedule(Update);
    let mut query = app
        .world_mut()
        .query_filtered::<(&PresentationSim, &Transform), With<PresentationSim>>();
    let scales: Vec<(u64, f32)> = query
        .iter(app.world())
        .map(|(sim, transform)| (sim.0 .0, transform.scale.x))
        .collect();
    assert_eq!(scales, vec![(1, 1.4), (2, 1.0)]);
}
