---
id: TASK-020
title: "Aging, Birth и Death"
status: done
current_step: done
step_status: completed
updated: 2026-08-23
---

# Цель

Добавить deterministic Sim lifecycle: birth, aging, life stages, death и переход full state в compact Historical state.

# Code-first baseline

- `crates/simulation/src/types.rs` defines stable `SimId`, `HouseholdId`, `Tick` and `GameTime`; `Sim` currently has household, hunger, social need, action queue and `next_action_id`, but no birth tick, age, life stage or death state. `Household` currently contains only its stable ID.
- `WorldState.sims` is the active runtime collection. There is no domain lifecycle registry, birth/death transition API or authoritative historical catalog in `simulation`.
- `crates/simulation/src/household.rs` derives membership from `Sim.household` and validates household/home references. It rejects dangling active household references but has no semantics for an empty household, removed Sim or household transfer.
- `crates/simulation/src/activity.rs` supports `ActivityLevel::Historical` as a scheduling marker and removes historical entries from active activity queues, but it does not archive a Sim or clean all action/movement/economy state.
- `crates/simulation/src/social.rs` provides `prune_social_state` for relationships/emotions not belonging to an explicitly supplied active ID set. It is not currently wired to birth/death and does not cover applied interaction history.
- `crates/navigation` and `crates/app/src/interaction.rs` already expose bounded movement/reservation interruption and participant cleanup. These are reusable cleanup seams, not lifecycle orchestration.
- `crates/persistence/src/compacted.rs` owns a versioned `CompactedSnapshot`, stable `CompactedSim` IDs and caller-supplied `HistoricalSummary` records. Compaction does not infer death/aging and materialization currently rebuilds active Sims from `snapshot.sims`; historical summaries are not resurrected as active Sims.
- Persistence validation already rejects unknown Sim/household references for active state, while `SimulationContextSnapshot` and `CompactedSnapshot` use additive defaults for newer fields. No lifecycle metadata or migration exists.
- TASK-019 owns household accounts/object ownership and TASK-030 owns deterministic wage policy. A lifecycle transition must define account/object/pending-income outcomes or explicitly reject the transition; it must not silently orphan economy state.

Facts above are verified from code and maintained task evidence. Production-scale aging, real-time GUI behavior, multi-process execution and authoritative historical storage remain unverified.

# Target contract

1. **Canonical time and age:** age is derived from persisted birth `Tick`/`GameTime`, never presentation frames or wall-clock time. Equal ordered inputs and equal seeds produce equal stage/death outcomes.
2. **Explicit bounded policy:** life-stage definitions, minimum/maximum age windows, newborn initialization and death causes are explicit deterministic content/configuration with bounded counts. No implicit demographic balancing or random mortality curve is introduced.
3. **Typed idempotent transitions:** birth and death use stable transition/event keys, typed outcomes and no partial mutation. Reprocessing an accepted key is a no-op/AlreadyApplied result; conflicting payloads are rejected; a long time jump processes each due transition at most once in stable ID order.
4. **Birth ownership:** a birth must identify its parent/household policy, allocate a fresh stable `SimId` without collision, initialize motives/actions/location deterministically and validate household capacity before mutating world/context. Parent/household links are explicit; no inferred genealogy beyond the accepted IDs.
5. **Death and archival:** death is terminal. Active queues, activity/background due entries, actions, movement, navigation reservations, interaction claims, social references and work/economy references are cleaned or transferred according to typed policy before the Sim becomes historical. Historical identity retains the same `SimId`; a historical Sim cannot be scheduled or resurrected implicitly.
6. **Household/economy boundary:** if death leaves a household empty or owns economy assets, the transition has an explicit `retain/transfer/quarantine/dispose` outcome for account, object ownership, pending income and home reference. Unsupported outcomes are rejected visibly; no orphan map entry is allowed.
7. **Persistence/replay:** lifecycle state and significant transition events are additive/defaulted or explicitly migrated. Save/load, compact/materialize and replay preserve birth/stage/death state and stable IDs; legacy payloads without lifecycle state preserve prior behavior.
8. **Caller ordering:** the supported runtime remains caller-ordered/serialized. No internal locking, detached task or cross-process safety claim is introduced by lifecycle code.

# Decisions required before implementation

- Select the minimal life-stage set and exact tick boundaries.
- Decide whether birth is player/content-command only or generated by a deterministic simulation rule; define parent/household capacity and fresh-ID allocation policy.
- Decide supported death causes and whether death immediately removes the active Sim or first creates a terminal state for one tick.
- Decide the canonical historical owner: persistence catalog, a domain historical collection, or an explicit task-local artifact assembled at compaction. Existing caller-supplied `HistoricalSummary` is not assumed authoritative.
- Decide account/object/home handling for an empty household and whether any ownership transfer is in TASK-020 or a follow-up economy lifecycle task.

These are product/ownership decisions, not implementation conveniences. Until accepted, unsupported branches must remain explicit rejection/absence rather than speculative APIs.

## Scope

Calendar age, stage transitions, birth/death causes needed by MVP, archival trigger, cleanup of active runtime-only state и stable identity preservation.

## Out of scope

Генетика beyond required IDs, demographic balancing и rich genealogy UI.

Additional exclusions: full genealogy semantics (TASK-021), population/story progression (TASK-022), market/tenancy/inventory policy (TASK-030 residual scope), network/distributed lifecycle execution, GUI presentation and production-scale historical catalog/storage.

## Зависимости

TASK-010, TASK-013..017.

## Acceptance

- age/lifecycle transitions driven by GameTime, not presentation/FPS;
- birth/death are deterministic, idempotent and persistable significant events;
- death/archival removes active queues/reservations/routes safely;
- Historical representation satisfies compaction invariant and retains stable SimId;
- no dangling household/social references or silent resurrection;
- headless lifecycle plus save/load test passes.

Additional constraints:

- no active or persisted reference points to a removed Sim/household/object after a terminal transition;
- lifecycle event ordering, duplicate handling and long-gap processing are deterministic and bounded;
- historical Sim IDs remain stable and are not recreated as active Sims by compact/materialize;
- legacy payloads without lifecycle fields retain previous behavior or fail with an explicit migration error;
- account/object/home handling for death and empty households is represented by a typed, tested decision rather than an implicit cleanup rule.

## Verification / risks

Long-gap, active/background, repeated-load and archival tests. Product choice of life stages and death rules must remain minimal and explicit.

## Ownership and Scope Ledger

| Seam or file | Status | Evidence / reason |
| --- | --- | --- |
| `crates/simulation/src/types.rs` | covered | Current Sim/Household/GameTime/WorldState owner; lifecycle fields and stable-ID rules belong here or an owning lifecycle module |
| `crates/simulation/src/household.rs` | covered | Canonical membership/home validation; empty-household and membership transition rules must extend this boundary |
| `crates/simulation/src/activity.rs`, `actions.rs` | covered | Existing due queues and active action lifecycle require terminal cleanup integration |
| `crates/simulation/src/social.rs` | covered | Existing relationship/emotion pruning is the social cleanup seam; applied-interaction policy still requires explicit decision |
| `crates/navigation/src/movement.rs`, `reservations.rs`, `crates/app/src/interaction.rs` | covered | Existing movement/reservation/claim cleanup APIs must be called or explicitly rejected at death |
| `crates/simulation/src/work.rs`, `economy.rs` | covered | Work/economy references can outlive active Sim only under an explicit typed transfer/quarantine/dispose policy |
| `crates/persistence/src/save.rs`, `compacted.rs` | covered | Additive lifecycle serialization, validation, replay and historical boundary are required |
| `crates/app/src/bin/headless.rs`, `performance.rs` | deferred | Runtime wiring and long-gap workload evidence belong after the domain contract is accepted |
| `crates/persistence/src/storage.rs` | already covered | Durable storage/writer policy is owned by TASK-028/029; lifecycle must not add locking |
| genealogy/population/GUI/network integrations | out of batch | Owned by TASK-021/022 or absent from the current workspace |

## Verification plan

- focused simulation tests for age derivation, stage boundaries, birth/death idempotency, fresh IDs, stable ordering and atomic failure;
- cleanup tests for actions, due/background activity, movement/reservations, interaction claims, social references and work/economy references;
- deterministic Active/Background and large `GameTime` gap tests with no duplicate transitions;
- persistence save/load and compact/materialize roundtrips, malformed lifecycle reference rejection and legacy-default fixtures;
- headless replay test proving equal final active/historical state and replay digest for equal inputs;
- quality workflow and explicit unsupported tests for product branches not selected.

## Implementation result

- Added `crates/simulation/src/lifecycle.rs` as the lifecycle owner with bounded `LifecycleState`, `LifeStagePolicy`, `SimLifecycle`, `LifecycleEventKey`, typed errors and idempotent birth/retirement outcomes.
- Birth registration validates past/current `GameTime`, household existence, stable-ID uniqueness and capacity before adding the active Sim; stage is derived deterministically from persisted birth tick and policy.
- Lifecycle advancement updates stage at deterministic ticks and emits bounded trace events. Retirement records terminal cause/tick, removes active runtime Sim/location/action scheduling references and prunes social references; active work or sole-household economy ownership is rejected until an explicit transfer policy exists.
- `SimulationContextSnapshot`/`SimulationContext` and `CompactedSnapshot` carry additive lifecycle state with `serde(default)`. Save and compact validation reject future births, invalid death ordering, live records without active Sims, dead records still active and dangling lifecycle events.
- Existing TASK-019 transaction/ownership semantics, schema versions, historical summary representation, navigation reservation ownership and durable writer policy were not silently changed. Cross-crate navigation/app claim cleanup remains an explicit integration seam for the next implementation/test scope.
- Implementation verification: `cargo fmt --all` and `cargo check --workspace --all-targets` passed. Tests were not changed or run at `impl` by workflow contract.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-23 | Code-first baseline inspected across Sim/Household/GameTime, activity/action cleanup, social pruning, navigation claims, work/economy and persistence compaction. Target lifecycle contract, product decisions, ownership boundary, Scope Ledger, compatibility requirements and verification plan recorded; product code and tests unchanged |
| impl | - [x] | completed | 2026-08-23 | Добавлен bounded `simulation::lifecycle` с deterministic age/stage policy, idempotent birth, guarded retirement cleanup, typed errors и lifecycle validation; runtime/save/compacted snapshots получили additive lifecycle state с defaults. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; tests не изменялись и не запускались |
| test | - [x] | completed | 2026-08-23 | Initial codec defect был исправлен corrective impl; финальные lifecycle regressions и workspace suite прошли, включая persistence roundtrip и legacy defaults |

### Test finding

- `crates/persistence/src/test_modules/lifecycle.rs::lifecycle_state_roundtrips_and_legacy_payload_defaults` обнаружил, что `LifecycleState::events: BTreeMap<LifecycleEventKey, Tick>` не сериализуется в JSON object key form. Ожидается corrective `impl` с deterministic wire representation, затем повторный `test`.

| impl (corrective) | - [x] | completed | 2026-08-23 | Populated lifecycle events переведены на deterministic pair-list serde codec с duplicate-key rejection и сохранением legacy `serde(default)` behavior; tests ожидают повторного запуска |
| impl (corrective 2) | - [ ] | in_progress | 2026-08-23 | Исправляются review findings: capacity guard до retirement mutation и отдельный `InvalidDeathTick`; tests не изменяются до следующего явного перехода |
| impl (corrective 2 result) | - [x] | completed | 2026-08-23 | `retire_sim` проверяет `LIFECYCLE_EVENT_CAPACITY` до lifecycle/world mutation и возвращает отдельный `InvalidDeathTick`; `cargo fmt --all` и `cargo check --workspace --all-targets` прошли, tests не изменялись и не запускались |

| test (corrective 2) | - [ ] | in_progress | 2026-08-23 | Добавляются regressions на event-capacity rejection без mutation и отдельный `InvalidDeathTick`; затем запускаются focused и workspace tests |
| test (corrective 2 result) | - [x] | completed | 2026-08-23 | Добавлены и прошли 2 regressions: full event ledger отклоняется без lifecycle/world mutation, invalid death tick возвращает `InvalidDeathTick` без mutation. Focused lifecycle: 5/5; `cargo test --workspace`: simulation 62, persistence 45, performance 4, остальные crates и doc-tests без failures |

| review (corrective 2) | - [x] | completed | 2026-08-23 | `APPROVED`: capacity guard выполняется до mutation, `InvalidDeathTick` отделён от birth error, regressions подтверждают отсутствие побочных мутаций; новых blocking findings нет |
| quality (corrective 2) | - [x] | completed | 2026-08-23 | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` и `cargo test --workspace` прошли; simulation 62, persistence 45, performance 4, остальные crates и doc-tests без failures |

| test (corrective) | - [ ] | in_progress | 2026-08-23 | Повторно запускаются simulation/persistence lifecycle regressions и workspace suite после codec correction |

| test (corrective result) | - [x] | completed | 2026-08-23 | Simulation lifecycle 3/3 и persistence lifecycle 1/1 прошли после codec correction. `cargo test --workspace` прошёл: simulation 60, persistence 45, performance 4, остальные crates и doc-tests без failures |

## Review findings

Результат: `CHANGES REQUESTED`.

- **P1:** `retire_sim` вставляет `LifecycleEventKey::Death` без проверки `LIFECYCLE_EVENT_CAPACITY`. При заполненном event ledger операция может превысить bounded runtime state и только затем быть обнаружена validator-ом; corrective `impl` должен выполнить проверку до любой мутации retirement state.
- **P2:** некорректный `death_tick` возвращается как `LifecycleError::InvalidBirthTick`, что смешивает birth/death contract и ухудшает typed diagnostics; corrective `impl` должен ввести отдельную семантическую ошибку либо явно зафиксировать совместимое решение.
- **P2:** отсутствуют regression tests для отказа retirement на event-capacity boundary и для invalid death-tick error mapping; corrective `test` должен закрепить обе границы.

На этапе `review` production code и tests не изменялись. Требуется corrective `impl`, затем повторный `test` и `review`.

## Corrective review

Результат: `APPROVED`.

- `retire_sim` проверяет bounded event capacity до изменения lifecycle record, event ledger, active Sim и runtime cleanup state.
- Invalid death time теперь имеет отдельный typed outcome `LifecycleError::InvalidDeathTick`; birth validation semantics не изменены.
- Regressions проверяют отказ при заполненном ledger, корректный error mapping и отсутствие lifecycle/world/trace mutation; focused lifecycle 5/5 и workspace suite прошли.
- Persistence codec, additive `serde(default)` compatibility и существующая idempotent retirement cleanup не затронуты.

Новых blocking findings не выявлено. Следующий этап — `quality`.

## Corrective implementation

- Added `serde_lifecycle_events`, a deterministic pair-list codec for populated lifecycle events with duplicate-key rejection; `LifecycleState::events` remains additive and `serde(default)` compatible for legacy payloads.
- Corrective verification is limited to formatter and compile-check at this stage; tests remain for the next explicit `test` transition.

## Final result and evidence

TASK-020 реализует bounded deterministic lifecycle slice в `crates/simulation/src/lifecycle.rs` и additive lifecycle state в runtime/save/compacted persistence boundaries. Birth и retirement остаются idempotent и typed; stage transitions используют persisted `Tick`; retirement очищает active runtime references, а unsupported work/economy ownership cases отклоняются явно.

Corrective cycle закрывает выявленные review findings: retirement проверяет `LIFECYCLE_EVENT_CAPACITY` до любой мутации, invalid death time возвращает `LifecycleError::InvalidDeathTick`, а pair-list serde codec сохраняет populated lifecycle events без JSON map-key incompatibility и отклоняет duplicate keys.

Проверенная evidence:

- lifecycle-focused tests: 5/5;
- `cargo fmt --all -- --check` — passed;
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed;
- `cargo test --workspace` — passed: simulation 62, persistence 45, performance 4, остальные crates и doc-tests без failures.

Изменены lifecycle owner/module, additive simulation/persistence snapshot wiring, persistence validation и ownership-aligned lifecycle test modules. Schema versions и legacy payloads без lifecycle state не изменены; `serde(default)` compatibility сохранена.

## Residual risks and explicit boundaries

- Lifecycle orchestration не подключена ко всем production headless/GUI/network callers; verified evidence относится к прямому domain API и workspace tests.
- Navigation reservations и app-level interaction claims имеют reusable cleanup seams, но cross-crate death orchestration не заявляется как полностью интегрированная гарантия.
- Authoritative historical catalog, genealogy/population progression и production-scale long-gap workload остаются scope следующих задач.
- Empty-household account/object/home transfer и pending-income policy по-прежнему требуют отдельного product/economy решения; unsupported cases отвергаются typed error.
- Concurrent, multi-process, distributed и real-time GUI execution, а также platform-specific storage guarantees не входят в TASK-020.
| review | - [x] | completed | 2026-08-23 | Corrective review approved: bounded capacity guard, dedicated `InvalidDeathTick` и no-mutation regressions закрыли findings |
| quality | - [x] | completed | 2026-08-23 | fmt check, Clippy `-D warnings` и `cargo test --workspace` прошли без failures |
| docs | - [x] | completed | 2026-08-23 | Зафиксированы final result, exact implementation/test/quality evidence, additive legacy compatibility и residual risks: orchestration, historical catalog, economy policy, production-scale, GUI/network и concurrency boundaries |
| done | - [x] | completed | 2026-08-23 | TASK-020 закрыта: bounded deterministic lifecycle, additive persistence/legacy compatibility, corrective capacity/error handling, regressions и quality evidence завершены; residual boundaries явно документированы |
