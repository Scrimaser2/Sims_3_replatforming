---
id: TASK-016
title: "Sim-to-Sim Interactions"
status: done
current_step: done
step_status: completed
updated: 2026-08-22
---

# Цель

Соединить social need, deterministic target selection, preconditions, participant reservations, local navigation, interaction execution, motive/relationship effects и cleanup в одну bounded causal chain для двух Sims.

# Проверенное текущее состояние

- `replatform-simulation` владеет `Sim`, `WorldState`, fixed `Tick`, action lifecycle, `SimulationContext`, canonical relationships/emotions и validated `apply_social_interaction`.
- `apply_social_interaction` уже проверяет actor/target, self-edge, current tick, optional `SimulationContext.sim_lots` location, bounded dedup и применяет relationship/emotion/trace effects атомарно относительно этой операции. Она не выбирает target и не инициирует navigation.
- `Sim` содержит только `hunger: Motive`; отдельного social-need motive нет. `ActionKind` содержит только food/rest/object actions, а `Action.target` может ссылаться только на `ObjectId`.
- `replatform-autonomy::Planner` выбирает только `SatisfyHunger`/`Rest`, не читает social need/relationship disposition и не создаёт social intent.
- `replatform-navigation` владеет deterministic house routes, per-Sim route reservations, movement progression, preemption, replan limit `MAX_REPLAN_ATTEMPTS = 3` и release при terminal movement outcome. Оно не владеет social state и не резервирует пару участников атомарно.
- Scheduler предоставляет `Autonomy`, `Actions`, `Movement`, `Reservations`, `Background` и external adapter seam. Текущий headless binary вручную оркестрирует social call, navigation и autonomy в разных фрагментах; общей interaction coordinator boundary нет.
- `SimulationContext.sim_lots` — текущий source of truth для Sim→Lot, `WorldState.sim_positions` — source of truth для house cell positions. Участник может быть неактивным/background/historical, иметь текущий movement или быть уже занят reservation.
- Existing save/compaction boundaries сериализуют `Sim` и relationship aggregates; transient navigation reservations, active movement coordination и scheduler state не являются persisted continuation state.
- Workspace не содержит async runtime, locks, multiplayer/network transport или generic job system. GUI не является verified runtime boundary.

# Архитектурное решение

## Ownership и dependency direction

```text
simulation: Sim/social need + canonical social effect
       ↑                 ↑
autonomy: read-only intent/target policy
       ↑                 ↑
navigation: route + movement reservations
       ↑
app interaction coordinator: cross-crate causal orchestration
```

- `simulation` остаётся единственным владельцем mutable relationship/emotion state и единственным исполнителем `apply_social_interaction`.
- `autonomy` получает read-only `WorldState`/`SimulationContext` и возвращает typed social intent; он не мутирует relationships, emotions, reservations или world positions.
- `navigation` остаётся владельцем route/movement reservation semantics; social coordinator не дублирует route algorithm и вызывает существующий API.
- Cross-crate coordinator размещается в named app module (с отдельным library boundary, если это требуется для integration tests), потому что только app уже зависит от autonomy, navigation, persistence и simulation. Он владеет только transient interaction attempts and participant locks; это не второй social graph owner.
- Participant lock — bounded transient table keyed by `SimId`, с atomic pair claim, deterministic ordering and release. Он не сериализуется и не восстанавливается как gameplay state.

## Минимальная interaction family

MVP использует только `Greet`. Остальные `Compliment`, `Help`, `Insult`, `Challenge`, `Apologize` остаются существующими direct-domain API, но не получают autonomous navigation pipeline в TASK-016. Это ограничивает tuning и не превращает задачу в generic interaction library.

Social need добавляется как persisted `Motive`-совместимое состояние `Sim.social_need` с additive serde compatibility (`#[serde(default)]` для старых JSON artifacts). Default — satisfied need; deterministic decay uses simulation tick, а успешный `Greet` восстанавливает social need обоих участников. Точная скорость decay — named task-local constant; wall clock не используется.

Добавление поля является additive serialized contract change: `CURRENT_SCHEMA_VERSION` не повышается, но save/load, v0 migration и compacted materialization обязаны принимать отсутствующее поле как default и сохранять populated value. Transient coordinator/reservation state в save schema не добавляется.

## Target selection и preconditions

- Planner создаёт intent только когда actor social need пересекает named threshold и actor находится в `Active` или `NearBackground` activity level.
- Candidate target должен быть другим known Sim, иметь допустимый activity level, valid Sim→Lot и house position, не иметь active movement и не быть participant-locked. Historical Sims и missing location исключаются.
- Для MVP candidate должен находиться в том же lot: local route can reach the target cell, а `SocialContext.lot_id` может пройти existing simulation validation. Межлотная travel/macro route orchestration deferred.
- Selection deterministic: filter by preconditions, then order by `(route_cost if available, target SimId)`; if route search is intentionally deferred until coordinator, stable `SimId` ordering is the fallback. No random target choice and no full historical scan.
- Target selection is read-only and must not reserve or mutate state. Claim happens only after intent validation in coordinator.

## Causal state machine

```text
Idle -> IntentSelected -> ParticipantsClaimed -> RouteReserved
     -> Moving -> ReadyToInteract -> Applied -> Released
```

Any failure after `ParticipantsClaimed` releases participant claim and navigation reservation before returning a terminal or bounded retry outcome. `Applied` is entered only after both participants are still valid, same-lot, at expected positions/context and the canonical `apply_social_interaction` succeeds.

- Coordinator generates a stable `InteractionId`/request sequence for the attempt. It must not call `apply_social_interaction` before route completion.
- Actor route uses current `WorldState.sim_positions` to the target's current cell and existing `find_route`/`start_reserved_movement` APIs.
- Target is participant-locked but does not get a fake movement reservation. If target moves, changes lot, becomes unavailable, or loses valid position before execution, the attempt terminates without relationship/emotion/motive effects.
- At `ReadyToInteract`, coordinator builds `SocialInteractionRequest { kind: Greet, actor, target, context: SocialContext { tick: world.time.tick, lot_id } }` and delegates all social effects to simulation.
- On success, coordinator releases locks and navigation reservation, emits typed bounded trace/replay records for intent, reservation, route completion, interaction outcome and cleanup, and restores both social needs.

## Failure and retry policy

Typed coordinator outcomes must distinguish at least:

- `SocialNeedNotDue`, `InvalidActor`, `InvalidTarget`, `SelfInteraction`;
- `HistoricalParticipant`, `MissingPosition`, `ParticipantBusy`, `ParticipantMoved`, `LotMismatch`;
- `NoRoute`, `ReservationBlocked`, `LostReservation`, `Interrupted`;
- delegated `SocialInteractionFailure` and `RepeatedFailureExhausted`.

Retry is bounded by a named maximum of three attempts per intent. Retries use deterministic sequence/backoff and re-read current positions/availability; they never reuse a successful interaction ID. After exhaustion, the coordinator releases all resources, records terminal failure, and leaves relationships/emotions/social needs unchanged. No unbounded queue, background retry task, async spawn or wall-clock delay is introduced.

## Scheduler and lifecycle integration

- The coordinator is invoked from the existing `Autonomy`/external adapter seam in deterministic SimId order; route progression remains in `Movement` and social application occurs only at the explicit interaction boundary.
- Normal fixed-step execution must preserve existing scheduler phase order. Fast-forward must not apply a skipped social interaction and must release transient participant/navigation resources through the existing cleanup seam.
- Interruption, preemption, route invalidation, target movement and fast-forward all converge on one cleanup path. No participant remains locked and no Sim remains permanently `Running` after terminal failure.
- No concurrency primitive is needed: current scheduler and coordinator are synchronous and caller-ordered. If future parallel execution is introduced, this task's deterministic pair-claim ordering is the invariant to preserve.

# Scope

- add a minimal persisted social-need motive with backward-compatible default semantics;
- extend autonomy with one deterministic `Greet` intent/target policy;
- add app-owned transient interaction coordinator and bounded participant claims;
- connect coordinator to existing local navigation route/reservation/movement APIs;
- delegate final social/motive/relationship effects to canonical simulation owners;
- cover terminal cleanup, bounded retries, interruption, moved/unreachable/busy participants and same-lot preconditions;
- add cross-crate/headless deterministic replay coverage and save/compaction compatibility tests for social need.

# Out of scope

- autonomous `Compliment`, `Help`, `Insult`, `Challenge`, `Apologize` pipelines;
- inter-lot/district social travel, macro-route social leases and streaming policy;
- generic job/behavior tree/interaction plugin system or fairness policy;
- multiplayer, networking, async tasks, locks, database/cloud storage or distributed reservations;
- family/genealogy/household semantics and population lifecycle;
- new social graph owner, directed reputation, social roles or full pair matrix;
- GUI/presentation interaction UX and production-scale population workload;
- persisting transient participant locks, route reservations, active movement or retry queues.

# Acceptance criteria

- A low-social-need active Sim selects a deterministic valid target or produces a typed no-target outcome without mutation.
- Actor/target ownership, activity, location, position, busy and self checks occur before any reservation or effect.
- Participant pair claim is atomic, bounded, deterministic and released on every success, failure, interruption, preemption and fast-forward cleanup path.
- Existing navigation route/reservation APIs are used; route failure, lost reservation, target movement and interruption produce typed terminal/retry outcomes and never leave `Running`/locked state.
- Successful local `Greet` executes exactly once through `apply_social_interaction`, changes canonical relationship/emotion state and restores both social needs; duplicate/replayed successful ID does not apply twice.
- Repeated route/availability failure stops after three deterministic attempts and does not mutate relationship, emotion or social-need state.
- Equal initial world/context/seed and equal ordered intents produce equal target choices, reservations, trace/replay digest, final positions, motives and relationship state.
- Save/load and compaction preserve `social_need` with old JSON payloads defaulting safely; transient coordinator state is absent from persisted snapshots.
- Active work and retry memory are bounded by participant capacity/attempt limit; no scan proportional to historical relationship events is introduced.

# Verification plan

- `simulation` unit tests: social-need motive decay/restore, serde default compatibility, and no effect before canonical execution.
- `autonomy` unit tests: threshold, candidate filtering, deterministic target tie-break and no-target explanation.
- app integration tests in a dedicated `tests/` file: successful causal chain, same-lot preconditions, busy/moved target, no position, no route, reservation conflict, lost reservation, interruption, retry exhaustion and cleanup assertions.
- navigation-focused regression only where coordinator integration exposes an existing reservation seam; do not duplicate route algorithm tests.
- persistence tests: save/load and compact/materialize preserve populated social need; old serialized payload without the field defaults; coordinator locks/reservations are not serialized.
- headless repeat-run fixture: compare final social snapshot, motive values, positions, bounded trace and replay digest across equal-seed runs.
- Quality later: repository fmt, check, Clippy, workspace/doc-tests and headless smoke. GUI, concurrent execution, district-scale workload and real durable deployment remain unverified.

# Open questions / explicit assumptions

- Assumption for this MVP: social need is a persisted `Motive` field on `Sim`, not a new generic need framework. If product requires a separate need taxonomy, split it into a follow-up task.
- Assumption for this MVP: autonomous social target must already share a lot; cross-lot social travel belongs to a later task after district travel policy is specified.
- Assumption for this MVP: target remains stationary while claimed; moving target causes bounded retry/terminal failure rather than implicit target chasing.
- The exact social-need decay constant and trace event names are implementation decisions, but must be named, deterministic and covered by tests; they must not alter existing direct social API semantics.
- No schema version bump is planned because the new field is additive with serde default, but legacy populated artifacts must be tested explicitly before claiming compatibility.

# Scope Ledger

| Контур | Статус | Владелец / граница |
| --- | --- | --- |
| `simulation` social need and canonical effects | implementation target | persisted Sim motive, validation, social effect owner |
| `autonomy` | narrow integration | read-only need/relationship target intent; no mutation |
| `navigation` | consumed integration | existing route/reservation/movement APIs; no redesign |
| `app` interaction coordinator | implementation target | transient participant claims, causal state machine, retry/cleanup |
| `persistence` save/compaction | compatibility integration | additive social-need field; no transient reservation state |
| `headless` | verification integration | deterministic end-to-end scenario and replay evidence |
| presentation/GUI | out of scope | no verified runtime consumer |
| genealogy/family/population | out of scope | TASK-017/020/021/022 future owners |

# Архитектурный вывод

The smallest coherent design is an app-owned synchronous coordinator over existing autonomy, navigation and simulation boundaries. Simulation remains the only social-state owner; navigation remains the only route/reservation owner; transient pair claims are coordinator-owned and never persisted. A single local `Greet` path provides the causal chain while avoiding a generic interaction framework, inter-lot travel policy and broad action-schema redesign.

# Фактический результат и evidence

- В `simulation` добавлен persisted `Sim.social_need` с social-specific serde default, validation, lazy decay/restore и canonical social effects.
- В `autonomy` добавлены deterministic `SocialInteractionIntent` и local same-lot target selection с threshold, activity, movement и action-busy filtering.
- В `app` добавлен synchronous `InteractionCoordinator`: typed preconditions, atomic bounded participant claims, existing navigation route/reservation APIs, three-attempt retry, typed terminal outcomes, movement/reservation cleanup, exact-once delegation в `apply_social_interaction` и fast-forward interrupt hook.
- В `headless` подключена causal chain `Planner → InteractionCoordinator → Scheduler Movement/FastForwardCleanup`; interaction intent/reservation/outcome/cleanup записываются в replay fixture.
- Replay contract расширен typed interaction lifecycle events; fixture schema поднята до `2`, version `1` явно unsupported, а canonical digest включает `ReplayRecord::InitialState.schema_version`.
- Persistence/compaction сохраняют `social_need`; legacy save/compacted payload без поля получают единый social default; coordinator state/reservations не persisted.

Проверенное evidence:

- `cargo fmt --all -- --check` — pass;
- `cargo check --workspace` — pass;
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — pass после одного mechanical bool-comparison fix;
- `cargo test --workspace` — pass: simulation 41, persistence 31, app 11, autonomy 11, navigation 18, presentation 5, world 3, asset-adapter 3, durable-storage integration 1, performance 2; doc-tests pass;
- headless repeat-run smoke — pass: tick `1728015`, replay hash `13956525922695233200`, replay digest `1834775512969713281`.

# Residual risks / unverified surfaces

- Replay fixture v1 migration не реализована: старые v1 artifacts намеренно отвергаются как `UnsupportedVersion`; отдельная migration policy остаётся follow-up.
- Coordinator claims, active interaction и navigation reservations transient и не восстанавливаются из save/compaction; crash/restart во время активного `Greet` не моделируется.
- Runtime wiring проверено на headless scheduler seam; presentation/GUI consumer, concurrent callers, multiplayer/networking и production event loop не проверены.
- Headless сохраняет отдельные legacy direct social/navigation sub-scenarios для существующего coverage; только новый local `Greet` path проходит через coordinator lifecycle.
- Проверены малые deterministic fixtures; district-scale population workload, fairness/starvation policy, inter-lot social travel и durable replay storage остаются вне scope.

# Review findings

Статус повторного review: **CHANGES REQUESTED**. Исправления внесены на impl; их regression verification ожидает отдельного test этапа.

1. **P1 — coordinator не проверяет social-need precondition на своей публичной границе.** `crates/app/src/interaction.rs:73-87,203-245` валидирует участников, но не проверяет `social_need.value_at(world.time)` против порога autonomy. Любой вызывающий код может передать вручную собранный `Greet` для Sim с достаточной social need, получить reservation/navigation и применить социальный эффект. Нужно либо сделать intent доверенным непубличным результатом planner, либо повторить invariant в coordinator; добавить regression на direct `start` с satisfied need.

2. **P1 — target selection исключает корректного co-located участника.** `crates/autonomy/src/lib.rs:104-107` отбрасывает target с той же `CellId`, хотя MVP разрешает двух разных Sims на одном lot, а coordinator уже имеет fast path для одинаковой позиции (`crates/app/src/interaction.rs:118`). Такой valid local `Greet` не стартует через autonomy. Нужно убрать лишний фильтр или явно зафиксировать запрет co-location во всём контракте; добавить regression.

3. **P1 — planner выбирает занятого target и не делает fallback.** `crates/autonomy/src/lib.rs:101-107` фильтрует movement, но не queued/running action. При минимальном `SimId` занятого кандидата planner выдаёт intent, после чего coordinator возвращает `ParticipantBusy`, даже если следующий кандидат валиден. Нужно синхронизировать candidate preconditions с coordinator или определить bounded re-selection; добавить regression с busy первым и valid вторым target.

4. **P1 — compacted legacy default отличается от SavePayload default.** `crates/persistence/src/compacted.rs:30-35` использует `#[serde(default)]`, то есть при отсутствии поля создаёт `Motive::default()` с rate `-0.00001`, тогда как `Sim` использует social-specific default с rate `-0.00005` (`crates/simulation/src/types.rs:302-304`). Старый compacted artifact после materialize получает другую динамику social need. Нужно вынести/переиспользовать один canonical default и проверить legacy compacted envelope без поля.

5. **P1 — acceptance coverage не подтверждает заявленные failure/cleanup paths.** `crates/app/tests/sim_to_sim_interactions.rs` покрывает только success-after-route и no-route retry exhaustion. Нет regression evidence для busy/moved target, reservation conflict/lost reservation, interruption, same-cell execution, duplicate/replayed success и fast-forward cleanup; поэтому утверждения acceptance о typed terminal outcomes, exact-once и освобождении состояния остаются непроверенными. Добавить минимальные focused tests перед повторным review.

## Повторный review после impl/test

Предыдущие findings по social-need guard, co-location, busy-target filtering и compacted default закрыты и подтверждены тестами. Review остаётся **CHANGES REQUESTED**:

1. **P1 — terminal cleanup не очищает `WorldState.movements`.** При moved target (`crates/app/src/interaction.rs:161-167`) и публичном `interrupt` (`:193-201`) вызывается `release_pair`, который освобождает только `ReservationTable`; `ReservationTable::release_sim` также не удаляет `world.movements` (`crates/navigation/src/reservations.rs:395-402`). Поэтому actor может остаться с активным movement после завершения interaction, а следующий scheduler tick продолжит/обработает stale movement. Это нарушает acceptance «не оставлять `Running`/locked state». Cleanup должен вызывать navigation terminal interrupt с доступом к `WorldState`; добавить assertions на отсутствие movement.

2. **P1 — coordinator не проверяет существующие navigation reservations до pair claim.** `validate_participants` (`crates/app/src/interaction.rs:204-250`) не получает `ReservationTable` и проверяет только `world.movements` и front action. Участник с reservation без movement может быть принят как свободный; затем coordinator создаёт новую interaction поверх уже занятого navigation state. Нужно включить reservation ownership в precondition и добавить reservation-conflict regression.

3. **P1 — остаются непокрытые acceptance paths.** Даже после добавленных regressions нет coordinator-level тестов для lost reservation, reservation conflict, duplicate/replayed successful interaction ID и fast-forward cleanup. Existing simulation replay/dedup tests не доказывают causal chain coordinator → navigation → `apply_social_interaction`. Добавить focused tests с проверкой `world.movements`, reservations, relationship count и social needs.

4. **P1 — coordinator не подключён к production runtime/headless causal path.** `InteractionCoordinator` используется только в `crates/app/tests/sim_to_sim_interactions.rs`; в `crates/app/src/bin/headless.rs:254-299` социальные эффекты вызываются напрямую через `apply_social_interaction`, а navigation оркестрируется отдельным ручным циклом (`:300-401`). Нет runtime вызовов `Planner::choose_social_intent`, `InteractionCoordinator::start/advance/interrupt` и нет fast-forward hook, который очищает его claims/active state. Поэтому acceptance подтверждён только isolated integration tests, а не observable headless/scheduler behavior.

## Финальный review после runtime wiring/test

Предыдущий runtime wiring finding закрыт headless Movement/FastForwardCleanup сценариями и 11 app regressions. Остаётся один блокер:

1. **P1 — coordinator causal chain не входит в replay fixture/digest.** Headless действительно выполняет `Planner → InteractionCoordinator` (`crates/app/src/bin/headless.rs:301-375`), но `replay_events` не получает ни intent, ни coordinator reservation/completion/interrupt records; digest строится только из `fixture.events` (`:33-51`), куда добавлены navigation/streaming/terminal события. Поэтому повторный headless run проверяет одинаковые final state и trace hash, но replay digest не содержит и не может воспроизвести social interaction causal path. Нужно добавить versioned replay records для coordinator lifecycle либо явно включить эти события в существующий replay event contract и regression на digest sensitivity.

2. **P1 — replay fixture schema version не изменён после расширения event vocabulary.** Новые enum variants добавлены в `ReplayExternalEvent` (`crates/simulation/src/replay.rs:39-67`), но `CURRENT_REPLAY_FIXTURE_VERSION` остаётся `1` (`crates/persistence/src/lib.rs:18`), а `encode/decode_replay_fixture` принимают version `1` без migration (`crates/persistence/src/save.rs:22-45`). Старый reader с version `1` не сможет декодировать новый fixture с interaction events, хотя metadata заявляет совместимую schema. Нужно либо bump version и явно reject старые readers/добавить migration, либо зафиксировать backward-compatible envelope strategy и regression для обоих поколений.

## Повторный review после schema bump

Schema version `2` и legacy rejection подтверждены тестами. Остаётся один residual blocker:

1. **P1 — replay digest не привязан к fixture schema version.** `ReplayDigest::VERSION` остаётся `replay-digest-v1` (`crates/simulation/src/replay.rs:146-149`), а `digest_fixture` (`crates/app/src/bin/headless.rs:34-52`) записывает initial state без `ReplayFixture.schema_version`. Поэтому version `1` и version `2` fixtures с одинаковым initial state/event sequence могут получить одинаковый digest, хотя их decode/compatibility contract различается. Нужно bump digest domain/version либо включить fixture schema version в canonical initial digest record и добавить cross-version non-equality regression.

## Impl после digest binding review

`ReplayRecord::InitialState` теперь содержит `schema_version`, а `digest_fixture` передаёт туда `ReplayFixture.schema_version`; digest canonical record различает fixture generations без изменения hash algorithm. Тесты ожидают отдельного `test` этапа.

## Финальный review после digest binding/test

Оба replay findings закрыты: fixture version `2` явно отвергает legacy `1`, а digest canonical initial record включает schema version. `cargo fmt --all -- --check`, schema/digest regressions, полный workspace и headless smoke подтверждены. Новых блокеров review не найдено; задача готова к `quality`.

## Impl после schema review

`CURRENT_REPLAY_FIXTURE_VERSION` поднят до `2`. Existing encode/decode contract теперь явно отвергает version `1` как `UnsupportedVersion`; migration старого event vocabulary не добавляется в scope TASK-016. Regression verification ожидает отдельного `test` этапа.

## Impl после runtime wiring review

`replatform-headless` теперь выбирает social intent через `Planner`, запускает и advances `InteractionCoordinator` через scheduler Movement phase, а отдельный fast-forward scenario вызывает coordinator interrupt на `FastForwardCleanup`. Manual navigation scenario получает явное восстановление позиции после causal interaction. `cargo fmt --all`, `cargo check --workspace` и headless smoke прошли; regression tests ожидают отдельного `test` этапа.

## Impl после повторного review

Coordinator теперь принимает `WorldState` в interrupt/abort cleanup, вызывает `interrupt_movement` вместе с release reservations и проверяет занятые navigation reservations до pair claim. `cargo fmt --all` и `cargo check --workspace` прошли; тестовые вызовы нового interrupt API и regressions ожидают следующего `test` этапа.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-22 | Проверены simulation social/action/context, autonomy planner, navigation route/reservation/movement, scheduler seams, headless wiring и persistence boundaries. Зафиксированы MVP `Greet`, persisted social need с additive serde default, app-owned transient coordinator, bounded participant claims/retries, cleanup state machine, acceptance, verification plan, open assumptions и Scope Ledger; product code и tests не изменялись |
| impl | - [x] | completed | 2026-08-22 | Добавлены `Sim.social_need` с serde default, autonomy `SocialInteractionIntent`, app-owned `InteractionCoordinator` с bounded pair claims/3-attempt retry, existing navigation integration, canonical `Greet` execution, motive restore и failure/completion trace. `cargo fmt --all -- --check` и `cargo check --workspace` прошли; tests не изменялись и не запускались |
| test | - [x] | completed | 2026-08-22 | Добавлены autonomy target-selection tests (2), app coordinator integration tests (2), save/compaction social-need roundtrip и legacy JSON default regressions; persistence 29/29, simulation 39/39, autonomy 9/9, app coordinator 2/2, полный `cargo test --workspace` и doc-tests прошли. Headless smoke: tick `1728003`, replay hash `15389113175737531848`, replay digest `3265722461393125608` |
| review | - [x] | completed | 2026-08-22 | CHANGES REQUESTED: fixture schema bump и legacy rejection закрыты, но digest domain не привязан к schema version. Пользователь подтвердил возврат к `impl` |
| review (final) | - [x] | completed | 2026-08-23 | APPROVED: schema v2/legacy rejection и digest schema binding закрыты и покрыты regressions; новых findings нет. Ожидается явный переход к `quality` |
| impl (replay schema) | - [x] | completed | 2026-08-23 | `CURRENT_REPLAY_FIXTURE_VERSION` повышен до `2`; version `1` явно отвергается existing decoder без silent reinterpretation. Тесты ожидают отдельного `test` этапа |
| test (replay schema) | - [x] | completed | 2026-08-23 | Добавлен persistence regression для v2 interaction-event roundtrip и rejection legacy v1 artifact. Persistence 31/31, полный `cargo test --workspace`, doc-tests и headless smoke прошли; simulation 40, app 11, headless digest `10879725009536339124` |
| impl (digest binding) | - [x] | completed | 2026-08-23 | `ReplayRecord::InitialState` дополнен `schema_version`; headless digest теперь включает fixture schema generation. `cargo fmt --all` и `cargo check --workspace` прошли; тесты ожидают отдельного `test` |
| test (digest binding) | - [x] | completed | 2026-08-23 | Добавлена regression на digest non-equality для schema versions `1` и `2`. Simulation 41/41, persistence 31/31, app 11/11, полный workspace/doc-tests и headless smoke прошли; headless digest `1834775512969713281` |
| impl (review fixes) | - [x] | completed | 2026-08-22 | Исправлены coordinator social-need guard с typed `SocialNeedSatisfied`, co-located target selection, busy-target filtering и canonical `default_social_need` для compacted legacy serde. `cargo fmt --all -- --check` и `cargo check --workspace` прошли без warnings; тесты не изменялись и не запускались |
| test (review regressions) | - [x] | completed | 2026-08-22 | Добавлены autonomy regressions для co-located/busy target, app regressions для satisfied need/co-located success/moved target/interruption и persistence regression для legacy compacted default. Focused tests, `cargo test --workspace`, doc-tests, fmt check и headless smoke прошли; headless tick `1728003`, replay hash `15389113175737531848`, replay digest `3265722461393125608` |
| impl (cleanup fixes) | - [x] | completed | 2026-08-22 | `InteractionCoordinator` теперь очищает actor movement при abort/interrupt и учитывает существующие navigation reservations до claims; `cargo fmt --all` и `cargo check --workspace` прошли. Тесты не изменялись и ожидают отдельного `test` |
| test (cleanup regressions) | - [x] | completed | 2026-08-22 | Обновлён interrupt API и добавлены app regressions для reservation conflict, lost reservation/stale movement cleanup и replay exact-once. Focused app 9/9, полный workspace/doc-tests и headless smoke прошли; tick `1728003`, replay hash `15389113175737531848`, replay digest `3265722461393125608` |
| impl (runtime wiring) | - [x] | completed | 2026-08-22 | Headless подключает Planner → InteractionCoordinator → scheduler Movement/ FastForwardCleanup hooks; direct legacy social/navigation checks сохранены отдельно. `cargo fmt --all`, `cargo check --workspace` и headless smoke прошли; tick `1728015`, replay hash `13956525922695233200`, replay digest `12056463204175250031`; тесты не изменялись |
| impl (replay lifecycle) | - [x] | completed | 2026-08-22 | Добавлены typed `InteractionIntent`, `InteractionReservation`, `InteractionOutcome`, `InteractionCleanup` replay events; headless записывает completed и fast-forward interrupted causal paths в fixture/digest. `cargo fmt --all`, `cargo check --workspace` и headless smoke прошли; tick `1728015`, replay hash `13956525922695233200`, replay digest `10879725009536339124`; тесты не изменялись |
| test (replay lifecycle) | - [x] | completed | 2026-08-23 | Добавлен simulation replay regression: lifecycle events serde roundtrip и digest sensitivity к outcome/cleanup changes. Simulation replay 8/8, persistence replay fixture, полный `cargo test --workspace`, doc-tests и headless smoke прошли; simulation 40 tests, headless tick `1728015`, replay hash `13956525922695233200`, replay digest `10879725009536339124` |
| test (runtime wiring) | - [x] | completed | 2026-08-22 | Добавлены scheduler Movement integration и FastForwardCleanup coordinator regressions. Focused app 11/11, полный `cargo test --workspace`, doc-tests и headless smoke прошли; tick `1728015`, replay hash `13956525922695233200`, replay digest `12056463204175250031` |
| quality | - [x] | completed | 2026-08-23 | `cargo fmt --all -- --check`, `cargo check --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, полный `cargo test --workspace`, doc-tests и headless smoke прошли. Clippy потребовал mechanical fix `== false` → `!`; после fix повторный Clippy успешен. Headless tick `1728015`, replay hash `13956525922695233200`, replay digest `1834775512969713281` |
| docs | - [x] | completed | 2026-08-23 | Зафиксированы фактический scope/result, quality evidence, replay schema v2 decision и residual risks; GUI, concurrency, v1 replay migration, production-scale workload и durable active-interaction recovery остаются unverified/out of scope |
| done | - [x] | completed | 2026-08-23 | TASK-016 закрыта после spec → impl → test → review approval → quality → docs. Residual risks сохранены в разделе выше |
