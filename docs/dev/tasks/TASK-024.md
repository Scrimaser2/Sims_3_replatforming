---
id: TASK-024
title: "Replay Risk Closure и Headless Fixture Runner"
status: done
current_step: done
step_status: completed
updated: 2026-08-16
---

# Цель

Закрыть подтверждённые остаточные риски TASK-011: восстановить repository quality gate и доказать whole-run deterministic replay через headless boundary.

# Проверенное текущее состояние

- `crates/simulation/src/lib.rs`: `ReplayDigest` и typed `ReplayRecord` существуют; TASK-011 quality blocker `large_enum_variant` закрыт локальным обоснованным suppression.
- `crates/app/src/bin/headless.rs`: headless smoke использует только bounded `SimulationTrace::replay_hash()`; fixture не загружается и whole-run digest не сравнивается.
- `crates/persistence/src/lib.rs`: `ReplayFixture` умеет versioned JSON encode/decode и semantic validation, но отдельного runner/replay orchestration нет.
- Workspace tests, fmt, check и headless smoke проходят; GUI runtime, production-scale replay и durable storage не проверены.

# Архитектурное решение

- `simulation` владеет canonical state, `ReplayDigest` и typed record semantics; он не знает о JSON fixture storage и app entrypoint.
- `persistence` владеет `ReplayFixture` schema/version/semantic validation и encode/decode; он не запускает simulation и не становится источником runtime state.
- `app` владеет headless orchestration и concrete fixture verification runner. Новая trait/generic abstraction не нужна.
- На этом этапе fixture является versioned ordered transcript: runner декодирует fixture, валидирует initial state, повторно строит digest из initial state + events и сравнивает его с digest capture-run. Полноценное event-driven применение каждого внешнего события не вводится молча: текущие `ReplayExternalEvent` смешивают inputs и derived outcomes, а `TopologyChange` не содержит payload topology.
- Полное canonical final-state сравнение выполняется между двумя одинаковыми deterministic headless runs; fixture round-trip участвует в digest/transcript verification. Event-driven replay с authoritative input semantics остаётся отдельным follow-up, если понадобится production replay.

# Scope

- Добавить минимальный headless fixture runner или эквивалентный boundary adapter.
- Зафиксировать initial canonical state, ordered typed external events и terminal outcome в fixture/digest path.
- Выполнить encode/decode, transcript verification и повторный deterministic headless run с сравнением полного canonical final state и whole-run digest.
- Добавить regression tests для повторяемости, mutation initial state/event/order и rejected invalid fixture.
- Уточнить и проверить ownership/order validation внешних replay events.

# Out of scope

Performance harness и long-run workload — TASK-012; historical compaction и durable storage — TASK-013/014; GUI replay viewer/runtime — отдельная задача.

# Зависимости

TASK-011.

# Preserved contracts

- Не менять `SaveEnvelope`/`SavePayload` и default canonical save schema.
- Не менять bounded `SimulationTrace::replay_hash()` и presentation consumers.
- Не добавлять filesystem/database storage, GUI runtime или production benchmark.
- Schema/version changes для `ReplayFixture` допускаются только с явной compatibility policy; предпочтительно сохранить текущий v1 fixture shape, если digest можно сравнить transiently в runner.

# Acceptance

- `cargo clippy --workspace --all-targets --all-features -- -D warnings` проходит для нового implementation scope.
- Один и тот же serialized fixture после decode/transcript verification даёт одинаковый `ReplayDigest`; два deterministic headless runs дают одинаковый full canonical final state.
- Capture → encode → decode → transcript verification не меняет fixture fields и даёт тот же digest, что capture-run.
- Изменение initial state, simulation version, event payload или event order меняет digest либо даёт явную compatibility/validation error.
- Headless smoke exercises fixture load/replay boundary, а bounded trace hash остаётся отдельным diagnostic API.
- Existing canonical save schema и presentation consumers не изменяются без отдельного решения.
- Unverified GUI, production-scale и durable-storage surfaces явно остаются за scope.
- Runner явно документирует, что event-driven authoritative replay не доказан текущим transcript verification path.

# Verification / risks

Минимально достаточные проверки: focused unit/serialization tests, deterministic headless contract test, `cargo test --workspace`, fmt, check, Clippy и headless smoke. Риск synthetic/headless scenario не отражает production workload; это покрывается TASK-012. Git diff audit остаётся недоступен из-за отсутствия Git metadata.

## Фактический результат

TASK-024 закрыл runtime replay-risk в согласованной transcript boundary. Headless runner захватывает initial canonical state и typed ordered events на фактических streaming/navigation runtime seams, кодирует и декодирует `ReplayFixture`, повторно строит `ReplayDigest`, а затем сравнивает результат с capture-run. Второй deterministic headless run дополнительно сравнивается по полному canonical final state, context, district, streaming state и digest.

Изменённые контуры:

- `crates/app/Cargo.toml` — добавлена зависимость app от persistence для headless fixture boundary.
- `crates/app/src/bin/headless.rs` — concrete headless capture/decode/transcript verification runner и repeat-run comparison.
- `crates/simulation/src/lib.rs` — regression coverage sensitivity к перестановке canonical replay records; bounded `SimulationTrace::replay_hash()` не изменён.
- `crates/persistence/src/lib.rs` — regression coverage field/event/order mutations и decode-side rejection для invalid context, incompatible simulation version и unsupported schema version.

Сохранены существующие `SaveEnvelope`/`SavePayload`, canonical save schema, presentation consumers и bounded trace API. Filesystem/database storage, GUI runtime и production benchmark не добавлялись.

## Evidence и непроверенные поверхности

Фактически выполнены:

- `cargo fmt --all -- --check` — успешно.
- `cargo check --workspace` — успешно.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — успешно.
- `cargo test --workspace` — успешно, включая workspace tests и doc-tests.
- `cargo run -p replatform-app --bin replatform-headless` — успешно; tick `1728003`, replay hash `15389113175737531848`, replay digest `15874612351675628047`.

Не утверждается и остаётся за scope:

- authoritative event-driven replay, применяющий decoded events для мутации состояния; текущий fixture — versioned ordered transcript verification;
- production-scale workload, long-run performance и memory behavior — TASK-012;
- GUI replay/runtime и durable filesystem/database storage — последующие отдельные задачи;
- Git diff/worktree audit: `git status --short` не выполняется, поскольку workspace не содержит Git metadata.

## Отклонения и остаточные риски

Отклонений от согласованного scope нет. Transcript verification сознательно не расширен до event-driven authoritative replay: текущие `ReplayExternalEvent` смешивают inputs и derived outcomes, а `TopologyChange` не несёт payload topology. Для production replay потребуется отдельный контракт authoritative inputs, topology payload и правила восстановления внешних границ.

## Review

Verdict: `CHANGES REQUESTED`.

### Finding

- `[important]` Fixture transcript не является capture фактического runtime event stream. В `crates/app/src/bin/headless.rs:444-483` `StreamingTransition`, `NavigationRequest`, `NavigationOutcome` и `TerminalOutcome` создаются отдельным hardcoded `vec!`, а не в точках выполнения соответствующих операций. Поэтому изменение runtime navigation/streaming может оставить тот же fixture и тот же `ReplayDigest`; digest не доказывает полный сценарий и mutation/order acceptance не проверяется. Требуется либо собирать typed events непосредственно из runtime seams, либо явно сузить контракт до static transcript и добавить regression tests на изменение event payload/order.

Повторный full-state compare (`headless.rs:518-538`) запускает сценарий заново и не применяет decoded fixture к state; это соответствует зафиксированному transcript boundary, но оставляет event-driven authoritative replay за пределами TASK-024.

## Повторный review после runtime capture correction

Verdict: `CHANGES REQUESTED`.

Runtime event capture finding закрыт: streaming load/eviction и navigation request/reservation/outcome теперь добавляются на соответствующих seams. Остаётся `[important]` отсутствие regression tests для обязательных mutation initial state/event payload/event order paths. `main` проверяет только round-trip equality, digest equality и два одинаковых fresh runs (`crates/app/src/bin/headless.rs:526-550`); ни один сценарий не мутирует decoded fixture или transcript и не доказывает, что mutation меняет digest либо отклоняется validation. Требуется добавить focused tests на initial-state mutation, event payload/order mutation и invalid fixture/version rejection.

## Повторный review после regression coverage

Verdict: `CHANGES REQUESTED`.

Mutation и order regression coverage теперь присутствует: simulation проверяет digest sensitivity, persistence проверяет fixture field/serialization mutations и encode-side version/context rejection. Остаётся `[important]` непокрытая persisted decode boundary: regression test вызывает `encode_replay_fixture(&invalid_context)` и проверяет ошибку encode (`crates/persistence/src/lib.rs:783-789`), но не сериализует invalid fixture и не вызывает `decode_replay_fixture()` на этих bytes. Возможная расходимость encode/decode validation поэтому не будет поймана тестом. Требуется добавить decode-side invalid serialized fixture/context/version regression.

## Финальный review после decode-side regression

Verdict: `APPROVED`.

Decode-side regression теперь сериализует invalid context, incompatible simulation version и unsupported schema version и прогоняет их через `decode_replay_fixture()`. Mutation initial/event/order coverage, runtime event capture, fixture round-trip и repeat-run full-state/digest checks подтверждены. Findings не обнаружены.

Остаточные границы: event-driven authoritative replay не реализован по согласованному transcript contract; production-scale workload, GUI replay и durable storage остаются вне scope.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-15 | Зафиксированы ownership/dependency direction, transcript-vs-event-driven replay decision, compatibility boundaries, acceptance и verification plan; product code/tests не изменялись |
| impl | - [x] | completed | 2026-08-15 | Production decode path проверен: semantic/version validation уже выполняется в `decode_replay_fixture`; product code change не требуется; требуется test-only decode regression |
| test | - [x] | completed | 2026-08-15 | Decode-side regression добавлена для invalid serialized context, incompatible simulation version и unsupported schema version; fmt check, focused persistence test, `cargo test --workspace`, doc-tests и headless smoke прошли; tick `1728003`, replay hash `15389113175737531848`, replay digest `15874612351675628047` |
| review | - [x] | completed | 2026-08-15 | `APPROVED`: decode-side serialized fixture/version/context regression закрывает последний review finding; residual scope зафиксирован |
| quality | - [x] | completed | 2026-08-15 | `git status --short` недоступен: workspace без Git metadata; `cargo fmt --all -- --check`, `cargo check --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` и headless smoke прошли; tick `1728003`, replay hash `15389113175737531848`, replay digest `15874612351675628047` |
| docs | - [x] | completed | 2026-08-16 | Зафиксированы фактические изменения, evidence, unverified surfaces и residual risks TASK-024; обновлены `docs/PROJECT_MAP.md` и roadmap |
| done | - [x] | completed | 2026-08-16 | TASK-024 закрыт после завершения всех workflow stages; acceptance и residual risks зафиксированы, quality evidence сохранено |
