---
id: TASK-057
title: "Autonomous Mortality Scheduling"
status: done
current_step: done
step_status: completed
updated: 2026-08-27
---

# Цель

Добавить минимальную deterministic/bounded mortality policy, которая естественно вызывает existing death/estate path без population target, equilibrium enforcement или automatic tuning.

## Основание и verified baseline

- TASK-044 доказала explicit death → estate continuation, но не mortality scheduling model.
- Lifecycle canonical state содержит age/stage и retirement validation; estate владеет disposition; TASK-045/052 не доказывают autonomous mortality chain.
- `LifeStagePolicy::stage_at` детерминированно вычисляет `Newborn`, `Adult` или `Elder` по `birth_tick`/`world.time.tick`; default `Elder` boundary — 70 игровых лет. `advance_lifecycle` только обновляет stage и не создаёт death events.
- `AutonomousPolicyStage` содержит Career/Relationship/Household/Birth/Estate; default enabled set пуст. `build_autonomous_policy_plan` умеет перечислять candidates, но mortality producer отсутствует.
- `PopulationEventKind::Death` уже bounded/persisted и scheduler-compatible, но `population::apply_event` сейчас вызывает `retire_sim` напрямую. Это обходит `plan_estate`/`apply_estate`, поэтому будущая mortality chain должна явно закрыть этот owner boundary, сохранив typed failure и no-mutation semantics.
- `death_estate` app fixture доказывает только explicit Scenario death → estate continuation; default headless runtime не активирует смерть автоматически.

## Spec result — 2026-08-26

### Decisions

1. **Canonical eligibility.** Mortality candidate — только active Sim с explicit live `SimLifecycle` record, для которого `current_life_stage(...) == Some(LifeStage::Elder)`. Legacy active Sims без lifecycle metadata не становятся смертными implicit policy candidates.
2. **Deterministic bounded policy.** Добавить отдельный `AutonomousPolicyStage::Mortality` и context-owned `AutonomousMortalityConfig` с `max_deaths_per_step` (default `1`, bounded by existing policy request/candidate capacities). At each policy step select sorted eligible `SimId`s, take the bound, and emit `PopulationEventKind::Death { cause: Natural, death_tick: due_tick }`. No RNG, target population, equilibrium controller or hidden retry loop.
3. **Canonical commit path.** Mortality requests remain population semantic events, but Death application must resolve through estate planning/application before lifecycle retirement: non-empty households use beneficiary retention; empty no-economy households use `RetainEmptyHousehold`; active work, pending income, sole-member economy and invalid topology remain typed failures with no canonical mutation. Existing direct scenario fixture behavior remains supported through the same estate owner.
4. **Default and rollout.** Mortality stage is disabled by default and only runs when explicitly enabled in policy config/opt-in fixture. Existing default runtime, existing policy stages and existing `DeathCause::Scenario` behavior remain unchanged.
5. **Characterization before tuning.** The only initial product constant is the bound `max_deaths_per_step = 1`; Elder timing remains the existing lifecycle policy. Characterization reports candidates, requests, applied/failed/deferred outcomes and stage/household/economy aftermath across repeated equal-seed runs without judging rates as balance.
6. **Persistence/replay.** Serialize the new mortality config/stage with defaults that preserve old payload behavior; preserve pending/applied/failed death events, lifecycle records, estate decisions and provenance through save/restore and compact/materialize. Old artifacts without mortality fields remain valid; forward reading of newly enabled mortality fields by older binaries is not claimed.

### Ownership and Scope Ledger

| Surface | Canonical owner | In scope | Explicit non-claim |
| --- | --- | --- | --- |
| Age/stage | `simulation::lifecycle` | reuse existing Elder boundary | realism or age recalibration |
| Mortality decision | `simulation::policy` | sorted Elder eligibility, bounded Natural death requests, transparent outcomes | probabilistic model, population target/equilibrium |
| Scheduling/ledger | `simulation::population` | bounded Death event delivery and idempotent failure bookkeeping | unbounded retries or concurrent writer guarantee |
| Estate/death commit | `simulation::estate` + `lifecycle` | plan/apply owner chain and typed no-mutation rejection | inheritance law, asset transfer/deletion |
| Persistence | `persistence` | additive config/event/estate continuation validation | forward compatibility with older binaries |
| Runtime evidence | `app`/headless | opt-in mortality characterization only | default activation, demographic production claim |

### Acceptance and verification plan

- Build deterministic policy matrix for non-elder, elder, missing lifecycle, already-dead, active-work, pending-income, non-empty beneficiary, empty no-economy and sole-member economy cases.
- Verify bounded sorted requests, explicit Natural cause, typed rejection/deferred outcomes, no mutation on failed commit, and no duplicate effect under retry/replay.
- Verify repeated equal-seed runs and pre/post-checkpoint save/restore plus compact/materialize continuation agree on policy report, population ledger, lifecycle, estate decisions, household/home and economy state.
- Add an opt-in headless mortality characterization with candidate/request/applied/failed/deferred counts and provenance; default headless output and activation remain unchanged.
- Characterize multiple bounded steps/seeds and report observed distributions without declaring a desired mortality rate or demographic equilibrium.

### Open questions and residual risks

- The exact older-binary behavior for payloads with newly enabled `Mortality` enum values is intentionally not a forward-compatibility guarantee.
- Full household departure, inheritance, account/object transfer, household GC, GUI activation, concurrent/distributed execution and production demographic validity remain outside scope.
- A future task may tune Elder timing or mortality grace/probability only after characterization and explicit product acceptance.

## Task-local contract

- Death decision выводится только из явно представленных canonical facts с прозрачными eligibility/rejection causes.
- Commit делегируется lifecycle/estate owners; active work, pending income, sole-member and invalid-beneficiary cases remain typed non-mutating outcomes.
- Constants are declared and characterized before any product tuning; default activation remains explicit/opt-in until separately accepted.

## Ownership, scope и non-claims

Policy decides, lifecycle retires, estate resolves, economy owns assets, population schedules semantic transition. Dependencies: TASK-020, TASK-037, TASK-044, TASK-054, TASK-056.

Вне scope: probabilistic realism, target population, fertility/mortality tuning, inheritance law, GUI, concurrency и production demographic claims.

## Acceptance / verification

- Repeated bounded runs produce typed mortality decisions and valid death/estate aftermath, or explicit starvation/deferred evidence.
- Equal-seed and checkpoint continuation agree on lifecycle, estate, household/economy references and provenance.
- Characterization compares causal funnel before/after without declaring observed rates good or bad.

## Test result — 2026-08-27

- Added simulation regressions for sorted Elder-only eligibility, bounded mortality budget, explicit `Natural` cause, estate-aware Death delivery, retained empty household and lifecycle retirement.
- Added persistence regressions for opt-in mortality config/stage save roundtrip and legacy save/compacted checksum compatibility when mortality fields are absent.
- `cargo test -p replatform-simulation policy`: 22 passed, 0 failed.
- `cargo test -p replatform-persistence save`: 35 passed, 0 failed.
- `cargo test -p replatform-persistence compaction`: 23 passed, 0 failed.
- `cargo test --workspace`: all workspace unit, integration and doc tests passed; simulation 124, persistence 72, app 45, navigation 18, autonomy 14, presentation 8, world 3, performance 9, plus integration suites.
- The legacy fixture was corrected to omit the newly additive `autonomous_mortality` field (and existing policy fields) when constructing an old checksum artifact; no production behavior was changed by that correction.
- At the initial test pass, opt-in headless characterization, multi-seed reporting and active-mortality checkpoint/compact continuation were not yet verified; the corrective test pass below closed those reviewable acceptance surfaces.

## Corrective test result — 2026-08-27

- `cargo test -p replatform-app mortality --lib`: 1 passed, 0 failed.
- `cargo test -p replatform-simulation autonomous_mortality`: 3 passed, 0 failed.
- `cargo test -p replatform-simulation population_death_rejections`: 1 passed, 0 failed; covers active work, pending income, sole-member economy, invalid topology, beneficiary retention, duplicate delivery and canonical-state preservation on failure.
- `cargo run -p replatform-app --bin replatform-headless -- --autonomous-mortality`: passed for 3 seeds; candidates `9`, requests/applied `6`, failed `0`, deferred `0`, natural deaths `6`, retained empty households `2`, equal save/restore and compact/materialize continuation `true`.
- Repeat `cargo test --workspace`: all workspace unit, integration and doc tests passed; app 46, simulation 126, persistence 72, navigation 18, autonomy 14, presentation 8, world 3, performance 9, plus integration suites.
- The previously unverified review surfaces are now covered by the corrective app/simulation tests and opt-in headless smoke; production-scale demographic validity and older-binary forward reading remain out of scope.

## Review result — 2026-08-27

**CHANGES REQUESTED**

1. **[P1] Runtime acceptance is incomplete.** The task ledger assigns opt-in mortality characterization to `app`/headless, but no mortality-specific app runner, report or CLI evidence was added. Existing headless scenarios do not enable `AutonomousPolicyStage::Mortality`; therefore candidates, requests, applied/failed/deferred outcomes and provenance are not observable at the requested runtime boundary. Add the explicit opt-in characterization and its regression/smoke evidence, or obtain an explicit scope decision before narrowing the contract.
2. **[P1] Required negative and continuation matrix is not covered.** The only new Death delivery test exercises an empty no-economy household. There is no regression through `population::process_due_events` for active work, pending income, sole-member economy, non-empty beneficiary retention, invalid topology, no-mutation failure, duplicate delivery, or an active mortality save/restore plus compact/materialize continuation. Add the matrix and compare canonical world, population ledger, lifecycle, estate, household/home and economy state before accepting the workflow stage.
3. **[P2] Mortality request construction does not enforce the established canonical-order precondition.** `build_autonomous_birth_requests` rejects a non-canonical `world.sims`, while `build_autonomous_mortality_requests` sorts and emits requests without the same guard (`crates/simulation/src/policy.rs:366-388`). A direct caller can therefore receive mortality requests from an input for which `build_autonomous_policy_plan` is empty and the policy executor will reject them as `CandidateNotInPlan`. Align the builder with the canonical-order boundary and add the unsorted-world regression.

Until findings 1–2 are closed or the task contract is explicitly narrowed, this review does not approve the transition to `quality`.

## Repeat review result — 2026-08-27

**APPROVED**

- The opt-in app/headless characterization now runs the supplied seed set and reports bounded candidates, requests, applied/failed/deferred outcomes, Natural deaths, retained-empty households and invariant status.
- Save/restore and compact/materialize continuation are compared against the continuous mortality run; default headless behavior remains unchanged.
- Population regressions now cover active work, pending income, sole-member economy, invalid topology, beneficiary retention, duplicate delivery and canonical-state preservation on failed Death application.
- Mortality request construction now has the same canonical Sim-order guard as the neighboring birth builder.
- Non-blocking follow-up: the new population regression asserts typed failure presence and no mutation, but does not assert each exact `PopulationFailureCode`; existing domain tests cover the underlying estate mappings.

No critical or important findings remain. TASK-057 may proceed to `quality`.

## Quality result — 2026-08-27

- `cargo fmt --all -- --check`: passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: passed.
- `cargo test --workspace`: passed, including app 46, simulation 126, persistence 72, navigation 18, autonomy 14, presentation 8, world 3, performance 9, integration suites and doc-tests.
- Default `cargo run -p replatform-app --bin replatform-headless`: passed with Tick `1728015`, replay hash `4934821821064291360`, replay digest `628143981352285991`.
- Opt-in `cargo run -p replatform-app --bin replatform-headless -- --autonomous-mortality`: passed with 3 seeds, candidates `9`, requests/applied `6`, failed `0`, deferred `0`, natural deaths `6`, retained empty households `2`, and equal save/restore plus compact/materialize continuation.
- `git status --short` and Git diff audit remain unavailable because the workspace has no Git metadata; no destructive or unrelated cleanup was performed.

## Documentation result — 2026-08-27

TASK-057 documentation is finalized for the implemented and verified slice. The changed surfaces are recorded by owner:

- `crates/simulation/src/policy.rs` and `types.rs`: additive `Mortality` policy stage, Elder-only canonical eligibility, sorted and bounded Natural death requests, and defaulted mortality configuration.
- `crates/simulation/src/population.rs`: Death delivery through the estate planning/application owner path, including typed rejection and no-mutation behavior for invalid topology, active work, pending income and sole-member economy cases.
- `crates/persistence/src/save.rs` and `compacted.rs`: additive save/restore and compact/materialize handling with legacy payload/checksum compatibility when mortality is absent.
- `crates/app/src/mortality_risk.rs`, `lib.rs`, the headless binary and focused tests: versioned opt-in characterization, invariant checks and continuous/save-restore/compact continuation comparisons.

The supported runtime contract is intentionally narrow: mortality is disabled by default; only Sims with an explicit lifecycle record at `LifeStage::Elder` are eligible; each policy step emits at most the configured bound (`1` by default); requests use explicit `DeathCause::Natural`; and estate/lifecycle owners determine whether the event is applied, retained as an empty household, failed or deferred. No demographic target, probabilistic mortality model, automatic tuning or production-rate claim is established.

Final evidence is the quality result above: formatter check, workspace Clippy with `-D warnings`, full workspace tests/doc-tests, unchanged default headless smoke (`Tick 1728015`, replay hash `4934821821064291360`, replay digest `628143981352285991`) and opt-in mortality smoke (`3` seeds, `9` candidates, `6` requests/applied, `0` failed, `0` deferred, `6` Natural deaths, `2` retained empty households, equal save/restore and compact/materialize continuation). The focused corrective tests additionally cover the negative/no-mutation Death matrix and non-canonical Sim ordering.

Residual and explicitly unverified boundaries remain: production-scale demographic validity and balance, GUI activation, concurrent/distributed writers, full household departure/inheritance/account or object transfer, and forward reading of newly enabled mortality fields by older binaries. The new population regression does not assert every exact `PopulationFailureCode`; existing estate-domain tests cover those mappings. Git status/diff evidence remains unavailable because this workspace has no Git metadata.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-26 | Code-first verified lifecycle stage semantics, absence of mortality producer, existing policy/population/persistence boundaries and explicit death-estate fixture. Defined bounded Elder-only Natural mortality, separate disabled-by-default policy stage, estate-aware commit path, additive persistence expectations, characterization and explicit non-claims; product code/tests unchanged. Следующий явный переход — impl |
| impl | - [x] | completed | 2026-08-27 | Corrective implementation adds `app::mortality_risk` and opt-in `--autonomous-mortality` characterization over supplied seeds, with bounded candidate/request/applied/failed counts, invariant validation and save/restore plus compact/materialize continuation comparisons; mortality builder now rejects non-canonical Sim order. `cargo fmt --all` and `cargo check --workspace --all-targets` passed; corrective tests remain for the next explicit stage |
| test | - [x] | completed | 2026-08-27 | Corrective app characterization 1/1, simulation mortality 3/3, population negative/no-mutation 1/1 and full `cargo test --workspace` passed. Headless `--autonomous-mortality` smoke passed for 3 seeds with candidates 9, requests/applied 6, failed 0, and equal save/restore plus compact/materialize continuation. Next explicit transition — review |
| review | - [x] | completed | 2026-08-27 | Repeat review APPROVED: prior runtime, continuation, negative Death/no-mutation and canonical-order findings are closed. Non-blocking follow-up is exact `PopulationFailureCode` assertions in the new regression. Следующий явный переход — quality |
| quality | - [x] | completed | 2026-08-27 | Repository quality workflow passed: fmt, Clippy `-D warnings`, full workspace tests/doc-tests, default headless smoke and opt-in mortality smoke. Следующий явный переход — docs |
| docs | - [x] | completed | 2026-08-27 | Final implemented slice, exact evidence, preserved default behavior, unverified surfaces and residual risks documented; roadmap and PROJECT_MAP synchronized. Следующий явный переход — done |
| done | - [x] | completed | 2026-08-27 | Full `spec -> impl -> test -> review -> quality -> docs -> done` workflow completed. Bounded opt-in Elder-only mortality scheduling, estate-aware Death delivery, persistence continuation, characterization evidence and residual boundaries are documented; TASK-058 remains the next pending integrated continuation task. |
