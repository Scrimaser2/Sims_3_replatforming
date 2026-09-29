---
id: TASK-012
title: "Long-Lived World Performance Harness"
status: done
current_step: done
step_status: completed
updated: 2026-08-16
---

# Цель

Создать headless harness, измеряющий observable algorithmic work долгоживущего мира независимо от нестабильного wall-clock.

## Scope

Параметры active/near/background/historical/years/seed; counters для visited entities, events, queues, GOAP/A*, replans, failures, conflicts, residency, trace, significant events, invariant violations, save size и optional memory/time.

## Out of scope

Оптимизация до измерений, GPU/multithreading, production benchmark SLA и изменение gameplay.

## Зависимости

TASK-010, TASK-011. Потребляет persistence counters после TASK-013, если это не нарушает минимальный standalone harness.

## Acceptance

- сценарий сравнивает одинаковый active world при 0/1k/10k/100k/1M Historical;
- `historical_entities_visited_per_active_tick == 0` проверяется структурно/счётчиками;
- для TASK-012 это проверка harness synthetic summary boundary, а не доказательство production historical storage; domain-owned historical/catalog representation и engine-level proof относятся к TASK-013;
- active work не растёт существенно от числа Historical по выбранному observable metric;
- scheduler queues, retries и searches имеют явные counters и invariant failures;
- wall-clock и peak memory отмечены как дополнительные, не основные assertions.

## Verification / risks

Deterministic harness output, table comparison и regression thresholds по work units. Риск: synthetic workload может не отражать реальные consumers; описать workload model и не выдавать его за production benchmark.

## Проверенное текущее состояние

- `crates/app/src/bin/headless.rs` — единственный текущий headless executable; он запускает фиксированный демонстрационный сценарий и печатает tick/replay hash/replay digest, но не принимает параметры workload и не формирует performance report.
- `crates/simulation/src/lib.rs` — `Scheduler` исполняет фиксированный phase order; `SimulationTrace` bounded и предназначен для диагностики/replay hash, отдельного work-counter API нет.
- `crates/simulation/src/lib.rs:1642-1738` — `advance_action_queues` проходит по всему `world.sims` на каждом вызове; это проверенный structural baseline для риска historical hot-path visits.
- `crates/simulation/src/lib.rs:1085-1153` — activity path извлекает due/background buckets, но для due entries проверяет наличие Sim через linear search по `world.sims`.
- `crates/autonomy/src/lib.rs` — Planner ищет Sim и объекты через linear scans; GOAP search возвращает plan, но не публикует количество expanded search nodes.
- `crates/navigation/src/lib.rs` — `RouteExplanation` уже содержит `expanded_nodes`, `reservation_conflicts`, `replans` и typed failure; отдельного aggregate report для harness нет.
- `crates/persistence/src/lib.rs` — versioned in-memory/JSON save boundary существует; performance harness не должен добавлять durable storage или менять canonical save schema.
- `git status --short` не выполняется: workspace не содержит Git metadata; это ограничивает diff audit, но не меняет scope spec.

## Архитектурное решение

### Выбранный вариант

Добавить concrete parameterized performance harness в `crates/app` отдельным headless binary или явно выделенным модулем, используя существующие simulation/world/autonomy/navigation/persistence entrypoints. Harness владеет workload configuration, deterministic scenario construction, report aggregation и threshold assertions; domain crates владеют своими state/invariants и предоставляют минимальные concrete work counters/reports там, где количество работы нельзя надёжно вывести из bounded trace.

Work counters не встраиваются в `ReplayDigest` и не меняют `SimulationTrace::replay_hash()`. Diagnostic trace остаётся bounded и отдельным; performance report — transient, deterministic и не является persistence/replay source of truth. Новые traits, generic benchmark framework, async runtime, filesystem/database adapter и wall-clock SLA не нужны.

Historical population в workload должна быть lightweight и отделена от active runtime state. В TASK-012 `HistoricalSummary` — explicit app-owned synthetic input для characterization matrix; harness не утверждает, что это production historical/catalog representation. Domain-owned historical state, compaction и engine-level no-tick proof передаются TASK-013. Простое добавление миллиона полноценных active `Sim` в общий `WorldState.sims` не считается доказательством bounded behavior.

### Ownership и границы

- `app` owns CLI/configuration, scenario matrix, report schema, comparison table and exit status.
- `simulation` owns scheduler/phase work counters and the historical/no-tick invariant; existing scheduler ordering and replay APIs remain authoritative.
- `autonomy` owns planner/search counters and failed/rejected decision counts.
- `navigation` owns route expansion/conflict/replan counters; existing `RouteExplanation` remains the source for one route outcome.
- `world` owns residency/eviction counters and loaded-region budget observations.
- `persistence` is consumed only for optional in-memory encoded save-size observation; no durable write or schema change belongs here.

Counters must be monotonic within one run, reset between runs, deterministic for identical seed/config/input, and exposed as typed report data rather than parsed log text. Counter overflow uses saturating arithmetic and is reported as an invariant violation if saturation is reached.

### Workload contract

Required report dimensions:

- configuration: `seed`, `years`, `active`, `near_background`, `background`, `historical`, tick count and scenario version;
- work: active/due entities visited, historical entities visited, scheduler phase executions, queue inserts/removals/peak, retries, GOAP expansions, route/A* expansions, replans, conflicts, typed failures;
- state: loaded regions/evictions/residency peak, trace event count/peak, significant-event count, invariant violations, optional encoded save bytes;
- supplementary observations: wall-clock duration and peak RSS/memory, clearly labeled non-gating and platform-dependent.

The mandatory comparison matrix fixes the active/near/background workload and seed while varying only historical count: `0`, `1_000`, `10_000`, `100_000`, `1_000_000`. The exact active/near/background counts, years and seed are CLI/config fields; the checked-in regression scenario uses a small deterministic baseline (recommended `active=16`, `near_background=16`, `background=64`, `years=10`, `seed=42`) and records its version. A later task may add larger production-shaped profiles without changing this baseline contract.

The primary invariant is exact for the selected observable active-work counter: with fixed active/due inputs, `historical_entities_visited_per_active_tick == 0` and active work does not increase when only historical count changes. Any constant harness/setup overhead is reported separately and cannot be folded into active work. A failure is a visible threshold/invariant failure, not a silently accepted benchmark result.

### Rejected alternatives

| Вариант | Причина решения |
| --- | --- |
| Criterion/black-box wall-clock benchmark | Нестабилен между machines/loads и не доказывает historical no-tick invariant; допускается только как supplementary observation. |
| Instrument only `headless.rs` by parsing trace/logs | Не видит skipped/visited work reliably, couples contract to bounded diagnostics/log wording и пропускает hidden scans. |
| Add a generic metrics/telemetry framework or async worker pool | Broadens architecture and introduces concurrency/measurement noise without a current consumer. |
| Materialize all historical entries as active runtime Sims | Fails the bounded-memory/no-regular-tick target and cannot serve as valid evidence for this task. |

## Scope ledger

| Seam / path | Status | Evidence / planned responsibility |
| --- | --- | --- |
| `crates/app/src/bin/headless.rs` or adjacent app harness module | covered | Own config, scenario matrix, deterministic report, threshold exit and human-readable table |
| `crates/simulation/src/**` | narrow integration | Scheduler/activity/action work counters and runtime-level observations; production historical no-tick proof is deferred to TASK-013 |
| `crates/autonomy/src/**` | narrow integration | Report planner/search expansions and failures without introducing a planner framework |
| `crates/navigation/src/**` | narrow integration | Reuse route explanation and expose aggregate route/conflict/replan observations |
| `crates/world/src/**` | narrow integration | Report residency/eviction/budget observations only; preserve deterministic streaming |
| `crates/persistence/src/**` | optional observation | Encode in-memory save-size sample only; no durable storage or schema change |
| presentation/Bevy/GPU | out of scope | Headless domain harness is authoritative for this task |
| filesystem/database/CI/production SLA | out of scope | Later operational/durability work; wall-clock/memory are supplementary |

## Open decisions

- Domain-owned historical summary/catalog seam is explicitly deferred to TASK-013; TASK-012 must label its app-owned summary as synthetic characterization.
- Which exact counters require core instrumentation versus derivation from existing typed explanations/events; decide per seam without changing replay hash or public save contracts.
- Whether encoded save-size observation remains in TASK-012 or is deferred to TASK-013 once compaction semantics are defined; default is optional report field only.
- Platform/method for optional peak RSS measurement; it must remain non-gating and unavailable measurements must be reported as `unverified`, not zero.

## Acceptance уточнение

- Harness output is deterministic for identical scenario version, seed, configuration and inputs; the report has a stable serialized/text form suitable for fixture comparison.
- The required historical matrix runs through the same scheduler/domain entrypoints and reports a visible row per historical size, not merely a loop over an app-local counter.
- The report proves or fails the synthetic summary no-visit and active-work characterization invariants with explicit counters; it never claims production historical no-tick, benchmark or SLA evidence.
- Queue, retry, search, route, replan, conflict, residency, trace, failure and invariant counters are explicit or marked `unavailable` with a recorded reason.
- `SimulationTrace::replay_hash()`, `ReplayDigest`, canonical save schema and presentation consumers remain unchanged.
- Wall-clock and memory observations are supplementary and do not gate correctness.

## Verification plan

- Focused deterministic harness tests for one run, same-config repeat, matrix ordering, report serialization and threshold failure.
- Characterization regression comparing fixed active workload across the synthetic historical-summary matrix and asserting zero runtime visits; TASK-013 owns the production historical no-tick regression.
- Focused counter tests for scheduler queues, activity/background due work, planner/search, route expansions/conflicts/replans, streaming residency/evictions and typed failures.
- `cargo test --workspace` plus repository quality workflow after implementation; exact commands/results recorded only after execution.
- Headless CLI smoke with the checked-in baseline and a bounded 1M historical case if the representation supports it; resource exhaustion or unsupported case is an explicit residual risk, not a pass.
- No GUI/GPU, network, durable storage, cross-process, release-SLA or statistically representative production benchmark claim.

## Review

Verdict: `CHANGES REQUESTED`.

### Findings

- `[important]` Harness materializes every Historical entry as a full runtime `Sim` in `world.sims`, directly contradicting the accepted lightweight historical boundary. `crates/app/src/bin/performance.rs:85-97` clones and stores up to 1,000,000 full Sims, while `crates/simulation/src/lib.rs:1700-1708` then visits them in `advance_action_queues`. The smoke result (`historical_visits = 1000/10000/100000/1000000`, `Invariant violations: 4`) is a useful characterization of the existing defect, but the passing test at `performance.rs:184-193` asserts that defect rather than the target invariant. This cannot be accepted as TASK-012 completion because the matrix is not evidence of bounded historical work and can impose material memory/CPU pressure. Required correction: run Historical through a lightweight domain-owned summary/catalog or explicitly return the task to a characterization-only scope; the target regression must assert zero historical visits per active tick once the supported boundary exists.

- `[important]` The configured long-lived dimensions are not executed. `Config` exposes `years` only as printed metadata (`performance.rs:12-17`, `122-126`); `near_background` and `background` are absent, and the scenario registers only the `Actions` phase (`performance.rs:99-105`). Consequently the harness does not exercise semantic years, activity/background due work, or the long-lived scheduler path described in the task. Required correction: wire the approved active/near/background/years configuration through the same scheduler/fast-forward entrypoints, or narrow and re-approve the task contract before implementation continues.

- `[important]` Most required work dimensions are neither measured nor marked unavailable. The report contains action visits, phase count, trace-derived queue/failure counts and a historical count, but no explicit queue insert/remove/peak, retry, GOAP/search, route/A*, replan, conflict, residency/eviction, significant-event, save-size or memory fields (`performance.rs:20-27`, `122-160`). `activity_entity_lookups` remains zero because the Background phase is never registered. Required correction: add typed counters/reports at the owning seams or emit explicit `unavailable` reasons in the report; do not present a partial table as the full acceptance report.

- `[minor]` Invalid CLI values panic through `panic!`/`assert!` (`performance.rs:51-63`) instead of returning a typed user-facing error. This is not the primary blocker for the internal harness, but should be corrected if the binary is treated as a reusable repository command.

### Evidence

`cargo test --workspace` and focused tests pass, but the matrix smoke reports four invariant violations and `--assert` exits with failure. Passing compilation/tests therefore confirms counter observability and determinism only; it does not confirm the bounded historical or long-lived workload acceptance.

## Повторный review после impl correction

Verdict: `CHANGES REQUESTED`.

### Finding

- `[important]` Historical matrix теперь не материализует full runtime Sims, но `HistoricalSummary` остаётся private app-local struct (`crates/app/src/bin/performance.rs:35-37, 142-143`) и не проходит через domain-owned historical/catalog boundary или scheduler path. Поэтому `historical_entities_visited == 0` достигается тем, что historical count вообще не представлен в simulation/world state; smoke доказывает отсутствие обхода app-local summary, но не доказывает production invariant для реального historical state. Это ровно boundary, отмеченный в spec как open decision: current `WorldState` не имеет отдельного historical summary/catalog API. Required correction: либо добавить минимальный domain-owned typed historical summary/catalog boundary, который harness передаёт в engine без regular tick, либо явно сузить TASK-012 acceptance до harness-only synthetic characterization и вынести production historical representation в отдельную задачу; нельзя считать текущий `Invariant violations: 0` доказательством engine-level historical no-tick invariant.

Остальные предыдущие findings закрыты или явно отражены: `years` вызывает `Scheduler::advance_to`, active/near/background dimensions участвуют в scenario, unavailable counters печатаются с причинами, а invalid CLI values возвращают exit code 2. `cargo test --workspace` и lightweight matrix smoke прошли.

## Решение после review finding

Принято явное сужение TASK-012: это deterministic headless performance harness и characterization app-owned synthetic `HistoricalSummary`. Он проверяет стабильность active/near/background work при изменении размера lightweight summary, но не выдаёт synthetic zero visits за доказательство production historical no-tick invariant.

Production historical/catalog representation, domain ownership, compaction semantics и engine-level no-tick regression относятся к TASK-013, который уже зависит от TASK-012. Это сохраняет текущие `WorldState`/save contracts и не вводит неподтверждённую persistence model в performance harness.

## Финальный review после scope clarification

Verdict: `APPROVED`.

Уточнённый contract выполнен: harness явно обозначает `historical_mode=synthetic_summary` и `production_historical_no_tick=unverified`, matrix остаётся lightweight и deterministic, active/near/background/years dimensions подключены, unavailable counters перечислены, а CLI validation recoverable. Предыдущий finding больше не является дефектом реализации, поскольку production historical/catalog/no-tick proof явно исключён из TASK-012 и передан TASK-013.

Residual boundary: TASK-012 не доказывает production historical storage или engine-level no-tick behavior; это отдельная ответственность TASK-013. `ReplayDigest`, bounded trace hash, canonical save schema и presentation contracts не затронуты.

## Итог и фактические изменения

TASK-012 реализовал deterministic headless performance harness в characterization-only scope. Он запускает одинаковый active/near-background/background workload при synthetic HistoricalSummary размера `0`, `1_000`, `10_000`, `100_000`, `1_000_000`, выполняет sample fixed steps и semantic `years` fast-forward, собирает typed work counters и печатает стабильную tabular report.

Изменённые product-контуры:

- `crates/app/Cargo.toml` — зарегистрирован binary `replatform-performance`.
- `crates/app/src/bin/performance.rs` — CLI/configuration, deterministic workload matrix, active/near/background/years execution, synthetic HistoricalSummary characterization, invariant gate, unavailable-counter report и recoverable CLI validation.
- `crates/simulation/src/lib.rs` — typed `WorkCounters` для scheduler phase/action/activity observations; bounded trace/replay hash semantics сохранены.

Изменённые harness-документы: TASK-012, `docs/dev/roadmap.md`, `docs/PROJECT_MAP.md`. Save schema, persistence representation, `ReplayDigest`, presentation consumers, GUI и durable storage не менялись.

## Quality evidence

Фактически выполнены:

- `git status --short` — недоступен: workspace без Git metadata.
- `cargo fmt --all -- --check` — успешно.
- `cargo check --workspace` — успешно.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — успешно.
- `cargo test --workspace` — успешно: performance-bin 2 tests, simulation 37 tests и остальные workspace/doc-tests прошли.
- `cargo run -p replatform-app --bin replatform-headless` — успешно; tick `1728003`, replay hash `15389113175737531848`, replay digest `15874612351675628047`.
- `cargo run -p replatform-app --bin replatform-performance -- --active 2 --ticks 1` — успешно; matrix до `1_000_000`, `Invariant violations: 0`, output содержит `historical_mode=synthetic_summary` и `production_historical_no_tick=unverified`.

## Residual risks и границы

- Synthetic `HistoricalSummary` не является production historical/catalog representation и не доказывает engine-level historical no-tick behavior.
- Production historical ownership, compaction, save growth и no-tick regression переданы TASK-013.
- Queue insert/remove/peak, retries, GOAP/search, route/A*, replans/conflicts, residency/evictions, significant events, save size и peak memory/wall-clock явно остаются unavailable в report.
- Harness не является production SLA или statistically representative benchmark; GUI/GPU, network, durable storage и cross-process execution вне scope.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-16 | Повторный spec разрешил review finding: TASK-012 явно ограничен synthetic characterization; production historical/catalog/no-tick boundary передан TASK-013; acceptance, scope ledger и verification plan уточнены |
| impl | - [x] | completed | 2026-08-16 | CLI report явно маркирует `historical_mode=synthetic_summary` и `production_historical_no_tick=unverified`; unavailable list содержит production boundary; `cargo fmt --all`, focused app-bin check и fmt check прошли; tests не запускались на impl |
| test | - [x] | completed | 2026-08-16 | Performance-bin tests (2), `cargo test --workspace` и CLI matrix smoke прошли; output содержит `historical_mode=synthetic_summary`, `production_historical_no_tick=unverified`, matrix `0/1k/10k/100k/1M` с `Invariant violations: 0`; unavailable list явно содержит production boundary |
| review | - [x] | completed | 2026-08-16 | `APPROVED`: characterization-only scope явно принят, synthetic/unverified markers подтверждены, matrix/counters/contracts соответствуют уточнённому acceptance; production historical proof передан TASK-013 |
| quality | - [x] | completed | 2026-08-16 | `git status --short` недоступен: workspace без Git metadata; `cargo fmt --all -- --check`, `cargo check --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace`, headless smoke и performance matrix smoke прошли. Headless: tick `1728003`, replay hash `15389113175737531848`, digest `15874612351675628047`; performance: `Invariant violations: 0`, synthetic/unverified markers подтверждены |
| docs | - [x] | completed | 2026-08-16 | Зафиксированы characterization result, changed files, quality evidence и residual production historical boundary; синхронизированы roadmap и `PROJECT_MAP.md` |
| done | - [x] | completed | 2026-08-16 | TASK-012 закрыт после завершения всех stages; characterization acceptance подтверждён, quality evidence сохранён, production historical/catalog/no-tick proof передан TASK-013 |
