---
id: TASK-078
title: "Household and Multi-Lot Routine"
status: in_progress
current_step: test
step_status: completed
updated: 2026-10-05
---

# Цель

Показать бытовой цикл Sims между домом и общественным участком с реальным route, streaming, reservation, movement и возвратом домой.

# Зависимости

TASK-075..077.

# Scope

- validated home/public-lot route;
- region load/lease and movement advancement;
- reservation claim/release;
- route failure, stale topology, interruption и retry;
- daily routine с выходом из дома и возвращением.

# Acceptance

- Sim реально меняет lot и position через navigation owner;
- unloaded/stale/no-route cases не мутируют canonical location ошибочно;
- после завершения routine не остаются reservations или active movements;
- repeated run даёт одинаковое движение и terminal outcomes.

# Out of scope

Полный транспорт, открытый бесшовный мир, unrestricted routing и multiplayer movement.

## Проверенное текущее поведение

- `crates/app/src/daily.rs::advance_daily_step` сортирует Sim IDs, принимает autonomy decision и исполняет `ReturnHome` через `find_macro_route` / `start_macro_movement`; autonomy выдаёт ReturnHome только когда `context.sim_lots` не совпадает с `household_homes` (`crates/autonomy/src/lib.rs::Planner::choose_daily_decision_internal`). Выбора public lot/outbound trip в planner сейчас нет.
- App daily adapter при `ReturnHome` запускает `MacroMovement`, вызывает `advance` ровно один раз и затем теряет movement при выходе из scope. Multi-link progress не сохраняется между ticks. `MacroMovement` в navigation обновляет только `SimulationContext::sim_lots`, держит region leases до `Drop`, не обновляет `WorldState::sim_positions` и не имеет reservation/interrupt/recovery API (`crates/navigation/src/macro_routes.rs`).
- `find_macro_route` проверяет origin/target lot references, loaded status origin/target regions, открытые links и bounded search. `start_macro_movement` повторно приобретает leases и проверяет форму plan, но не сверяет plan с текущим `DistrictLayout`; `advance` не валидирует topology по шагам. `StreamingState::acquire_interest` синхронно вызывает request/load/complete_load и учитывает lease (`crates/navigation/src/macro_routes.rs`, `crates/world/src/lib.rs`). Это поведение кода, не production runtime evidence.
- Cell-level owner — `crates/navigation/src/movement.rs`: route claims reservations; `advance_reserved_movement` проверяет open portal и reservation, освобождает reservation/movement/action при invalid route и делает bounded replan. Cell topology читается из одного `WorldState::layout: HouseLayout`; `WorldState::sim_positions` — CellId без канонической привязки к lot (`crates/simulation/src/types.rs`). `set_sim_position` проверяет только Sim identity (`crates/simulation/src/movement.rs`).
- `DistrictLayout` хранит `Building.layout`, но не имеет общего per-lot cell topology или cell membership. TASK-075 alpha fixture имеет homes, отдельный public lot, стартовые позиции и одну загруженную region, но не задаёт macro links; public lot не имеет building. Fixture напрямую не исполняет home↔public trip с cell position.
- Persistence сериализует `DistrictLayout` в save и compact snapshot. Добавление сериализуемой per-lot topology затронет world/save contract. `StreamingState` сохраняется в обычном save, но не в compact snapshot (TASK-075); изменение persistence/replay schema не подтверждено.
- На старте worktree содержал посторонние untracked `crates/app/.DS_Store` и `target/`; они сохранены. Product code/tests в spec не менялись.

## Целевой контракт и решения spec

- Добавить bounded deterministic opt-in routine для выбранного household member: home → назначенный public lot → home. Home берётся из canonical `household_homes`, destination public lot — из явного validated fixture/config input.
- Runtime orchestration и typed outcome/recovery принадлежат app; macro routing, reservation и movement invariants — navigation; topology и residency — world; household home/Sim identity и canonical Sim state остаются в simulation. Не дублировать home/current lot в новом источнике истины.
- Маршрут сохраняет multi-link progress между ticks, удерживает необходимые region leases, продвигает location только через валидированный navigation step и освобождает lease/reservation/movement при terminal outcome, interruption или retry exhaustion. Retry ограничен, выбор deterministic.
- Failed/unloaded/stale/no-route start не меняет canonical `sim_lots` или `sim_positions`. Успешная поездка меняет обе части canonical location через navigation owner. Failure не должен телепортировать Sim; terminal outcome оставляет его в достигнутой валидной позиции либо исходной позиции, согласованной с current lot.
- Не менять default runtime/scheduler, demographic workload, save/replay schema или поведение TASK-075..077; scenario opt-in. Runtime-only lease metadata не включается в canonical replay digest без отдельного решения.

### Архитектурная рекомендация и открытый вопрос

`CellId` не идентифицирует lot, а cell movement использует единственный `WorldState::layout`. Поэтому изменить и проверить lot-local position нельзя одним `MacroMovement` или app-level `set_sim_position`. Минимальная корректная рекомендация — дать world/navigation явную lot-local position topology, включая public lot, чтобы navigation валидировал пару `(LotId, CellId)` и выполнял локальные переходы; старые записи должны декодироваться с пустой topology без смены schema version. Это расширяет сериализуемый `DistrictLayout` и требует legacy decode regression.

До `impl` требуется согласовать наблюдаемую семантику `position`: считать клетку lot-local и требовать cell traversal у обоих участков, или для alpha slice считать navigation-owned macro-step изменением только lot assignment, оставив `sim_positions` без изменения на границе lot. Текущий Acceptance сформулирован строго (lot и position change), поэтому spec сохраняет строгий вариант; упрощение требует явного сужения Acceptance.

## Уточнённый scope и исключения

- In scope: opt-in bounded routine одного household member и одного public lot; outbound/return traversal; multi-link progress; topology validation; streaming lease; reservation lifecycle; interruption/retry/cleanup; deterministic outcome evidence; совместимость старых topology records.
- Out of scope: произвольный выбор leisure destination, несколько public целей, transport/cross-district, multiplayer navigation, production scheduling/GUI, async streaming loader, смена persistence/replay version, широкая перестройка остальных callers.
- Если согласованное решение потребует перестройки `WorldState::layout`, persistence representation или общей movement модели шире этого контракта, остановиться и оформить отдельный архитектурный task.

## Acceptance уточнения

- Opt-in run строит deterministic home↔public trip по validated topology; повтор даёт те же canonical movement sequence и terminal outcomes.
- Movement хранит progress между scheduler ticks. Sim проходит ожидаемые lot-и и валидированные position-и через navigation owner; проверяется отсутствие посторонних location changes.
- Unloaded/lease failure, no route, stale topology, interruption и retry exhaustion имеют typed outcome, не оставляют ошибочную canonical location, reservation, active movement или лишний lease.
- После успеха обе части Sim location соответствуют destination/home topology; после terminal failure позиция согласуется с текущим lot.
- Default runtime, старые serialized snapshots и replay digest остаются совместимы; это пока target, evidence будет собрана только на последующих этапах.

## План проверки

- `test`: focused navigation cases для staleness, lease acquire/release, reservation и multi-step progress; app integration полного repeated outbound/return и failure/retry/interruption cleanup; legacy decode regression, если меняется serialized `DistrictLayout`.
- `review`: проверить mutation ordering, lot/cell association, cleanup всех early-return/drop branches, ownership через ticks и opt-in isolation.
- `quality`: established workspace workflow после разрешённых gates; headless opt-in smoke показывает locations, trips, terminal outcomes, movements/reservations и leases.
- Не заявлять production, GUI или async streaming behavior по fixture evidence.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
|---|---|---|---|---|
| spec | - [x] | completed | 2026-10-05 | Зафиксированы текущий runtime boundary, opt-in home/public/home contract, recovery/compatibility acceptance и recommendation по lot-local topology; product code/tests не менялись. |
| impl | - [x] | completed | 2026-10-05 | Alpha routine теперь отпускает ровно один baseline region interest, принадлежащий fixture, перед проверкой cleanup. Тестовый failure объяснил остаточный count; route-owned leases по-прежнему должны освобождаться самостоятельно. `cargo check -p replatform-app --bin replatform-headless`, scoped rustfmt и `git diff --check` прошли. App integration test нужно повторить; navigation 3/3 и legacy serde 1/1 не затронуты этой коррекцией. |
| test | - [x] | completed | 2026-10-05 | После baseline lease correction: `cargo test -p replatform-navigation` — 23/23 + doc-tests; `cargo test -p replatform-persistence household` — 10/10; `cargo test -p replatform-app --test household_routine` — 1/1; `cargo run -p replatform-app --bin replatform-headless -- --household-routine-alpha` — home→public→home, complete=true, reservations_released=true, leases_released=true. Focused regressions покрывают multi-edge location updates, stale/no-route no-mutation, link conflict, cancellation+retry, legacy serde default и deterministic roundtrip. Первый app run до corrective impl упал на baseline lease; после исправления repeat прошёл. Полный workspace и GUI/production runtime не проверялись. |
| review | - [ ] | pending | - | После test. |
| quality | - [ ] | pending | - | Установленный workspace quality workflow. |
| docs | - [ ] | pending | - | Зафиксировать фактический результат/evidence/residuals. |
| done | - [ ] | pending | - | Отдельный явный переход. |

## Workflow

| Этап | Состояние |
|---|---|
| spec | completed |
| impl | completed |
| test | completed |
| review | pending |
| quality | pending |
| docs | pending |
| done | pending |
