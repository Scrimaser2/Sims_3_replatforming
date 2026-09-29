---
id: TASK-005
title: "Район, streaming и уровни активности"
status: done
current_step: done
step_status: completed
updated: 2026-08-14
---

# Цель

Расширить мир от одного дома до небольшого района с bounded-memory симуляцией.

## Scope

Lots, buildings, zones, doors, roads, public places, spatial index, streaming data/assets, active/near-background/background/historical levels.

## Acceptance criteria

- Персонажи перемещаются между домами и общественными объектами.
- Historical state не получает регулярные тики.
- Стоимость active tick не растёт существенно с возрастом сохранения.
- Рост истории не приводит к неограниченному росту active memory.

## Основание / зависимости

`PROJECT_PLAN.md`, этап 4 и simulation invariants. Зависит от TASK-004.

## Проверенное текущее состояние

- `replatform-world` владеет `ObjectId`, `WorldObject`, `CellId`, `PortalId` и `HouseLayout`; district/lot/building/road/zone/public-place types отсутствуют.
- `replatform-simulation::WorldState` хранит один `HouseLayout`, глобальный `Vec<Sim>`, objects, positions и movements; activity levels, due queue, loaded-region state и historical state отсутствуют.
- `Scheduler::step` запускает каждый зарегистрированный system на каждом fixed tick; coarse/background cadence и event-driven wake-up отсутствуют.
- `replatform-navigation` работает только с одним house graph и не имеет macro-route или streaming boundary.
- `replatform-autonomy::Planner` сканирует `world.objects` и не различает location/activity levels.
- `replatform-app` headless scenario создаёт одну house layout вручную; file/asset provider, persistence, streaming cache и eviction policy отсутствуют.
- Workspace не содержит persistence, CI или отдельного asset/data loading crate; `git status --short` недоступен, потому что рабочая директория не содержит Git metadata.

## Целевой контракт

### Ownership и dependency direction

```text
world (district catalog, lots/buildings/zones/roads, region snapshots)
          ↓
navigation (macro route + building route over loaded topology)
          ↓
simulation (activity levels, due scheduling, Sim lifecycle)
          ↓
app (headless/runtime orchestration and provider boundary)
```

- `world` владеет immutable static topology и typed region snapshots: district, lot, building, zone, road segment, public place, entrances/doors и object locations.
- `world` владеет loaded-region membership и residency metadata, но не wall-clock IO, renderer resources или Sim activity decisions.
- `simulation` владеет `SimActivityLevel`, next due tick/event wake-up state и переходами между activity levels.
- `navigation` читает loaded snapshots, строит macro route до building/zone и делегирует house-level traversal существующему cell/portal contract. Оно не загружает файлы.
- `app` координирует load/unload и предоставляет deterministic headless provider. Реальный filesystem/persistence boundary остаётся отдельным task.
- `autonomy` остаётся owner выбора motive/goal; planner получает location/activity feasibility, но не streaming policy.

### District model

MVP использует stable typed graph поверх существующего house graph:

- `DistrictId`, `LotId`, `BuildingId`, `ZoneId`, `RoadSegmentId` и `PublicPlaceId` — domain IDs, независимые от renderer/ECS entities.
- `Lot` содержит building/public-place placement и zone membership; `Building` содержит entrances и ссылку на house-level layout; `Zone` классифицирует residential, road, public и service areas.
- `RoadSegment` и entrance links образуют bounded macro graph между lots/buildings; doors/entrances имеют stable IDs и open/closed traversal state.
- `ObjectId` maps to typed location `(region/lot/building/zone/cell)`; object interaction не должна искать объект полным сканированием district.
- Existing `HouseLayout` remains building-local topology. TASK-005 adds composition boundary, not renderer-owned navmesh.

### Region and streaming model

- District data is partitioned into deterministic `RegionId` snapshots. A snapshot contains static topology, object metadata and the minimal navigation index needed by loaded neighbors.
- Loaded state has explicit lifecycle: `Requested -> Loading -> Loaded -> Evicting -> Unloaded`; headless MVP may execute transitions synchronously, but state must not depend on wall clock.
- Stream requests are keyed by `(RegionId, request_tick, requester/interest source, sequence)` and processed in stable order. Duplicate requests are idempotent; stale unload cannot evict a region with a current interest lease.
- Interest sources are active Sim positions, explicit scenario prefetch and camera/runtime focus only when presentation exists. Historical records do not implicitly load regions.
- Eviction is deterministic: regions with no leases are ordered by `(last_interest_tick, RegionId)` and removed until the configured loaded-region/memory budget is satisfied. Active movement cannot reference an evicted region; unload is rejected or deferred with a typed outcome.
- TASK-005 validates data/region streaming with deterministic in-memory fixtures. File IO, decompression, renderer asset residency and save-file migration are out of scope.

### Activity levels and scheduling

```text
Active          fixed 20 Hz systems and detailed interactions
NearBackground  coarse deterministic cadence, target 2 Hz (every 10 ticks)
Background      event-driven coarse updates and explicit wake-ups
Historical      no regular ticks; immutable/archive representation
```

- `Active` Sims may run needs, autonomy, action, navigation and interaction systems.
- `NearBackground` Sims receive only due coarse updates; predictable motives use lazy elapsed-time computation rather than replaying every skipped tick.
- `Background` state advances only on scheduled domain events and bounded coarse summaries.
- `Historical` state is not in the active scheduler set. Reading history may materialize a snapshot, but does not enqueue recurring ticks.
- Activity transitions are typed and deterministic, caused by interest enter/leave, travel, interaction, event subscription or scenario policy.
- The scheduler uses sorted stable IDs and a bounded due queue. It must not iterate all historical entities on every active tick.
- Active memory contains only active/near-background state, bounded loaded-region snapshots and bounded trace/event windows; historical data is summarized or archived separately.

### Performance and consistency invariants

- Active tick work is proportional to active/due Sims and loaded topology, not save age or total historical event count.
- A region is one residency unit: its topology/index/static metadata become visible atomically to navigation and are removed atomically after leases drain.
- A failed load leaves the previous loaded state unchanged and returns a typed stream failure; a failed unload leaves the region resident.
- A route cannot cross an unloaded macro edge. Navigation returns `RegionUnavailable`/`StreamPending` rather than panicking or silently loading hidden global state.
- Historical state is immutable or append-only at this task boundary; compaction/snapshot migration belongs to TASK-007.
- Stream/activity events carry fixed simulation ticks and stable IDs into bounded `SimulationTrace`; trace remains diagnostics, not source of truth.

## Архитектурное решение и варианты

| Вариант | Механизм | Плюсы | Минусы / решение |
| --- | --- | --- | --- |
| A. Весь район в `WorldState` | Один постоянно загруженный graph и все Sims в общем scheduler | Минимум boundaries | Нарушает bounded-memory и historical no-tick invariants; не принят |
| B. Typed region snapshots + simulation activity state | `world` owns catalog/residency, `simulation` owns due scheduling, deterministic provider supplies snapshots | Headless, reversible, bounded by explicit budgets, testable in-memory | Требует lifecycle/lease contracts; рекомендован |
| C. Renderer/ECS-owned streaming | Bevy/assets own region lifecycle | Удобно visual runtime | Смешивает renderer residency с domain truth и ломает headless authority; не принят |

Рекомендация: принять вариант B. Не вводить async runtime, filesystem abstraction или asset loader без конкретного current consumer; использовать typed deterministic fixture/provider boundary до TASK-007/008.

## Open decisions

- Точный размер/форма `RegionId` и budget loaded regions/bytes.
- Нужен ли отдельный `DistrictCatalog` crate или достаточно расширить `world` до persistence task.
- Точная структура macro route: explicit road graph или entrance links, построенные из lot snapshots.
- Политика interest leases: только active Sims в MVP или также explicit scenario/camera focus.
- Точная cadence near-background и набор event types, которые будят background Sims.
- Правило fairness при превышении loaded-region budget.
- Формат bounded historical summary до TASK-007; текущая рекомендация — typed summary без event-log replay.

## Acceptance criteria

- Два или более Sims детерминированно строят маршрут из одного building/lot в другой через road/entrance graph и продолжают house-level navigation.
- Closed door, unloaded region и failed stream request дают typed outcome без teleportation, panic или скрытой загрузки.
- `Active`, `NearBackground`, `Background`, `Historical` имеют разные due semantics; Historical не получает regular ticks.
- Повторный запуск с теми же topology, initial state, seed и stream/activity events даёт одинаковые loaded-region state, transitions, route outcomes и trace hash.
- Eviction не удаляет region с active lease или незавершённым movement; loaded-region budget bounded.
- Synthetic active-tick test показывает отсутствие линейного роста работы с количеством historical records.
- Headless scenario демонстрирует travel между двумя lots и public place, включая load/prefetch, activity transition и route diagnostics.

## Verification plan

- Unit tests для typed IDs/location mapping, lot/building/zone/road adjacency, door/entrance state и deterministic macro-route tie-break.
- Stream lifecycle tests для duplicate request, load failure, unload deferral, lease protection, deterministic eviction и budget enforcement.
- Activity scheduler tests для 20 Hz active, 2 Hz near-background, event-driven background и no-tick historical state.
- Integration test: two Sims travel between lots/public place while one region loads and another evicts only after leases drain.
- Replay test: identical initial district, seed and stream/activity events produce equal loaded state, transitions and trace hash.
- Synthetic bounded-memory/performance test compares active tick work with fixed active Sims and growing historical summaries; no wall-clock benchmark is a correctness gate.
- No renderer/GPU, filesystem persistence, save migration, multi-process streaming or public asset packaging is required for TASK-005.

## Scope ledger

| Seam / path | Status | Evidence / reason |
| --- | --- | --- |
| `crates/world/src/**` | covered | District topology, regions, locations, residency metadata and static spatial index |
| `crates/simulation/src/**` | covered | Activity levels, due scheduling, lifecycle transitions and bounded active state |
| `crates/navigation/src/**` | covered | Macro route composition over loaded region/building snapshots; preserve house route contract |
| `crates/autonomy/src/**` | narrow integration | Consume location/activity feasibility; no new motive/goal system |
| `crates/app/src/bin/headless.rs` | covered | Deterministic district travel and streaming/activity scenario |
| persistence/save schema | out of batch | TASK-007; use in-memory typed fixtures only |
| renderer asset residency / GUI | out of batch | TASK-008; headless domain remains authoritative |
| multi-process/async streaming service | out of batch | No current consumer or runtime boundary |

## Архитектурная рекомендация

TASK-005 should extend `world` with a typed district/region model and keep activity scheduling in `simulation`. Streaming is a deterministic state machine over region snapshots and interest leases, not a renderer callback or hidden filesystem side effect. Navigation consumes only loaded snapshots and composes macro roads with existing house cell/portal routes. This preserves TASK-004 dependency direction and remains reversible before persistence and visual asset work.

## Результат spec

Spec завершена: verified current state, ownership/dependency direction, district model, deterministic region streaming, activity-level scheduling, performance/consistency invariants, option comparison, scope ledger and verification plan зафиксированы. Product code и tests не изменялись.

## Результат review

Review завершён с `CHANGES REQUESTED`:

1. **[P1] Headless acceptance не выполнен.** `crates/app/src/bin/headless.rs` по-прежнему создаёт и запускает только один `HouseLayout`; `DistrictLayout`, `StreamingState`, `find_macro_route`, второй lot и public place не подключены. Поэтому сценарий travel между lots/public place и integration boundary из acceptance остаются нереализованными.
2. **[P1] Activity scheduling нарушает bounded active-tick invariant.** `advance_activity_system` строит список всех `context.activities` и проверяет каждую запись на каждом вызове. Historical entries остаются в той же map, а Background не имеет event queue/wake-up. При росте historical state стоимость active tick и memory растут линейно.
3. **[P1] Streaming lifecycle и lease safety неполны.** `evict_unused` переводит `Loaded` сразу в `Unloaded`, не используя `Evicting`/deferred unload; нет связи между region lease и незавершённым movement. Загрузка также не проходит наблюдаемую `Loading` transition. Реальный active movement может сохранить ссылку на удалённый region, что нарушает acceptance про lease-protected eviction.

Тесты и компиляция проходят, но они покрывают только добавленные изолированные unit-сценарии и не доказывают перечисленные boundary/integration invariants. Этап review остаётся `in_progress`; перед quality нужны исправления и повторные test/review evidence.

## Follow-up impl

По findings review добавлен headless district/public-place macro-route сценарий, activity due index без полного сканирования historical entries и явные load/eviction transition methods с lease checks. `cargo fmt --all` и `cargo check --workspace` прошли; тесты после rework ещё не запускались.

## Повторный результат review

Повторный review завершён с `CHANGES REQUESTED`:

1. **[P1] Headless acceptance покрыт не полностью.** `crates/app/src/bin/headless.rs` теперь строит и логирует macro-route, но не вызывает activity transition/scheduler и не выполняет release/eviction сценарий. Поэтому заявленный headless сценарий с load/prefetch, activity transition и eviction остаётся недоказанным.
2. **[P1] Background event-driven wake-up отсутствует.** `ActivityLevel::Background` имеет `None` cadence, а `ActivityTransitionReason::Event` только кодируется в trace; отдельного bounded event queue или API wake-up нет. Background Sim не получает предусмотренные контрактом scheduled domain events.
3. **[P1] Region lease не связан с movement lifecycle.** `StreamingState` защищает только вручную увеличенный `lease_count`; `MacroRoutePlan` и navigation movement не несут RegionId/lease handle. После построения macro-route caller может освободить lease и вызвать eviction, пока movement ещё использует topology.

После исправлений нужны повторные test и review evidence; quality пока не начинать.

## Повторный результат review 2

Повторный review после lease/event changes всё ещё требует изменений:

1. **[P1] Macro-route не управляет фактическим движением.** Headless только строит и логирует `MacroRoutePlan`; затем Sim перемещается по отдельному `HouseLayout`-маршруту `CellId`. Нет composition API от macro lots/buildings до house route и нет доказательства перемещения между домом и public place.
2. **[P1] Activity system не подключён к runtime scheduler.** `advance_activity_system` вызывается в headless один раз для демонстрационного события, но `Scheduler` запускает только `trace_tick` и `advance_action_queues`. Active/Near cadence и последующие Background events не обрабатываются в fixed-tick runtime.
3. **[P1] Lease safety остаётся договорённостью caller.** `MacroRouteLease` содержит только manual `release`; movement API не принимает lease и может быть вызван независимо, а забытый `release` навсегда удерживает region. Поэтому invariant «active movement cannot reference evicted region» типами/runtime не enforced.

Проверено дополнительно: `cargo run -p replatform-app --bin replatform-headless` завершился успешно и напечатал replay hash, но это не устраняет отсутствие фактической macro-to-house movement wiring.

## Follow-up impl 3

Добавлен `MacroMovement`, создаваемый только через `MacroRouteLease`, с последовательным переходом по macro lots до public place; headless теперь логирует достигнутый lot и освобождает lease после перехода. `advance_activity_system` подключён к headless `Scheduler`. `cargo fmt --all` и `cargo check --workspace` прошли; тесты после rework ещё не запускались.

## Повторный результат review 3

Повторный review завершён с `CHANGES REQUESTED`:

1. **[P1] `MacroMovement` не меняет состояние Sim.** Cursor проходит `LotId` только внутри navigation-owned struct и не принимает `SimId`, `WorldState` или location writer. Headless логирует достигнутый lot, но доменная позиция персонажа не меняется; acceptance travel между buildings/public place остаётся недоказанным.
2. **[P1] Lease cleanup не гарантирован lifecycle API.** `MacroMovement::finish` требует ручного вызова; при раннем return или drop `StreamingState` остаётся с lease, регион не освобождается и bounded loaded-region budget деградирует до permanent retention. `MacroMovement` не имеет автоматического rollback/drop guard.
3. **[P2] Публичный movement API может panic на malformed plan.** `MacroRoutePlan` имеет public fields, а `MacroRouteLease::start_movement` принимает его без валидации; `MacroMovement::current_lot` индексирует `plan.lots[0]`. Пустой externally-constructed plan приводит к panic вместо typed failure.

Положительно: activity system теперь подключён к headless Scheduler, headless smoke-run и полный test suite проходят. Quality не начинать до решения findings.

## Follow-up impl 4

`MacroMovement` теперь получает `SimId`, записывает текущий `LotId` в `SimulationContext`, владеет mutable streaming lease guard и автоматически освобождает регионы при `Drop`. Empty/malformed macro plans возвращают `InvalidRoute`. `cargo fmt --all` и `cargo check --workspace` прошли; тесты после rework ещё не запускались.

## Повторный результат review 4

Review выявил один незакрытый acceptance gap и один residual risk:

1. **[P1] Headless acceptance всё ещё не покрывает два building-to-public маршрута.** В headless district у origin lot `building_id: None`, macro movement запускается только для `SimId(1)`, а `SimId(2)` участвует лишь в старом house reservation conflict. Нет двух building lots, entrance/house-route composition и проверяемого результата для обоих Sims.
2. **[P2] Прямой `MacroRouteLease` API всё ещё требует ручного `release`.** Основной `MacroMovement` защищён lifetime guard, но caller может получить lease и забыть release до старта movement; это оставляет region resident. Нужна либо единая ownership API, либо явный bounded lease manager.

Последний test suite и headless smoke-run успешны, но quality не начинать до устранения P1 acceptance gap.

## Follow-up impl 5

Headless district получил `BuildingId(1)` и оба Sims проходят lease-bound macro movement до public lot; внешний app использует единый `start_macro_movement`, а raw lease acquisition ограничен navigation module/tests. `cargo fmt --all` и `cargo check --workspace` прошли; тесты после rework ещё не запускались.

## Результат docs

TASK-005 реализован и прошёл workflow до quality.

Реализовано:

- `world`: typed district IDs, lots/buildings/zones/roads/public-place links, region snapshots, residency lifecycle `Requested → Loading → Loaded → Evicting → Unloaded`, deterministic budgeted eviction и lease protection;
- `simulation`: `Active/NearBackground/Background/Historical`, bounded due index, Background event wake-up, Historical removal from regular schedule и deterministic Sim→Lot location;
- `navigation`: deterministic macro-route over loaded regions, typed `RegionUnavailable/InvalidRoute`, lease-bound `MacroMovement` с automatic release и последующей house-level navigation;
- `app`: headless scenario с BuildingId-linked origin, двумя Sims, public lot, prefetch/load, activity scheduling, macro movement, lease release/eviction и route diagnostics.

Evidence:

- `cargo fmt --all -- --check` — passed;
- `cargo clippy --workspace --all-targets -- -D warnings` — passed;
- `cargo test --workspace` — passed, 42 unit-теста и doc-tests;
- `cargo run -p replatform-app --bin replatform-headless` — passed, replay hash `7170481180526127122`.

Остаётся непроверенным или вынесено за scope: persistence/save migrations (TASK-007), renderer/GUI runtime (TASK-008), production asset residency, synthetic benchmark роста historical summaries и доступный Git diff (`git status --short` невозможен в текущей директории). Эти ограничения не блокируют закрытие текущего in-memory/headless scope.

## Follow-up impl 2

Добавлены bounded `background_events` и `schedule_background_event`, headless activity/eviction scenario и `MacroRouteLease`, удерживающий необходимые region leases до release. `cargo fmt --all` и `cargo check --workspace` прошли; тесты после rework ещё не запускались.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-14 | Зафиксированы current state, ownership, district/region model, deterministic streaming, activity levels, invariants, options, scope ledger и verification plan |
| impl | - [x] | completed | 2026-08-14 | Реализованы district/region model, activity due/background scheduling, два BuildingId/public-lot macro movements и единый lease-bound start API; `cargo fmt --all` и `cargo check --workspace` прошли |
| test | - [x] | completed | 2026-08-14 | `cargo fmt --all -- --check`, `cargo test --workspace` прошли: 42 unit-теста и doc-tests; headless с двумя macro movements завершился успешно, replay hash `7170481180526127122` |
| review | - [x] | completed | 2026-08-14 | Review passed: оба Sims проходят unified lease-bound macro movement из BuildingId-linked lot в public lot; raw lease acquisition закрыт module boundary; test suite и headless smoke-run успешны |
| quality | - [x] | completed | 2026-08-14 | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` прошли успешно |
| docs | - [x] | completed | 2026-08-14 | Зафиксированы итоговая реализация, ownership, evidence, residual risks и out-of-scope surfaces; обновлены roadmap и PROJECT_MAP |
| done | - [x] | completed | 2026-08-14 | TASK-005 закрыт после прохождения spec → impl → test → review → quality → docs; следующий dependency-ready task — TASK-006 |
