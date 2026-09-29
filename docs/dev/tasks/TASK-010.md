---
id: TASK-010
title: "Unified Simulation Scheduler"
status: done
current_step: done
step_status: completed
updated: 2026-08-15
---

# Цель

Зафиксировать минимальный контракт единого causal ordering для motives, autonomy, actions, movement, reservations, background work, streaming и world events, явно разделив execution step (`SimulationTick`) и семантическое календарное время (`GameTime`). Реализация начинается только после отдельного подтверждения перехода `spec -> impl`.

## Проверенное текущее состояние

- `crates/simulation/src/lib.rs:28-40`: `Tick` и `GameTime` существуют, но `GameTime` содержит только тот же `Tick`; отдельной календарной семантики или conversion contract нет.
- `crates/simulation/src/lib.rs:978-1001`: `Scheduler` хранит `Vec<System>`, порядок определяется порядком вызовов `.with_system(...)`, после чего tick увеличивается на единицу. Scheduler сам не владеет navigation, reservations или streaming.
- `crates/simulation/src/lib.rs:884-957`: activity/background due work хранится в `BTreeMap<Tick, BTreeSet<SimId>>`; обработка извлекает все due keys `<= world.time.tick`, затем background events. Historical activity не ставится в `activities`, но общая bounded capacity для этих очередей отсутствует.
- `crates/simulation/src/lib.rs:1260-1358`: action queues и motive updates выполняются отдельной функцией; её включение и порядок зависят от caller.
- `crates/presentation/src/lib.rs:161-179,201-210`: Bevy `FixedUpdate` вызывает simulation scheduler; это runtime adapter, но текущий код не доказывает, что presentation clock не может менять causal ordering.
- `crates/app/src/bin/headless.rs:287-326`: navigation, streaming и background activity частично исполняются вручную вне `Scheduler`; затем отдельный scheduler получает `trace_tick`, activity и actions.
- `crates/world/src/lib.rs:213-345`: streaming lifecycle имеет explicit state transitions и lease count, но принимает primitive `u64 tick` и не является частью simulation scheduler.
- `crates/navigation/src/lib.rs`: reservations/movement используют `Tick` и explicit calls; navigation crate не владеет canonical `WorldState`, что соответствует сохранению domain ownership, но единый causal entrypoint не подтверждён.
- Workspace contract: edition 2021, MSRV 1.94; simulation зависит от world, presentation зависит от simulation/world, Bevy отсутствует в simulation. Новые зависимости, async и multithreading не обоснованы текущим scope.

Runtime evidence отсутствует: GUI не запускался, а headless smoke проверяет текущий сценарий, но не единый порядок всех перечисленных контуров.

## Target contract

- Simulation crate владеет canonical `GameTime`, `SimulationTick`/step progression и scheduler orchestration; world/navigation предоставляют domain operations, но не собственные clocks.
- Один scheduler entrypoint принимает canonical world/context и исполняет явно определённые deterministic phases. Presentation только вызывает этот entrypoint из своего fixed adapter и не может менять domain ordering.
- `SimulationTick` — bounded deterministic execution step; `GameTime` — semantic world time. Их связь должна быть явной и versioned: обычный шаг продвигает время по фиксированному mapping, fast-forward обрабатывает due semantic work без разворачивания gap в миллиарды active iterations.
- Due work индексируется по времени/очередям так, чтобы при отсутствии due work не требовался обход всех Sims/regions; stale entries, invalid entities и unavailable work удаляются или получают terminal outcome.
- Внутри одного canonical step порядок фиксируется контрактом и наблюдаемым event log: time advance/input intake → motive synchronization → autonomy/goal selection → action lifecycle/effects → movement → reservation arbitration → background wakeup processing → streaming/world transitions → invariant/diagnostic emission. Background wakeups, появившиеся во время шага, не перепрыгивают causal order: они становятся due input для определённой следующей фазы/следующего шага согласно policy. Если конкретный consumer пока отсутствует, фаза остаётся no-op, но ordering contract тестируется на registered events.
- Navigation не получает отдельный causal clock; reservation arbitration и movement progress получают текущий canonical time из scheduler context.
- Queues и event batches имеют explicit bounds/backpressure/terminal failure. `BTreeMap` сам по себе bound не доказывает.

## Scope

- architecture/spec contract для time ownership, scheduler phases, due work, long-gap semantics и caller boundary;
- минимальная implementation seam внутри simulation с concrete types; trait/generic framework не вводится без consumer;
- headless deterministic acceptance tests: event order, cadence, long gap, stale due work, background wakeup, navigation/streaming integration boundary;
- migration notes для текущих direct callers в headless/presentation.

## Out of scope

Replay digest (TASK-011), performance harness (TASK-012), compaction/durability, fairness policy без congestion evidence, new gameplay systems, async/multithreading, Bevy coupling, generic job system и content compatibility.

## Зависимости

TASK-001..009. Результат блокирует TASK-011..023.

## Invariants / acceptance criteria

- один source of truth для causal time; presentation clock и navigation не имеют независимого simulation clock;
- одинаковые initial state/seed/input/version дают одинаковый order и canonical result;
- active/near/background cadence не требует полного обхода мира при отсутствии due work;
- длительный `GameTime` gap не разворачивается в неограниченное число active ticks; fast-forward имеет explicit policy для missed/repeated due work;
- event-order test фиксирует motive → goal → action → movement/reservation → background wakeup → streaming transition;
- invalid/stale due work, removed Sims и failed transitions имеют bounded cleanup и terminal observable outcome;
- scheduler queue/batch bounds измеряются структурным invariant/counter, а не только wall-clock;
- existing public serialized `WorldState`/`SimulationContextSnapshot`, deterministic RNG continuation и renderer-independent dependency direction не меняются без отдельного решения.

## Verification plan

- До impl: characterization fixtures для текущего `Scheduler::with_system` order, `world.time` increment, activity due/background behavior и direct headless/presentation callers.
- На test: headless event-order fixture с systems/phase markers для motive, goal, action, movement/reservation, background и streaming; повторный run сравнивает canonical state и order.
- Проверить Active cadence (1 tick), NearBackground cadence (10 ticks), Background event wakeup, Historical exclusion и no-due-work path с visited counters.
- Проверить long-gap policy на большом `GameTime` jump: отсутствие миллиардов active invocations, bounded catch-up/semantic transition и deterministic output.
- Проверить stale queue entry, missing Sim, invalid streaming transition и navigation terminal failure; ни один не оставляет вечное Running или бесконечную retry очередь.
- Проверить presentation adapter boundary статически/тестом: Bevy вызывает один simulation entrypoint, но simulation crate не зависит от Bevy.
- Quality/runtime checks относятся к последующим этапам; GUI и production frame pacing остаются unverified.

## Архитектурное решение для spec

Выбрать один concrete scheduler owner в `replatform-simulation`, который получает explicit mutable references к canonical state и external domain adapters. Сохранить существующий dependency direction `simulation -> world`; navigation/world не импортируют presentation/Bevy и не создают clocks. Сначала использовать deterministic sequential phases и bounded collections. Traits, async, shared ownership и parallel execution не нужны для текущего consumer.

## Open questions / decisions required before impl

1. Точная единица `GameTime`: оставить integer tick как canonical storage с semantic calendar helpers или добавить отдельный calendar type; решение должно сохранить serialization compatibility.
2. Fast-forward: какие activity classes coalesce semantic transitions, а какие имеют bounded catch-up; что происходит с missed action/movement/reservation.
3. Максимальный размер due batch/queue и typed failure при превышении; лимит должен быть конфигурационным только если есть текущий consumer, иначе concrete bounded default.
4. Как scheduler получает world/streaming/navigation operations, не создавая duplicate source of truth и не протаскивая Bevy types.
5. Нужно ли включить streaming transitions в canonical simulation state или оставить explicit scheduler-owned adapter state; выбрать по ownership текущих APIs.
6. Fairness при постоянной reservation competition, planner scalability и whole-run digest deferred до evidence TASK-011/012.

## Preserved contracts / migration

- Сохранить `SimId`, `Tick`, canonical `WorldState`/`SimulationContextSnapshot`, RNG continuation и renderer-independent simulation.
- Сохранить terminal action/navigation failure semantics, отсутствие teleport и existing activity level meanings.
- Мигрировать direct calls headless/presentation к одному entrypoint последовательно; не оставлять два активных источника causal ordering после impl.
- Изменение serialized time/scheduler fields требует version/migration review в TASK-013/014; на TASK-010 не расширять save schema без необходимости.

## Scope Ledger

| Seam / file | Status | Evidence / reason |
| --- | --- | --- |
| `crates/simulation/src/lib.rs` time/context/scheduler/activity/action APIs | covered for spec | Проверены types, due maps, `Scheduler::step`, action/activity order и tests; impl scope ограничивается concrete scheduler boundary |
| `crates/navigation/src/lib.rs` reservation/movement callers | covered for spec | Проверены Tick inputs, reservation lifecycle и terminal failures; canonical state остаётся у simulation/world |
| `crates/world/src/lib.rs` streaming lifecycle | covered for spec | Проверены residency/lease transitions; clock ownership и adapter seam требуют решения перед impl |
| `crates/presentation/src/lib.rs` | covered for spec; migration consumer | Проверен Bevy FixedUpdate adapter; GUI runtime не verified |
| `crates/app/src/bin/headless.rs` | covered for spec; migration consumer | Проверены ручные navigation/streaming/activity calls и scheduler setup |
| `crates/autonomy/src/**` | deferred | Goal selection consumer нужен для phase ordering, но planner internals не менять в TASK-010 |
| `crates/persistence/src/**` | out of batch | Save schema/compaction/durability принадлежат TASK-013/014; только compatibility constraints учтены |
| Bevy/presentation clock implementation | out of batch | Adapter boundary проверяется, но presentation architecture/GUI behavior не расширяется |
| async, multithreading, fairness, planner optimization | deferred | Нет текущего evidence/consumer; revisit после TASK-011/012 |

## Observability / evidence

Добавляемый acceptance evidence должен включать deterministic phase/event log, due queue size/peak, visited work counters, stale-entry/terminal-failure counters и canonical state comparison. Bounded diagnostic trace остаётся отдельным механизмом TASK-011; scheduler не должен использовать trace как единственный proof.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-15 | Проверены simulation/world/navigation/presentation/headless consumers, зафиксированы ownership, target ordering, fast-forward/queue decisions, Scope Ledger, compatibility constraints, acceptance и verification plan; product code/tests не изменялись |
| impl | - [x] | completed | 2026-08-15 | `FastForwardCleanup` исключён из обычного fixed-step order и остаётся fast-forward-only; `cargo fmt --all -- --check` и `cargo check --workspace` прошли |
| test | - [x] | completed | 2026-08-15 | Добавлен navigation regression test для fast-forward-only cleanup и сохранения reservations на обычном fixed step; `cargo test --workspace` прошёл: simulation 32, navigation 18, persistence 13, presentation 5, autonomy 7, world 3, asset-adapter 3; doc-tests и headless smoke прошли; `cargo fmt --all -- --check` успешен |
| review | - [x] | completed | 2026-08-15 | `APPROVED`: `FastForwardCleanup` исключён из обычного fixed-step order; navigation regression подтверждает сохранение reservations и active movement |
| quality | - [x] | completed | 2026-08-15 | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` и headless smoke прошли; tick `1728003`, replay hash `15389113175737531848` |
| docs | - [x] | completed | 2026-08-15 | Зафиксированы implementation contract, quality evidence, unverified surfaces и residual risks в task и `docs/PROJECT_MAP.md` |
| done | - [x] | completed | 2026-08-15 | TASK-010 закрыт после завершения spec, impl, test, review, quality и docs; residual risks и unverified surfaces зафиксированы |

## Review result

Verdict: `CHANGES REQUESTED`.

### Findings

- `[important]` Headless production path обходит canonical scheduler: `crates/app/src/bin/headless.rs:287-326` вручную меняет `world.time.tick`, вызывает navigation/streaming и отдельно `advance_activity_system`; `step_with_external` не используется. Поэтому unified causal ordering и единый source of time не доказаны для фактического navigation/streaming runtime path. Требуется перевести эти операции на external phase hook либо явно зафиксировать отдельный owner/adapter contract и покрыть его headless test.
- `[important]` `SimulationTick` и `GameTime` не разделены observably: `GameTime` по-прежнему содержит только `Tick`, а scheduler имеет только one-step `step()` без fast-forward/semantic due-work policy. Тест `scheduler_step_remains_bounded_for_large_game_time_gap` лишь проверяет один вызов на значении около `u64::MAX`; он не проверяет переход через большой gap и не доказывает missed-work semantics. Требуется реализовать или явно сузить approved contract fast-forward и добавить regression coverage.
- `[important]` Public compatibility `Scheduler::with_system` складывает systems в `legacy_systems` и запускает их после всех phased systems (`crates/simulation/src/lib.rs:1059-1106`). Любой caller, включая existing autonomy/persistence test helpers, может обойти canonical phase order; это оставляет два causal ordering paths. Требуется удалить/закрыть legacy path после миграции либо дать ему explicit phase mapping и проверить preserved behavior.

### Passing evidence

- `cargo test -p replatform-simulation`: 28 unit tests и doc-tests прошли.
- `cargo test -p replatform-presentation -p replatform-autonomy -p replatform-persistence`: 5 + 7 + 13 unit tests и doc-tests прошли.
- `cargo check --workspace` и `cargo fmt --all -- --check` прошли до review.

Passing tests не закрывают перечисленные integration/fast-forward gaps.

## Повторный review

Verdict: `CHANGES REQUESTED` при сохранении исходного TASK-010 contract.

Закрыто предыдущим impl:

- `crates/app/src/bin/headless.rs:287-346` использует scheduler phase hook для movement, streaming и background; ручного `world.time.tick +=` в этом flow больше нет.
- `crates/simulation/src/lib.rs:1051-1137` больше не имеет отдельного `legacy_systems` execution loop; `with_system` маппится в Diagnostics.

Оставшиеся findings:

- `[important]` `Scheduler::advance_to` не реализует fast-forward: любой gap больше одного tick возвращает `GapRequiresPolicy` и оставляет мир на месте (`crates/simulation/src/lib.rs:1090-1117`). Это bounded и безопасно, но не удовлетворяет заявленному target contract, где долгий `GameTime` gap должен обрабатываться explicit semantic due-work policy, и не позволяет long-lived background world progress. Требуется либо реализовать policy для due/background work, либо отдельным task decision сузить TASK-010 acceptance и вынести fast-forward в следующий task до перехода quality.
- `[important]` `GameTime` по-прежнему содержит только `Tick` (`crates/simulation/src/lib.rs:32-35`), а `WorldState` не имеет отдельного `SimulationTick`/execution counter. Scheduler увеличивает тот же `world.time.tick` (`crates/simulation/src/lib.rs:1136`), поэтому разделение causal execution time и semantic calendar time остаётся контрактом на словах. Требуется отдельное representation/mapping либо явное accepted decision, что TASK-010 пока сохраняет Tick-compatible storage и закрывает только ordering boundary.

Остаточный minor risk: внутренние autonomy/persistence test helpers всё ещё используют compatibility `with_system`, который маппит action execution в Diagnostics; production callers используют explicit phases, но test fixtures не являются полным доказательством фазовой регистрации этих consumers.

## Повторный review после semantic fast-forward

Verdict: `CHANGES REQUESTED`.

Закрыто:

- `SimulationTick` теперь отдельный scheduler execution counter и не смешивается с `GameTime` storage.
- Large gap получает bounded semantic fast-forward; active phases не replay-ятся миллиардами fixed ticks.

Новые findings:

- `[important]` `Scheduler::advance_to` запускает fast-forward phases через `no_external_system` (`crates/simulation/src/lib.rs:1124-1142`). Поэтому streaming/navigation adapters не получают `Background`/`Streaming` callbacks при semantic time jump. При fast-forward canonical `WorldState` time изменится, а external residency/leases/movement state могут остаться на старом времени. Требуется external-aware fast-forward entrypoint либо явная гарантия, что такие adapters не участвуют в semantic jump, с соответствующим acceptance test.
- `[important]` Fast-forward молча оставляет active action/movement/reservation state в прежнем runtime состоянии (`crates/simulation/src/lib.rs:1124-1127`); текущий test специально подтверждает queued action без interruption/replan. После скачка `GameTime` это может оставить stale reservation/route и вечное Running состояние. Требуется terminal cleanup/recovery contract для skipped active state либо explicit rejection для worlds with active runtime work; добавить negative test на stale state.

`cargo test` evidence подтверждает unit behavior, но не закрывает эти external/lifecycle paths.

## Review после terminal cleanup

Verdict: `CHANGES REQUESTED`.

### Findings

- `[important]` `FastForwardCleanup` включён в обычный `SimulationPhase::ORDER` (`crates/simulation/src/lib.rs:1040-1050`), хотя его external semantics предназначены только для semantic fast-forward (`crates/simulation/src/lib.rs:1166-1177`). Headless adapter без различения режима на каждом обычном `step_with_external` вызывает `reservations.release_sim(SimId(1))` и `release_sim(SimId(2))` перед фазой `Movement` (`crates/app/src/bin/headless.rs:297-305`). Затем `advance_reserved_movement` видит отсутствующую reservation, запускает interruption/replan path (`crates/navigation/src/lib.rs:788-809`) вместо штатного движения. Это нарушает preserved navigation lifecycle и может превращать каждый fixed step в лишний replan/terminal failure. Требуется исключить fast-forward-only cleanup из обычного `ORDER` либо передавать режим выполнения в adapter; добавить regression/integration test с реальным `ReservationTable`, подтверждающий сохранение reservation и прогресс movement на обычном шаге.

### Passing evidence

- `cargo test -p replatform-simulation`: 32 unit tests и doc-tests прошли.
- `cargo test --workspace`: simulation 32, navigation 17, persistence 13, presentation 5, autonomy 7, world 3, asset-adapter 3; doc-tests прошли.
- `cargo run -p replatform-app --bin replatform-headless`: прошёл, tick `1728003`, replay hash `15389113175737531848`.

Passing tests и headless smoke не закрывают найденный lifecycle-риск: smoke не утверждает, что reservation сохраняется на каждом обычном movement step.

## Повторный review после fast-forward-only cleanup

Verdict: `APPROVED`.

Findings не обнаружены. `SimulationPhase::ORDER` содержит только обычные 9 fixed-step phases; `FastForwardCleanup` вызывается только в semantic fast-forward path. Новый navigation regression проверяет, что обычный `step_with_external` не вызывает cleanup и не освобождает active reservation/movement state.

Остаточные риски: GUI runtime и production-scale long-gap behavior остаются вне проверенного scope; headless smoke не является доказательством всех streaming/navigation fast-forward combinations.

Проверенное evidence:

- `cargo test --workspace`: simulation 32, navigation 18, persistence 13, presentation 5, autonomy 7, world 3, asset-adapter 3; doc-tests прошли.
- `cargo fmt --all -- --check` прошёл.
- `cargo run -p replatform-app --bin replatform-headless` прошёл: tick `1728003`, replay hash `15389113175737531848`.

## Documentation result

TASK-010 зафиксировал concrete scheduler boundary в `replatform-simulation`: обычный `step_with_external` исполняет 9 deterministic phases, отдельный `SimulationTick` считает execution steps, а `GameTime` остаётся canonical semantic tick-compatible storage. `advance_to_with_external` выполняет bounded semantic fast-forward, обрабатывает due/background и streaming hooks, а `FastForwardCleanup` очищает active action/movement state и позволяет external adapters освободить reservations.

Проверенные результаты: fast-forward regression, normal navigation reservation lifecycle, workspace tests, doc-tests, formatting, Clippy и headless smoke. Не проверены GUI runtime, production-scale performance, whole-run replay digest и все возможные streaming/navigation adapter combinations при semantic fast-forward; эти поверхности относятся к последующим задачам или отдельному runtime evidence.

Ограничение среды: Git metadata недоступен, поэтому `git status --short` не может быть использован для diff audit.
