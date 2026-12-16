//! Phase 5 batch W1 regressions for the streaming state machine (M-W-01..M-W-05).
//!
//! Every positive case carries a negative control: a wrong-state or
//! wrong-owner operation must fail with a typed error and mutate nothing.

use std::collections::BTreeMap;

use replatform_world::{
    validate_district_layout, DistrictLayout, Lot, LotId, RegionId, RegionLease, RegionResidency,
    RegionSnapshot, StreamFailure, StreamingState, TopologyError, Zone, ZoneId, ZoneKind,
};

fn layout_with_regions(region_ids: &[u32]) -> DistrictLayout {
    DistrictLayout {
        regions: BTreeMap::from_iter(region_ids.iter().map(|id| {
            (
                RegionId(*id),
                RegionSnapshot {
                    id: RegionId(*id),
                    lot_ids: vec![LotId(*id)],
                    macro_link_ids: Vec::new(),
                },
            )
        })),
        ..DistrictLayout::default()
    }
}

fn lease(status: RegionResidency, lease_count: u32, last_interest_tick: u64) -> RegionLease {
    RegionLease {
        status,
        lease_count,
        last_interest_tick,
    }
}

fn streaming_with(budget: usize, entries: &[(u32, RegionResidency, u32, u64)]) -> StreamingState {
    StreamingState {
        budget,
        regions: BTreeMap::from_iter(
            entries
                .iter()
                .map(|(id, status, count, tick)| (RegionId(*id), lease(*status, *count, *tick))),
        ),
    }
}

// ---------------------------------------------------------------- M-W-01

#[test]
fn restored_loading_region_is_acquirable() {
    let layout = layout_with_regions(&[1]);
    // Persistence restore zeroes lease counts but keeps the residency
    // picture: a region saved mid-load comes back as Loading with no leases.
    let mut streaming = streaming_with(1, &[(1, RegionResidency::Loading, 0, 7)]);

    streaming.acquire_interest(&layout, RegionId(1), 8).unwrap();

    let restored = streaming.regions[&RegionId(1)];
    assert_eq!(restored.status, RegionResidency::Loaded);
    assert_eq!(restored.lease_count, 1);
    assert_eq!(restored.last_interest_tick, 8);
}

#[test]
fn restored_evicting_region_is_acquirable() {
    let layout = layout_with_regions(&[1]);
    let mut streaming = streaming_with(1, &[(1, RegionResidency::Evicting, 0, 7)]);

    streaming.acquire_interest(&layout, RegionId(1), 8).unwrap();

    let restored = streaming.regions[&RegionId(1)];
    assert_eq!(restored.status, RegionResidency::Loaded);
    assert_eq!(restored.lease_count, 1);
}

#[test]
fn evicting_region_with_leases_is_not_stolen_by_acquire() {
    let layout = layout_with_regions(&[1]);
    let mut streaming = streaming_with(1, &[(1, RegionResidency::Evicting, 2, 7)]);

    assert_eq!(
        streaming.acquire_interest(&layout, RegionId(1), 8),
        Err(StreamFailure::InvalidTransition)
    );
    // Negative control: no mutation at all.
    let lease = streaming.regions[&RegionId(1)];
    assert_eq!(lease.status, RegionResidency::Evicting);
    assert_eq!(lease.lease_count, 2);
    assert_eq!(lease.last_interest_tick, 7);
}

#[test]
fn cancel_load_and_cancel_eviction_are_deterministic() {
    let layout = layout_with_regions(&[1]);
    let mut streaming = streaming_with(1, &[(1, RegionResidency::Loading, 0, 1)]);

    // Loading -> Requested -> Loading -> Loaded is a defined round trip.
    streaming.cancel_load(RegionId(1), 2).unwrap();
    assert_eq!(
        streaming.regions[&RegionId(1)].status,
        RegionResidency::Requested
    );
    assert_eq!(
        streaming.cancel_load(RegionId(1), 3),
        Err(StreamFailure::InvalidTransition)
    );
    streaming.begin_load(RegionId(1)).unwrap();
    streaming.complete_load(&layout, RegionId(1), 4).unwrap();

    // Loaded -> Evicting -> Loaded aborted eviction retains the region.
    streaming.begin_eviction(RegionId(1)).unwrap();
    streaming.cancel_eviction(RegionId(1), 5).unwrap();
    assert_eq!(
        streaming.regions[&RegionId(1)].status,
        RegionResidency::Loaded
    );
    assert_eq!(
        streaming.cancel_eviction(RegionId(1), 6),
        Err(StreamFailure::InvalidTransition)
    );
    assert_eq!(
        streaming.cancel_load(RegionId(9), 6),
        Err(StreamFailure::UnknownRegion)
    );
}

#[test]
fn normalize_after_restore_resolves_every_transient_status() {
    let layout = layout_with_regions(&[1, 2, 3, 4, 5, 6]);
    let mut streaming = streaming_with(
        4,
        &[
            (1, RegionResidency::Loading, 0, 1),
            (2, RegionResidency::Evicting, 0, 1),
            (3, RegionResidency::Evicting, 2, 1),
            (4, RegionResidency::Unloaded, 0, 1),
            (5, RegionResidency::Loaded, 0, 1),
            (6, RegionResidency::Requested, 0, 1),
        ],
    );

    streaming.normalize_after_restore();

    assert_eq!(
        streaming.regions[&RegionId(1)].status,
        RegionResidency::Requested,
        "Loading rolls back to a retryable Requested"
    );
    assert!(
        !streaming.regions.contains_key(&RegionId(2)),
        "zero-lease Evicting completes and drops the entry"
    );
    assert_eq!(
        streaming.regions[&RegionId(3)].status,
        RegionResidency::Loaded,
        "leased Evicting aborts to Loaded"
    );
    assert_eq!(streaming.regions[&RegionId(3)].lease_count, 2);
    assert!(
        !streaming.regions.contains_key(&RegionId(4)),
        "zero-lease Unloaded entries are dropped"
    );
    assert_eq!(
        streaming.regions[&RegionId(5)].status,
        RegionResidency::Loaded
    );
    assert_eq!(
        streaming.regions[&RegionId(6)].status,
        RegionResidency::Requested
    );

    // Idempotent, and acquire works for every normalized region.
    let snapshot = streaming.clone();
    streaming.normalize_after_restore();
    assert_eq!(streaming, snapshot);
    streaming.acquire_interest(&layout, RegionId(1), 9).unwrap();
    streaming.acquire_interest(&layout, RegionId(6), 9).unwrap();
}

#[test]
fn every_restored_status_has_a_path_to_loaded_or_unloaded() {
    let layout = layout_with_regions(&[1, 2, 3, 4, 5]);
    for (id, status) in [
        (1, RegionResidency::Unloaded),
        (2, RegionResidency::Requested),
        (3, RegionResidency::Loading),
        (4, RegionResidency::Loaded),
        (5, RegionResidency::Evicting),
    ] {
        let mut streaming = streaming_with(1, &[(id, status, 0, 1)]);
        streaming
            .acquire_interest(&layout, RegionId(id), 2)
            .unwrap_or_else(|_| panic!("restored {status:?} must be acquirable"));
        assert!(
            streaming.is_loaded(RegionId(id)),
            "restored {status:?} reached Loaded"
        );
        streaming.release_interest(RegionId(id), 3).unwrap();
        streaming.begin_eviction(RegionId(id)).unwrap();
        streaming.complete_eviction(RegionId(id), 3).unwrap();
        assert!(
            !streaming.regions.contains_key(&RegionId(id)),
            "restored {status:?} reached Unloaded-clean"
        );
    }
}

// ---------------------------------------------------------------- M-W-02

#[test]
fn double_release_is_typed_error_and_steals_nothing() {
    let layout = layout_with_regions(&[1, 2]);
    let mut streaming = StreamingState {
        budget: 2,
        ..StreamingState::default()
    };
    streaming.acquire_interest(&layout, RegionId(1), 1).unwrap();
    streaming.acquire_interest(&layout, RegionId(2), 1).unwrap();

    streaming.release_interest(RegionId(1), 2).unwrap();
    assert_eq!(streaming.regions[&RegionId(1)].lease_count, 0);

    // Second release of the same interest: typed error, no mutation, and the
    // other owner's lease on region 2 is untouched.
    assert_eq!(
        streaming.release_interest(RegionId(1), 99),
        Err(StreamFailure::LeaseUnderflow)
    );
    let region1 = streaming.regions[&RegionId(1)];
    assert_eq!(region1.lease_count, 0);
    assert_eq!(
        region1.last_interest_tick, 2,
        "failed release must not touch the tick"
    );
    assert_eq!(streaming.regions[&RegionId(2)].lease_count, 1);
}

#[test]
fn foreign_release_without_interest_errors_without_touching_owner() {
    let layout = layout_with_regions(&[1, 2]);
    let mut streaming = StreamingState {
        budget: 2,
        ..StreamingState::default()
    };
    streaming.acquire_interest(&layout, RegionId(1), 1).unwrap();
    // Region 2 is known/requested but nobody holds an interest in it.
    streaming.request_region(&layout, RegionId(2), 1).unwrap();

    assert_eq!(
        streaming.release_interest(RegionId(2), 5),
        Err(StreamFailure::LeaseUnderflow)
    );
    assert_eq!(
        streaming.release_interest(RegionId(9), 5),
        Err(StreamFailure::UnknownRegion)
    );
    assert_eq!(
        streaming.regions[&RegionId(1)].lease_count,
        1,
        "owner lease untouched"
    );
    assert_eq!(streaming.regions[&RegionId(2)].lease_count, 0);
}

#[test]
fn token_release_is_owner_bound_to_its_region() {
    let layout = layout_with_regions(&[1, 2]);
    let mut streaming = StreamingState {
        budget: 2,
        ..StreamingState::default()
    };
    let token = streaming
        .acquire_interest_token(&layout, RegionId(1), 1)
        .unwrap();
    assert_eq!(token.region_id(), RegionId(1));
    assert_eq!(token.acquired_tick(), 1);
    assert_eq!(token.lease_count_at_acquire(), 1);
    streaming.acquire_interest(&layout, RegionId(2), 1).unwrap();

    // The token can only release region 1; region 2's lease survives.
    streaming.release_interest_token(token, 2).unwrap();
    assert_eq!(streaming.regions[&RegionId(1)].lease_count, 0);
    assert_eq!(streaming.regions[&RegionId(2)].lease_count, 1);

    // Releasing the drained interest again (e.g. through the anonymous path
    // with a stale handle) underflows instead of stealing region 2's lease.
    assert_eq!(
        streaming.release_interest(RegionId(1), 3),
        Err(StreamFailure::LeaseUnderflow)
    );
    assert_eq!(streaming.regions[&RegionId(2)].lease_count, 1);
}

#[test]
fn token_release_after_count_drained_underflows_without_stealing() {
    let layout = layout_with_regions(&[1]);
    let mut streaming = StreamingState {
        budget: 1,
        ..StreamingState::default()
    };
    let token = streaming
        .acquire_interest_token(&layout, RegionId(1), 1)
        .unwrap();
    // Mixing paths drains the count underneath the token (documented
    // remaining surface); the token release must then fail cleanly.
    streaming.release_interest(RegionId(1), 2).unwrap();
    assert_eq!(
        streaming.release_interest_token(token, 3),
        Err(StreamFailure::LeaseUnderflow)
    );
    assert_eq!(streaming.regions[&RegionId(1)].lease_count, 0);
}

// ---------------------------------------------------------------- M-W-03

#[test]
fn budget_full_acquire_evicts_oldest_unleased_region() {
    let layout = layout_with_regions(&[1, 2]);
    let mut streaming = StreamingState {
        budget: 1,
        ..StreamingState::default()
    };
    streaming.acquire_interest(&layout, RegionId(1), 1).unwrap();
    streaming.release_interest(RegionId(1), 2).unwrap();
    assert_eq!(streaming.loaded_count(), 1, "budget is exactly full");

    streaming.acquire_interest(&layout, RegionId(2), 3).unwrap();

    assert!(
        !streaming.regions.contains_key(&RegionId(1)),
        "evicted entry removed"
    );
    assert!(streaming.is_loaded(RegionId(2)));
    assert_eq!(streaming.regions[&RegionId(2)].lease_count, 1);
    assert_eq!(streaming.loaded_count(), 1);
}

#[test]
fn budget_full_acquire_fails_when_every_loaded_region_is_leased() {
    let layout = layout_with_regions(&[1, 2]);
    let mut streaming = StreamingState {
        budget: 1,
        ..StreamingState::default()
    };
    streaming.acquire_interest(&layout, RegionId(1), 1).unwrap();

    assert_eq!(
        streaming.acquire_interest(&layout, RegionId(2), 2),
        Err(StreamFailure::BudgetExceeded)
    );
    // Negative control: leased region untouched, target retryable.
    assert_eq!(streaming.regions[&RegionId(1)].lease_count, 1);
    assert_eq!(
        streaming.regions[&RegionId(2)].status,
        RegionResidency::Requested
    );
    assert_eq!(streaming.regions[&RegionId(2)].lease_count, 0);
}

#[test]
fn evict_unused_frees_a_slot_at_exactly_budget() {
    let mut streaming = streaming_with(
        2,
        &[
            (1, RegionResidency::Loaded, 0, 10),
            (2, RegionResidency::Loaded, 0, 20),
        ],
    );
    assert_eq!(streaming.loaded_count(), 2);

    assert_eq!(streaming.evict_unused(30), vec![RegionId(1)]);
    assert_eq!(streaming.loaded_count(), 1, "one free slot remains");
    assert!(!streaming.regions.contains_key(&RegionId(1)));
    assert!(streaming.is_loaded(RegionId(2)));

    // Below budget there is nothing to free.
    assert!(streaming.evict_unused(31).is_empty());
    assert!(streaming.is_loaded(RegionId(2)));
}

#[test]
fn make_room_evicts_one_slot_at_budget_and_refuses_when_all_leased() {
    let layout = layout_with_regions(&[1, 2]);
    let mut streaming = StreamingState {
        budget: 1,
        ..StreamingState::default()
    };
    streaming.acquire_interest(&layout, RegionId(1), 1).unwrap();
    assert_eq!(
        streaming.make_room(2),
        None,
        "leased region cannot be evicted"
    );

    streaming.release_interest(RegionId(1), 3).unwrap();
    assert_eq!(streaming.make_room(4), Some(RegionId(1)));
    assert_eq!(streaming.loaded_count(), 0);

    streaming.acquire_interest(&layout, RegionId(2), 5).unwrap();
    assert!(streaming.is_loaded(RegionId(2)));
}

#[test]
fn evict_unused_handles_many_candidates_in_tick_order() {
    let entries: Vec<(u32, RegionResidency, u32, u64)> = (1..=50)
        .map(|id| (id, RegionResidency::Loaded, 0, u64::from(id)))
        .collect();
    let mut streaming = streaming_with(2, &entries);

    let evicted = streaming.evict_unused(100);

    let expected: Vec<RegionId> = (1..=49).map(RegionId).collect();
    assert_eq!(evicted, expected, "oldest-first, down to one free slot");
    assert_eq!(streaming.regions.len(), 1, "evicted entries are removed");
    assert!(streaming.is_loaded(RegionId(50)));
}

#[test]
fn evict_unused_never_evicts_leased_regions() {
    let mut streaming = streaming_with(
        1,
        &[
            (1, RegionResidency::Loaded, 1, 10),
            (2, RegionResidency::Loaded, 3, 20),
        ],
    );

    assert!(streaming.evict_unused(30).is_empty());
    assert_eq!(streaming.loaded_count(), 2);
    assert_eq!(streaming.regions[&RegionId(1)].lease_count, 1);
    assert_eq!(streaming.regions[&RegionId(2)].lease_count, 3);
}

// ---------------------------------------------------------------- M-W-04

#[test]
fn completed_eviction_removes_entry_and_reload_recreates_it() {
    let layout = layout_with_regions(&[1, 2, 3]);
    let mut streaming = StreamingState {
        budget: 3,
        ..StreamingState::default()
    };

    for round in 0_u32..3 {
        let tick = u64::from(round) + 1;
        for id in [1, 2, 3] {
            streaming
                .acquire_interest(&layout, RegionId(id), tick)
                .unwrap();
        }
        assert_eq!(streaming.regions.len(), 3);
        for id in [1, 2, 3] {
            streaming.release_interest(RegionId(id), tick).unwrap();
            streaming.begin_eviction(RegionId(id)).unwrap();
            streaming.complete_eviction(RegionId(id), tick).unwrap();
            assert!(
                !streaming.regions.contains_key(&RegionId(id)),
                "round {round}: evicted region {id} entry removed"
            );
        }
        assert!(
            streaming.regions.is_empty(),
            "round {round}: map returns to empty"
        );
        assert!(
            streaming.regions.len() <= layout.regions.len(),
            "map stays bounded by the layout"
        );
    }
}

#[test]
fn failed_complete_load_leaves_no_stray_entry() {
    let layout = layout_with_regions(&[1]);
    let mut streaming = StreamingState::default();

    // Never requested/began: InvalidTransition, and importantly no entry.
    assert_eq!(
        streaming.complete_load(&layout, RegionId(1), 1),
        Err(StreamFailure::InvalidTransition)
    );
    assert!(!streaming.regions.contains_key(&RegionId(1)));
    assert_eq!(
        streaming.complete_load(&layout, RegionId(9), 1),
        Err(StreamFailure::UnknownRegion)
    );
}

// ---------------------------------------------------------------- M-W-05

#[test]
fn validate_district_layout_is_the_public_world_entry_point() {
    // Positive control through the crate-root re-export persistence calls.
    let mut layout = layout_with_regions(&[1]);
    layout.zones.insert(
        ZoneId(1),
        Zone {
            id: ZoneId(1),
            kind: ZoneKind::Residential,
        },
    );
    layout.lots.insert(
        LotId(1),
        Lot {
            id: LotId(1),
            region_id: RegionId(1),
            building_id: None,
            public_place_id: None,
            zone_id: ZoneId(1),
        },
    );
    assert_eq!(validate_district_layout(&layout), Ok(()));

    // Empty region: cannot own anything.
    let mut empty = layout_with_regions(&[1]);
    empty.regions.get_mut(&RegionId(1)).unwrap().lot_ids.clear();
    assert_eq!(
        validate_district_layout(&empty),
        Err(TopologyError::EmptyRegion {
            region: RegionId(1)
        })
    );

    // Duplicated lot inside a region is not canonical.
    let mut duplicated = layout.clone();
    duplicated
        .regions
        .get_mut(&RegionId(1))
        .unwrap()
        .lot_ids
        .push(LotId(1));
    assert_eq!(
        validate_district_layout(&duplicated),
        Err(TopologyError::RegionLotsNotCanonical {
            region: RegionId(1)
        })
    );
}
