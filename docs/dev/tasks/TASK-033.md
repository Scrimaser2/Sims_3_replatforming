---
id: TASK-033
title: "Autonomous Career Progression"
status: done
current_step: done
step_status: completed
updated: 2026-08-24
---

# Цель

Добавить bounded policy, которая самостоятельно находит eligible unemployed Sim и инициирует существующий work/career transition.

# Проверенный baseline и ownership

`crates/simulation/src/work.rs` владеет career assignments, schedules, due processing, terminal transitions и idempotency. `economy.rs` владеет wage settlement. Policy не меняет assignments, schedules, balances или transactions напрямую.

Проверка кода уточняет границу:

- `assign_career` принимает только существующий `SimId` и отклоняет duplicate assignment, но не проверяет наличие `WorkDefinition` и не создаёт schedule;
- `schedule_work` принимает caller-owned `ScheduleId`, проверяет существующий Sim, окно и capacity, но не проверяет assignment/definition до записи; недействительное сочетание становится `WorkStatus::Unavailable` во время due processing;
- `advance_work_system` детерминированно обрабатывает due schedules, записывает terminal `WorkEffect` один раз и после completion вызывает economy settlement;
- `apply_work_income` и `settle_work_income` защищают income от повторного применения через `EconomicEventKey::WorkCompletion`, но career policy не должна вызывать их напрямую;
- `SimulationContext` уже сериализует work definitions, assignments, schedules, due entries, applied transitions/effects и economy. Отдельного career policy configuration или owner-side schedule allocator сейчас нет;
- headless/performance регистрируют `advance_work_system` в Background, а TASK-032 policy adapter работает в Autonomy. Production career generation в runtime отсутствует.

Эти факты установлены чтением `crates/simulation/src/work.rs`, `economy.rs`, `types.rs`, `crates/app/src/bin/headless.rs`, `performance.rs`, persistence validation и work/economy tests. Passing tests подтверждают только покрытые owner-level сценарии, а не autonomous career behavior.

# Target contract

- deterministic stable-Sim candidate ordering and bounded scan;
- explicit eligibility, capacity and unavailable outcomes;
- no duplicate assignment, due entry or income settlement;
- Active/Background semantic equivalence;
- policy parameters are explicit data and persistence-compatible;
- successful assignment flows through existing work schedule/completion/wage boundaries.

## Task-local decisions

- Career policy remains a concrete simulation module, without a generic registry or a second work state owner.
- Read-only input is canonical active Sims, existing `work_assignments`, `work_definitions`, `work_schedules` and explicit `AutonomousCareerConfig`. Historical/non-active records are not scanned.
- Candidate order is canonical `WorldState.sims` order, with `max_candidates_per_step` applied before collection. Assignment attempts are bounded by `max_assignments_per_step` and existing work schedule capacity.
- Eligibility is structural and deterministic: active Sim, no existing career assignment, and at least one configured available `WorkDefinition`, selected in stable `(CareerId, WorkUnitId)` order. Need balancing, employer topology, promotion and personality tuning are excluded.
- The work owner receives one atomic operation that validates the definition, assigns the career, allocates the next collision-free `ScheduleId`, and schedules the first bounded work window. Failure leaves both assignment and schedule unchanged.
- Career policy reports typed outcomes and delegates every mutation to the work owner. It does not call economy settlement; completion remains `advance_work_system` → existing wage boundary.
- Policy configuration is additive/defaulted in `SimulationContextSnapshot`, `SavePayload` and `CompactedSnapshot`; old artifacts decode with disabled/empty career policy. No second pending request queue is introduced.
- The scheduler adapter runs in `Autonomy` before `Background` work processing. Active and fast-forward paths use the same candidate/assignment decision semantics; due processing timing remains owned by `advance_work_system`.

## Architecture choice

| Option | Result | Decision |
| --- | --- | --- |
| Policy mutates `work_assignments`/`work_schedules` directly | Duplicates owner invariants and cannot atomically roll back assignment plus schedule | Reject |
| Add career-specific population deferred event | Existing `Deferred::Career` is intentionally terminal `UnsupportedTransition`; adding a new serialized population event expands TASK-032 scope | Reject for TASK-033 |
| Concrete career policy plus work-owned atomic assignment/schedule operation | Preserves work ownership, reuses due/completion/economy path and keeps persistence additive | Accept |

# Scope Ledger

| Seam | Owner | Decision | Evidence |
| --- | --- | --- | --- |
| candidate selection | new policy under simulation/population | completed | stable ordering and assignment-budget tests |
| assignment/schedule | `simulation::work` | completed; one atomic owner operation; existing public APIs preserved | invalid-definition no-mutation regression |
| wage settlement | `simulation::economy` | preserved | existing work/economy exactly-once tests; career policy does not call economy |
| policy configuration | `simulation::types` + persistence | completed; additive/defaulted config; disabled for old artifacts | save legacy-default roundtrip |
| scheduler integration | simulation scheduler + app fixtures | completed; Autonomy decision before Background work processing | active/fast-forward origin-tick regression |
| save/replay | persistence/replay | completed; additive default only; no pending policy queue | workspace persistence/replay suite and quality smoke |

# Out of scope

Career balancing, employer/workplace topology, promotion ladder redesign, macro-economy and GUI behavior.

# Dependencies

TASK-032, TASK-018, TASK-019, TASK-030.

# Acceptance

At least one autonomous assignment is generated from canonical state, executes through the existing work owner, remains bounded/idempotent, and produces deterministic equal-run plus save/load continuation evidence.

Additional acceptance:

- no partial assignment when schedule creation fails or capacity is exhausted;
- no duplicate assignment/schedule on repeated Autonomy execution or save/load continuation;
- completed work settles income exactly once through the existing economy boundary;
- disabled/empty/invalid configuration and unavailable candidates produce typed bounded outcomes without direct domain mutation;
- old save/compacted/replay artifacts without career policy fields remain readable and career policy is disabled by default;
- active and fast-forward decision paths produce equal canonical assignment/schedule decisions for equal state/configuration.

## Open decisions before impl

- Exact first-window schedule duration and cadence: recommended initial contract is explicit positive bounded `schedule_duration_ticks` in policy config; deriving it from a new WorkDefinition field is deferred.
- Whether policy chooses one configured work unit globally or per Sim: recommended initial slice is the first stable available definition globally; per-Sim preferences remain out of scope.
- Whether successful assignment needs persisted provenance: recommended initial slice is bounded typed trace plus existing assignment/schedule state; no new provenance ledger.

## Verification plan

- `spec`: code-first contract and ownership recorded; no product code/tests changed.
- `impl`: add concrete `simulation::career` policy, `AutonomousCareerConfig`, and a work-owned atomic assignment/schedule operation; preserve existing work APIs and use additive serde defaults.
- `test`: candidate ordering/eligibility/budget; owner rollback/capacity/idempotency; Autonomy→Background completion and exactly-once income; save/compaction/replay legacy and populated continuation; equal-seed and fast-forward equivalence.
- `review`: inspect owner boundary, schedule ID allocation, rollback, persisted config compatibility and no direct economy mutation.
- `quality`: repository fmt/check/Clippy/workspace tests/headless smoke.

Product/runtime evidence remains limited to current headless/performance fixtures; no GUI or production-scale career workload claim is made.

## Итог

TASK-033 реализован и прошёл review/quality. Добавлена concrete bounded career policy в `crates/simulation/src/career.rs`: она выбирает active eligible Sims в canonical `WorldState.sims` order, применяет candidate/assignment budgets, выбирает стабильную WorkDefinition и возвращает typed outcomes. Policy не мутирует work/economy state напрямую.

В `crates/simulation/src/work.rs` добавлена work-owned atomic операция назначения career и создания первого schedule с проверкой definition, окна, capacity и collision-free ScheduleId. Existing due processing, terminal transitions и economy settlement сохранены. Scheduler fast-forward передаёт transient origin tick только в Autonomy decision boundary; значение очищается и не сериализуется.

Конфигурация `AutonomousCareerConfig` добавлена additive/defaulted в SimulationContext и save/compacted snapshot boundaries. Старые save/compacted artifacts без поля получают disabled default. Runtime wiring добавлен в headless/performance Autonomy phase перед Background work processing.

Изменённые контуры: `simulation` career/work/scheduler/types/tests, `persistence` save/compaction/tests, `app` headless/performance wiring, а также task/roadmap/project documentation. Schema migration и новые зависимости не добавлялись.

Evidence:

- `cargo fmt --all -- --check` — passed;
- `cargo check --workspace --all-targets` — passed;
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed;
- `cargo test --workspace` — passed: simulation 100 tests, persistence 56 tests, remaining workspace tests and all doc-tests passed;
- `cargo run -p replatform-app --bin replatform-headless` — passed: tick `1728015`, replay hash `4934821821064291360`, replay digest `14215940978179961719`.

Residual risks: default runtime career config remains disabled; GUI/presentation does not own this policy; production-scale workload, concurrent writers, deployment/platform behavior and a dedicated career-to-income end-to-end scenario remain unverified. Git metadata is unavailable in the workspace, so a Git diff/status audit could not be performed.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-24 | Code-first inspection confirms work/economy ownership, non-atomic legacy APIs, bounded schedule capacity and unsupported Career deferred events. Accepted direction: concrete bounded career policy plus work-owned atomic assignment/schedule operation, additive/defaulted config and Autonomy→Background integration; product code/tests unchanged |
| impl | - [x] | completed | 2026-08-24 | Bounded career policy, additive persisted config, work-owned atomic assignment/schedule operation and Autonomy wiring implemented; `cargo fmt --all -- --check` and `cargo check --workspace` passed; tests deferred to `test` |
| impl correction | - [x] | completed | 2026-08-24 | Review correction preserves the originating semantic tick for career decisions during fast-forward via transient scheduler context; formatting and `cargo check --workspace` passed; regression test deferred to `test` |
| test | - [x] | completed | 2026-08-24 | Added bounded-order/idempotency/atomicity career tests and save legacy-default roundtrip coverage; focused tests passed; full `cargo test --workspace` passed, including doc-tests |
| test correction | - [x] | completed | 2026-08-24 | Added active/fast-forward origin-tick regression; focused test passed and full `cargo test --workspace` passed with 100 simulation tests and all doc-tests |
| review | - [x] | completed | 2026-08-24 | APPROVED after correction: transient origin tick restores active/fast-forward schedule equivalence; it is initialized/cleared at scheduler boundary, excluded from persistence, and covered by regression; no new ownership, economy or compatibility findings |
| quality | - [x] | completed | 2026-08-24 | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, Clippy `--workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` and headless smoke passed. Smoke: tick `1728015`, replay hash `4934821821064291360`, replay digest `14215940978179961719`; simulation 100 tests, persistence 56 tests, all doc-tests passed |
| docs | - [x] | completed | 2026-08-24 | Final implementation, ownership, persistence compatibility, quality evidence and residual risks recorded; PROJECT_MAP and roadmap synchronized |
| done | - [x] | completed | 2026-08-24 | TASK-033 закрыта: bounded autonomous career policy, work-owned atomic assignment/schedule operation, additive persistence, active/fast-forward equivalence correction, tests, approved review, quality and documentation завершены. Residual risks зафиксированы: disabled default runtime policy, dedicated career-to-income E2E, GUI, production-scale, concurrency and deployment/platform behavior |
