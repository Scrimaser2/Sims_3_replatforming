---
id: TASK-030
title: "Economy Lifecycle и External Input Risk Closure"
status: done
current_step: done
step_status: completed
updated: 2026-08-23
---

# Основание

TASK-019 закрыла bounded deterministic household ledger, explicit object ownership, canonical work-income settlement и additive save/compaction compatibility. Остались product/lifecycle и boundary risks, которые нельзя закрывать неявными правилами в текущем ledger.

# Цель

Определить и безопасно закрыть lifecycle, product-policy и external-input guarantees для economy без превращения MVP ledger в market, banking или distributed accounting system.

# Scope

- deterministic wage tables и product policy для work-to-income mapping;
- household merge/split, death/aging, inheritance и orphan account/ownership lifecycle;
- inventory/consumable ownership handoff и accounting effects;
- market, sale, landlord/tenant и co-ownership decisions, если они подтверждены product scope;
- external transaction boundary: validation, authorization, replay/idempotency, abuse/rate limits и audit surface;
- concurrent transaction callers and coordination policy at the economy boundary;
- migrations, save/compaction/replay compatibility for lifecycle metadata;
- bounded scenario/property tests and operational support matrix.

# Out of scope

- banking, credit, interest, taxation or macro-economic simulation;
- network/distributed consensus or payment-provider integration;
- silently changing TASK-019 transaction, ownership or persistence semantics;
- speculative generic accounting abstractions without a concrete consumer.

# Dependencies

TASK-017, TASK-018, TASK-019, TASK-020, TASK-021, TASK-028/029.

# Verified baseline

- TASK-019 owns a bounded household-owned integer ledger and `ObjectId -> HouseholdId` ownership map.
- Work income requires configured deterministic definitions and is settled once from canonical completion transitions.
- Household identity/home references exist, but merge/split/death/inheritance semantics do not.
- Inventory, market, landlord/tenant, co-ownership and external transaction APIs do not exist.
- TASK-028/029 leave concurrent writer/storage guarantees explicitly bounded; economy-level concurrent callers must not infer thread/process safety.

## Code-first evidence

- `crates/simulation/src/economy.rs` is the current owner of `Money`, household accounts, transaction ordering, event idempotency, object ownership, work-income settlement and bounded economy validation. `EconomicEventKey` currently distinguishes only `External(EconomicTransactionId)` and `WorkCompletion(WorkTransitionKey)`; `EconomicSource::External` exists as a domain value, but no authenticated external ingress exists.
- `crates/simulation/src/household.rs` derives members from `Sim.household` and validates household/home references. `Household` currently contains only a stable `HouseholdId`; no lifecycle transition API exists for merge, split, aging, death, inheritance or orphan cleanup.
- `crates/world/src/lib.rs` owns `WorldObject` identity/kind and world placement. Ownership is an economy-side map, so lifecycle work must define the handoff between world object existence and economy ownership without creating a second owner map.
- `crates/simulation/src/work.rs` calls economy settlement after canonical `WorkCompleted` transitions for both configured work-income paths. Amounts are currently registered by `WorkUnitId`; wage/product policy, revisions and effective-time semantics are not defined.
- `crates/simulation/src/types.rs` carries economy state additively in runtime snapshots. `crates/persistence/src/compacted.rs` carries and validates the same state during compact/materialize; legacy missing economy fields default to empty state. No lifecycle metadata migration exists.
- `crates/persistence/src/storage.rs` reports `SerializedCallerOnly` and returns typed `ConcurrentWriterUnsupported` for same-slot overlap. That storage decision does not provide an economy transaction lock, thread safety or multi-process coordination.
- Workspace manifests use Rust 2021, MSRV 1.94, concrete path dependencies and no async runtime/database/external integration. No new dependency, trait or synchronization primitive is justified by the current evidence.

Facts above are code-verified; production deployment behavior, untrusted external integrations and cross-process economy concurrency remain unknown or explicitly unsupported.

## Target contract

TASK-030 must produce an explicit decision for each residual surface, including an explicit `unsupported/deferred` outcome where product scope is not accepted:

1. Work income uses versioned deterministic definitions with explicit effective tick/revision behavior. Equal ordered inputs produce equal balances and replay state; wall-clock time and schedule duration are not implicit wage inputs.
2. Household/Sim/object lifecycle transitions have typed outcomes for account fate, pending income, ownership, idempotency records and home references. A transition cannot leave an economy reference to a removed entity, and failed transitions are atomic.
3. Inventory or consumable ownership, if accepted, has one canonical owner and one bounded atomic economy boundary. Purchase, disposal, transfer and any sale/tenancy outcome must define duplicate delivery and partial-failure behavior before implementation.
4. No external transaction ingress is implied by the existing `External` enum. If introduced, it must have a concrete trust/authorization boundary, bounded payload and rate limits, stable idempotency key, replay/conflict policy, fail-closed rejection and audit/correlation data. Otherwise the supported contract remains explicit rejection/absence.
5. Economy callers remain serialized by default. A future in-process or multi-process coordination mechanism requires a separate concrete owner, lock ordering/critical-section contract, cancellation/error behavior and stress evidence; `DurableSaveStore` support does not satisfy it.
6. New lifecycle state is additive or explicitly migrated. Legacy TASK-019 payloads retain empty/default semantics, and save/load, compact/materialize and replay validate all new references before state becomes observable.

## Preserved contracts and side effects

- Do not change TASK-019 transaction IDs, event keys, typed errors, ownership semantics, work-completion idempotency or legacy empty-economy decoding unless a separate migration decision is accepted.
- Keep `simulation` as the owner of economy and lifecycle invariants; `persistence` owns only representation/validation/restore; `app` may orchestrate but must not duplicate ledger state.
- Keep lifecycle and economy operations synchronous and caller-ordered unless a concrete runtime need proves otherwise. No detached tasks, implicit parallelism, `Arc<Mutex<_>>`, database, network client or `unsafe` is part of this spec.
- Failed validation must produce no partial balance, ownership, inventory or lifecycle mutation; repeated accepted events remain idempotent and conflicting keys remain visible errors.

## Scope Ledger

| Seam or file | Status | Evidence / reason |
| --- | --- | --- |
| `crates/simulation/src/economy.rs` | covered | Current invariant owner; implementation may extend only after product decisions in this task |
| `crates/simulation/src/household.rs`, `types.rs` | covered | Current household membership/home and snapshot boundaries; lifecycle semantics are absent and are the main design seam |
| `crates/world/src/lib.rs` | covered | World object identity/placement owner; economy ownership must remain a single cross-crate boundary |
| `crates/simulation/src/work.rs` | covered | Canonical completion path and current work-income handoff inspected |
| `crates/persistence/src/save.rs`, `compacted.rs` | covered | Additive economy serialization, validation and legacy defaults inspected |
| `crates/persistence/src/storage.rs` | already covered | TASK-028/029 own durable storage and serialized-caller policy; no duplicate locking design here |
| `crates/app/**` | deferred | No external ingress or product lifecycle orchestration exists; add only concrete accepted consumers |
| network/database/payment integrations | out of batch | No such dependency or product boundary exists in the workspace |

## Open product decisions

- Are wages only authored deterministic content, or is an in-simulation employer/market required?
- Which lifecycle events are in the next product slice: merge/split, death/inheritance, aging, inventory consumption, tenancy, sale or none?
- If household deletion is accepted, which account/objects are transferred, destroyed or quarantined, and who authorizes that transition?
- Is any external economic input required in this phase, or should `EconomicSource::External` remain an internal placeholder with explicit rejection at all current callers?
- Is single-process serialized calling sufficient for the supported runtime, or is an actual in-process concurrent caller a required consumer? Multi-process coordination remains a separate storage/platform decision.

These are product decisions, not assumptions to be resolved by implementation convenience.

# Spec decisions required

1. **Product policy:** wage definitions, effective ticks, revisions and backward compatibility must be explicit data, not inferred from schedule duration or wall-clock time.
2. **Lifecycle:** every household/Sim/object removal or transfer must have a typed outcome for accounts, ownership, pending income and idempotency records; silent orphaning is forbidden.
3. **Inventory:** consumable ownership and expense/income effects need one canonical owner and atomic mutation boundary; no duplicate economy event may arise from active/background execution.
4. **External boundary:** if introduced, external inputs require authorization, bounded payloads, stable idempotency keys, replay policy, visible rejection and audit/abuse controls. No external API is implied before this decision.
5. **Concurrency:** serialized caller remains the default until a concrete lock/coordination contract and stress evidence exist; no implicit thread/process safety claim.
6. **Compatibility:** lifecycle metadata or new ownership forms require additive/default or explicitly migrated persistence representation; legacy TASK-019 payloads must preserve behavior.

# Acceptance

- deterministic wage policy produces equal balances and replay results across equal-seed Active/Background runs;
- merge/split/death/inheritance scenarios have explicit account/ownership outcomes and no orphan references;
- inventory mutation, purchase/sale or tenancy (if accepted into scope) is atomic and idempotent;
- external inputs are either absent and explicitly unsupported, or pass authorization/size/idempotency/replay/abuse contract tests;
- concurrent caller behavior is typed and bounded, with no unverified safety expansion;
- save/load, compact/materialize and replay compatibility preserve or explicitly migrate all lifecycle state;
- full repository quality workflow passes for supported changes.

For the `spec` stage itself, acceptance is that the current code owners, preserved contracts, product decisions, Scope Ledger, migration boundary, concurrency policy and verification matrix are explicit; no production code or tests are changed.

## Implementation result

- `crates/simulation/src/economy.rs` now provides additive `WageRevision` records with explicit `revision`, `effective_tick` and integer `Money` amount, stored in `EconomicState::wage_revisions` with `serde(default)` for legacy payloads.
- `register_wage_revision` validates known work units, non-zero amounts, duplicate revision/effective-tick rejection and bounded total capacity; failures use dedicated typed `EconomicError` variants.
- Work completion resolves the latest wage revision effective at the schedule completion tick, ordered by `(effective_tick, revision)`. Existing `work_income` entries remain a compatibility fallback when no revision applies.
- Economy validation rejects unknown work units, zero amounts, unsorted/duplicate revisions and capacity overflow before save/restore or compact/materialize acceptance.
- No lifecycle mutation API, inventory/market/tenancy API, external ingress, lock, thread/process coordination or new dependency was introduced because the corresponding product decisions remain open or are owned by TASK-028/029.
- Implementation verification: `cargo fmt --all` and `cargo check --workspace --all-targets` passed. Tests were not changed or run at `impl` by workflow contract.

# Verification plan

- architecture/spec review for product and lifecycle ownership;
- deterministic property tests for wage revisions and lifecycle transitions;
- failure injection for orphan prevention and atomic inventory/ownership changes;
- external-input rejection/idempotency/audit tests if that boundary is introduced;
- bounded concurrent-caller tests and explicit unsupported cases;
- persistence/compaction/replay migration matrix and full quality workflow.

Implementation must first choose the smallest accepted product subset, then add focused simulation tests, persistence contract tests and app/API tests only for concrete consumers. Unsupported/deferred branches require explicit rejection or absence tests rather than speculative APIs.

## Review findings

- **P1 — typed capacity contract mismatch:** `register_wage_revision` returns `EconomicError::TransactionCapacityExceeded` when the wage revision budget is full, even though `WageRevisionCapacityExceeded` exists and the implementation result claims a dedicated typed error. Callers cannot distinguish transaction exhaustion from wage-policy exhaustion.
- **P1 — persisted duplicate effective tick bypass:** runtime registration rejects duplicate `effective_tick`, but `validate_economy_state` only checks strict ordering of `(effective_tick, revision)` and uniqueness of revision IDs. A persisted vector with the same effective tick and different revision IDs is accepted, leaving an invariant that registration would reject and making policy precedence depend on revision tie-breaking.
- **P2 — incomplete regression boundary:** tests cover an effective revision at completion and populated roundtrip, but do not cover pre-effective settlement falling back to legacy `work_income`, duplicate/effective-tick rejection or wage-capacity rejection.

Review outcome: **CHANGES REQUESTED**. Corrective implementation and focused tests are required before approval; lifecycle/market/external/concurrency deferred scope remains unchanged.

## Corrective implementation

- Wage revision capacity now returns the dedicated `WageRevisionCapacityExceeded` error instead of `TransactionCapacityExceeded`.
- Persisted wage revision validation now rejects non-increasing effective ticks, including duplicate effective ticks with distinct revision IDs, matching runtime registration semantics.
- Corrective implementation changed only `crates/simulation/src/economy.rs`; tests remain for the next explicit `test` transition.

# Residual risks after creation

- Product decisions may defer market, tenancy, inventory or inheritance entirely; deferred scope must remain explicit.
- Physical/network durability and distributed coordination remain owned by TASK-028/029 rather than this economy task.
- Real-world legacy artifacts and untrusted integrations remain unverified until an actual boundary exists.

## Final result and operational boundary

TASK-030 закрыла только подтверждённый wage-policy slice остаточных economy risks. `simulation::economy` теперь хранит additive `WageRevision` records с integer amount, explicit revision и simulation `effective_tick`; settlement выбирает последнюю применимую revision детерминированно и использует legacy `work_income` fallback до первой effective revision.

Runtime registration и persistence validation имеют единый bounded contract: известный `WorkUnitId`, ненулевой amount, уникальные revision/effective tick, строго возрастающие effective ticks и `ECONOMIC_WAGE_REVISION_CAPACITY`. Capacity и duplicate cases возвращают typed errors, а invalid persisted state отклоняется до save/restore или compact/materialize acceptance.

Compatibility boundary additive: `EconomicState::wage_revisions` использует `serde(default)`, поэтому TASK-019 payloads без wage revisions сохраняют прежнее поведение. Existing transaction IDs, event keys, legacy `work_income`, work-completion idempotency и schema versions не изменялись. Persistence owns representation/validation; `simulation::economy` остаётся owner бизнес-инвариантов.

Changed files:

- `crates/simulation/src/economy.rs` — wage revision model, registration, deterministic resolution, typed errors and validation;
- `crates/simulation/src/test_modules/economy.rs` — effective-tick, fallback, duplicate and capacity regressions;
- `crates/persistence/src/test_modules/economy.rs` — populated roundtrip and invalid persisted effective-tick regression;
- `docs/dev/tasks/TASK-030.md`, `docs/dev/roadmap.md`, `docs/PROJECT_MAP.md` — workflow/evidence and boundary documentation.

Verification evidence:

- focused simulation economy: 9/9;
- focused persistence economy: 4/4;
- `cargo fmt --all -- --check` — passed;
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed;
- `cargo test --workspace` — passed: simulation 58, persistence 44, performance 4, remaining crates and doc-tests without failures.

Residual risks and ownership remain explicit: household merge/split/death/inheritance, inventory/market/tenancy semantics and external economic ingress are not implemented; economy-level thread/process coordination is not implied by TASK-028/029 storage policy; Windows/network filesystem, real power-loss and distributed writer guarantees remain outside this task. Product decisions are recorded as open rather than inferred from wage implementation.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-23 | Code-first baseline inspected across economy, household/world ownership, work handoff, additive save/compaction and storage writer policy. Target contract, preserved contracts, Scope Ledger, open product decisions, migration boundary and verification plan recorded; product code and tests unchanged |
| impl | - [x] | completed | 2026-08-23 | Добавлены additive deterministic wage revisions с effective-tick/revision ordering, typed validation/errors, bounded capacity и legacy `work_income` fallback; settlement использует revision policy, persistence defaults остаются backward-compatible. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; tests не изменялись и не запускались |
| test | - [x] | completed | 2026-08-23 | Добавлена regression на effective-tick/revision ordering и completion settlement; persistence economy roundtrip расширен populated wage revision state. Focused: simulation economy 7/7, persistence economy 3/3. `cargo test --workspace` прошёл: simulation 56, persistence 43, performance 4, остальные crates и doc-tests без failures |
| review | - [ ] | in_progress | 2026-08-23 | CHANGES REQUESTED: wage-capacity error mapping, persisted duplicate effective-tick validation и boundary regression coverage требуют corrective impl/test |
| quality | - [x] | completed | 2026-08-23 | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` и `cargo test --workspace` прошли. Workspace totals: simulation 58, persistence 44, performance 4; остальные crates и doc-tests без failures |
| docs | - [x] | completed | 2026-08-23 | Зафиксированы final result, changed files, additive persistence/legacy boundary, exact test/quality evidence и residual ownership: lifecycle/market/tenancy, external ingress, economy synchronization и platform durability остаются вне implemented slice |
| done | - [x] | completed | 2026-08-23 | TASK-030 закрыта после review, quality и docs; deterministic wage policy реализована и проверена, остальные lifecycle/market/external/concurrency risks явно оставлены deferred или переданы существующим владельцам |

### Corrective cycle

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| impl (corrective) | - [x] | completed | 2026-08-23 | Исправлены dedicated wage-capacity error mapping и persisted duplicate/non-increasing effective-tick validation; тесты ожидают повторного запуска |
| test (corrective) | - [x] | completed | 2026-08-23 | Добавлены regressions на pre-effective legacy fallback, duplicate/effective-tick rejection, wage capacity и invalid persisted payload. Focused: simulation economy 9/9, persistence economy 4/4. `cargo test --workspace` прошёл: simulation 58, persistence 44, performance 4, остальные crates и doc-tests без failures |
| review (corrective) | - [x] | completed | 2026-08-23 | APPROVED: dedicated wage-capacity error mapping, persisted duplicate/non-increasing effective-tick rejection и fallback/duplicate/capacity regressions закрывают review findings; compatibility и deferred lifecycle/market/external/concurrency boundaries не расширены |
