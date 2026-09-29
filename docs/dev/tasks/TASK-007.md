---
id: TASK-007
title: "Сохранения и инструменты контента"
status: done
current_step: done
step_status: completed
updated: 2026-08-15
---

# Цель

Сделать состояние мира версионируемым, восстанавливаемым и расширяемым через data-driven content без привязки save-файлов к renderer/ECS.

## Scope

- versioned snapshot serialization для `WorldState`, `SimulationContext`, social state, district/streaming state и активных action queues;
- schema envelope, integrity metadata и явные миграции;
- atomic load с validation до публикации состояния;
- минимальный data-driven registry для world objects и action definitions;
- read-only Sim inspector, decision explanation и bounded event viewer;
- headless save/load/replay evidence.

Не входит: выбор Lua/Rhai/modding language, полноценные CAS/build mode editors, сетевой sync, cloud saves, database backend, production GUI redesign и сохранение renderer entities.

## Проверенное текущее состояние

- Persistence, serialization и migrations в workspace отсутствуют; `Cargo.toml` содержит только текущие domain crates и не содержит serde/format/database dependency.
- `WorldState` владеет Sims, households, objects, topology, positions и movements; `SimulationContext` владеет deterministic RNG, activity queues, Sim→Lot, traits, relationships, emotions и bounded interaction dedup state.
- `DistrictLayout` и `StreamingState` находятся в `world`; navigation leases/reservations содержат runtime ownership и должны восстанавливаться через canonical state либо создаваться заново.
- `SimulationTrace` — bounded diagnostic ring buffer; trace не является source of truth и не хранит полную историю решений.
- `ActionKind`, `WorldObjectKind` и текущие planner definitions частично закрыты Rust enum/const definitions; data-driven extension point ещё отсутствует.
- `DecisionExplanation` и `TraceEvent` уже дают минимальные данные для inspector/event viewer; presentation GUI фактически не проверялся.

## Целевой contract

### Ownership и dependency direction

```text
simulation/world/navigation/autonomy
              ↓ typed snapshots
       persistence + content schemas
              ↓ validated load / registries
          app + inspector/viewer
```

- Domain crates остаются владельцами runtime state и invariants.
- Persistence crate/adapter владеет wire snapshot, schema versions, codecs, migrations и validation orchestration; он не владеет live state и не импортирует Bevy.
- Content registry владеет data definitions, stable content IDs и validation; simulation получает typed runtime definitions/snapshots.
- Load строит candidate state, полностью валидирует его, затем одним commit заменяет live state; частично загруженное состояние не публикуется.
- Save-файл не содержит `bevy::Entity`, raw pointers, runtime leases, locks, channels или platform-specific absolute paths.

### Save envelope and snapshot

Рекомендуемый MVP — versioned binary/structured snapshot behind a codec trait, с human-readable debug export как отдельным инструментом. Формат выбирается на impl после проверки dependency policy; SQLite и моддинг-язык остаются open decisions.

Envelope должен содержать:

- format/schema version и migration source version;
- `SIMULATION_VERSION`, seed и canonical `Tick`;
- payload checksum/integrity metadata;
- world/domain snapshot, district layout and loaded-region residency intent;
- simulation context including social aggregates, bounded queues and RNG state required for deterministic continuation;
- optional diagnostic metadata, не влияющую на domain truth.

Не сохранять как source of truth: bounded trace contents, derived caches, active streaming leases, reservation guards и presentation state. Их нужно либо исключить, либо восстановить детерминированно из canonical snapshot.

### Migration and validation

- Migration chain явная: `vN -> vN+1`; нельзя silently treat unknown version as current.
- Каждая migration pure/deterministic, idempotence policy фиксируется тестом, failures typed (`UnsupportedVersion`, `InvalidPayload`, `MigrationFailed`, `IntegrityFailure`).
- Validation проверяет unique IDs, referential integrity, enum/value ranges, action queue invariants, canonical relationship keys, bounded collections, tick monotonicity и compatibility `simulation_version`.
- Migration/validation errors не мутируют live world/context и не запускают simulation ticks.
- Save/load roundtrip и load-then-continue должны сохранять deterministic result для одинакового seed/input sequence.

### Data-driven content

Минимальный supported path: typed content documents для object definitions и action definitions с stable IDs, schema version, capabilities/effects, validation и deterministic registry ordering.

- Existing Rust built-ins получают adapter в registry, чтобы сохранять текущий behavior.
- Новый object/action fixture добавляется data file + registry validation, без изменения core simulation branch.
- Unknown content IDs fail clearly at load; no silent fallback to unrelated object/action.
- Content definitions не получают mutable access к `WorldState` и не вызывают wall-clock/random outside `SimulationContext`.

### Inspector and event viewer

- Read-only inspector показывает выбранного Sim, motives, current action/status, lot/position, activity level, relationships/emotions и latest decision explanation.
- Event viewer фильтрует bounded `SimulationTrace` по tick, SimId, event kind и severity/diagnostic category.
- Viewer/inspector не меняют simulation state и работают headless через typed snapshot/query API; GUI wiring остаётся thin adapter.

## Architectural options

| Вариант | Механизм | Решение |
| --- | --- | --- |
| A. Separate persistence adapter + typed snapshots | Domain crates export snapshot contract; adapter owns codec/migrations | **Recommended**: сохраняет ownership и позволяет сменить codec без live-state coupling |
| B. `serde` derive на всех live structs | Directly serialize runtime types | Rejected for MVP: протекают runtime caches/leases и ломается migration boundary |
| C. SQLite as canonical save backend | Tables for every domain aggregate | Deferred: useful later for tooling/query, но добавляет schema/transaction surface без текущего consumer |
| D. Event-log-first persistence | Rebuild world from full event history | Rejected: trace bounded and not source of truth; violates snapshot-first invariant |

## Open decisions

- Concrete codec: versioned binary, RON/JSON debug-first или SQLite-backed file.
- Whether RNG state is serialized directly or represented by a deterministic continuation seed/cursor.
- Exact content document schema and whether action definitions remain compatible with current closed `ActionKind`.
- Atomic file write/backup policy and corruption recovery UX.
- Maximum save size and whether historical trace export is a separate artifact.
- Whether inspector is headless CLI/JSON first or receives a thin presentation panel in this task.

## Acceptance criteria

- Save/load roundtrip restores canonical world, simulation, social, district and action state without live-state degradation.
- Load-then-continue with the same inputs produces equal state and replay hash to uninterrupted execution.
- At least one legacy fixture migrates through an explicit versioned migration and invalid/unknown versions fail without mutation.
- Corrupt/incomplete payload is rejected by integrity/validation boundary before commit.
- A new object and action fixture are registered through the supported data-driven path without changing core simulation logic.
- Inspector returns deterministic read-only Sim state and decision explanation; event viewer queries bounded trace without mutating state.
- Save format excludes Bevy entities and runtime-only leases/caches; persistence cost is proportional to snapshot size, not save age or full event history.

## Verification plan

- Snapshot roundtrip tests for world, context, social state, actions, district and streaming intent.
- Deterministic continuation/replay test comparing uninterrupted vs save/load execution.
- Migration fixtures for supported old versions, unknown version and malformed payload.
- Atomicity tests proving failed load leaves target state and trace unchanged.
- Content registry tests for valid new object/action, duplicate/unknown IDs and invalid ranges.
- Inspector/event viewer query tests asserting read-only behavior and deterministic ordering.
- Quality workflow remains repository-defined: fmt, clippy, workspace tests and headless smoke-run.

## Scope ledger

| Seam / path | Status | Evidence / reason |
| --- | --- | --- |
| `crates/simulation/src/**` | covered contract | Canonical runtime state, actions, social state and tick source |
| `crates/world/src/**` | covered contract | Objects, district layout and streaming residency intent |
| `crates/navigation/**` | narrow integration | Persist route/action intent; rebuild transient leases/reservations |
| `crates/autonomy/src/**` | narrow integration | Persist/inspect decision explanation and data-driven action definitions |
| new persistence adapter/crate | implementation target | Codec, snapshots, migrations and atomic load |
| new content registry/fixtures | implementation target | Object/action data-driven path |
| `crates/presentation/**` | thin/optional | Inspector/viewer adapter only if accepted scope requires it |
| Bevy entities, CAS/build mode, cloud/database sync | out of batch | Explicitly deferred |

## Результат spec

Spec завершена: verified current persistence/content boundaries, snapshot ownership, versioned envelope, migration/validation contract, data-driven extension path, inspector/event viewer scope, option matrix, open decisions, acceptance criteria, verification plan и Scope Ledger зафиксированы. Product code и tests не изменялись.

## Результат impl

Реализован MVP adapter boundary:

- новый `replatform-persistence` crate добавлен в workspace;
- `SavePayload`/`SaveEnvelope` сериализуют world/context/district/streaming snapshot в versioned JSON с simulation version, checksum и typed validation errors;
- `restore`/`restore_into_full` валидируют candidate payload и возвращают/применяют полный world/context/district/streaming state атомарно;
- explicit structural `SavePayloadV0 -> SavePayload` migration boundary проверяет legacy checksum и отклоняет неизвестные версии;
- `SimulationContextSnapshot` сохраняет bounded social/activity state и O(1) ChaCha word cursor для deterministic continuation;
- `ContentRegistry` поддерживает stable object/action definitions с duplicate/name/duration validation, built-in adapters и generic data-driven action/effect runtime models; executor применяет effects, проверяет typed targets и публикует bounded typed content events;
- save validation проверяет streaming region references, loaded budget и lease/status invariants; schema version parsing отклоняет значения до narrowing conversion;
- `inspect_sim` и `query_events` дают read-only deterministic inspection поверх domain state и bounded trace;
- core domain types получили serde contracts без зависимости от Bevy.

Evidence impl: `cargo fmt --all -- --check` и `cargo check --workspace` прошли. Executor, validation и content-event API покрыты последующими тестами.

## Результат review

Review завершён с findings; переход к `quality` не рекомендован до устранения следующих проблем:

1. **[P1] District и streaming snapshot теряются при restore.** `snapshot` сохраняет `district` и `streaming`, но `restore` возвращает только `(WorldState, SimulationContext)`, а `restore_into` также применяет только эти два поля (`crates/persistence/src/lib.rs:38-49`, `crates/persistence/src/lib.rs:85-102`). Roundtrip поэтому не восстанавливает заявленное состояние district/streaming, нарушая save/load acceptance. Нужен typed restored state или commit API, который атомарно возвращает/применяет все snapshot components.

2. **[P1] Migration chain отсутствует.** `CURRENT_SCHEMA_VERSION` равен `1`, а `decode` отвергает любую другую версию (`crates/persistence/src/lib.rs:11`, `crates/persistence/src/lib.rs:65-82`). Нет `vN -> vN+1` миграций, legacy fixtures или `MigrationFailed` boundary; старый save не может быть явно обновлён до current schema. Это не выполняет acceptance criterion для старых версий.

3. **[P1] RNG restore масштабируется с числом исторических random draws.** `SimulationContext::from_snapshot` восстанавливает RNG, выполняя `rng.random()` `rng_draws` раз (`crates/simulation/src/lib.rs` snapshot restore), поэтому загрузка старого save может стоить пропорционально возрасту/числу random calls. Это противоречит invariant о стоимости, не растущей с возрастом save. Нужен O(1) state/cursor restore либо явный bounded continuation contract.

4. **[P2] Content registry не подключён к runtime creation path.** `ContentRegistry` регистрирует и валидирует definitions, но simulation/world/autonomy не используют его для создания нового `WorldObject` или `Action`; data file/fixture сам по себе ещё не расширяет runtime behavior. Нужен typed adapter/loader и минимальный integration path для object/action definitions.

Положительно подтверждено: checksum rejection, unknown schema rejection, payload validation до commit, no-mutation при failed restore, JSON roundtrip текущих world/context полей, registry validation и read-only inspector/event queries покрыты тестами. Findings требуют возврата на `impl`, затем `test` и новый `review`.

## Результат повторного review

Новые findings текущего review:

1. **[P1] Legacy `restore_into` silently drops optional snapshot state.** Полный state можно восстановить через `restore`/`restore_into_full`, но публичный `restore_into(world, context, payload)` по-прежнему применяет только world/context и игнорирует district/streaming (`crates/persistence/src/lib.rs:106-115`). Вызов generic restore API поэтому может успешно завершиться с потерей сохранённого состояния. Нужна единая full-state API либо явный typed error/deprecation boundary без silent data loss.

## Результат текущего review

Review завершён с новыми findings; переход к `quality` не рекомендован:

1. **[P1] Validation не выполняет зафиксированные invariants snapshot contract.** `validate` проверяет только Sim map references, relationships на существующие Sims и часть streaming state (`crates/persistence/src/lib.rs:193-250`), но не проверяет action queue invariants, canonical ordering `RelationshipKey`, monotonicity tick и ranges значений. Изменённый save может быть принят, а затем продолжен simulation с невозможным action state, перевёрнутой дублирующей relationship key или некорректными числовыми значениями. Добавить boundary validation и regression fixtures для каждого инварианта, указанного в spec (`docs/dev/tasks/TASK-007.md:67-73`).

2. **[P2] Runtime continuation/replay acceptance не покрыта persistence-тестом.** Текущий тест проверяет только следующий RNG value (`crates/persistence/src/lib.rs:487-498`); fixture использует пустую action queue (`crates/simulation/src/lib.rs:1339-1351`), а uninterrupted vs save/load scheduler execution и replay hash не сравниваются. Поэтому заявленный acceptance criterion load-then-continue остаётся непроверенным. Нужен тест с активной action queue и одинаковой последовательностью scheduler steps до/после save.

3. **[P2] Data-driven trace effect теряет payload marker и связь с исполнителем.** `ActionEffect::TraceMarker(String)` pattern игнорирует строку, а `execute_data_action` пишет constant event name и action ID as value (`crates/persistence/src/lib.rs:357-371`). В результате marker из content definition нельзя найти по имени, а `inspect_sim` фильтрует recent events по `sim_id`, поэтому effect не появляется в inspector конкретного Sim. Нужен стабильный event contract, сохраняющий marker и actor/action association, либо явное ограничение API и тест этого ограничения.

2. **[P1] `v0 -> v1` migration не преобразует legacy schema.** `migrate` десериализует payload уже в текущий `SavePayload` и только переписывает version/checksum (`crates/persistence/src/lib.rs:132-156`). Тест меняет номер версии у current payload, но не проверяет старую структуру/renamed fields/defaults. Нужен отдельный `SavePayloadV0`/legacy fixture и структурная migration function с тестом несовместимого/неполного v0.

3. **[P2] Data-driven action path не расширяет action catalogue.** `ActionDefinition` содержит закрытый `ActionKind`, а `instantiate` создаёт только существующее enum-поведение (`crates/persistence/src/lib.rs:239-252`). Новый data file может переименовать/настроить существующий action, но не добавить новый action behavior без изменения core enum/logic. Нужен generic data-driven action/effect adapter либо explicit narrowing acceptance до registry-only definitions.

Положительно подтверждено: district/streaming full restore, O(1) RNG cursor, checksum/validation, runtime object/action adapters, 57 workspace tests и headless replay проходят. Findings требуют возврата на `impl`, затем `test` и новый `review`.

## Результат повторного review

Новые findings текущего review:

1. **[P2] Generic data-driven effects пока не исполняются runtime.** `ActionDefinition::instantiate` создаёт `DataDrivenAction` с effects, но scheduler/planner/simulation не принимает этот тип и не применяет `TraceMarker`/`RestoreMotive` (`crates/persistence/src/lib.rs:272-312`). Data path теперь расширяет модель данных, но не даёт end-to-end добавления исполняемого action без отдельного runtime executor.

2. **[P2] Streaming state не валидируется относительно district.** `validate` проверяет Sim references и bounded interaction state, но не проверяет, что `StreamingState::regions` ссылается на `DistrictLayout::regions` и что residency/lease invariants согласованы (`crates/persistence/src/lib.rs:192-229`). Повреждённый save с неизвестным region может пройти load validation и упасть позже в navigation.

3. **[P2] Version parsing допускает u16 truncation.** `migrate` получает `schema_version` как `u64`, но сразу приводит к `u16` (`crates/persistence/src/lib.rs:139-143`); значение `65536` превращается в `0` и попадает в v0 migration branch. Неизвестные версии должны отклоняться до narrowing conversion.

Положительно подтверждено: partial restore guard, structural `SavePayloadV0` migration, O(1) RNG cursor, full district/streaming restore, checksum/validation, 58 workspace tests и headless replay проходят. Findings требуют возврата на `impl`, затем `test` и новый `review`.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-15 | Зафиксированы current persistence boundaries, typed snapshot contract, migrations, content registry, inspector/viewer, options, acceptance criteria и Scope Ledger |
| impl | - [x] | completed | 2026-08-15 | Добавлен bounded typed content-event stream с marker/action/Sim association и executor target validation; `cargo fmt --all` и `cargo check --workspace` прошли |
| test | - [x] | completed | 2026-08-15 | Добавлены marker query/inspector и target enforcement regression-тесты; persistence 13 тестов, workspace 64 unit-теста и headless replay прошли |
| review | - [x] | completed | 2026-08-15 | Typed content events, marker query и target enforcement подтверждены; новых findings нет |
| quality | - [x] | completed | 2026-08-15 | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` и headless smoke-run прошли |
| docs | - [x] | completed | 2026-08-15 | Зафиксированы фактический scope, evidence, residual risk и deferred external surfaces |
| done | - [x] | completed | 2026-08-15 | TASK-007 закрыта после прохождения всех workflow stages; quality и evidence зафиксированы |

## Результат текущего review

Финальный review завершён без новых findings. Подтверждены validation boundary, deterministic save/load continuation, typed content events, marker query, inspector integration и target enforcement.

## Результат docs

Зафиксированы фактический scope, evidence, ownership boundaries и residual risk. Вне TASK-007 остаются filesystem adapter, production GUI, cloud/database sync, modding language и полноценная content schema evolution. Непроверенными внешними поверхностями остаются production storage durability, crash-safe atomic file replacement и compatibility с будущими schema versions.
