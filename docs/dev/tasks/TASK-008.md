---
id: TASK-008
title: "Visual vertical slice"
status: done
current_step: done
step_status: completed
updated: 2026-08-15
---

# Цель

Собрать цельный визуальный vertical slice поверх независимой simulation.

## Проверенное текущее состояние

- `crates/simulation` остаётся renderer-independent; canonical `WorldState`, `SimulationContext`, fixed 20 Hz scheduler и deterministic trace принадлежат domain/runtime crates.
- `crates/presentation/src/lib.rs` запускает `run_demo(SimulationSeed(42), TICKS_PER_DAY)`, сохраняет только `DemoSummary` и создаёт Bevy `Camera2d` с одним текстовым debug overlay. World objects, Sims, actions, district и streaming в presentation entities не проецируются.
- `crates/app/src/bin/presentation.rs` — тонкая entrypoint-обёртка над `replatform_presentation::run`; headless entrypoint существует отдельно и не зависит от окна/GPU.
- `Cargo.toml` использует Bevy `0.15` из workspace; presentation crate зависит от Bevy, simulation и tracing. Отдельной asset pipeline, renderer abstraction, presentation snapshot или GUI test harness нет.
- Headless smoke-run и workspace quality checks пройдены; presentation GUI фактически не запускался в текущем verified evidence.

## Scope

Минимальный играбельный 2D vertical slice поверх существующей simulation:

- typed presentation projection для district/house, Sims, world objects и текущих action/motive states;
- Bevy scene с камерой, базовыми placeholder visuals, selection/focus и readable HUD/debug overlay;
- синхронизация presentation projection с simulation ticks без передачи `bevy::Entity` в domain state;
- визуальное отображение минимум одного автономного сценария: Sim → объект → action → изменение motive;
- deterministic/headless parity evidence: renderer не меняет canonical simulation result;
- минимальные lighting/material/animation hooks только в объёме, необходимом для цельного slice.

Не входит в текущий batch: production-grade art/assets, полноценный 3D renderer, skeletal animation graph, spatial audio, editor/build mode, network/cloud rendering, asset compatibility research, GPU performance optimization и production crash recovery.

## Acceptance criteria

- Simulation может работать без presentation и даёт тот же `WorldState`/replay hash для одинакового seed и input sequence.
- Presentation визуализирует district/house, минимум одного Sim, world object, текущую action/status и motive HUD через typed projection.
- Один автономный scenario path наблюдаем end-to-end: action state меняется в соответствии с simulation, а motive отражает canonical state.
- Presentation entities и camera/UI state не становятся source of truth и не сериализуются в persistence payload.
- Streaming projection показывает loaded/residency intent и не вызывает domain mutation напрямую из render/update systems.
- Presentation update не нарушает fixed tick ordering и не добавляет random/wall-clock decisions в simulation.
- Headless verification и presentation smoke evidence фиксируют одинаковый simulation result; GUI-only surfaces явно отмечены как runtime evidence, а не как unit-test proof.

## Основание / зависимости

`PROJECT_PLAN.md`, этап 7. Зависит от TASK-005; частично использует TASK-002.

## Архитектурный контракт

- `simulation`, `world`, `autonomy`, `navigation` остаются владельцами canonical state и invariants; presentation только читает snapshot/projection inputs и отправляет typed user intent через существующую boundary.
- Bevy `Entity`, `Component`, `Handle<Asset>` и camera/UI resources не пересекают persistence/domain contracts.
- Rendering systems не вызывают planner/social/navigation mutations напрямую; orchestration выполняется application/presentation adapter boundary.
- Projection обновляется по fixed simulation tick или по явно versioned snapshot; frame rate не меняет simulation ordering.
- Asset loading, GPU resources и window lifecycle принадлежат `presentation`; при их недоступности headless simulation остаётся работоспособной.

## Открытые решения

- 2D orthographic MVP или минимальная 3D сцена; для этого batch рекомендуется 2D, так как текущая presentation уже использует `Camera2d`.
- Placeholder primitives или checked-in разрешённые assets; production art переносится за пределы TASK-008.
- User input scope: только selection/focus и pause/step либо полноценное управление action intent.
- Формат presentation projection: read-only typed view model в `presentation` или сериализуемый snapshot из domain adapter.
- GUI smoke strategy: manual launch evidence, Bevy app test harness или оба варианта.

## Verification plan

- Unit tests for projection mapping: stable Sim/object IDs, action/status/motive values, district/streaming residency and no mutation of canonical state.
- Headless parity test comparing uninterrupted simulation with the same simulation driven without presentation.
- Presentation smoke test or documented manual run proving window/camera/HUD/scene startup; GUI result не выдавать за headless behavioral proof.
- Workspace `fmt`, `clippy`, tests and headless smoke-run via repository-defined quality workflow.
- Review surfaces: dependency direction, Bevy lifecycle, asset/window failure, frame-vs-tick ordering, entity identity leakage and streaming ownership.

## Scope ledger

| Seam / path | Status | Evidence / reason |
| --- | --- | --- |
| `crates/simulation/src/**` | read-only integration | Canonical fixed-tick state and deterministic replay must remain unchanged |
| `crates/world/src/**` | read-only integration | District, objects and streaming intent are projected into scene |
| `crates/navigation/**` | thin adapter | Presentation may display movement/residency; reservation mutation remains domain-owned |
| `crates/autonomy/**` | thin adapter | Display current decision/action explanation; planner remains headless-owned |
| `crates/presentation/**` | primary implementation target | Bevy scene, projection, camera, UI and lifecycle |
| `crates/app/**` | entrypoint integration | Keep presentation and headless launch paths separate |
| assets/audio/production pipeline | deferred | Not required for minimal verified vertical slice |
| persistence, Bevy entities, cloud/network, asset compatibility | out of batch | Explicit boundary and TASK-009/deferred scope |

## Результат spec

Зафиксирован минимальный 2D presentation vertical slice поверх текущей renderer-independent simulation: typed projection, district/Sim/object/action HUD, fixed-tick parity, bounded Bevy ownership и GUI/headless evidence boundaries. Production art, 3D/audio/editor/network и asset compatibility явно deferred.

## Результат impl

- `replatform-presentation` получил typed `PresentationSnapshot`/projection для Sims, motives, action status, objects и optional district/streaming summary;
- Bevy scene теперь создаёт orthographic camera, placeholder house/object/Sim visuals и HUD с tick, hunger, action и replay hash;
- presentation владеет отдельным `PresentationSimulation` adapter, который advances canonical simulation on `FixedUpdate`, а projection/UI systems только читают его state;
- `PresentationSim`/`PresentationObject` содержат presentation-only identity; Bevy entities не попадают в domain/persistence types;
- presentation crate явно зависит от `replatform-world`; runtime задаёт `Time::<Fixed>::from_hz(20.0)` и хранит district/streaming projection inputs; `cargo fmt --all` и `cargo check --workspace` прошли.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-15 | Зафиксированы current presentation seams, minimal 2D slice contract, ownership boundaries, open decisions, acceptance criteria, verification plan и Scope Ledger |
| impl | - [x] | completed | 2026-08-15 | Исправлены конфликтующие Bevy queries через disjoint filters и убран duplicate tracing subscriber из presentation entrypoint; fmt/check и presentation tests прошли |
| test | - [x] | completed | 2026-08-15 | Добавлен B0001 regression test для disjoint queries; presentation 5 тестов, workspace 69 unit-тестов и headless smoke-run прошли; GUI launch ограничен отсутствием GPU |
| review | - [x] | completed | 2026-08-15 | Disjoint Bevy queries, B0001 regression coverage и single subscriber entrypoint подтверждены; новых findings нет |
| quality | - [x] | completed | 2026-08-15 | fmt check, clippy `-D warnings`, workspace tests и headless smoke-run прошли; GUI launch остаётся GPU-limited |
| docs | - [x] | completed | 2026-08-15 | Зафиксированы runtime incident B0001, исправление subscriber/query ownership, quality evidence и GPU-limited residual risk |
| done | - [x] | completed | 2026-08-15 | TASK-008 закрыта после прохождения spec, impl, test, review, quality и docs; GUI GPU limitation зафиксирована как residual risk |

## Результат docs

Зафиксирован runtime incident при запуске presentation:

- Bevy `B0001` возникал из-за двух mutable `Transform` queries без disjoint filters в `sync_entity_positions`; исправлено через `Without<PresentationObject>` и `Without<PresentationSim>`;
- duplicate tracing subscriber warning устранён удалением отдельной инициализации `tracing_subscriber` из presentation entrypoint; Bevy остаётся владельцем GUI logging;
- добавлен regression-тест инициализации entity sync, который предотвращает повторение query access panic;
- quality evidence: fmt check, clippy с `-D warnings`, workspace tests (69 unit-тестов), doc-тесты и headless smoke-run прошли;
- GUI runtime smoke в текущем окружении не завершён из-за отсутствия GPU (`Unable to find a GPU`), поэтому отсутствие GPU отмечено как residual environment risk, а не как дефект headless simulation.

## Результат review

Review завершён с findings; переход к quality не рекомендован:

## Результат текущего review

Runtime launch fix review завершён без новых findings. GUI smoke остаётся непроверенным из-за отсутствия GPU в текущем окружении.

1. **[P1] Presentation simulation не зафиксирована на 20 Hz.** `PresentationSimulation` advances canonical scheduler из Bevy `FixedUpdate`, но `App` не вставляет `Time::<Fixed>::from_hz(20.0)` (`crates/presentation/src/lib.rs:127-142`). Частота `FixedUpdate` остаётся конфигурацией Bevy и не подтверждает repository invariant `TICKS_PER_SECOND = 20`; runtime presentation может обработать другое число simulation ticks за единицу времени. Нужна явная fixed timestep configuration и regression/evidence для tick cadence.

2. **[P2] District/streaming projection не подключена к presentation runtime.** `project` умеет принимать district/streaming, но `run` и каждый `refresh_projection` передают `None, None` (`crates/presentation/src/lib.rs:125,174-179`). Поэтому запущенная сцена не показывает loaded/residency intent и не выполняет acceptance criterion streaming projection; покрыт только isolated unit fixture. Нужен runtime-owned snapshot/input для district и streaming либо явное narrowing scope.

## Результат повторного review

Fixed timestep теперь явно задан на 20 Hz, а district/streaming inputs подключены к runtime projection. Остался один P2:

1. **[P2] Entity transforms не следуют canonical position projection.** `sync_entity_positions` вычисляет координаты только из порядкового индекса Sim/object (`crates/presentation/src/lib.rs:253-280`), игнорируя `SimProjection.position` и district object locations. При изменении canonical movement presentation entity останется на прежнем fixture slot; snapshot/HUD обновятся, но spatial visual state будет устаревшим. Нужен deterministic mapping `CellId`/`WorldLocation` → scene coordinates и regression test на movement projection.

## Результат текущего review

Review завершён без новых findings. Fixed 20 Hz cadence, runtime district/streaming projection и canonical spatial transform mapping подтверждены кодом и тестами. GUI launch остаётся непроверенным runtime surface.
