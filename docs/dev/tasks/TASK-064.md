---
id: TASK-064
title: "Runtime Birth and N+1 Residual Risk Closure"
status: done
current_step: done
step_status: completed
updated: 2026-08-28
---

# Цель

Закрыть остаточные риски именно bounded Birth/N+1 контура после TASK-061: повторяемость runtime births, allocator/capacity boundaries, lifecycle/genealogy consistency и persistence compatibility без подмены integrated loop TASK-062 или demographic characterization TASK-063.

## Основание и зависимости

Зависит от TASK-061. Текущий verified boundary доказывает один runtime `HouseholdJoin` → `BirthRequest` → newborn → Adult → ordinary consumer path, equal-seed continuation и typed malformed/stale rejection. Остались bounded repeated-birth, exhaustion/failure recovery, populated genealogy/lifecycle persistence и compatibility cases.

## Task-local contract

- Только runtime-generated `BirthRequest`/population commit; authored future Birth events и direct child insertion запрещены.
- Повторные bounded births сохраняют canonical sorted IDs, household membership, genealogy acyclicity, lifecycle records, cooldown ledger и applied/failed idempotency.
- Capacity/allocator/household-member rejection происходит до mutation, с typed failure и сохранением canonical state.
- Save/load и compact/materialize continuation сохраняют проверяемый semantic birth/lifecycle/genealogy state; transient runtime queues не объявляются сохранёнными после compaction.
- Legacy/default runtime остаётся unchanged; compatibility claims формулируются только для реально проверенных payloads/versions.

## Вне scope

Integrated autonomous society causal loop (TASK-062), multi-seed/10–100-year demographic characterization (TASK-063), fertility/mortality tuning, genetics, population equilibrium, GUI authority, concurrency/distributed writers, production SLA и новый persistence format без отдельного решения.

## Spec result — 2026-08-27

### Verified current boundary

- `crates/simulation/src/policy.rs` строит bounded `BirthRequest` только для canonical sorted Adult pair с Positive relationship, same-household membership, candidate/pair/birth budgets и cooldown ledger. Policy stage остаётся opt-in; default enabled stage set пуст.
- `crates/simulation/src/population.rs` является commit owner: проверяет event shape, liveness/Adult eligibility, household membership, active-Sim bound, household-member bound, cooldown и fresh stable ID allocation до `register_birth_with_parents`. Applied/failed population ledgers различают commit и typed rejection.
- `crates/simulation/src/genealogy.rs` и `lifecycle.rs` владеют parent edges, cycle/capacity checks, birth records и stage transitions. Existing validators проверяют unknown endpoints, cycles, live/dead record consistency and capacities.
- `crates/persistence/src/save.rs` и `compacted.rs` уже сохраняют/валидируют population, lifecycle, genealogy, relationships, household homes и `autonomous_birth_last`; compaction materializes semantic state and clears transient runtime queues. Existing focused tests cover populated genealogy/lifecycle and birth cooldown serialization, but not repeated runtime Birth continuation.
- TASK-061 proves one joined-household birth and one N+1 continuation. It does not prove repeated children, allocator exhaustion, event/active/member capacity failures or compatibility behavior across the full residual matrix.

### Selected implementation contract

1. Add a bounded opt-in risk harness that performs multiple runtime `BirthRequest` commits through the existing policy/population owners, with no direct child insertion or authored future Birth events. Keep all default behavior unchanged.
2. Use deterministic pair/child ordering and record each request, applied child, genealogy edge count, lifecycle stage, cooldown update and typed failure. Repeated attempts must be idempotent and must not consume `next_sim_id` or mutate genealogy/lifecycle on rejected commits.
3. Exercise active-Sim, household-member, event/applied/failure capacity and allocator exhaustion as explicit injected policy bounds. The harness must report `Unavailable`/`Deferred` when a lower layer cannot be safely driven, rather than weakening production constants or claiming unsupported exhaustion semantics.
4. Compare continuous and save/load continuation for repeated Birth state. Compare compact/materialize continuation only for retained semantic fields: Sims/households/homes, population ledgers, cooldown, lifecycle/genealogy, relationships and economy/work references; transient queues are not claimed after compaction.
5. Preserve existing `--birth-risk`, `--joined-generational-risk`, default headless behavior and current persistence schema. Any compatibility result must identify the exact payload/version exercised.

### Ownership and scope ledger

| Surface | Owner | TASK-064 contract | Non-claim |
| --- | --- | --- | --- |
| Birth selection/request | `simulation::policy` | Bounded runtime request generation, sorted candidates and cooldown | Fertility model or tuning |
| Birth commit/IDs | `simulation::population` | Atomic typed validation, fresh IDs, applied/failed ledgers | Direct app mutation or allocator redesign |
| Parentage/lifecycle | `simulation::genealogy` + `simulation::lifecycle` | Acyclic edges, birth records, stage consistency and capacities | Genetics, mortality or realism |
| Persistence | `persistence` save/compaction owners | Repeated semantic state continuation and exact compatibility evidence | New format, crash/concurrent writer guarantees |
| Risk evidence | `app` opt-in harness/report | Deterministic failure matrix and causal report | Integrated loop/demographic claims owned by TASK-062/063 |

### Verification plan and residual boundaries

- Focused tests must cover at least two successful runtime births, stable sorted IDs, two parent edges per child, cooldown/idempotency, lifecycle validation and Adult participation.
- Failure tests must cover active-Sim/member/event/applied/failure capacity and allocator exhaustion where the existing owner exposes a deterministic seam; assert typed failure and full no-mutation snapshots.
- Persistence tests must continue a repeated-birth checkpoint through save/load and compact/materialize, comparing only retained semantic state and checking malformed/unknown identity rejection.
- Equal-seed repeated harnesses and opt-in headless smoke must match causal report/order; default headless must remain unchanged.
- TASK-062 integrated loop, TASK-063 longer demographic characterization, production-scale behavior, GUI, concurrency/distributed writers, physical durability and demographic equilibrium remain outside this task.

Spec completed: product code and tests were not changed. Implementation may proceed only after an explicit `impl` transition.

## Acceptance / verification plan

- Bounded multi-birth runtime scenario с deterministic child IDs, genealogy/lifecycle validation и ordinary Adult participation.
- Negative matrix для event capacity, active-Sim bound, household-member bound, allocator exhaustion, cooldown duplicate и stale parent/relationship state; no-mutation проверяется по всем затронутым semantic owners.
- Save/load и compact/materialize checkpoints сравнивают births, lifecycle/genealogy, population ledgers, cooldown, household/home, relationship, economy/work references и typed provenance согласно retention semantics.
- Equal-seed repeat и opt-in headless report должны быть deterministic; default headless остаётся unchanged.
- Каждый неподдержанный production/compatibility surface получает typed `Unavailable`/`Deferred` classification, а не inferred success.

## Final docs result — 2026-08-28

### Implemented slice

- `crates/app/src/birth_residual_risk.rs` содержит bounded opt-in harness для трёх последовательных runtime-generated `BirthRequest` commits через существующие policy/population owners. Проверены canonical child IDs `3/4/5`, два parent edge на ребёнка, lifecycle/population validation, cooldown и typed capacity rejection.
- `semantic_equal` сравнивает `WorldState` и полный сериализуемый `SimulationContextSnapshot`, поэтому save/load и compact/materialize continuation проверяют все сохранённые context owners.
- Capacity failure строит ожидаемый snapshot после enqueue и допускает только предусмотренное перемещение события `pending → failed` с `PolicyBoundExceeded`; world и остальные context fields должны совпасть.
- `crates/app/src/bin/headless.rs` получил отдельный `--birth-residual-risk` smoke path; default headless behavior не менялся. `crates/app/src/lib.rs` экспортирует harness/report boundary.

### Evidence

- Focused residual tests: `2/2`.
- `cargo fmt --all -- --check`, `cargo check --workspace --all-targets` и Clippy `--workspace --all-targets --all-features -- -D warnings`: passed.
- `cargo test --workspace --quiet`: passed; app `60`, simulation `131`, persistence `75`, remaining suites and doc-tests green.
- Default headless smoke: `Tick 1728015`, replay hash `4934821821064291360`, replay digest `628143981352285991`.
- Residual smoke: schema `birth-n-plus-one-residual-risk-v1`, requested/applied `3/3`, children `SimId(3)/SimId(4)/SimId(5)`, genealogy edges `6`, `capacity_rejected=true`, typed `PolicyBoundExceeded`, `save_load_equal=true`, `compact_equal=true`; focused assertions confirm computed equal-seed determinism and exact capacity-ledger/no-mutation behavior.
- Review approved after corrective impl 3. Quality workflow passed after moving the test module to satisfy Clippy `items_after_test_module`.

### Changed artifacts

- Production: `crates/app/src/birth_residual_risk.rs`, `crates/app/src/lib.rs`, `crates/app/src/bin/headless.rs`.
- Harness documentation: `docs/dev/tasks/TASK-064.md`, `docs/dev/roadmap.md`, `docs/PROJECT_MAP.md`.

### Residual and unverified boundaries

- Allocator exhaustion is explicitly `Deferred`: the current runtime does not expose a safe deterministic allocator-exhaustion seam; no production limits were weakened.
- Event/applied/failure capacity, household-member bound, stale parent/relationship qualification and malformed/legacy compatibility outside the exercised payloads are not claimed by this harness.
- Integrated autonomous society loop, long-horizon demographic characterization, fertility/mortality tuning, genetics, GUI authority, concurrency/distributed writers, physical durability/crash recovery and production-scale workload remain outside TASK-064.
- Git metadata is unavailable in this workspace (`git status --short` reports “not a git repository”); no Git diff/index claim is made.

Docs result: the bounded Birth/N+1 residual-risk slice and its exact evidence are recorded. The task awaits an explicit `done` transition.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-27 | Code-first verified Birth policy/population owners, genealogy/lifecycle validators, persistence birth state and TASK-061 residual gap. Selected bounded repeated runtime Births, typed capacity/allocator failure matrix, semantic continuation and exact compatibility evidence; product code/tests не изменялись. Следующий явный переход — `impl`. |
| impl | - [x] | completed | 2026-08-27 | Добавлены `run_birth_residual_risk_scenario` и `--birth-residual-risk`: два последовательных runtime Birth через существующие policy/population owners, deterministic child IDs `3/4`, genealogy/lifecycle validation, active-capacity typed rejection/no-mutation и save/load/compact semantic reports. Allocator exhaustion явно помечен Deferred; `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; tests/smoke ожидают `test`. |
| impl | - [x] | completed | 2026-08-27 | Corrective persistence continuation, full semantic/no-mutation comparison and computed determinism. Superseded by corrective impl 2. |
| impl | - [x] | completed | 2026-08-27 | Corrective impl 2: checkpoint branches реально продолжают третий Birth; semantic comparator включает economy/work и retained state, determinism вычисляется двумя equal-seed прогонами, no-mutation coverage расширена. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; нужен repeat `test`. |
| test | - [x] | completed | 2026-08-27 | Initial focused residual suite `2/2`, workspace and smoke evidence. Superseded by corrective impl 2. |
| test | - [x] | completed | 2026-08-27 | Repeat verification after corrective impl 2: focused residual suite `2/2`; full `cargo test --workspace --quiet` passed (app `60`, simulation `131`, persistence `75`, remaining suites/doc-tests green); `--birth-residual-risk` smoke passed with children `SimId(3)/SimId(4)/SimId(5)`, `6` genealogy edges, typed `PolicyBoundExceeded`, `capacity_rejected=true`, `save_load_equal=true`, `compact_equal=true`, computed determinism true. Allocator exhaustion remains explicitly Deferred. Следующий явный переход — `review`. |
| review | - [x] | completed | 2026-08-27 | `CHANGES REQUESTED`: corrective continuation и computed determinism подтверждены, но no-mutation snapshot всё ещё покрывает только часть semantic owners после capacity rejection; не проверяются остальные context fields и ожидаемая population-ledger transition. `semantic_equal` также пропускает часть сериализуемого `SimulationContextSnapshot` (activities, social/emotion/replay state, policy/config/request fields и estate state). Код на review не изменялся; требуется corrective `impl` и повторный `test`. |
| impl | - [x] | completed | 2026-08-28 | Corrective impl 3: semantic continuation comparison использует полный `SimulationContextSnapshot`; capacity rejection сравнивается с ожидаемым snapshot, где изменяется только pending/failed population ledger. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; требуется явный переход к `test`. |
| test | - [x] | completed | 2026-08-28 | Repeat verification after corrective impl 3: focused residual suite `2/2`; full `cargo test --workspace --quiet` passed (app `60`, simulation `131`, persistence `75`, remaining suites/doc-tests green); `--birth-residual-risk` smoke passed with children `SimId(3)/SimId(4)/SimId(5)`, `6` genealogy edges, typed `PolicyBoundExceeded`, `save_load_equal=true`, `compact_equal=true`; focused assertions confirm computed determinism and exact capacity-ledger/no-mutation result. Следующий явный переход — `review`. |
| review | - [x] | completed | 2026-08-28 | `APPROVED`: full `SimulationContextSnapshot` comparison closes semantic continuation coverage; expected capacity-failure snapshot permits only `pending → failed` population-ledger transition and preserves world/other context owners. No new blocking findings. Следующий явный переход — `quality`. |
| quality | - [x] | completed | 2026-08-28 | Repository quality workflow started; completed by the final quality evidence below. |
| quality | - [x] | completed | 2026-08-28 | Quality-only Clippy correction: `items_after_test_module` закрыт переносом test module в конец production-файла. |
| quality | - [x] | completed | 2026-08-28 | Quality completed: `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, Clippy `--workspace --all-targets --all-features -- -D warnings` и `cargo test --workspace --quiet` прошли. Default headless smoke прошёл (`Tick 1728015`, replay hash `4934821821064291360`, replay digest `628143981352285991`); `--birth-residual-risk` smoke подтвердил 3 Birth, детей `SimId(3)/SimId(4)/SimId(5)`, 6 genealogy edges, typed `PolicyBoundExceeded`, save/load и compact equality. Ожидается явный переход к `docs`. |
| docs | - [x] | completed | 2026-08-28 | Final documentation pass completed by the docs result above. |
| quality | - [x] | completed | 2026-08-28 | Repository quality workflow completed by the final quality evidence above. |
| docs | - [x] | completed | 2026-08-28 | Final implemented slice, changed artifacts, exact test/quality/headless evidence, compatibility/allocator limitations, Git metadata limitation and residual boundaries recorded above. Следующий явный переход — `done`. |
| done | - [x] | completed | 2026-08-28 | TASK-064 закрыта после полного workflow. Bounded repeated Birth/N+1 residual-risk slice, persistence continuation, full semantic/no-mutation evidence, quality evidence и residual boundaries зафиксированы; allocator exhaustion и production-scale/integrated-loop claims остаются явно вне verified scope. |
| done | - [x] | completed | 2026-08-28 | Explicit user `done` confirmation received; task closed. |
