---
id: TASK-035
title: "Household Formation, Split и Move Policy"
status: done
current_step: done
step_status: completed
updated: 2026-08-24
---

# Цель

Определить и реализовать минимальную policy для изменения household composition и topology-valid home без partial transition.

# Baseline и ownership

`simulation::household` хранит canonical membership query и `household_homes`; membership выводится из `Sim.household`, а не из отдельного списка участников. `population` владеет semantic event delivery и policy bounds. `world`/navigation поставляют topology facts, но не становятся владельцами household state. `simulation::economy` владеет account и `ObjectId -> HouseholdId` ownership и уже запрещает implicit household transfer.

Проверенные seams:

- `WorldState.households` содержит только `HouseholdId`, а `Sim` ссылается на household;
- `validate_households` проверяет duplicate household IDs, unknown Sim household и dangling home references;
- `PopulationEventKind::MoveHomeAtEpoch` уже требует caller-supplied known lots и matching `topology_epoch`, затем делает rollback при нарушении household invariant;
- `PopulationPolicy.max_households` является существующим prospective bound для population transitions;
- `EconomicState.accounts` и `ownership` индексированы `HouseholdId`; lifecycle уже отклоняет удаление последнего Sim household с economic references без отдельной policy;
- save/snapshot/compaction имеют additive `serde(default)` boundaries, но household lifecycle operation/event пока не persisted как отдельный semantic record.

# Target contract

- **Formation is split-only in this slice.** A new household may be formed only by one explicit split request; creation of an empty household is unsupported.
- A split request contains source household, a non-empty sorted set of member `SimId`s, explicit destination `HouseholdId`, destination home `LotId`, and the expected topology epoch. Every selected Sim must belong to source; at least one Sim must remain in source; destination ID must be unused; destination home must be in the caller-supplied known-lot set and pass the matching epoch freshness gate.
- The transition is one domain operation: validate all references, bounds and economy references first; then append destination household, reassign selected Sims and insert the destination home. Any failure leaves `WorldState`, `household_homes`, economy state and transition/event ledger byte-for-byte unchanged.
- Source account, source-owned objects and source home remain with source. Destination gets no implicit account, balance, object or ownership. A request that asks to move an account, object or balance is rejected as unsupported; a future explicit economy transfer must be a separate operation.
- An existing household may move home through the same explicit epoch-bound validation. Move does not imply property ownership and does not enforce home-lot uniqueness unless a future world/estate owner introduces that invariant.
- Merge, co-ownership, member-level account ownership, landlord/tenant semantics and implicit death/inheritance transfer are typed unsupported operations.
- Delivery is idempotent by the existing population event identity and deterministic by sorted member IDs; conflicting reuse of an event ID is rejected without mutation.
- Stale/missing topology epoch, unknown household/Sim/lot, duplicate member, empty source remainder, household/transition capacity and invalid economy references have distinct typed failures. No error may be collapsed into a successful no-op.

# Scope Ledger

| Seam | Owner | Decision | Evidence |
| --- | --- | --- | --- |
| membership/home | `simulation::household` | split + move mutation and invariant validation | atomic transition tests |
| lot validity | world/navigation | preserve caller-supplied known-lot + epoch contract | stale/no-mutation tests |
| account/object ownership | `simulation::economy` | validate references; no implicit transfer | source-retention and failure tests |
| event delivery | `simulation::population` | additive explicit split/move event, idempotent/conflict-safe | replay/delivery tests |
| persistence/compaction | persistence | additive default-compatible state/event continuation | populated save/compact roundtrip |
| bounds | population policy | existing `max_households` plus named transition/event capacity | overflow/no-mutation tests |

# Out of scope

Merge, co-ownership, landlord/tenant, market, implicit asset/balance transfer, empty household creation, generalized household graph, concurrent writers, GUI authority and production-scale demographic balancing.

# Dependencies

TASK-032, TASK-019, TASK-030, TASK-031.

# Acceptance

One supported split path and one existing-household move path change membership/home atomically, preserve source economy references, reject capacity/stale/unknown/unsupported ownership failures without mutation, and remain deterministic/idempotent across event replay, save/load and compact/materialize. Existing legacy payloads without the new additive state retain current behavior.

## Implementation contract

1. Add the smallest named request/result/error surface under `simulation::household`; keep `lib.rs` as facade and do not duplicate canonical mutation in app/autonomy.
2. Route scheduler/population delivery through an explicit event variant or adapter. The adapter must use policy-owned known lots and topology epoch, preserve typed outcomes in the trace/failure ledger, and enforce prospective `max_households` before mutation.
3. Keep operation ordering stable: source/destination IDs, selected member IDs, event ID and topology epoch are all explicit; no wall-clock or hash-map iteration order may select members or IDs.
4. Extend snapshot/compaction only additively and validate restored household, home, event, account and object references before accepting state. A populated continuation must not silently drop a pending split/move event.

## Verification plan

- focused simulation tests for valid split, valid move, duplicate/conflicting delivery, deterministic member ordering and every pre-mutation rejection;
- economy cross-boundary tests proving source account/object ownership is retained and no destination account/ownership is fabricated;
- persistence tests for populated save/load and compact/materialize, legacy defaults, malformed references and pending-event continuation;
- population/app integration test for policy-owned topology freshness and typed runtime outcome; no GUI or production-scale claim without a corresponding harness;
- workspace quality workflow only after `impl`, `test` and `review` transitions.

## Spec decisions

- “Formation” is intentionally defined as split-created destination household, avoiding a second empty-household lifecycle with no product consumer.
- Account/object transfer is never inferred from membership movement. This follows TASK-019's `HouseholdId` ownership contract and TASK-030's lifecycle residual boundary.
- Home occupancy uniqueness is not invented: current state models a home reference, not estate rights. Any exclusivity rule belongs to a future world/estate task.
- Existing `MoveHomeAtEpoch` semantics are preserved and generalized only through the same typed, atomic household boundary; legacy topology-less move remains rejected by population policy.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-24 | Code-first исследованы `household`, `population`, `lifecycle`, `economy`, world/topology boundary и persistence snapshots. Зафиксированы split-only formation, explicit member/home/epoch request, atomic membership+home mutation, source-retained economy references, typed unsupported merge/transfer, deterministic/idempotent delivery, additive continuation и verification plan. Product code и tests не изменялись |
| impl | - [x] | completed | 2026-08-24 | Добавлены `HouseholdSplitRequest`, typed household transition errors и canonical `split_household`/`move_household_home`; population получил сериализуемый `SplitHousehold` event, prospective household bound, topology-epoch delivery и typed failure mapping; autonomous household policy признаёт split request. Source account/home/object references не переносятся implicit, destination account/ownership не создаются. `cargo fmt --all -- --check` и `cargo check --workspace --all-targets` прошли; tests не изменялись и не запускались по контракту impl |
| impl (corrective) | - [x] | completed | 2026-08-24 | `validate_population_with_known_lots` теперь проверяет pending household event semantics и envelope shape persisted ledgers; save/compact validation передают district known lots. Legacy topology-less `MoveHome` rejected и исключён из autonomous request mapping; population failure codes сохраняют unknown lot, invalid membership, duplicate destination и invalid economy causes. `cargo fmt --all -- --check` и `cargo check --workspace --all-targets` прошли; tests ожидают отдельного перехода |
| test | - [x] | completed | 2026-08-24 | Добавлены и прошли household 9/9 и population 21/21 focused regressions: valid split, stale/capacity no-mutation, deterministic ordering и idempotency. Persistence save 24/24 и compaction 19/19 подтверждают pending split save/load и compact/materialize continuation. Полный `cargo test --workspace` прошёл: simulation 104, persistence 58, app 10, performance 4, navigation 18, autonomy 14, presentation 5, world 3, asset adapter 3, integration/doc-tests без failures |
| test (corrective) | - [x] | completed | 2026-08-24 | Population focused 21/21 подтверждает legacy MoveHome rejection, epoch-bound move и split atomicity; persistence save 25/25 и compaction 19/19 подтверждают pending split continuation и rejection pending split с unknown member. Полный `cargo test --workspace` прошёл: simulation 104, persistence 59, app 10, performance 4, navigation 18, autonomy 14, presentation 5, world 3, asset adapter 3, integration/doc-tests без failures |
| review | - [x] | completed | 2026-08-24 | Corrective review approved: strict save/compact validation, runtime terminal rejection for legacy MoveHome и exact household/economy failure mapping подтверждены corrective tests; код и тесты на review не изменялись |
| quality | - [x] | completed | 2026-08-24 | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` и `cargo test --workspace` прошли. Simulation 104, persistence 59, app 10, performance 4, navigation 18, autonomy 14, presentation 5, world 3, asset adapter 3, integration/doc-tests без failures |
| docs | - [x] | completed | 2026-08-24 | Финальный result, changed production/test surfaces, exact evidence, operational boundary и residual risks зафиксированы; workflow ожидает `done` |
| done | - [x] | completed | 2026-08-24 | TASK-035 закрыта после corrective impl/test/review, quality и docs; residual risks и operational boundaries зафиксированы |

## Review result

**CHANGES REQUESTED. Код и тесты на review не изменялись.**

1. **P1 — persisted population events are not semantically validated.** `validate_population`
   проверяет только capacities, ledger IDs, active-Sim/household bounds и epoch monotonicity;
   `save::validate` и `validate_compacted` вызывают именно его, но не проверяют payload
   `SplitHousehold`/`MoveHomeAtEpoch`: source/destination household, member IDs, destination
   lot, sorted/unique member set и epoch могут быть dangling или некорректными. Такой payload
   принимается save/load и compact/materialize, а ошибка обнаруживается только при runtime
   delivery. Требуется domain-level semantic validation до restore/acceptance и regressions
   для malformed pending/applied/failed events.

2. **P1 — legacy `MoveHome` bypasses the new epoch-bound household boundary.**
   `population::apply_event` обрабатывает `MoveHome` отдельной старой веткой: при
   `policy.topology_epoch == None` она принимает известный lot без epoch evidence и не
   вызывает `move_household_home`. Это расходится с target contract, где topology-valid move
   должен быть explicit epoch-bound, а topology-less legacy move остаётся rejected. Требуется
   либо route legacy event через typed rejection/compatibility decision, либо явно пересмотреть
   и изменить task contract вместе с tests.

3. **P2 — typed failure information is lost at the population boundary.**
   `move_household_home` объединяет invalid household и invalid economy state в
   `InvalidHouseholdState`; `map_household_error` далее схлопывает duplicate destination,
   non-member, invalid home, invalid economy и malformed ordering в `HouseholdRejected`.
   Зафиксированный contract требует различимых typed failures для ownership/economy,
   unknown lot, duplicate/invalid membership и transition rejection. Требуется расширить
   public failure mapping и добавить exact-code regressions.

Required corrective impl: semantic population-event validation at save/compact/restore,
explicit decision and enforcement for topology-less `MoveHome`, and preservation of typed
household/economy failure causes. Repeat `test` evidence is required before review can be
reopened.

## Corrective review result

**APPROVED.** Strict save/compaction validation теперь проверяет pending household event
references/member ordering/epoch/known lots и persisted ledger envelope shape. Runtime
validation остаётся delivery-compatible: legacy `MoveHome` получает terminal
`UnsupportedTransition`, не меняя home state; autonomous policy такой request не принимает.
Exact `UnknownHomeLot`, `InvalidMembership`, `DuplicateDestinationHousehold` и
`InvalidEconomyState` causes сохраняются через population boundary. Corrective focused и
workspace tests прошли; новых blocking findings нет.

Residual risks: applied/failed event history validates envelope/shape, но не реконструирует
historical membership at every point in time; production-scale workload, GUI authority,
concurrent writers, merge/inheritance/co-ownership и разнообразие реальных legacy payloads
остаются вне scope.

## Final documentation result

TASK-035 реализует bounded household lifecycle slice:

- `simulation::household` владеет атомарным split и epoch-bound home move;
- `population` доставляет сериализуемый `SplitHousehold`, применяет prospective household
  bound, deterministic member ordering, idempotency и typed terminal outcomes;
- source household сохраняет home/account/object ownership; destination не получает implicit
  account, balance или owned object;
- save/load и compact/materialize сохраняют pending split continuation, а strict persistence
  validation отклоняет malformed pending household references;
- legacy topology-less `MoveHome` остаётся совместимым на envelope boundary, но при runtime
  завершается `UnsupportedTransition` без mutation и не принимается autonomous policy.

### Changed production surfaces

- `crates/simulation/src/household.rs` — request/error types, split/home mutation and validation;
- `crates/simulation/src/population.rs` — `SplitHousehold`, strict event validation and typed failure mapping;
- `crates/simulation/src/policy.rs` — household stage mapping excludes legacy `MoveHome`;
- `crates/persistence/src/save.rs` and `crates/persistence/src/compacted.rs` — strict population validation with topology facts;
- `crates/persistence/src/lib.rs` — import surface cleanup.

### Test surfaces

- simulation household/population regressions cover split/move atomicity, stale topology, capacity, idempotency and legacy rejection;
- persistence save/compaction regressions cover pending split continuation and malformed member rejection.

### Evidence and unverified surfaces

Focused corrective tests: population 21/21, persistence save 25/25, compaction 19/19.
Quality: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, and final `cargo test --workspace` all passed. Final workspace counts include simulation 104, persistence 59, app 10, performance 4, navigation 18, autonomy 14, presentation 5, world 3 and asset adapter 3, with integration/doc-tests passing.

This evidence does not establish production-scale household throughput, GUI authority, concurrent writer safety, historical reconstruction of applied/failed membership transitions, merge/inheritance/co-ownership semantics or compatibility with arbitrary real-world legacy payloads.
