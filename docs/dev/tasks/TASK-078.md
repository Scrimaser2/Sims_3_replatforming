---
id: TASK-078
title: "Household and Multi-Lot Routine"
status: done
current_step: done
step_status: completed
updated: 2026-10-06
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
| impl | - [x] | completed | 2026-10-05 | В `start_macro_route_progress` добавлен локальный ownership-обоснованный allow без public API/callsite changes; `validate_macro_plan` predicate заменён на `is_none_or(|cells| cells.is_empty())`. Scoped rustfmt, `cargo check -p replatform-app --all-targets`, full workspace Clippy `-D warnings`, diff check прошли. Test files не менялись/не запускались. |
| test | - [x] | completed | 2026-10-05 | `cargo test -p replatform-world` — 4/4, включая BudgetExceeded/retry regression; `cargo test -p replatform-navigation` — 26/26 + doc-tests; `cargo test -p replatform-app --test household_routine` — 4/4. `git diff --check` прошёл. Full workspace tests остаются частью следующего quality gate; GUI/production не проверялись. Ожидается отдельный переход к `review`. |
| review | - [x] | completed | 2026-10-06 | Два свежих independent `gpt-6-luna high` blind review commit `2499c6db071df446c01fff4c7bb1b2d17a803750` одобрили без findings; затем провели reciprocal critique и согласились. Подробный binding и evidence limits записаны ниже. |
| quality | - [x] | completed | 2026-10-06 | На exact commit `2499c6db071df446c01fff4c7bb1b2d17a803750` прошли `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, serial `cargo test --workspace --quiet -- --test-threads=1`, default и TASK-078 opt-in headless smokes, `git diff --check`. Полный Clippy больше не находит findings. Workspace tests: app 117/117 (544.32s), performance 9/9, navigation 26/26, simulation 131/131 и остальные suites passed. Default replay: Tick 1728015, hash 4934821821064291360, digest 628143981352285991; opt-in home→public→home complete, reservations/leases released. GUI/production runtime не проверялись. Ожидается отдельный переход к `docs`. |
| docs | - [x] | completed | 2026-10-06 | Итог implementation, final review/quality candidate, точные проверки и unverified boundaries записаны ниже и в project snapshot. Следующий явный переход — `done`. |
| done | - [x] | completed | 2026-10-06 | TASK-078 закрыта после завершения всех workflow stages; verified boundary и residuals остаются ограниченными записанными headless/test evidence. |

## Workflow

| Этап | Состояние |
|---|---|
| spec | completed |
| impl | completed |
| test | completed |
| review | completed |
| quality | completed |
| docs | completed |
| done | completed |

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

### Corrective implementation round 3 (2026-10-05)

- `StreamingState::acquire_interest` после собственного успешного `begin_load` при ошибке `complete_load` переводит оставшийся `Loading` обратно в `Requested` и возвращает исходный `StreamFailure`. Это закрывает stuck-state при `BudgetExceeded` и позволяет следующему acquisition повторить переход.
- Изменён только production file `crates/world/src/lib.rs`; tests не редактировались и не запускались.
- Evidence: `rustfmt --edition 2021 crates/world/src/lib.rs`, `cargo check -p replatform-world`, `git diff --check` — успешно. Behavioral regression ожидает явного перехода к `test`.

## Corrective test round 3 (2026-10-05)

- Добавлен regression `failed_budgeted_acquisition_can_be_retried_after_capacity_is_freed` в `crates/world/src/lib.rs`. Он воспроизводит budget exhaustion на второй streaming region, проверяет typed `BudgetExceeded`, retryable `Requested`, нулевой lease и успешный retry после освобождения/eviction первой region. Предыдущая реализация оставляла бы `Loading` и провалила status/retry assertions.
- `cargo test -p replatform-world` — 4/4; `cargo test -p replatform-navigation` — 26/26; `cargo test -p replatform-app --test household_routine` — 4/4.
- `cargo run -p replatform-app --bin replatform-headless -- --household-routine-alpha` успешно завершился: visited `[LotId(1), LotId(4), LotId(1)]`, `complete=true`, `reservations_released=true`, `leases_released=true`.
- `rustfmt --edition 2021 --check crates/world/src/lib.rs` и `git diff --check` прошли. Household persistence 10/10 из предыдущего test receipt не повторялся: persistence/serialization код этим исправлением не менялся. Workspace-wide tests, GUI и production runtime не проверялись. Следующий этап `review` требует отдельного подтверждения.

## Candidate-bound independent review round 4 (2026-10-05)

- Candidate: commit `7ebb272e1bced512b6d927620b29e3224db61bb2`; tree `83faeaccd510c608b4386bc42083808248e8d186`; parent `bef30cea6f74407e39674be3663d04928a719a3c`. Review scope: committed diff only (`crates/world/src/lib.rs`) and the bounded retry contract; uncommitted task/roadmap bookkeeping plus `.DS_Store`/`target` excluded.
- Formal pass использовал двух свежих независимых `gpt-6-luna high` агентов, которым contract был передан напрямую; им было указано не читать task/roadmap/review history. Оба blind verdict: **APPROVED**, findings нет. После чтения отчётов друг друга оба повторно подтвердили вердикт; технических разногласий нет.
- Оба проверили, что acquisition восстанавливает только собственный `Loading` в `Requested`, возвращает исходный `StreamFailure`, не увеличивает lease count на ошибке, а regression провалился бы на parent commit из-за оставшегося `Loading`. Прямые navigation callers освобождают ранее приобретённые ресурсы.
- Ранее запущенные exploratory reports не включены в независимый итог: их исполнители обнаружили в TASK-078 исторические review entries. Чистый formal pass не использовал task/history file.
- Reviewers не запускали tests/build и не редактировали файлы. Test evidence данного candidate ранее зафиксировано отдельно: world 4/4, navigation 26/26, app integration 4/4, opt-in headless smoke; full workspace, GUI и production runtime не проверялись.
- Итог round 4: **APPROVED**. Текущий этап `review` завершён; следующий переход к `quality` требует отдельного подтверждения.

## Quality run (2026-10-05)

- `cargo fmt --all -- --check` — passed.
- `cargo check --workspace --all-targets` — passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — failed: `crates/navigation/src/macro_routes.rs:174` `clippy::too_many_arguments` on `start_macro_route_progress` and `:372` `clippy::nonminimal_bool` in `validate_macro_plan`. `git blame` shows both spans introduced by TASK-078 commit `6122e283`; therefore these are in-scope quality findings, not unrelated baseline warnings.
- `cargo clippy -p replatform-world --all-targets --all-features -- -D warnings` — passed for the directly changed crate.
- `cargo test --workspace --quiet -- --test-threads=1` — passed; app library 117/117 in 535.59s, performance 9/9, navigation 26/26, simulation 131/131 and all remaining workspace unit/integration/doc test processes reported success.
- Default headless `cargo run -p replatform-app --bin replatform-headless` — passed: Tick `1728015`, replay hash `4934821821064291360`, digest `628143981352285991`.
- `cargo run -p replatform-app --bin replatform-headless -- --household-routine-alpha` — passed: visited `[LotId(1), LotId(4), LotId(1)]`, `complete=true`, reservations/leases released.
- `git diff --check` — passed. Full workspace Clippy is the remaining failed gate. No quality-stage source changes were made; requested lint corrections require an explicit backward transition to `impl`. If approved, affected tests, review, and quality evidence must be refreshed.

## Corrective implementation round 4 (2026-10-05)

- Начат после quality Clippy findings и явного возврата к `impl`. `start_macro_route_progress` сохраняет established explicit-owner API: локальный `clippy::too_many_arguments` allow обоснован независимыми topology/streaming/reservation/world/context ownership boundaries и route identity/timing inputs; это соответствует существующим app adapter patterns и не вводит искусственный публичный request wrapper.
- `validate_macro_plan` использует `is_none_or(|cells| cells.is_empty())` для явного отсутствующего/пустого cell-list predicate.
- Public signature и callsites сохранены; test sources не изменялись. Evidence: `rustfmt --edition 2021 --check crates/navigation/src/macro_routes.rs crates/app/src/household_routine.rs crates/navigation/src/test_modules/macro_progress.rs`, `cargo check -p replatform-app --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `git diff --check` — passed. Tests не запускались на impl этапе. Предыдущие test/review/quality receipts сохранены как история; повторная behavioral verification требует отдельного `test`.

## Corrective test round 4 (2026-10-05)

- `cargo test -p replatform-world` — 4/4 + doc-tests (0), включая `failed_budgeted_acquisition_can_be_retried_after_capacity_is_freed`.
- `cargo test -p replatform-navigation` — 26/26 + doc-tests (0).
- `cargo test -p replatform-app --test household_routine` — 4/4, включая retry, exhaustion cleanup, interruption cleanup и deterministic round trip.
- `git diff --check` прошёл. Полный workspace tests и default/opt-in headless smokes входят в следующий `quality`; GUI/production runtime не проверялись. Следующий этап `review` требует отдельного подтверждения.

## Candidate-bound independent review round 5 (2026-10-06)

- Candidate: commit `2499c6db071df446c01fff4c7bb1b2d17a803750`; tree `f28d636a8b12167b8d2ce0168496d34cf6c1bc21`; parent `7ebb272e1bced512b6d927620b29e3224db61bb2`. Review scope: committed diff in `crates/navigation/src/macro_routes.rs`, surrounding validator/callers and workspace MSRV; no task/roadmap/history files in blind prompts.
- Два свежих независимых `gpt-6-luna high` агента провели blind passes, затем обменялись отчётами и выполнили reciprocal critique. Оба initial и final verdict: **APPROVED**, findings и разногласий нет.
- Confirmed: `Option::is_none_or` доступен на Rust MSRV 1.94; predicate по-прежнему отклоняет отсутствующий/пустой `lot_cells` и принимает непустой список; `start_macro_route_progress` public signature и owner boundaries неизменны; scoped lint allowance сопровождается ownership rationale.
- Reviewers не запускали tests/build и не меняли файлы. Предыдущие test receipts принадлежат этому candidate; full workspace tests/default+opt-in headless smokes ожидают quality retry. GUI/production runtime не проверялись.
- Итог round 5: **APPROVED**. Этап review завершён; следующий переход к `quality` требует отдельного подтверждения.

## Quality retry (2026-10-06)

- Candidate binding: `2499c6db071df446c01fff4c7bb1b2d17a803750`, tree `f28d636a8b12167b8d2ce0168496d34cf6c1bc21`.
- `cargo fmt --all -- --check` — passed.
- `cargo check --workspace --all-targets` — passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed; prior `too_many_arguments` is covered by documented local owner-boundary rationale, and `nonminimal_bool` is resolved.
- `cargo test --workspace --quiet -- --test-threads=1` — passed. App 117/117 in 544.32s, performance 9/9, navigation 26/26, simulation 131/131; all remaining workspace unit/integration/doc test processes reported success.
- Default headless `cargo run -p replatform-app --bin replatform-headless` — passed: Tick `1728015`, replay hash `4934821821064291360`, digest `628143981352285991`.
- Opt-in `cargo run -p replatform-app --bin replatform-headless -- --household-routine-alpha` — passed: home→public→home, `complete=true`, reservations/leases released.
- `git diff --check` — passed. GUI and production runtime remain unverified. Следующий этап `docs` требует отдельного подтверждения.

## Итог docs (2026-10-06)

- TASK-078 добавляет opt-in bounded household routine home→назначенный public lot→home. App-owned session удерживает route progress между ticks, выполняет bounded retry/exhaustion и cleanup при success, interruption и terminal failure. Navigation владеет validated macro traversal, эксклюзивными reservation claims, movement progress и region leases; world topology содержит backward-compatible lot-local cell topology. Ошибка budgeted streaming acquisition возвращает собственное состояние в retryable `Requested`.
- Изменённые product modules за реализацию и corrective rounds: `crates/app/src/household_routine.rs`, `crates/app/src/lib.rs`, `crates/navigation/src/macro_routes.rs`, `crates/world/src/lib.rs`; regression coverage включает `crates/app/tests/household_routine.rs`, `crates/navigation/src/test_modules/macro_progress.rs` и world streaming tests в `crates/world/src/lib.rs`. `DistrictLayout::lot_cells` использует serde default и опускает пустое значение, сохраняя legacy serialized representation; schema version не менялась.
- Финальная независимая candidate-bound review round 5 одобрена двумя `gpt-6-luna high` reviewers после blind passes и reciprocal critique, без findings и разногласий. Approval относится к commit `2499c6db071df446c01fff4c7bb1b2d17a803750`; reviewers не запускали проверки.
- На этом commit прошли fmt, workspace all-target check, full workspace Clippy `-D warnings`, serial workspace tests и оба headless runs. Полный workspace: app 117/117, performance 9/9, navigation 26/26, simulation 131/131 и остальные suites passed. Default replay: Tick 1728015, hash `4934821821064291360`, digest `628143981352285991`. Opt-in smoke завершил home→public→home и подтвердил освобождение reservations/leases. Полный список команд и receipts сохранён в `Quality retry` выше.
- Verified boundary — локальная deterministic opt-in/headless alpha slice и перечисленные тестовые сценарии. GUI/player flow, production runtime, asynchronous streaming, production-scale workload и общий scheduler auto-dispatch для outbound trip не подтверждены. Полный транспорт, свободный выбор leisure destination и cross-district routing вне scope.
- Документационный этап завершён; task остаётся `in_progress`. Следующий шаг — отдельное подтверждение `done`.

## Candidate-bound independent review (2026-10-05)

- Candidate: commit `54703dd60cf23d0bffc428318a03b1c5674de5f2`; tree `e38c12b77e17aff4e39410804840e93f5ff85b24`; parent `6122e2831cc8664cfccab2b0c4b03c92fb0638e8`. Scope был ограничен committed diff и acceptance TASK-078; uncommitted task/roadmap bookkeeping и untracked `.DS_Store`/`target` исключены. SHA-256 изменённых файлов в candidate: app `acd53db373f4f1d4745dc4c8053001c5bc56dc17ea7524ab4bb8fbcd0c0d0e70`; navigation `abf999c05e06e69c09ae1a216bb7b3e374e5c1c966b8a81760e02c0b288397c4`; nav tests `b0e213f8da98dee322755a1e591b319014de545d002acd12d30c364162f04744`; persistence tests `14e90edddaa6ff032cdb36a39af08a76f7a141821976341e3311673692f92d1f`; world `335419e29deedc1380f1c6f99df9acc471c15e84d02db2bc82143698af1bb730`; task/roadmap hashes относятся к commit snapshot до этого review receipt.
- Два независимых reviewer/critic на `gpt-6-luna high` сначала сделали blind passes без обмена отчётами. Оба вынесли `CHANGES REQUESTED`; затем каждый изучил отчёт другого и дал reciprocal critique. Они согласовали findings и severity; разногласий не осталось.
- **[P2] Stale handle cancels a newer reservation.** Завершённый или уже отменённый `MacroRouteProgress A` сохраняется у caller. Если после этого для того же Sim начать `progress B`, повторный `cancel_macro_route_progress(A)` всё ещё вызывает `release_sim(A.sim_id)` через `release_macro_progress`, снимает активные claims B и приводит следующий advance B к `ReservationLost` (`crates/navigation/src/macro_routes.rs:283-301`). Рецензенты согласились, что это достижимая lifecycle hazard без token/generation check; Critic B уточнил severity с P1 до P2, Reviewer A согласился.
- **[P2] Missing app fault-path evidence.** `run_household_routine_alpha` имеет bounded retries/exhaustion и cleanup ветки, но app integration покрывает только успешный повторяемый round trip по построенной loaded/validated topology. Task verification plan требует app-level failure/retry/interruption cleanup; существующие navigation tests не подтверждают app orchestration (`crates/app/src/household_routine.rs:124-229`, `crates/app/tests/household_routine.rs:3-17`). Оба reviewer считают это acceptance evidence gap, а не доказанным source bug.
- Strengths подтверждены обоими: пустой `lot_cells` опускается при serialization; progress non-cloneable и exclusive per Sim; reservation ownership сверяется перед advance; duration и intermediate-region leases соблюдаются; alpha fixture согласует region references и валидируется; final edge regression покрыта.
- Reviewers не запускали tests/build и не редактировали файлы. Верификация относится к orchestration test receipts TASK-078, не к работе reviewers. GUI, production runtime и injected app failure/exhaustion остаются unverified.
- Overall verdict: **CHANGES REQUESTED**. Требуется явный corrective `impl`; после этого повторить затронутые tests и заново провести candidate-bound review.

## Candidate-bound independent review round 3 (2026-10-05)

- Candidate: commit `bef30cea6f74407e39674be3663d04928a719a3c`; parent `54703dd60cf23d0bffc428318a03b1c5674de5f2`; tree `86174572b40b15cb72c15e7c0b0e2a46315fc910`. Review scope ограничен committed candidate и acceptance TASK-078; task/roadmap bookkeeping, `.DS_Store` и `target/` исключены.
- Два свежих независимых агента `gpt-6-luna high` выполнили blind review, затем взаимно изучили отчёты и провели critique. Reviewer A сначала одобрил candidate, Critic B вынес `CHANGES REQUESTED`; после проверки finding A изменил verdict на `CHANGES REQUESTED`. Critic B подтвердил P2 и отсутствие remaining disagreement.
- **[P2] Failed region acquisition can strand streaming status at `Loading`.** `acquire_interest` переводит `Requested` в `Loading`, затем `complete_load` может вернуть `BudgetExceeded` до завершения перехода; lease не выдаётся. В `start_macro_route_progress` cleanup освобождает только ранее успешно собранные регионы, поэтому не очищает failing region. Повторная попытка не может вызвать `begin_load` для `Loading` и получает `InvalidTransition` (`crates/world/src/lib.rs:242-295`; `crates/navigation/src/macro_routes.rs:197-205`). Route discovery фильтрует незагруженные регионы, поэтому сценарий относится к ставшему stale плану/изменению residency между публичными find и start boundaries, а не к обычному немедленному старту свежего плана. Рецензенты согласны с дефектом и P2 severity; фиксация acquisition как transactional либо возврат failing region в retryable state и regression на BudgetExceeded/retry рекомендованы.
- Reviewers не запускали tests/build и не редактировали файлы. Зафиксированный ранее test evidence остаётся orchestration evidence для этого candidate; review сам по себе не добавляет behavioral verification. Production runtime и GUI не проверялись.
- Итог round 3: **CHANGES REQUESTED (P2)**. Текущий шаг `review` завершён; corrective `impl` требует отдельного явного перехода пользователя.

## Candidate-bound independent review

- Candidate: `6122e2831cc8664cfccab2b0c4b03c92fb0638e8`; parent: `a06cb5a08d691bfea0373b5c931366f94709cae8`. Оба агента сделали отдельный blind pass по одному commit, затем получили отчёт друг друга и провели reciprocal critique. В первичных отчётах оба вынесли `CHANGES REQUESTED`; каждый подтвердил все замечания другого, итоговых разногласий нет. Reviewers не запускали tests/build и не меняли файлы.
- **[important] Replay digest compatibility:** `DistrictLayout::lot_cells` сериализуется как пустой map даже при default; `serde(default)` обеспечивает только старое decode. Поскольку `ReplayDigest::record` хеширует JSON bytes initial state, существующий canonical state получает другой digest без версии/миграции (`crates/world/src/lib.rs:149-151`, `crates/simulation/src/replay.rs:172-175`). Нужна регрессия legacy digest и совместимое представление либо утверждённое versioning.
- **[important] Same-Sim reservation ownership:** два live progress одного Sim могут claim одни links; cancel любого вызывает `release_sim` и снимает claims обоих. Оставшийся progress двигает Sim, не проверяя собственное reservation ownership, после чего другой Sim может claim тот же link (`crates/navigation/src/macro_routes.rs:95-108,245-255`). Нужно отклонять duplicate live progress или выдавать claims по movement token и проверять их при advance.
- **[important] Multi-region plan/lease mismatch:** `find_macro_route` формирует required regions из endpoints и link regions, а `validate_macro_plan` требует все регионы lot-ов пути. Валидный путь через intermediate lot в отдельном регионе отклоняется как stale; planned lease set должен включать каждый traversed lot region (`crates/navigation/src/macro_routes.rs:272-294,454-461`). Нужна multi-region regression.
- **[important] App scenario не покрывает cross-tick/retry contract:** `run_household_routine_alpha` синтезирует прямую одно-link topology на каждой ноге и вызывает advance немедленно на неизменном tick; на route failure прекращает цикл. Нет retained app state across scheduler ticks, honoring traversal duration, bounded retry либо exhaustion behavior (`crates/app/src/household_routine.rs:83-157`). Навигационный unit test сам по себе не доказывает app lifecycle acceptance.
- **[minor] Injected topology невалидна по fixture validator:** routine добавляет MacroLink в `district.macro_links`, но не обновляет `RegionSnapshot.macro_link_ids` и не вызывает `validate_alpha_neighborhood`; validator требует link reference с обеих сторон (`crates/app/src/household_routine.rs:83-91`, `crates/app/src/alpha_neighborhood.rs:446-459`). Требуется собрать согласованные region snapshots и валидировать итоговую fixture.
- Overall verdict: **CHANGES REQUESTED**. Независимые reviewers не запускали tests; ранее пройденные task test receipts принадлежат orchestration run, а review claims здесь подтверждены чтением candidate source/diff. GUI, production runtime и full-workspace behavior остаются unverified.
