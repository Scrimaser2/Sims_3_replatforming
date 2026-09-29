---
id: TASK-003
title: "Базовая симуляция и автономные действия"
status: done
current_step: done
step_status: completed
updated: 2026-08-14
---

# Цель

Дать персонажу возможность самостоятельно удовлетворять базовые потребности через цепочки действий.

## Scope

Sim, Household, Motive/Hunger, WorldObject, interaction effects, action queue, Utility AI, GOAP и гибридный planner.

Не входит: междомовые маршруты, социальная модель, сохранения и визуальное качество.

## Acceptance criteria

- Один персонаж самостоятельно ест, спит и использует объекты.
- Поддерживаются автономные цепочки минимум из 3 шагов.
- Прерывание и восстановление действия имеют определённую семантику.
- Решение planner можно объяснить диагностически.

## Основание / зависимости

`PROJECT_PLAN.md`, этап 2. Зависит от TASK-002; требуется архитектурное решение по расширяемости Utility AI + GOAP.

## Проверенное текущее состояние

- `replatform-simulation` содержит `Sim`, `Household`, `WorldState`, fixed tick, scheduler, motives, action lifecycle и bounded trace; object identity/capabilities импортируются из `replatform-world` и re-export-ятся для compatibility.
- `replatform-autonomy` содержит deterministic Utility/GOAP planner, typed action definitions, bounded search и `DecisionExplanation` trace events.
- `replatform-world` владеет `ObjectId`, `WorldObject` и `WorldObjectKind` без зависимости от simulation.
- Focused tests покрывают deterministic spine, motives, action lifecycle, planner, world ownership и headless autonomy flow.
- Persistence, navigation, social systems и GUI presentation не являются источниками истины для этого scope.

## Целевой контракт

### Ownership и dependency direction

```text
simulation (state, motives, actions, effects, lifecycle)
       ↑                  ↑
   autonomy         world objects
 (Utility + GOAP)   (capabilities)
```

- `simulation` владеет `Sim`, `Household`, motive state, `ActionQueue`, action lifecycle и применением effects к `WorldState`.
- `autonomy` читает typed simulation snapshot и возвращает concrete `Decision`/`ActionPlan`; он не мутирует `WorldState` напрямую.
- `world` владеет описанием объектов и их доступных capabilities; конкретная базовая interaction contract должна оставаться headless-compatible.
- Scheduler вызывает planner только в определённых decision points; application of an action/effect выполняется simulation owner-ом.
- Bevy и `bevy::Entity` не пересекают этот контур.
- Traits, generics, `Arc<Mutex<_>>`, async и global mutable state не вводятся без конкретного второго consumer-а.

### Motive model

Использовать существующий lazy-time принцип: `Motive { value, rate, updated_at }`. Для MVP:

- Hunger имеет явно заданный диапазон и clamp policy;
- значение вычисляется при чтении/изменении по `GameTime`, а не отдельным storage tick для каждого Sim;
- `Eat` применяет effect один раз при завершении action;
- повторное выполнение или interruption не должно дважды применить effect.

Точное значение шкалы (`0..1` или `0..100`), rate и пороги голода являются task-local decisions до impl, но не должны зависеть от wall clock.

### Action lifecycle

Ввести явные состояния: `Queued → Running → Completed | Interrupted | Failed`.

- `Queued` actions имеют deterministic order.
- `Running` имеет checkpoint/remaining work, достаточный для interruption.
- transient interruption возвращает action/plan в queue с определённым retry policy;
- permanent failure завершает action с typed reason и не применяет effect;
- effect применяется ровно один раз в completion transition.

Минимальная цепочка должна иметь не менее трёх наблюдаемых шагов, например `SelectFood → PrepareEat → Eat`; фактические шаги должны быть typed actions, а не строковые labels.

### Utility AI + GOAP

- Utility AI оценивает доступные goals по motive deficit, context и action availability.
- Tie-break выполняется по stable domain ID/priority, не по hash/map iteration.
- GOAP строит chain из concrete action definitions: preconditions, cost, effects и stable action ID.
- Planner output включает `DecisionExplanation`: candidates, score factors, selected goal, chosen plan и rejection reasons.
- Planner не меняет world state; scheduler/executor применяет только validated plan.
- Planner должен иметь bounded search/plan length для защиты от combinatorial explosion.

### Determinism and diagnostics

- Все scoring, tie-breaks и GOAP traversal используют deterministic ordering и `SimulationContext`.
- Decision explanation и action transitions пишутся в существующий bounded `SimulationTrace`.
- Replay hash остаётся диагностикой trace, snapshots — источником истины.
- Нормальное отсутствие доступного действия — typed planner outcome, не panic.

## Scope ledger

| Seam / path | Status | Evidence / reason |
| --- | --- | --- |
| `crates/simulation/src/lib.rs` | covered | Владелец state, motive/action lifecycle и effects; текущий spine уже здесь |
| `crates/autonomy/src/lib.rs` | covered | Planner boundary существует как crate, implementation отсутствует |
| `crates/world/src/lib.rs` | covered | Object/capability boundary существует, базовый object contract требуется для MVP |
| `crates/navigation/**` | out of batch | Междомовые маршруты и navmesh относятся к TASK-004/005 |
| `crates/presentation/**` | out of batch | Presentation только отображает state; gameplay truth остаётся headless |
| persistence / save migrations | out of batch | TASK-007 |
| social relationships / emotions | out of batch | TASK-006 |

## Verification plan

- Unit tests for lazy Hunger calculation, clamp/threshold transitions and one-time Eat effect.
- Unit tests for deterministic Utility scores and tie-breaks.
- GOAP tests for a valid 3-step chain, unavailable precondition and bounded search failure.
- Action lifecycle tests for completion, transient interruption/requeue and permanent failure without effect.
- Headless scenario: one Sim autonomously selects food, executes a 3-step plan, restores Hunger and emits explanation trace.
- Replay scenario: same initial state/seed/input events yields equal final state, action trace and replay hash.
- No GUI or navigation runtime is required for TASK-003 verification.

## Open decisions

- Motive scale and exact Hunger decay/threshold values.
- Whether `WorldObject` capabilities are a closed enum for MVP or a small concrete registry.
- Exact retry count/backoff semantics for transient action interruption.
- Plan search bound and tie-break priority order.
- Whether decision explanations keep all rejected candidates or only bounded top-N plus rejection counters.

## Результат spec

Спецификация завершена: зафиксированы owners, dependency direction, lazy motive model, action lifecycle, Utility AI + GOAP contract, determinism rules, Scope Ledger и verification plan. Product code и tests не изменялись. Реализация возможна после отдельного подтверждения `spec → impl`.

## Результат review

Вердикт: PASSED.

Проверено устранение предыдущих findings: object identity/capabilities принадлежат `replatform-world`, `replatform-simulation` использует их через dependency и сохраняет compatibility re-export; `trace_decision` записывает selected goal и rejection reasons. Dependency cycle отсутствует, workspace tests после изменений проходят.

Residual risk: GUI/presentation runtime не запускался; отдельный replay test для полного autonomy path не добавлен.

Вердикт: CHANGES REQUESTED.

1. **[P2] World ownership contract всё ещё нарушен.** `WorldObjectKind`, `WorldObject` и список объектов находятся в `replatform-simulation` (`crates/simulation/src/lib.rs:45-62`), а `crates/world/src/lib.rs:3` только re-export-ит их. Это сохраняет текущий headless behavior, но расходится с task contract, по которому `world` владеет object descriptions/capabilities, и оставляет simulation источником истины для будущих world capabilities.
2. **[P2] `DecisionExplanation` не записывается в `SimulationTrace` полностью.** `trace_decision` (`crates/autonomy/src/lib.rs:203-221`) пишет `decision_selected` и score factors, но не пишет `selected_goal` и `rejection_reasons`. Поэтому bounded trace не позволяет восстановить, почему был выбран конкретный goal или почему кандидат отклонён, хотя это обещано diagnostics contract.

Положительно: прошлые P1 устранены и regression-покрыты — `Interrupted` не прогрессирует и не применяет effects, `Failed` удаляется без effects, `UseObject` проверяет target, food→Bed→sleep flow проходит; workspace tests успешны.

Вердикт: CHANGES REQUESTED.

1. **[P1] Acceptance end-to-end не закрыт.** `crates/app/src/bin/headless.rs` планирует и выполняет только hunger/food chain. Rest plan проверен unit-тестом, но headless scenario не заставляет одного Sim последовательно есть, использовать Bed и спать; `UseObject` также не содержит target object ID, поэтому executor не проверяет, что используется именно Bed.
2. **[P1] Interrupted/Failed states не являются terminal-safe.** `advance_action_queues` (`crates/simulation/src/lib.rs:340-405`) обрабатывает любой front action как исполняемый: после `Interrupted` или `Failed` он может продолжить уменьшать `remaining_ticks` и перейти в `Completed`, включая применение Eat effect. Нужен явный guard: interrupted ждёт recovery, failed удаляется/останавливает plan и не применяет effects.
3. **[P2] World ownership contract не отражён в crate structure.** `WorldObjectKind` и базовая object model реализованы в `replatform-simulation`, а `crates/world/src/lib.rs` остаётся re-export-only. Это не ломает headless behavior, но расходится с согласованным ownership `world` для object capabilities.
4. **[P2] Cost в GOAP definition не влияет на выбор.** `search_plan` (`crates/autonomy/src/lib.rs:135-165`) накапливает `cost`, затем выбрасывает его (`let _ = cost`); при появлении альтернатив planner не сможет выбрать минимальную стоимость. Для текущего линейного набора это не меняет результат, но контракт расширяемости пока не доказан.

Положительно: typed preconditions/effects и bounded plan length присутствуют; Sleep/UseObject plan, interruption/requeue, decision trace и owner-scoped IDs покрыты тестами; 14 tests проходят.

## Результат review

Вердикт: CHANGES REQUESTED.

1. **[P1] Sleep и UseObject из acceptance criteria не реализованы.** `ActionKind` содержит эти варианты (`crates/simulation/src/lib.rs:112-119`), но `Planner` строит только hunger plan (`crates/autonomy/src/lib.rs:69-78`), а executor применяет effect только для `Eat` (`crates/simulation/src/lib.rs:314-330`). Один Sim не может самостоятельно спать и пользоваться объектами.
2. **[P1] Interruption/recovery не реализованы.** `ActionStatus::Interrupted` и `Failed` объявлены (`crates/simulation/src/lib.rs:121-128`), но нет transition API, retry/requeue policy или executor веток; `advance_action_queues` переводит только `Queued → Running → Completed`. Acceptance criterion про interruption/recovery не закрыт.
3. **[P1] Planner не является GOAP.** `Planner::choose_plan` возвращает hard-coded `Vec<Action>` из трёх действий без action definitions, preconditions, cost, effects или bounded search (`crates/autonomy/src/lib.rs:35-79`). `MAX_PLAN_LENGTH` используется только в тесте и не ограничивает поиск. Это Utility-предикат для Hunger, но не подтверждённый Utility AI + GOAP contract.
4. **[P2] DecisionExplanation не попадает в SimulationTrace.** Planner возвращает explanation и headless пишет краткий `tracing` event, но диагностический trace получает только tick/action/effect events. Replay/diagnostic сценарий не может восстановить причины выбора из bounded trace.
5. **[P2] Action IDs статичны (`1,2,3`) для каждого плана.** При двух Sims или повторном планировании IDs могут совпасть, что нарушит ожидаемую domain identity action events. Нужен owner-scoped или scheduler-owned deterministic ID allocation.

Положительно: lazy motive calculation, clamp/restore, one-time Eat effect, hunger decision explanation, missing-object outcome и 10 focused tests работают; simulation остаётся headless-compatible.

## Результат docs

TASK-003 реализует headless автономность одного Sim: hunger plan из трёх typed actions (`SelectFood → PrepareEat → Eat`), targeted `UseObject` для Bed и `Sleep`; planner не мутирует `WorldState`, а executor применяет effects и lifecycle transitions.

Изменённые контуры:

- `crates/world`: ownership `ObjectId`, `WorldObject`, `WorldObjectKind`; crate независим от simulation.
- `crates/simulation`: motives, action queue/lifecycle, interruption/requeue/failure semantics, one-time effects и compatibility re-export world types.
- `crates/autonomy`: bounded deterministic GOAP search, cost-aware selection и decision trace (`goal`, rejection reasons, score factors).
- `crates/app`: headless food→Bed→sleep сценарий.
- `docs/PROJECT_MAP.md`, `docs/dev/roadmap.md` и этот task: актуализированы по фактическому состоянию.

Public/runtime contracts: добавлен `Action.target: Option<ObjectId>` и `Action::new_targeted`; object domain types теперь определены в `replatform-world`, при этом `replatform-simulation` сохраняет re-export. Persistence, migrations, serialized storage и async/concurrency contracts не затронуты.

Evidence:

- `cargo fmt --all -- --check` — passed.
- `cargo check --workspace` — passed.
- `cargo test --workspace` — passed: 7 autonomy, 12 simulation, 1 world tests; остальные workspace/doc targets без тестов.
- `cargo clippy --workspace --all-targets -- -D warnings` — passed.
- Два headless запуска дали одинаковый replay hash `273790740841898789`.

Residual risks / unverified surfaces: Bevy GUI фактически не запускался; отдельный replay test полного autonomy path отсутствует; persistence, CI и production deployment отсутствуют в repository scope. Директория не является Git repository, поэтому `git status --short` недоступен.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-14 | Зафиксированы gameplay contract, ownership, planner boundaries, interruption semantics и verification plan |
| impl | - [x] | completed | 2026-08-14 | Два clippy::question_mark findings заменены на эквивалентный `?`; fmt/check успешны, поведение не менялось |
| test | - [x] | completed | 2026-08-14 | Добавлены tests для world-owned object types и goal/rejection events; narrow и workspace suites passed |
| review | - [x] | completed | 2026-08-14 | PASSED: world ownership и полная DecisionExplanation в trace проверены; workspace tests passed; GUI/replay autonomy остаются residual risks |
| quality | - [x] | completed | 2026-08-14 | `cargo fmt --all -- --check`, `cargo check --workspace`, `cargo test --workspace` и `cargo clippy --workspace --all-targets -- -D warnings` прошли успешно |
| docs | - [x] | completed | 2026-08-14 | Зафиксированы фактические изменения, evidence, public contracts, unverified surfaces и residual risks; PROJECT_MAP и roadmap актуализированы |
| done | - [x] | completed | 2026-08-14 | TASK-003 закрыта после spec → impl → test → review → quality → docs; quality passed, residual risks задокументированы |
