# ADR-001: Long-term state and archival separation

- Status: proposed
- Date: 2026-12-16
- Task: TASK-107 (parent TASK-106)
- Decision owners: product owner + repository maintainers

## Context

### Verified current state

- `SavePayload` is one JSON envelope containing `WorldState`, `SimulationContextSnapshot`, an optional `DistrictLayout` and an optional `StreamingState` (`crates/persistence/src/lib.rs`, `crates/persistence/src/save.rs`).
- Historical and idempotency ledgers live inline in `SimulationContextSnapshot` (`crates/simulation/src/types.rs:563`): population applied/failed/cancelled, lifecycle records/events, work schedules/transitions/effects, economy transactions/applied events/ownership/wage revisions, genealogy edges, estate decisions, household transitions, applied interactions, autonomous birth cooldowns.
- The production caps are hard lifetime limits for the whole save: population applied 16 384 / failed 4 096, lifecycle records 8 192 / events 16 384, work schedules 4 096 / transitions and effects 20 480, estate decisions 4 096, economy transactions 16 384 / ownership 8 192 / wage revisions 4 096, genealogy 16 384, household transitions 4 096 (`crates/simulation/src/{population,lifecycle,work,estate,economy,genealogy,household}.rs`).
- At a cap the owning subsystem returns a typed capacity error. TASK-100 kept these as documented hard lifetime limits; TASK-104 measured that none was crossed (century fixture: applied 1, failed 99, births 1, deaths 0, save 235 366 B); TASK-105 left I-8 PARTIAL.
- `CompactedSnapshot` retains every ledger in full (`crates/persistence/src/compacted.rs`), so compaction does not bound history.
- `MAX_SAVE_FILE_BYTES = 64 MiB` bounds a single save read (`crates/persistence/src/storage.rs`).
- Durable storage already provides current/previous generations, atomic publication points, typed failures and crash injection (`crates/persistence/src/storage.rs`, TASK-014/026/028/029).

### Problem

History grows for the lifetime of a save. Because caps are lifetime limits and nothing is ever removed, a long-lived save eventually stops a mandatory subsystem even though the runtime still works. Compaction keeps everything, so it cannot relieve the pressure. Nothing is lost today, but progress is not bounded by design.

### Constraints

- Genealogy, gameplay, replay and idempotency require their history; deletion is not an acceptable default.
- Increasing caps is explicitly not a fix.
- Determinism, stable IDs, referential integrity and equal replay are mandatory.
- Public/serialized contracts may change only with this ADR and a migration strategy.
- Single-process writers, macOS arm64 first target; no `unsafe`.
- Active memory and save size must stay bounded and measured.

## Decision drivers

- Correctness and no silent data loss.
- Save must never become permanently unwritable because of history.
- Compatibility: old binaries must fail with a typed error, not destroy or misread newer saves.
- Ownership: persistence owns envelope/archive format and publication; simulation owns record semantics; app owns orchestration.
- Deterministic, reproducible archive contents and ordering.
- Bounded resources: active save, archive on disk, peak RSS.
- Reversibility: immutable segments, manifest as the single commit point.
- Maintainability: incremental delivery, no big-bang schema change.

## Considered options

### Option A — Keep hard lifetime limits as a documented product limit

- Mechanism: no code change; caps remain and a hit is a typed error.
- Ownership and boundaries: unchanged.
- Benefits: zero risk, no schema change.
- Costs and risks: a long-lived save irreversibly stops population/economy/lifecycle; TASK-104's cap-crossing criterion remains FAIL.
- Compatibility impact: none.
- Operational impact: users must start a new save at some point.
- Migration and rollback: none.

### Option B — Prune or delete old history

- Mechanism: remove oldest records when approaching a cap.
- Ownership and boundaries: simulation owns deletion policy.
- Benefits: bounded storage with small code.
- Costs and risks: genealogy, replay and idempotency semantics are lost; a replayed event may be applied twice or a family tree may break. This contradicts the repository invariant "не удалять историю, необходимую для семантики".
- Compatibility impact: silent semantic change.
- Operational impact: irreversible data loss.
- Migration and rollback: not recoverable.

### Option C — Archive sidecar with manifest and bounded active window (recommended)

- Mechanism: immutable, content-addressed archive segments plus a manifest; the active save references a manifest generation and keeps only the canonical active state plus bounded windows and terminal disposition indexes. Historical detail is read on demand.
- Ownership and boundaries: `replatform-persistence` owns segments, manifest, publication and GC; `replatform-simulation` owns per-ledger split/read semantics and validators; `replatform-app` orchestrates and decides which read paths need history.
- Benefits: no history deletion; active save stays below 64 MiB; caps become non-blocking because the ledger can spill; history remains inspectable.
- Costs and risks: schema change and migration; more code paths; a missing segment must be a typed error; validators must be split into active and archived checks; runtime lookups must be deterministic.
- Compatibility impact: new archive fields on the save envelope; old binaries reject a newer schema with `UnsupportedVersion` (they already refuse to overwrite an unreadable current generation, I-1).
- Operational impact: save is a directory (generations + archive), not a single file; export must include referenced segments.
- Migration and rollback: legacy inline save migrates on next save; previous generation plus its manifest remain until rotation depth advances.

### Option D — Archive sections inside the same save file

- Mechanism: keep one file but split active and archived sections.
- Benefits: one-file portability preserved.
- Costs and risks: the file still grows unboundedly, so the 64 MiB read bound and memory pressure remain; rewrites everything on each save.
- Compatibility impact: same as C.
- Operational impact: no incremental append/GC.
- Migration and rollback: same as C.

## Decision

Adopt **Option C**, delivered in phases. Reject A because it leaves a demonstrated release blocker, B because it destroys required semantic history, and D because it does not solve growth or memory.

Recommended defaults (safe, non-destructive):

1. **Retention:** keep all history. Segments are never deleted while referenced by the current or previous manifest. Compaction merges small segments and re-indexes; it does not drop records.
2. **Save unit:** the save directory (generations + referenced archive segments) is the unit of save/restore/export. Copying only `current.save` is not a complete save and must be rejected by the loader when the manifest reference is missing (typed `MissingArchiveSegment`).
3. **Disk budget:** default archive budget 1 GiB with typed `ArchiveBudgetExceeded`; the active save keeps the existing 64 MiB read bound. Budget is configuration, not a silent drop.
4. **Issue report:** archive segments are excluded by default (user history), like save data requires explicit opt-in.
5. **Compatibility:** schema bump; current v1 saves migrate on load/save; older binaries get `UnsupportedVersion`. Previous generation remains rollback-capable within the declared policy.

## Boundaries and invariants

- Data owner and source of truth: `WorldState` + active `SimulationContext` remain canonical for the living world; the archive is historical evidence owned by persistence.
- Contract owner and consumers: persistence owns `ArchiveManifest`/segments; simulation consumes an `ArchiveReader` view for read-only historical queries.
- Module/crate dependency direction: `world → serde`, `simulation → world`, `navigation → simulation + world`, `autonomy → simulation`, `presentation → bevy + simulation + world`, `app → all`; no simulation dependency on persistence.
- Ownership and lifecycle boundary: segments are immutable; manifest generations are replaceable; GC only removes segments unreferenced by current and previous manifests.
- Transaction and concurrency boundary: single-process caller-serialized writes; publication is manifest rename + save rotation under the existing storage contract.
- Retry, replay, and idempotency: a terminal disposition index (applied/failed/cancelled + code) remains queryable by event id; absence of an archived record is never interpreted as "not applied".
- Serialization and compatibility invariants: archive schema versioned; unknown future fields rejected at the versioned envelope; duplicate keys rejected; deterministic ordering by `(kind, stable id)`.
- Persistence invariants: the last restorable generation is never destroyed; a crash leaves either the old or the new manifest valid; orphan segments are ignored, not deleted during recovery.
- Error boundary and public error semantics: typed `ArchiveError` variants (`MissingSegment`, `CorruptSegment`, `DigestMismatch`, `BudgetExceeded`, `UnsupportedVersion`, `IncompleteSaveSet`).

## Archive format (recommended)

```text
<slot>/
  current.save              # active SaveEnvelope (v2) + archive manifest reference
  previous.save
  archive/
    manifest-<generation>.json
    segments/<kind>/<first-id>-<last-id>.json
```

- Segment: a versioned JSON document with `schema_version`, `kind`, `records` sorted by stable ID, `record_count`, `first_id`, `last_id`, `sha256`. Segments are immutable and bounded (target 8–16 MiB).
- Manifest: `schema_version`, `generation`, `created_tick`, ordered segment entries with path/count/range/digest, totals per kind, and a digest of the canonical manifest body.
- Active save envelope stores `archive_manifest: Option<ArchiveReference>` (`generation`, `digest`) with serde default for v1 compatibility.
- Index: in-memory `BTreeMap<(kind, stable id range), segment>` reconstructed from the manifest at restore; bounded by segment count, not record count.

## Per-ledger classification (initial)

| Ledger | Active window | Archive | Never archive | Replay/idempotency requirement |
| --- | --- | --- | --- | --- |
| population applied | terminal disposition index for all IDs + recent window | payloads beyond window | disposition index (id → outcome) | dedupe by event id must answer `AlreadyApplied` for archived IDs |
| population failed/cancelled | same | payloads beyond window | disposition index | `AlreadyFailed` / cancelled answer preserved |
| lifecycle records | living Sims + records referenced by active estate/pending events | deceased records beyond references | birth/death identity stubs used by genealogy queries | `register_birth` conflict detection by event key |
| lifecycle events | recent window + referenced keys | older event keys | key → tick index for duplicate detection | `ConflictingEvent` must still detect archived keys |
| genealogy edges | edges incident to living Sims | older edges | edges needed by active query | ancestry queries load segments on demand |
| work schedules | non-terminal + referenced by pending income | terminal beyond window | none for active Sims | transition keys must stay unique |
| economy transactions | recent window + referenced by applied events | older transactions | balances/accounts/ownership | applied event index preserved |
| estate decisions | referenced by pending events + recent | older decisions | none | Death idempotency by deceased SimId |
| household transitions | recent window | older | none | operation idempotency |
| applied interactions | ring (existing) | not applicable | none | bounded ring is already the policy |

The classification is the contract for TASK-108; each row needs a regression proving the archived lookup still yields the same answer as the inline record.

## Migration and rollout

1. **Phase A (container):** add archive format, manifest, durable publication and reader in persistence with no semantic split; legacy saves keep working. Tests: atomic publication, crash injection, missing/corrupt segment, budget.
2. **Phase B (disposition index):** archive population payloads beyond a window while keeping a terminal disposition index; prove `AlreadyApplied`/`AlreadyFailed` for archived IDs and save/restore/replay equality.
3. **Phase C (lifecycle/genealogy):** archive deceased records and old edges with an on-demand reader; split validators into active and segment checks.
4. **Phase D (work/economy/estate/household):** same pattern; the order is by risk (estate and economy last).
5. **Phase E (cap-crossing):** a multi-generation harness crosses each pre-archival production cap with real births, deaths, household changes, economic operations and genealogy links; save/load at archive boundaries, checkpoint-only continuation, replay and equal-seed comparison; negative controls.
6. Old path removal only after the new path has equivalent evidence and no consumer remains.

Rollback / forward repair:

- Keep current and previous generations with their manifests; a failed new generation leaves the previous one loadable.
- Orphan segments are ignored on recovery and only collected after two successful generations.

Irreversible points:

- Deleting archive segments. Policy: never in Phase A–E; GC only unreferenced segments.

Schema/data compatibility:

- v1 inline save → v2 with archive reference on load/save.
- v2 → v1 binary: typed `UnsupportedVersion`, current generation preserved (I-1).

## Validation

### Automated

- Unit: manifest ordering/digest, segment split/rejoin, disposition index lookups, validator split, budget errors.
- Integration: save → restore → lookups equal inline behavior; crash injection at segment write / manifest rename / save rotation / GC.
- Contract: v1→v2 migration, v2→v1 rejection without data destruction, duplicate keys, unknown fields version-scoped.
- Serialization compatibility: archived records encode/decode identically to inline records.
- Concurrency: existing caller-serialized contract; no new shared state.
- Migration/persistence tests: full save set copy, missing segment typed error.

### Static and build-time

- `cargo fmt --check`, `cargo check --workspace --all-targets`, `cargo clippy -- -D warnings`.
- `#![forbid(unsafe_code)]` preserved.

### Runtime

- Cap-crossing e2e (Phase E) with measured counters, peak RSS, save/archive sizes, throughput and growth per checkpoint.
- Repeated and checkpoint-only continuation equality; negative controls.

## Consequences

### Positive

- History is preserved while active state stays bounded.
- Mandatory subsystems no longer stop at lifetime caps.
- Old saves keep loading; newer saves fail typed on old binaries.

### Negative

- Save is a directory; export/copy is more error-prone and needs an explicit API.
- More code and more failure modes (missing/corrupt segment, manifest mismatch).
- Validators split in two, so coverage must be maintained in both places.
- Archive reads may be I/O-bound in rare historical queries.

### Neutral

- Existing caps remain as segment-local bounds.
- Workload and performance evidence must be extended to the archive path.
- Issue-report privacy policy must exclude archive by default.

## Residual risks and open questions

- Can every ledger be split without changing canonical semantics? The disposition index is assumed sufficient for population; lifecycle/genealogy need an on-demand reader and may need an identity stub.
- Impact: if a ledger cannot be split safely, it stays a documented hard limit.
- Owner/follow-up: TASK-108 per-ledger specs.
- Revisit condition: any cap crossed by the e2e harness.

- Archive disk budget and whether users may ever prune history.
  - Impact: operational.
  - Owner/follow-up: product owner (defaults above).
  - Revisit condition: real save sizes from Phase E.

- Whether historical queries belong to runtime or only to tools/UI.
  - Impact: API surface.
  - Owner/follow-up: TASK-108.

## References

- TASK-100, TASK-104, TASK-105
- `docs/dev/tasks/TASK-095-remediation-register.md` (I-8)
- `crates/simulation/src/types.rs`, `crates/persistence/src/{save,storage,compacted}.rs`
- `docs/PROJECT_MAP.md`
