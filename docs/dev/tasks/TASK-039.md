---
id: TASK-039
title: "Autonomous Career Residual Risk Closure"
status: done
current_step: done
step_status: completed
updated: 2026-08-24
---

# Цель

Закрыть остаточные риски TASK-033 на career-контуре: доказать enabled runtime path, end-to-end wage settlement, bounded workload и честную границу поддержки для GUI, concurrent writers и deployment/platform behavior.

# Проверенный baseline

- TASK-033 реализует bounded policy, work-owned atomic assignment/schedule operation, additive save/compaction configuration и Autonomy-before-Background wiring.
- `AutonomousCareerConfig` по умолчанию disabled; существующий headless/performance runtime регистрирует adapter, но quality smoke не включает enabled career scenario.
- Simulation tests покрывают candidate order, budgets, idempotency, atomic no-mutation, persistence defaults и active/fast-forward schedule equivalence.
- Existing work/economy tests покрывают completion и exactly-once income boundary, но dedicated career-policy → work completion → income → save/load continuation scenario не заявлен как отдельное evidence.
- Workspace quality и headless smoke проходят, однако они не являются доказательством production-scale workload, concurrent writers, GUI authority или deployment/platform matrix.
- Durable storage risk closure tasks фиксируют supported/unsupported filesystem and writer profiles; TASK-039 должен переиспользовать эти boundaries, а не создавать второй storage owner.

Проверка кода уточняет runtime boundary:

- `crates/app/src/bin/headless.rs` и `performance.rs` регистрируют career adapter в Autonomy перед `advance_work_system`, но default `SimulationContext` оставляет `AutonomousCareerConfig.enabled = false`; текущий headless smoke поэтому не доказывает enabled career generation.
- `crates/app/src/bin/performance.rs` создаёт populated work workload через прямые `assign_career`/`schedule_work`; это characterization work workload, а не autonomous career policy workload.
- `settle_work_income` принадлежит `simulation::economy`, вызывается только work completion path и дедуплицирует `EconomicEventKey::WorkCompletion`; новая task не должна добавлять второй income path.
- `DurableSaveStore` сообщает `WriterCoordinationPolicy::SerializedCallerOnly` и `ConcurrentWriterUnsupported`; TASK-029 явно не заявляет internal lock, multi-process safety, Windows/network filesystem или real power-loss guarantees.
- `crates/presentation` строит projection из canonical state и не является authoritative simulation scheduler; GUI не может быть способом доказать career policy execution.

Эти факты подтверждены чтением runtime wiring, performance harness, work/economy owner, persistence/storage implementation и TASK-014/026/028/029. Они не доказывают production SLA, memory profile, real power-loss, Windows/network filesystem или overlapping-writer behavior.

# Архитектурные решения

| Вариант | Решение | Причина |
| --- | --- | --- |
| Enable existing career adapter in an explicit app fixture and reuse work/economy owners | Принять | Минимально расширяет существующий runtime seam, сохраняет default-disabled behavior и один source of truth |
| Add a new career ledger/income service or make policy settle wages directly | Отклонить | Дублирует `work`/`economy` ownership, усложняет idempotency и создаёт риск двойной выплаты |
| Add an internal mutex/OS lock to close all concurrent-writer risks | Отклонить для TASK-039 | Existing storage contract is serialized-caller-only; lock lifecycle, stale owner recovery, reentrancy and cross-platform semantics требуют отдельного approved storage decision |
| Make presentation/GUI an authoritative policy runner | Отклонить | `presentation` is projection boundary; authoritative state remains in simulation/app scheduler |

Принятый rollout: enabled behavior только через explicit bounded fixture/config; production default остаётся disabled до отдельного product/runtime decision. Storage/platform surfaces получают evidence matrix and explicit unsupported classifications, без ложного расширения guarantees.

# Target contract

- Explicit enabled career runtime fixture/config produces observable assignment, schedule start/completion and exactly-one income settlement through existing owners.
- Continuous run and save/load continuation produce equal canonical career/economy state for a bounded enabled scenario.
- A reproducible 500-Sim career workload reports bounded assignments, schedules, due entries and transitions/effects; memory/wall-clock and production SLA remain explicitly unverified unless an existing harness can measure them without changing the runtime contract.
- Repeated equal-seed enabled runs are equal; duplicate Autonomy execution and retry do not duplicate assignments, schedules or income.
- GUI remains a projection/observation boundary and does not become a second simulation owner; if no GUI integration is required, that is explicitly documented as out of scope.
- Concurrent-writer and deployment/platform claims are either closed by repository-supported deterministic tests or explicitly classified as unsupported with fail-closed operational guidance; serialized-caller-only remains an acceptable supported result.

# Scope Ledger

| Surface | Owner | Decision | Evidence |
| --- | --- | --- | --- |
| enabled runtime policy | `simulation` + app headless/performance | add explicit enabled fixture/config; keep default disabled | runtime assignment report; no production default activation |
| work → economy E2E | `simulation::work` + `economy` | reuse existing owners; no direct policy settlement | completion/income/save-load regression |
| bounded workload | app performance harness | extend existing harness; no parallel benchmark framework; counters before SLA claims | 500-Sim bounded report and repeat equality |
| save/load continuation | persistence/replay | preserve additive config and canonical state | uninterrupted vs continuation equality |
| GUI boundary | presentation | observe canonical state only; no second policy owner; no gameplay authority | projection contract and explicit out-of-scope marker |
| concurrent writers | durable storage owner | retain `SerializedCallerOnly`; no new synchronization model in this task | deterministic unsupported/operational matrix |
| deployment/platform | storage/app quality boundary | document verified host profile and unverified platforms; do not infer stronger guarantees | operational limitation evidence |

# Out of scope

Multi-policy century progression (TASK-038), relationship/household/birth/estate policy implementation (TASK-034..037), production SLA or cloud deployment, multiplayer/distributed simulation, GUI gameplay authority, and a new durable storage/concurrency architecture.

# Dependencies

TASK-033, TASK-014, TASK-026, TASK-028, TASK-029, TASK-038.

# Что должно сохраниться

- `AutonomousCareerConfig` default-disabled and additive serde compatibility;
- work-owned assignment, schedule, due processing and economy settlement boundaries;
- exactly-once `EconomicEventKey::WorkCompletion` semantics;
- `DurableSaveStore` serialized-caller-only contract and typed unsupported writer result;
- presentation projection non-mutation and scheduler phase ordering;
- no new generic registry, parallel persistence backend, lock abstraction or direct policy mutation.

# Acceptance

- Enabled headless scenario assigns at least one Sim, reaches work completion and records exactly one wage event; repeated execution remains idempotent.
- Save/load continuation preserves enabled career config, pending schedule state, completion state, economy ledger and replay-relevant canonical state.
- 500-Sim bounded workload completes within declared fixture bounds and reports synthetic/unverified production markers.
- Equal-seed repeated run and continuous-vs-save/load run agree on career assignments, schedules, transitions, effects and economy state.
- Existing full quality workflow remains green.
- GUI, concurrency and deployment/platform boundaries have explicit evidence or explicit unsupported status; no unsupported capability is implied by passing local tests.

# Verification plan

- `spec`: inspect enabled runtime, work/economy, persistence, performance, presentation and durable-storage boundaries; decide exact fixture bounds and support matrix.
- `impl`: add only approved fixture/config/report or boundary changes; preserve default-disabled behavior and existing owners.
- `test`: enabled career-to-income, save/load continuation, idempotency, 500-Sim bounded workload and equal-run regressions.
- `review`: check no direct economy mutation, no second runtime owner, bounded resource usage, persistence compatibility and honest support claims.
- `quality`: fmt, check, Clippy, workspace tests/doc-tests, headless enabled smoke and bounded performance smoke.
- `docs`: record exact measurements, supported host/profile, unverified platforms and residual risk disposition.
- `done`: close only after every residual risk is either evidenced or explicitly transferred/unsupported.

# Open questions before impl

- Exact enabled fixture location: extend headless scenario, performance scenario, or add one app-owned career-risk fixture while reusing the existing scheduler seam.
- Whether 500 Sims should be one-step bounded assignment or a multi-step workload; the choice must preserve deterministic bounded budgets and fit existing schedule capacity.
- Whether any supported target beyond the current Unix host is available for storage evidence; otherwise Windows/network filesystem and real power-loss remain explicitly unverified.
- Whether TASK-038 must complete before TASK-039 implementation because it consumes the same long-running/save-load harness; default dependency ordering says yes.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-24 | Verified enabled/default-disabled runtime boundary, direct performance prepopulation, work→economy owner path, additive persistence and serialized-caller storage contract. Accepted explicit enabled fixture, E2E/save-load/bounded workload evidence and support matrix; rejected duplicate income owner, GUI authority and new lock architecture. Product code/tests unchanged; impl awaits explicit transition |
| impl | - [x] | completed | 2026-08-24 | Corrective implementation: added explicit `replatform-headless --career-risk` opt-in entrypoint invoking the enabled bounded fixture and asserting assignment/completion/income/continuation/invariant outcomes. Default headless behavior remains unchanged. `cargo fmt --all -- --check` and `cargo check --workspace --all-targets` passed; tests deferred to `test` |
| test | - [x] | completed | 2026-08-24 | `cargo run -p replatform-app --bin replatform-headless -- --career-risk` прошёл: 500 Sims, 64 assigned/completed, 64 income events, `Money(6400)`, continuation equal и zero invariant violations. `cargo test -p replatform-app` прошёл 6/6; `cargo test --workspace` прошёл: app 6, performance 4, persistence 56, simulation 100, остальные crates/integration/doc-tests без failures |
| review | - [x] | completed | 2026-08-24 | `--career-risk` является явным opt-in entrypoint и вызывает тот же app-owned fixture; default headless path остаётся неизменным. Assertions покрывают assignment/completion/income/continuation/invariants; policy не мутирует economy напрямую, новый owner не добавлен. Test и executable smoke подтверждают контракт; новых findings нет |
| quality | - [x] | completed | 2026-08-24 | `cargo fmt --all -- --check` и `cargo clippy --workspace --all-targets --all-features -- -D warnings` прошли. `cargo test --workspace` прошёл: app 6, performance 4, persistence 56, simulation 100, остальные crates/integration/doc-tests без failures. Default headless smoke прошёл: tick `1728015`, replay hash `4934821821064291360`, digest `14215940978179961719`; enabled `--career-risk` smoke: 500 Sims, 64/64 assignment/completion, 64 income, `Money(6400)`; performance smoke `16/16/64`, 10 years, 20 ticks, 0 invariant violations |
| docs | - [x] | completed | 2026-08-24 | Final result, exact quality/smoke evidence, changed files, supported host and residual risk disposition зафиксированы ниже; roadmap и PROJECT_MAP синхронизированы |
| done | - [x] | completed | 2026-08-24 | TASK-039 закрыта после завершения spec → impl → test → review → quality → docs → done. Enabled career runtime, work→economy E2E, save/load continuation, bounded workload, executable smoke и residual risk disposition зафиксированы; deferred/unsupported boundaries переданы соответствующим задачам |

## Final result

TASK-039 closes the verified enabled-career residual slice through an app-owned bounded fixture and explicit opt-in executable path:

- `replatform-headless --career-risk` runs the enabled career policy through the existing Autonomy → Work → Economy pipeline; ordinary headless remains default-disabled and behavior-preserving.
- The 500-Sim fixture reports 64 assignments, 64 completed schedules, 64 exactly-once `WorkCompletion` income events, balance `Money(6400)`, zero due entries and zero invariant violations.
- Continuous execution and save/load continuation agree on canonical world/context; equal-seed reports are deterministic.
- GUI, storage writer coordination and deployment/platform claims were not expanded: presentation remains a projection boundary and storage remains `SerializedCallerOnly`.

## Final evidence

Executed on `Darwin 25.3.0 arm64`:

- `cargo fmt --all -- --check` — passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed.
- `cargo test --workspace` — passed; app 6, performance 4, persistence 56, simulation 100, all other crate/integration/doc-tests passed.
- `cargo run -p replatform-app --bin replatform-headless` — passed; tick `1728015`, replay hash `4934821821064291360`, replay digest `14215940978179961719`.
- `cargo run -p replatform-app --bin replatform-headless -- --career-risk` — passed; 500 Sims, 64 assigned/completed, 64 income events, `Money(6400)`.
- `cargo run -p replatform-app --bin replatform-performance -- --active 16 --near-background 16 --background 64 --years 10 --ticks 20 --assert` — passed; invariant violations were zero.

## Changed files

- `crates/app/src/career_risk.rs` — bounded enabled fixture/report and save/load continuation comparison.
- `crates/app/src/lib.rs` — app module and public fixture exports.
- `crates/app/src/test_modules/career_risk.rs` — deterministic, income and bounded-input regressions.
- `crates/app/src/bin/headless.rs` — explicit `--career-risk` opt-in runtime smoke.
- `docs/dev/tasks/TASK-039.md`, `docs/dev/roadmap.md`, `docs/PROJECT_MAP.md` — workflow, evidence and residual disposition.

## Residual risk disposition

- Production SLA, memory profile and wall-clock guarantees for 500+ Sims — unverified; this is a bounded correctness smoke, not a production benchmark.
- Default production activation — intentionally deferred to a product/runtime decision; default remains disabled.
- Concurrent writers, multi-process coordination, Windows/network filesystems and real power-loss behavior — unsupported/unverified under the existing serialized-caller storage contract; no new lock architecture was added.
- GUI gameplay authority, multi-policy century progression and relationship/household/birth/estate policies — out of scope and owned by their respective tasks.
- Repository Git metadata was unavailable in this workspace (`git status --short` reports not a git repository); no Git diff/status evidence is claimed.
