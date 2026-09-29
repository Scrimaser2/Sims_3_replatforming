---
id: TASK-050
title: "Generational Concurrency Writer Evidence"
status: done
current_step: done
step_status: completed
updated: 2026-08-26
---

# Цель

Зафиксировать writer model, duplicate/conflict/recovery evidence и unsupported concurrent-writer behavior для generational save/restore paths.

Dependencies: TASK-043, TASK-046, TASK-047, TASK-028, TASK-029.

# Verified current behavior

- `crates/persistence/src/storage.rs` owns synchronous filesystem saves with bounded `current.save`/`previous.save` generations and a temporary `.save.tmp` commit path.
- `DurableSaveStore::support_profile()` reports `WriterCoordinationPolicy::SerializedCallerOnly`; the store has no internal thread/process lock or lease. `Clone` copies the root path and does not provide shared coordination.
- `save` rejects a visible temporary generation with typed `StorageError::ConcurrentWriterUnsupported`; `OpenOptions::create_new` maps an in-flight creation race to the same typed error. Cleanup is explicit through `repair`.
- Sequential current/previous rotation, corrupt-generation fallback, stale-temp repair and subprocess crash/recovery are covered by TASK-026/028/029 evidence. That evidence does not prove overlapping in-process or multi-process correctness, real power-loss behavior or lock safety.
- `SavePayload` is a versioned serializable snapshot of world/context/district/streaming. TASK-043 generational continuation uses persistence encode/decode and compact/materialize checkpoints, but no bounded generational scenario currently drives two overlapping durable writers.
- `InteractionCoordinator` and simulation/autonomy state are ordinary mutable single-owner values. No `Send`/`Sync`, lock, or concurrent runtime contract is established for them.

# Target contract

TASK-050 will produce versioned evidence for the generational save/restore writer boundary while preserving the supported policy:

- sequential caller ownership remains the only supported writer model;
- overlapping same-slot in-process and multi-process writers remain explicitly unsupported unless a separately accepted lock/lease decision changes the contract;
- duplicate and conflicting payload attempts must have observable, typed outcomes and must not be reported as idempotent success or thread/process safety;
- a rejected/racing writer must not corrupt the committed current/previous generations; stale temporary state requires explicit repair before retry;
- a bounded generational checkpoint must restore and continue deterministically through the existing save/restore boundary, separately from the concurrency outcome;
- process-abort evidence, physical power-loss evidence and platform portability remain separate evidence classes.

The task may implement a bounded opt-in evidence harness/report, but must not add implicit locking, change save schema, or broaden writer guarantees without a new architecture decision.

# Scope / out of scope

In scope:

- versioned/provenance-bearing concurrency evidence for a TASK-043-shaped generational `SavePayload`;
- same-slot duplicate and conflicting payload attempts under serialized and overlapping caller scenarios;
- bounded in-process and multi-process harness behavior using disposable temporary roots;
- typed rejection, inspection, repair-before-retry, current/previous validity and deterministic generational continuation;
- explicit platform/evidence labels for Unix local filesystem, unsupported/unverified environments and subprocess crash versus power loss.

Out of scope:

- introducing an internal mutex, OS lock, lease service or distributed coordination protocol;
- claiming `Send`/`Sync`, thread safety, multi-process safety, exactly-once save semantics or idempotent duplicate saves;
- database/cloud/distributed storage, real power-cut experiments or destructive filesystem operations;
- changing save/replay schemas, generation naming, recovery order or TASK-043 domain ownership;
- concurrent mutation of simulation, autonomy or interaction coordinator state outside the durable save boundary.

# Ownership and decisions

- `crates/persistence` owns writer policy, storage errors, generation inspection and repair semantics.
- `crates/app` owns the bounded generational fixture and evidence reporting; `simulation` remains canonical for world/context state.
- `SerializedCallerOnly` is the baseline. The harness must identify which caller won/failed and inspect durable generations, but may not reinterpret one successful writer plus one rejected writer as safe concurrent coordination.
- Duplicate payloads and conflicting payloads are separate cases. Sequential duplicates preserve existing rotation semantics; overlapping attempts are unsupported and require deterministic safety/diagnostic evidence, not a success guarantee.
- A temporary file is evidence of an incomplete/competing commit, not proof of ownership. Only explicit `repair` may remove it.
- All stress inputs use bounded payloads, bounded attempts, deterministic seeds and disposable roots. No production data or broad workspace deletion is allowed.

# Scope Ledger

| Surface | Canonical owner | Required evidence | Explicit non-claim |
| --- | --- | --- | --- |
| Writer policy | persistence/storage | `SerializedCallerOnly` support profile and typed unsupported overlap result | no internal lock or thread/process safety |
| Duplicate payload | persistence + app fixture | sequential rotation plus overlapping bounded outcome/inspection | no idempotent exactly-once semantics |
| Conflicting payload | persistence + app fixture | typed rejection/loser result and valid current/previous generations | no conflict resolution or last-writer guarantee |
| Recovery/repair | persistence | stale temp, current/previous validity, repair-before-retry and continuation | no physical power-loss guarantee |
| Generational continuation | app fixture + persistence | save/restore continuation and equal semantic result for a bounded TASK-043 checkpoint | no concurrent simulation mutation contract |
| Process/platform matrix | harness/environment | Unix local, subprocess crash, unavailable Windows/network/power-loss labels | no portability inferred from Unix evidence |

# Acceptance and verification plan

- Define schema/source/fixture metadata for the concurrency evidence and record writer policy, payload identity, attempt count and environment class.
- Add focused sequential duplicate, conflicting payload, stale-temp and repair regressions, plus a bounded actual in-process overlap test that uses synchronization rather than timing luck.
- Add a bounded multi-process case only through a disposable subprocess harness; assert typed unsupported/rejection or safe generation inspection, not arbitrary winner ordering.
- Verify that valid current/previous generations remain loadable after the overlap outcome and that explicit repair enables a later sequential retry.
- Verify TASK-043-shaped generational save/restore continuation separately with equal-seed semantic comparison; do not mix it with unsupported overlap claims.
- Run persistence/app focused tests, the bounded harness and repository quality workflow; record unavailable platform/power-loss surfaces explicitly.

## Review findings — 2026-08-26

1. **P1 — generation inspection is for the wrong slot.** `crates/app/src/generational_concurrency.rs:89-111` runs the two-thread attempt against slot `"overlap"`, but then calls `store.inspect(slot)` where `slot` is the earlier sequential `"generational"` slot. The report's generation fields therefore do not evidence the concurrent outcome; a bad `overlap` result could be hidden by valid sequential generations. Required: inspect/load the `overlap` slot separately and report its state independently.
2. **P2 — the opt-in CLI can report an unexpected overlap failure as success.** `crates/app/src/bin/headless.rs:738-760` prints `overlap_outcome`, but asserts only stale-temp repair and the sequential slot's generation validity. `OverlapOutcome::UnexpectedFailure` can therefore exit `0` without being treated as a failed evidence run. Required: reject unexpected worker/storage failures with a non-zero typed result.
3. **P2 — multi-process evidence is missing.** The harness only spawns two threads (`generational_concurrency.rs:92-109`); TASK-050 acceptance requires a bounded disposable subprocess case or an explicit deferred/unverified process disposition. Required: add the subprocess boundary, or narrow the report/acceptance so missing process evidence cannot be mistaken for completed coverage.

Review disposition: **CHANGES REQUESTED**. Return to corrective impl, then repeat test and review. No code changes were made during review.

## Corrective implementation — 2026-08-26

- The report now inspects the actual two-thread `overlap` slot independently from the sequential `generational` slot.
- The opt-in headless command now rejects `UnexpectedFailure` for either in-process or multi-process evidence and exits non-zero.
- Added a bounded disposable subprocess worker path. The headless executable launches two workers against one slot and classifies typed writer rejection, both commits, or unexpected failure; non-headless callers report `Unavailable` rather than implying process coverage.
- Added separate overlap/process generation validity and temporary-file fields. No storage lock, schema, or writer guarantee was changed.
- `cargo fmt --all` and `cargo check -p replatform-app --all-targets` pass. Tests remain deferred to the explicit repeat-test stage.

## Repeat test finding — 2026-08-26

- Focused app concurrency tests pass 3/3; persistence storage tests pass 8/8; app library tests pass 41/41.
- The opt-in command reaches the new report, but `cargo run -p replatform-app --bin replatform-headless -- --generational-concurrency` exits non-zero: the subprocess probe returns `process=Unavailable` because the executable identity check accepts `headless` but Cargo's actual binary is `replatform-headless`.
- The printed in-process evidence is valid (`overlap=TypedUnsupported`, `overlap_current_valid=true`, `overlap_temp_present=false`), while process evidence is not yet verified. Corrective impl must align executable identity handling, then repeat test and review.

## Repeat test evidence — 2026-08-26

- Generational concurrency focused tests pass 3/3.
- Persistence storage focused tests pass 8/8.
- App library tests pass 41/41.
- `cargo run -p replatform-app --bin replatform-headless -- --generational-concurrency` exits 0 and reports `overlap=TypedUnsupported`, `overlap_current_valid=true`, `overlap_temp_present=false`, `process=TypedUnsupported`, `process_current_valid=true`, `process_previous_valid=false`, `process_temp_present=false`, plus sequential duplicate/conflict and stale-temp repair evidence as true.
- `cargo fmt --all -- --check` passes. This verifies the bounded Unix-local subprocess path; winner ordering remains scheduling-dependent, and no general concurrent-writer safety guarantee is claimed.

## Corrective implementation 2 — 2026-08-26

- Relaxed the subprocess executable identity check to accept both Cargo's `replatform-headless` name and a plain `headless` name, while keeping test-harness binaries excluded from process probing.
- No storage behavior, subprocess protocol, report schema or test code was changed.
- `cargo fmt --all` and `cargo check -p replatform-app --all-targets` are the only verification commands for this impl stage; repeat test remains pending.

## Repeat review — 2026-08-26

Review result: **APPROVED**.

- P1 is closed: sequential, two-thread overlap and subprocess inspections are separate report fields, and the overlap fields are sourced from slot `overlap`.
- P2 is closed: headless assertions reject unexpected in-process and process outcomes; the executable identity gate supports the actual Cargo binary.
- P2 is closed: the bounded subprocess probe launches two workers, classifies typed `ConcurrentWriterUnsupported`, and records the resulting generation state. Non-headless callers remain explicitly `Unavailable`.
- No new blocking finding was found. The evidence remains Unix-local and characterization-only; it does not claim general concurrent-writer safety, power-loss behavior or network-filesystem support.

## Quality — 2026-08-26

- `cargo fmt --all -- --check` passed.
- `cargo check --workspace --all-targets` passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` passed.
- `cargo test --workspace` passed, including app 41, performance 9, daily-life 6, durable crash 1, interaction 11, asset-adapter 3, autonomy 14, navigation 18, persistence 70, presentation 8, simulation 117 and world 3 tests; all doc-tests passed.
- Opt-in `cargo run -p replatform-app --bin replatform-headless -- --generational-concurrency` passed with Unix-local `process=TypedUnsupported`, valid process current generation and no process temp file.
- Git metadata remains unavailable (`git status --short` reports `not a git repository`).

## Final documentation — 2026-08-26

### Delivered boundary

TASK-050 now provides a versioned, app-owned concurrency characterization report over the existing `DurableSaveStore` contract. It covers sequential duplicate/conflicting payloads, stale temporary-file rejection and explicit repair, synchronized in-process same-slot overlap, and a disposable two-worker subprocess overlap when invoked through the headless executable.

### Verified claims

- The configured writer policy remains `SerializedCallerOnly`.
- On this Unix local filesystem, both in-process and subprocess overlap attempts produce the typed `ConcurrentWriterUnsupported` outcome, with a valid current generation and no temporary file after completion.
- Sequential duplicate/conflict commits, stale-temp rejection, explicit repair, and current/previous generation validity are verified by the report and tests.
- The headless command fails on unexpected overlap/process outcomes instead of presenting them as successful evidence.

### Explicit non-claims and residual risk

This task does not add an internal lock, change the storage schema, or establish a general concurrent-writer guarantee. It does not verify winner ordering, Windows directory-sync behavior, network filesystems, real physical power loss, crash timing at every subprocess boundary, production-scale contention, or GUI/runtime integration. Non-headless callers report process evidence as typed `Unavailable`; no platform portability is inferred from the Unix result.

### Changed artifacts

- `crates/app/src/generational_concurrency.rs` — report, in-process harness, subprocess worker/probe and independent generation inspection.
- `crates/app/src/lib.rs` — public app re-exports.
- `crates/app/src/bin/headless.rs` — opt-in report command and subprocess worker entrypoint.
- `docs/dev/tasks/TASK-050.md`, `docs/dev/roadmap.md`, `docs/PROJECT_MAP.md` — workflow, evidence and residual-risk records.

Documentation is complete for the verified bounded boundary. The task awaits the explicit `done` transition.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-26 | Verified `DurableSaveStore` serialized-caller policy, typed temp-race rejection, sequential recovery evidence and TASK-043 save/restore boundaries. Defined duplicate/conflict/recovery/process evidence, ownership, Scope Ledger, compatibility constraints and explicit no-lock/no-safety non-claims. Product code/tests unchanged; next explicit transition is impl |
| impl | - [x] | completed | 2026-08-26 | Initial implementation added the report and bounded same-slot harness. Corrective implementation now inspects the actual overlap slot, adds separate overlap/process evidence fields, rejects unexpected CLI outcomes, and adds a disposable two-process worker probe with explicit `Unavailable` outside the headless executable. Corrective implementation 2 accepts the actual `replatform-headless` identity. No storage lock, schema or writer guarantee changed. `cargo fmt --all` and `cargo check -p replatform-app --all-targets` pass; repeat tests remain deferred |
| test | - [x] | completed | 2026-08-26 | Repeat concurrency focused tests 3/3, persistence storage 8/8 and app library 41/41 pass. Headless smoke exits 0 with in-process and subprocess outcomes both `TypedUnsupported`, current generations valid and temp files absent; sequential duplicate/conflict and stale-temp repair evidence remain true. Format check passes. Next explicit transition is repeat review |
| review | - [x] | completed | 2026-08-26 | APPROVED. Corrective impl and repeat tests close wrong-slot inspection, permissive CLI handling and missing subprocess evidence. Bounded Unix-local process characterization passes; general concurrent-writer safety, power-loss and network-filesystem guarantees remain out of scope. Next explicit transition is quality |
| quality | - [x] | completed | 2026-08-26 | Fmt check, workspace all-target check, Clippy with `-D warnings`, full workspace tests/doc-tests and the opt-in generational concurrency smoke all pass. Unix-local bounded process characterization is verified; Git metadata is unavailable. Next explicit transition is docs |
| docs | - [x] | completed | 2026-08-26 | Final boundary, verified claims, exact quality evidence, changed artifacts and explicit non-claims/residual risks are documented. Non-headless process evidence remains typed `Unavailable`; Unix-local evidence is not generalized to other platforms or production scale. Next explicit transition is done |
| done | - [x] | completed | 2026-08-26 | TASK-050 closed after completed `spec → impl → test → review → quality → docs → done` workflow. Bounded Unix-local sequential/in-process/subprocess concurrency characterization is verified; unsupported production/platform/concurrency claims remain explicitly documented |
