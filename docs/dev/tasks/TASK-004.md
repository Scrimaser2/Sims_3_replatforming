---
id: TASK-004
title: "Навигация и автономность в доме"
status: done
current_step: done
step_status: completed
updated: 2026-08-14
---

# Цель

Обеспечить перемещение нескольких персонажей по одному дому с резервированием проходов.

## Scope

Navigation crate, navmesh, pathfinding, проходы/двери, reservation, action interruption/recovery и объяснение маршрута.

Не входит: районный streaming и общественные места.

## Acceptance criteria

- Несколько персонажей находят путь к объектам без ручного управления.
- Конфликты проходов разрешаются детерминированно.
- Navigation не требует окна, GPU или real time.

## Основание / зависимости

`PROJECT_PLAN.md`, этап 3. Зависит от TASK-003.

## Проверенное текущее состояние

- `replatform-navigation` содержит только re-export `SimId`; graph, positions, pathfinding и reservations отсутствуют.
- `replatform-world` владеет только `ObjectId`, `WorldObject` и закрытым `WorldObjectKind`; spatial layout и object positions отсутствуют.
- `replatform-simulation` владеет fixed tick 20 Hz, `Sim`, action lifecycle и bounded trace; у `Sim` пока нет spatial position или movement state.
- `replatform-autonomy` создаёт typed plans, но не рассчитывает маршрут и не знает про проходы.
- Workspace headless-compatible и не использует Bevy в simulation/world/autonomy/navigation boundaries; persistence и CI отсутствуют.

## Целевой контракт

### Ownership и dependency direction

```text
world (house layout, cells, portals, object positions)
          ↓
navigation (pathfinding, reservations, route explanation)
          ↓
simulation (Sim movement state, action lifecycle/effects)
```

- `world` владеет immutable topology дома: walkable cells, directed adjacency/portals и позиции объектов.
- `navigation` владеет algorithm state: open/closed search state, route result, reservation table и conflict explanation. Оно читает typed world/simulation snapshots и не мутирует `WorldState` напрямую.
- `simulation` владеет текущей позицией Sim, movement action lifecycle и применением фактического шага только после validated reservation.
- `autonomy` остаётся planner owner-ом: navigation предоставляет route feasibility/cost, но не выбирает motive/goal.
- Dependency direction: `navigation -> world + simulation`; `world` не зависит от navigation/simulation; Bevy, GPU, wall clock, async и global mutable state не вводятся.

### House topology and route model

- MVP использует deterministic graph of `CellId` nodes and `PortalId` edges; topology is bounded to one house and can represent rooms, doors and narrow passages without requiring a renderer.
- Each traversable edge has stable domain ID, endpoints, traversal cost and optional `PortalId`; object positions map `ObjectId` to a cell.
- A route is an ordered sequence of cells/portals with total cost and per-step traversal ticks. Empty route is valid only when origin equals destination.
- A missing cell, closed portal or unreachable target is a typed navigation outcome, not panic.

### Pathfinding

- Use bounded deterministic A* over the immutable house graph; heuristic must be admissible for the chosen edge cost.
- Tie-break order is explicit: lowest `f`, then lowest `g`, then stable `CellId`/`PortalId`; never hash/map iteration order.
- Search has a node-expansion bound and returns `SearchBoundExceeded` separately from `NoRoute`.
- Same topology, origin, target, closed-portal state and seed/input events produce the same route, cost and explanation.

### Reservations and conflicts

- Reservation table is keyed by `(traversable edge, simulation tick)` and stores the owning `SimId`; endpoint occupancy is also reserved for the arrival tick to prevent swap-through conflicts.
- Reservation acquisition is atomic for the complete route prefix being committed; a partial prefix is not published as a successful reservation.
- Conflicting requests are ordered by deterministic priority `(request_tick, SimId, request_sequence)`; winner keeps its reservation, loser receives a typed conflict outcome and may wait/replan.
- Reservations are released on arrival, cancellation or terminal failure. Stale reservations cannot survive beyond their owner’s declared route window.
- This task uses bounded retry/replan attempts; exhaustion yields `ReservationBlocked` and an explainable interruption/failure for simulation.

### Simulation integration and interruption

- Navigation does not teleport Sims or apply gameplay effects. Simulation advances at most one reserved route step per tick and emits movement events into the existing bounded trace.
- If a portal closes, a reservation is lost, or the next step becomes invalid, the movement action becomes `Interrupted`, preserves the current cell, releases the unconsumed suffix, and requests bounded replan.
- Permanent no-route/search-bound/reservation exhaustion becomes `Failed` without applying the target interaction effect; successful arrival completes the movement prerequisite and lets the existing action queue continue.
- Replanning is deterministic and uses the same snapshot tick; no wall-clock timeout is part of correctness.

### Diagnostics

`RouteExplanation` contains request Sim/object IDs, origin/target cells, selected route, total cost, expanded-node count, reservation conflicts, replans and typed rejection reason. It is written to `SimulationTrace` through bounded events without making the trace the source of truth.

## Acceptance criteria

- Two or more Sims in one deterministic house graph find routes to reachable object cells without manual input.
- A* returns the same route and cost for the same snapshot and tie-break inputs.
- Two Sims competing for one narrow portal receive deterministic, non-overlapping reservations; the loser waits/replans or fails with an explanation.
- Closed/unreachable portal and search-bound cases return typed outcomes without panic or teleportation.
- Movement interruption preserves the current cell, releases stale reservations and recovers through bounded replan; permanent failure does not apply object effects.
- A headless scenario demonstrates two Sims reaching different objects through shared passages and emits route/reservation explanation events.

## Verification plan

- Unit tests for graph adjacency, admissible heuristic, A* shortest route, stable tie-break and bounded search.
- Unit tests for object-to-cell lookup, missing/closed portal and unreachable target outcomes.
- Reservation tests for same-edge conflict, opposite-direction swap conflict, deterministic priority, atomic prefix acquisition and release after arrival/failure.
- Integration test with two Sims and one house graph: route planning, conflict resolution, movement steps, interruption/replan and final arrival state.
- Replay test: identical topology/initial positions/requests/seed produce equal routes, reservation trace and replay hash.
- No GUI, GPU, real-time clock, persistence or multi-house streaming runtime is required for TASK-004.

## Scope ledger

| Seam / path | Status | Evidence / reason |
| --- | --- | --- |
| `crates/world/src/**` | covered | Add house topology, cells/portals and object-position contract |
| `crates/navigation/src/**` | covered | Add A*, route result/explanation and reservation table |
| `crates/simulation/src/**` | covered | Add Sim movement state and validated movement-step integration |
| `crates/autonomy/src/**` | narrow integration | Consume route feasibility only; no new goal logic |
| `crates/app/src/bin/headless.rs` | covered | Add two-Sim headless navigation scenario |
| `crates/presentation/**` | out of batch | No GUI/runtime dependency |
| district streaming / public spaces | out of batch | TASK-005 |
| persistence / saves | out of batch | TASK-007 |
| social / emotions | out of batch | TASK-006 |

## Архитектурная рекомендация

Для TASK-004 принять explicit cell/portal graph как MVP topology и держать reservation logic в `navigation`. Grid-only navigation проще для прототипа, но плохо выражает двери и узкие проходы; renderer-owned navmesh нарушит headless/dependency boundary. Graph contract остаётся обратимым: позднее world может построить его из navmesh или streaming data без изменения reservation API.

## Open decisions

- Точный формат storage graph: компактные `Vec` adjacency для MVP или отдельный spatial index; текущая рекомендация — sorted `Vec`/adjacency без hash-dependent ordering.
- Единицы traversal cost/ticks и допустимый node-expansion bound.
- Максимальное число replans и приоритет fairness после многократного проигрыша.
- Нужно ли в TASK-004 резервировать только portals или также все cell occupancy slots; текущая рекомендация — оба для предотвращения swap-through.
- Точный способ связать `ObjectId` с cell position для movable objects.

## Результат spec

Spec завершена: зафиксированы verified current state, world/navigation/simulation ownership, deterministic A* contract, reservation/conflict semantics, interruption/replan behavior, diagnostics, Scope Ledger и verification plan. Product code и tests не изменялись.

## Результат docs

TASK-004 реализует headless cell/portal navigation для одного дома:

- `world` владеет `CellId`, `PortalId`, topology и object-to-cell mapping;
- `navigation` реализует bounded deterministic A*, typed route failures, traversal-duration reservations, endpoint occupancy, deterministic priority и bounded replan;
- `simulation` владеет Sim positions, movement state, action lifecycle и bounded trace;
- `app` содержит headless two-Sim scenario без renderer/GPU/real-time dependency.

Verified evidence:

- `cargo fmt --all -- --check` — успешно;
- `cargo clippy --workspace --all-targets -- -D warnings` — успешно;
- `cargo test --workspace` — успешно: autonomy 7, navigation 16, simulation 13, world 1; doc tests без failures;
- `cargo run -p replatform-app --bin replatform-headless` — успешно, simulation завершает day loop и печатает replay hash;
- regression coverage включает multi-tick traversal, portal invalidation, three replan attempts, terminal failure without movement, origin mismatch, malformed direct `try_reserve` и explicit `ActionId` ownership.

Unverified / residual risks:

- GUI/presentation runtime не запускался; TASK-004 проверяет headless boundary.
- Persistence, CI, multi-house streaming и real-time scheduling не входят в scope.
- Headless orchestration вызывает reserved movement напрямую; полноценное подключение navigation movement к общему `Scheduler` остаётся следующим integration concern.
- Replay hash проверен существующим bounded trace mechanism, но отдельный identical two-Sim navigation replay test не добавлялся.

Документация отражает фактически выполненные проверки и не утверждает production/runtime deployment readiness.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-14 | Зафиксированы graph topology, deterministic A*, reservations, movement lifecycle, conflict outcomes и verification plan |
| impl | - [x] | completed | 2026-08-14 | Direct try_reserve теперь возвращает InvalidRoute для malformed RoutePlan; fmt/check успешны, тесты отложены на test |
| test | - [x] | completed | 2026-08-14 | Navigation 16/16, simulation 13/13 и workspace tests passed; direct try_reserve malformed RoutePlan regression добавлен |
| review | - [x] | completed | 2026-08-14 | PASS: direct try_reserve validation, ActionId ownership и regression coverage подтверждены; focused/workspace tests passed |

## Результат review

Вердикт: PASS.

Последний finding закрыт: `ReservationTable::try_reserve` валидирует shape публичного `RoutePlan` до indexing и возвращает `InvalidRoute`. Action interruption/recovery привязан к explicit `ActionId`, а malformed route и unrelated running action покрыты regression tests.

Проверенные evidence: Navigation 16/16, Simulation 13/13, `cargo test --workspace` — успешно. Новых blocking findings по текущему scope не найдено.

Вердикт: CHANGES REQUESTED.

1. **[P1] Direct `ReservationTable::try_reserve` всё ещё может panic на malformed public `RoutePlan`.** Validation добавлена только в `start_reserved_movement` (`crates/navigation/src/lib.rs:474-484`), но сам публичный `try_reserve` сразу индексирует `route.cells[index + 1]` и `route.traversal_ticks[index]` (`crates/navigation/src/lib.rs:321-353`). Caller, использующий reservation API напрямую — включая уже существующие tests/будущий orchestration — обходит защиту и получает panic вместо `InvalidRoute`. Проверка формы route должна находиться внутри `try_reserve` либо API должен сделать эту функцию непубличной.

Положительно: orchestration boundary теперь защищён, ActionId ownership покрыт regression test, focused и workspace tests проходят. Direct reservation boundary остаётся непроверенным на malformed input.

Вердикт: CHANGES REQUESTED.

1. **[P1] Публичный `RoutePlan` не валидируется перед indexing и может вызвать panic.** `RoutePlan` и его `cells`, `portals`, `traversal_ticks` публичны, а `ReservationTable::try_reserve` без проверки обращается к `route.cells[index + 1]` и `route.traversal_ticks[index]` (`crates/navigation/src/lib.rs:47-53`, `326-352`). Любой caller с несовпадающими длинами vectors получает panic вместо typed navigation failure; это нарушает контракт «invalid route — typed outcome, not panic».
2. **[P1] Preemption/replan прерывает первый running action, а не связанный movement action.** `start_reserved_movement` и invalidation вызывают `interrupt_current_action(world, sim_id, ...)` без `ActionId` (`crates/navigation/src/lib.rs:495-497`, `544-545`). Если у Sim выполняется другой action, navigation пометит его `Interrupted`; при этом movement не содержит action identity и не гарантирует, что interruption/recovery относится к правильному действию. Это может остановить gameplay effect, не связанный с проходом.

Положительно: origin mismatch теперь не телепортирует Sim, retry loop выполняет три попытки, counters отражают preemption/replan state, а focused и workspace tests проходят. Эти тесты не проверяют malformed public `RoutePlan` и конкуренцию movement с независимым running action.

Вердикт: CHANGES REQUESTED.

1. **[P1] `begin_movement` может телепортировать Sim к origin маршрута.** `start_reserved_movement` передаёт `route.cells` в `simulation::begin_movement`, а тот без проверки текущей позиции записывает `route[0]` в `sim_positions` (`crates/navigation/src/lib.rs`, `crates/simulation/src/lib.rs`). Если request origin отличается от фактической cell либо позиция отсутствует, успешная reservation превращается в teleport, нарушая simulation integration contract и acceptance «без teleportation». Нужно отклонять mismatch typed outcome или явно разрешать только initial placement вне movement path.
2. **[P1] Bounded replan фактически завершается после первой неудачной попытки поиска.** При invalidation код допускает до `MAX_REPLAN_ATTEMPTS`, но после одного `find_route` с `NoRoute` сразу вызывает `fail_interrupted_action` и пишет `movement_replan_exhausted` (`crates/navigation/src/lib.rs`). Последующие попытки не выполняются, поэтому заявленный bounded retry/replan semantics не соответствует фактическому lifecycle; временно закрытый/конфликтующий маршрут преждевременно становится terminal failure.
3. **[P2] Diagnostics counters не отражают фактический lifecycle.** `RouteExplanation.replans` и `reservation_conflicts` инициализируются нулём и не обновляются при replan/preemption; `trace_route` поэтому пишет `route_replans=0` и `route_conflicts=0`, даже когда отдельные `movement_replanned`/`reservation_preempted` events уже произошли (`crates/navigation/src/lib.rs`). Replay/debug consumers получают противоречивое объяснение маршрута.

Положительно: reservation windows учитывают traversal duration, focused tests покрывают multi-tick wait, alternative replan/recovery и no-route terminal failure, а workspace tests проходят. Эти тесты не проверяют origin mismatch, повторные попытки после временной неудачи и согласованность counters с trace events.

Вердикт: CHANGES REQUESTED.

1. **[P1] Reservation schedule игнорирует `Portal::traversal_ticks`.** В `ReservationTable::try_reserve` каждый следующий portal резервируется на `start_tick + index`, а `advance_reserved_movement` переводит Sim на следующую cell через один вызов независимо от `traversal_ticks` (`crates/navigation/src/lib.rs:275-313`, `439-474`). Для portal с cost/traversal duration больше одного tick Sim прибывает раньше заявленного времени, а следующий переход может начаться до завершения предыдущего. Это нарушает route model и fixed-tick movement semantics.
2. **[P1] Replan не реализован как bounded recovery flow.** При invalidation код освобождает reservations, помечает текущий action `Interrupted` и пишет `movement_replan_requested`, но не создаёт новый `RouteRequest`, не считает попытки и не вызывает `recover_interrupted_action`/`Failed` после exhaustion (`crates/navigation/src/lib.rs:459-468`, `crates/simulation/src/lib.rs:401-421`). Тест подтверждает только сигнал, поэтому acceptance «recovers through bounded replan» остаётся незакрытым.
3. **[P2] `RouteExplanation` не соответствует diagnostics contract.** Тип содержит Sim/cells/portals/cost/expanded nodes/failure, но не содержит `ObjectId`, reservation conflicts или replan count; `trace_route` также пишет только expanded/selected/failed events (`crates/navigation/src/lib.rs:29-39`, `477-515`). При конфликте/вытеснении trace получает отдельный event, но не связывает его с объяснением маршрута и числом replans, что ограничивает replay/debug evidence.

Положительно: regression tests закрывают закрытие портала, сохранение текущей клетки, interruption action, освобождение reservations и typed failure trace; focused и workspace tests проходят. Эти тесты не проверяют traversal duration и фактический bounded replan/recovery.

Вердикт: CHANGES REQUESTED.

1. **[P1] Tick advance не проверяет актуальность прохода и reservation.** `advance_reserved_movement` делегирует шаг в `simulation::advance_movement`, который просто переносит Sim на следующую cell (`crates/navigation/src/lib.rs`, `crates/simulation/src/lib.rs`). Перед переходом не проверяются `Portal::open`, соответствующая reservation на текущий tick или потеря reservation. Поэтому после закрытия портала либо удаления reservation route всё ещё пересекается, что нарушает interruption contract и может привести к недетерминированному stale movement.
2. **[P1] Interruption не интегрирована с action lifecycle и bounded replan.** `interrupt_movement` удаляет только `WorldState.movements` и пишет `movement_interrupted`; `ActionStatus::Interrupted` для активного действия не устанавливается, suffix reservation не связывается с action, а replan/wait/failure outcome не запрашивается. Preemption теперь возвращает `preempted` и уведомляет текущий movement owner, но recovery semantics из spec остаётся невыполненной.
3. **[P2] Navigation failure/conflict diagnostics не полностью записываются в `SimulationTrace`.** `start_reserved_movement` вызывает `trace_route` только после успешного reserve и `begin_movement`; ошибки `find_route`, `ReservationBlocked` и результаты preemption при отказе не получают соответствующих route/reservation events. `RouteExplanation` как значение возвращается, но не обеспечивает требуемую explainable failure/replan историю и не попадает в replay trace для этих веток.

Положительно: reverse-cost admissible heuristic, stable PortalId ordering, deterministic priority-aware preemption, endpoint occupancy, typed failures, tick-step completion/release и preempted-owner interruption покрыты focused tests; workspace tests проходят. Эти проверки не доказывают portal/reservation validation на каждом tick, action recovery/replan и diagnostics для failure/conflict веток.

Для перехода к `quality` необходим отдельный impl/test цикл, закрывающий перечисленные findings.

Вердикт: CHANGES REQUESTED.

1. **[P1] Movement integration всё ещё демонстрационная, а не tick-driven.** В `crates/app/src/bin/headless.rs:65-67` все клетки маршрута применяются через последовательные `set_sim_position` вызовы до scheduler loop; нет movement action, проверки reservation на каждый tick, release после прибытия или bounded replan при закрытии портала/потере reservation. Acceptance про фактическое перемещение нескольких Sims и interruption/recovery semantics не закрыт runtime path-ом.
2. **[P1] Reservation preemption оставляет прежнего владельца без recovery outcome.** `ReservationTable::try_reserve` может удалить конфликтующие reservations более низкого приоритета (`crates/navigation/src/lib.rs:308-333`), но не возвращает вытесненных `SimId`, не переводит их action в `Interrupted`/`Failed`, не эмитит event и не инициирует replan. Их запланированный route становится stale при сохранённом simulation state.
3. **[P2] Route diagnostics не интегрированы с bounded `SimulationTrace`.** `RouteExplanation` возвращается из `find_route`, но navigation API и headless path не записывают route selection, expansion, reservation conflict или failure events в `SimulationTrace`; trace остаётся слепым к navigation decisions, а replay hash не учитывает их.

Положительно: reverse-cost admissible heuristic, stable PortalId ordering, priority-aware preemption, endpoint occupancy, typed failures и owner-scoped position updates покрыты focused tests; workspace tests проходят. Эти tests не доказывают tick-driven movement, stale-owner recovery или route trace integration.

Вердикт: CHANGES REQUESTED.

1. **[P1] Navigation не интегрирована с movement lifecycle simulation.** `WorldState.sim_positions` (`crates/simulation/src/lib.rs:53-61`) нигде не обновляется, `navigation` предоставляет только чистый `find_route`/`ReservationTable`, а `crates/app/src/bin/headless.rs` не содержит house/two-Sim navigation scenario. В результате acceptance «несколько персонажей перемещаются без ручного управления» и interruption/replan semantics из spec не проверяются runtime path-ом: маршрут можно вычислить, но Sim фактически не движется и action/effect lifecycle не связан с reservation loss.
2. **[P1] Deterministic reservation priority не реализована.** `RouteRequest` содержит `request_tick`/`request_sequence`, но `ReservationTable::try_reserve` (`crates/navigation/src/lib.rs:204-237`) их не принимает и не сравнивает; winner определяется порядком вызовов. При одинаковом snapshot два клиента, вызванные в разном порядке, получают разные результаты, нарушая explicit priority `(request_tick, SimId, request_sequence)`.
3. **[P2] `find_route` заявлен как A*, но фактически является Dijkstra.** `OpenNode.estimate` всегда равен `next_cost` (`crates/navigation/src/lib.rs:119-123`), heuristic от target отсутствует. Это сохраняет shortest-path behavior на текущих тестах, но не выполняет bounded A* contract и может расширять существенно больше узлов на house graph.
4. **[P2] Reservation table не резервирует endpoint occupancy.** Она проверяет только `(portal_id, tick)` (`crates/navigation/src/lib.rs:221-227`). Два разных портала, ведущих в одну cell в один tick, могут быть зарезервированы одновременно, хотя spec требует occupancy reservation для предотвращения collision/swap-through.
5. **[P2] Tie-break зависит от порядка `HouseLayout.portals`.** `cell_neighbors` (`crates/world/src/lib.rs:42-47`) возвращает portals в порядке исходного `Vec`, а search не сортирует равные candidates по `PortalId`; перестановка topology input может изменить выбранный равностоимостный маршрут.

Положительно: typed route failures, bounded expansion guard, shortest-cost path на покрытом графе, opposite-direction conflict и atomic reservation/release имеют focused tests; workspace tests проходят. Эти проверки не закрывают перечисленные integration/priority/occupancy gaps.
| quality | - [x] | completed | 2026-08-14 | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` и `cargo test --workspace` успешно |
| docs | - [x] | completed | 2026-08-14 | Зафиксированы implementation summary, verified commands, test evidence, unverified surfaces и residual risks |
| done | - [x] | completed | 2026-08-14 | TASK-004 закрыта после успешных review, quality и docs; residual risks зафиксированы |
