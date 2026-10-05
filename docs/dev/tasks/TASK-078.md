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
| impl | - [x] | completed | 2026-10-05 | После review добавлены monotonic progress-specific reservation IDs и conditional release; stale cancel больше не снимает claims нового route. App orchestration вынесена в retained `HouseholdRoutineSession` с one-tick `step`, retry/exhaustion, typed interruption/failure, report/cleanup и fixture mutation seam для failure-path tests. Scoped rustfmt, workspace fmt check, workspace all-target check и diff check прошли; tests не менялись/не запускались. Предыдущие test receipts устарели; ожидается явный `test`. |
| test | - [x] | completed | 2026-10-05 | `cargo test -p replatform-navigation` — 26/26 + doc-tests; `cargo test -p replatform-persistence household` — 10/10; `cargo test -p replatform-app --test household_routine` — 4/4, включая transient no-route retry, typed retry exhaustion cleanup и interruption cleanup; `cargo run -p replatform-app --bin replatform-headless -- --household-routine-alpha` — home→public→home, complete=true, reservations_released=true, leases_released=true. `cargo fmt --all -- --check` и `git diff --check` прошли. Полный workspace, GUI и production runtime не проверялись. Ожидается явный переход к `review`. |
| review | - [ ] | pending | 2026-10-05 | Previous candidate review `CHANGES REQUESTED` сохранён ниже; нужен новый независимый review после corrective test. |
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

## Corrective implementation receipt (2026-10-05)

- Изменены только production files `crates/world/src/lib.rs`, `crates/navigation/src/macro_routes.rs` и `crates/app/src/household_routine.rs`; tests не редактировались и не запускались.
- `DistrictLayout::lot_cells` сохраняет legacy serialized bytes, когда topology пустая, и продолжает декодировать старые snapshots через `serde(default)`.
- Macro reservations теперь не допускают второй активный прогресс для того же Sim, прогресс нельзя клонировать, ownership каждого link проверяется перед движением, а потеря reservation имеет отдельный typed outcome. Traversal ждёт `traversal_ticks`; каждый новый link отсчитывается от фактического arrival tick.
- Planned leases теперь включают регионы каждого lot пути и regions самих links. App scenario выполняет deterministic bounded tick loop/retry и terminal exhaustion, валидирует обновлённые endpoint region references до использования topology.
- Evidence: `rustfmt --edition 2021 crates/world/src/lib.rs crates/navigation/src/macro_routes.rs crates/app/src/household_routine.rs`; `cargo fmt --all -- --check`; `cargo check --workspace --all-targets`; `git diff --check` — успешно. Это compile/format evidence; behavioral tests и повторный review ожидают соответствующих переходов.

### Terminal-link correction (2026-10-05)

- После явного возврата к `impl` финальный edge теперь помечает progress завершённым и освобождает ресурсы по исчерпанию link list, не индексируя несуществующий следующий link.
- Tests не запускаются на этом этапе; ранее добавленные regression tests ожидают повторного `test`.

### Corrective implementation round 2 (2026-10-05)

- `MacroLinkReservations` выдаёт монотонный `reservation_id` каждому progress. `MacroRouteProgress` хранит id; ownership/cleanup сверяют `(SimId, reservation_id)`. Повторная отмена старого завершённого handle больше не удаляет claims нового route. Sequence overflow возвращает typed `ReservationSequenceExhausted`.
- App scenario переведён на retained `HouseholdRoutineSession`: `step()` обрабатывает максимум один tick, хранит progress между вызовами, делает две bounded retries, сообщает typed failure/exhaustion, а `interrupt()` отменяет текущий route и очищает trip и fixture leases. `fixture_mut()` позволяет scenario driver менять topology между ticks для последующей fault-injection интеграционной проверки. CLI helper использует ту же session до terminal outcome.
- Изменены только production files `crates/navigation/src/macro_routes.rs`, `crates/app/src/household_routine.rs`, `crates/app/src/lib.rs`; tests не менялись и не запускались.
- Evidence: scoped rustfmt, `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `git diff --check` — успешно. Behavioral evidence ожидает явного перехода к `test`.

## Candidate-bound independent review (2026-10-05)

- Candidate: commit `54703dd60cf23d0bffc428318a03b1c5674de5f2`; tree `e38c12b77e17aff4e39410804840e93f5ff85b24`; parent `6122e2831cc8664cfccab2b0c4b03c92fb0638e8`. Scope был ограничен committed diff и acceptance TASK-078; uncommitted task/roadmap bookkeeping и untracked `.DS_Store`/`target` исключены. SHA-256 изменённых файлов в candidate: app `acd53db373f4f1d4745dc4c8053001c5bc56dc17ea7524ab4bb8fbcd0c0d0e70`; navigation `abf999c05e06e69c09ae1a216bb7b3e374e5c1c966b8a81760e02c0b288397c4`; nav tests `b0e213f8da98dee322755a1e591b319014de545d002acd12d30c364162f04744`; persistence tests `14e90edddaa6ff032cdb36a39af08a76f7a141821976341e3311673692f92d1f`; world `335419e29deedc1380f1c6f99df9acc471c15e84d02db2bc82143698af1bb730`; task/roadmap hashes относятся к commit snapshot до этого review receipt.
- Два независимых reviewer/critic на `gpt-6-luna high` сначала сделали blind passes без обмена отчётами. Оба вынесли `CHANGES REQUESTED`; затем каждый изучил отчёт другого и дал reciprocal critique. Они согласовали findings и severity; разногласий не осталось.
- **[P2] Stale handle cancels a newer reservation.** Завершённый или уже отменённый `MacroRouteProgress A` сохраняется у caller. Если после этого для того же Sim начать `progress B`, повторный `cancel_macro_route_progress(A)` всё ещё вызывает `release_sim(A.sim_id)` через `release_macro_progress`, снимает активные claims B и приводит следующий advance B к `ReservationLost` (`crates/navigation/src/macro_routes.rs:283-301`). Рецензенты согласились, что это достижимая lifecycle hazard без token/generation check; Critic B уточнил severity с P1 до P2, Reviewer A согласился.
- **[P2] Missing app fault-path evidence.** `run_household_routine_alpha` имеет bounded retries/exhaustion и cleanup ветки, но app integration покрывает только успешный повторяемый round trip по построенной loaded/validated topology. Task verification plan требует app-level failure/retry/interruption cleanup; существующие navigation tests не подтверждают app orchestration (`crates/app/src/household_routine.rs:124-229`, `crates/app/tests/household_routine.rs:3-17`). Оба reviewer считают это acceptance evidence gap, а не доказанным source bug.
- Strengths подтверждены обоими: пустой `lot_cells` опускается при serialization; progress non-cloneable и exclusive per Sim; reservation ownership сверяется перед advance; duration и intermediate-region leases соблюдаются; alpha fixture согласует region references и валидируется; final edge regression покрыта.
- Reviewers не запускали tests/build и не редактировали файлы. Верификация относится к orchestration test receipts TASK-078, не к работе reviewers. GUI, production runtime и injected app failure/exhaustion остаются unverified.
- Overall verdict: **CHANGES REQUESTED**. Требуется явный corrective `impl`; после этого повторить затронутые tests и заново провести candidate-bound review.

## Candidate-bound independent review

- Candidate: `6122e2831cc8664cfccab2b0c4b03c92fb0638e8`; parent: `a06cb5a08d691bfea0373b5c931366f94709cae8`. Оба агента сделали отдельный blind pass по одному commit, затем получили отчёт друг друга и провели reciprocal critique. В первичных отчётах оба вынесли `CHANGES REQUESTED`; каждый подтвердил все замечания другого, итоговых разногласий нет. Reviewers не запускали tests/build и не меняли файлы.
- **[important] Replay digest compatibility:** `DistrictLayout::lot_cells` сериализуется как пустой map даже при default; `serde(default)` обеспечивает только старое decode. Поскольку `ReplayDigest::record` хеширует JSON bytes initial state, существующий canonical state получает другой digest без версии/миграции (`crates/world/src/lib.rs:149-151`, `crates/simulation/src/replay.rs:172-175`). Нужна регрессия legacy digest и совместимое представление либо утверждённое versioning.
- **[important] Same-Sim reservation ownership:** два live progress одного Sim могут claim одни links; cancel любого вызывает `release_sim` и снимает claims обоих. Оставшийся progress двигает Sim, не проверяя собственное reservation ownership, после чего другой Sim может claim тот же link (`crates/navigation/src/macro_routes.rs:95-108,245-255`). Нужно отклонять duplicate live progress или выдавать claims по movement token и проверять их при advance.
- **[important] Multi-region plan/lease mismatch:** `find_macro_route` формирует required regions из endpoints и link regions, а `validate_macro_plan` требует все регионы lot-ов пути. Валидный путь через intermediate lot в отдельном регионе отклоняется как stale; planned lease set должен включать каждый traversed lot region (`crates/navigation/src/macro_routes.rs:272-294,454-461`). Нужна multi-region regression.
- **[important] App scenario не покрывает cross-tick/retry contract:** `run_household_routine_alpha` синтезирует прямую одно-link topology на каждой ноге и вызывает advance немедленно на неизменном tick; на route failure прекращает цикл. Нет retained app state across scheduler ticks, honoring traversal duration, bounded retry либо exhaustion behavior (`crates/app/src/household_routine.rs:83-157`). Навигационный unit test сам по себе не доказывает app lifecycle acceptance.
- **[minor] Injected topology невалидна по fixture validator:** routine добавляет MacroLink в `district.macro_links`, но не обновляет `RegionSnapshot.macro_link_ids` и не вызывает `validate_alpha_neighborhood`; validator требует link reference с обеих сторон (`crates/app/src/household_routine.rs:83-91`, `crates/app/src/alpha_neighborhood.rs:446-459`). Требуется собрать согласованные region snapshots и валидировать итоговую fixture.
- Overall verdict: **CHANGES REQUESTED**. Независимые reviewers не запускали tests; ранее пройденные task test receipts принадлежат orchestration run, а review claims здесь подтверждены чтением candidate source/diff. GUI, production runtime и full-workspace behavior остаются unverified.
