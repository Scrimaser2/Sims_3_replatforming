---
id: TASK-044
title: "Autonomous Death and Estate Continuation"
status: done
current_step: done
step_status: completed
updated: 2026-09-28
---

# Цель

Закрыть autonomous death → household/estate causal boundary для long-running progression, не расширяя существующую bounded estate policy в скрытое наследственное право.

# Основание и verified baseline

- `simulation::lifecycle::retire_sim` уже проверяет active work, household/economy constraints и сохраняет historical lifecycle identity.
- `simulation::estate` поддерживает только deterministic `RetainHouseholdAssets`; ActiveWork, PendingIncome, SettledWork и sole-member cases typed-reject.
- `TASK-037/038` доказали validation и persistence boundaries, но не autonomous death/estate chain и не behavior sole-member households на длинном горизонте.

# Target contract

- Explicit opt-in death policy выбирает только canonical eligible lifecycle state и вызывает lifecycle/estate owners; policy не удаляет Sims и не раздаёт assets напрямую.
- Active work/pending income, sole-member economy, missing beneficiary и unsupported dispositions дают typed disposition/telemetry, а не fake success.
- Supported household-retention path is idempotent, сохраняет economy/object ownership semantics, genealogy/history и validated estate decision persistence.
- Long-running evidence показывает active/historical population, deaths, estate outcomes, sole-member/deferred counts и structural invariant status.

# Scope / out of scope

В scope: explicit death fixture/policy, estate continuation, household membership after death, existing supported retention path, typed telemetry и save/load/compaction evidence.

Вне scope: cross-household inheritance, empty-household cleanup law, adoption, taxes/market, real-world mortality model, GUI authority и concurrent writers.

# Ownership и зависимости

Lifecycle owns retirement; estate owns decision; economy owns accounts/objects; genealogy owns history. Dependencies: TASK-019, TASK-020/021, TASK-037, TASK-043.

# Acceptance / verification

- Equal-seed and continuation runs agree on active/historical Sims, estate decisions, economy and genealogy.
- Each unsupported/blocked case is observable and non-mutating; supported retention is atomic and idempotent.
- Persisted endpoint/capacity/terminal validation and compact/materialize roundtrip regressions pass.
- No default activation or unsupported inheritance claim is implied.

# Spec decisions

1. **One bounded causal death path.** The opt-in fixture starts from a canonical live household with at least two members and selects one eligible Adult through deterministic Sim order. It plans and applies the existing `RetainHouseholdAssets` estate decision, then retires the Sim through lifecycle; no direct deletion, asset transfer or prewritten estate decision is allowed.
2. **Explicit mortality, not simulation law.** Death is an explicit scenario/policy event with a declared `DeathCause::Scenario` (or existing equivalent), not a probabilistic mortality model. Default scheduler and autonomous stages remain disabled.
3. **Canonical eligibility and negative matrix.** The supported case requires a live terminal-eligible Sim, same-household beneficiary, no active/pending/settled work conflict and valid economy/household state. Active work, pending income, settled work, sole-member economy, missing beneficiary, unknown Sim and duplicate/conflicting estate decision remain typed rejection/no-mutation cases.
4. **Estate semantics stay narrow.** Only existing `EstateDisposition::RetainHouseholdAssets` is claimed. Accounts, objects, household home, beneficiary membership, genealogy and historical lifecycle identity remain owned by their existing modules; no cross-household inheritance or empty-household cleanup is introduced.
5. **Continuation boundary.** Compare equal-seed continuous and save/restore plus compact/materialize branches after death/estate apply. Compare active versus historical lifecycle records, estate decision, beneficiary/household/home, economy/object ownership, genealogy and population validation; repeated apply must be idempotent.
6. **Evidence horizon is bounded.** The initial implementation proves one causal supported transition and a typed negative matrix. Long-running demographic/death-rate characterization is explicitly deferred and must not be inferred from this fixture.

# Scope Ledger

| Surface | Canonical owner | Supported TASK-044 contract | Evidence | Explicit non-claim |
| --- | --- | --- | --- | --- |
| Death selection | app opt-in fixture + lifecycle owner | deterministic explicit eligible Adult selection | selected Sim, cause, event/provenance and no direct deletion | no mortality model or demographic controller |
| Estate plan/apply | simulation estate + lifecycle | one `RetainHouseholdAssets` decision, atomic apply and idempotent replay | disposition, beneficiary, apply result, decision ledger | no general inheritance/asset redistribution |
| Negative outcomes | simulation estate/economy/lifecycle | typed rejection and no mutation for blocked cases | disposition/error and before/after snapshots | no fake success or fallback estate policy |
| Persistence | persistence save/compaction | post-death estate/lifecycle continuation equality | save/restore, compact/materialize, validation and provenance | no schema migration unless required |
| Runtime boundary | app/headless | explicit opt-in death/estate fixture | headless smoke and default-disabled assertion | no default activation or production-scale claim |

# Verified current behavior and gaps

- `plan_estate` deterministically derives beneficiary/disposition from canonical household/economy/work state; `apply_estate` delegates retirement to lifecycle and records the decision only after successful validation.
- `EstateDisposition::ActiveWork`, `PendingIncome`, `SettledWork`, `SoleMemberEconomy` and `SoleMemberUnsupported` are existing typed outcomes and must remain observable rather than coerced into retention.
- `validate_estate_decisions` and persistence save/compaction validation reject active deceased identities, missing/invalid beneficiaries, invalid dispositions and capacity violations.
- Existing tests cover simulation estate idempotency/negative semantics and persistence roundtrips, but no app-owned autonomous death → estate → historical lifecycle fixture exists.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-25 | Selected one explicit bounded Adult death → existing RetainHouseholdAssets estate → lifecycle retirement path, typed negative/no-mutation matrix, save/restore and compact/materialize continuation, and explicit non-claims for mortality law, inheritance and demographic balancing. Product code/tests unchanged; next explicit transition is impl |
| impl | - [x] | completed | 2026-08-25 | Added bounded app-owned Estate policy evidence with a typed `AutonomousPolicyRequest`/`PopulationEventKind::Death` provenance before canonical apply, plus isolated active-work, sole-member-economy and conflicting-decision no-mutation evidence via existing persistence snapshot/restore. Default runtime and canonical `apply_estate` ownership remain unchanged. `cargo fmt --all` and `cargo check --workspace --all-targets` passed; tests deferred |
| test | - [x] | completed | 2026-08-25 | Focused `death_estate` tests pass 3/3, including typed Estate Death request/provenance and active-work, sole-member-economy and conflicting-decision no-mutation evidence, plus pre-death continuous vs restored/materialized canonical apply. Headless `--death-estate-risk` passes with deceased SimId(1), beneficiary SimId(2), `RetainHouseholdAssets`, applied/idempotent results, active=1, historical=1 and economy balance 25. `cargo test --workspace` passes: app 36, performance 6, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3 and all integrations/doc-tests |
| review | - [x] | completed | 2026-08-25 | APPROVED. Corrective policy provenance and app-level negative/no-mutation evidence are implemented and regression-tested; pre-death continuation and persistence evidence remain valid. No new findings. Next explicit stage is quality |

## Review findings — 2026-08-25

1. **P1 — the fixture is opt-in but not autonomous-policy owned.** `crates/app/src/death_estate.rs` calls `plan_estate` and `apply_estate` directly after manually constructing lifecycle records. Although `AutonomousPolicyStage::Estate` is enabled, the fixture never builds, queues or records an `AutonomousPolicyRequest` carrying `PopulationEventKind::Death`, so the flag is not evidence of policy selection or provenance. Required: route the supported scenario through an existing policy/population adapter or add a bounded app-owned policy adapter that emits typed request/provenance before canonical estate apply, without direct deletion or prewritten decision.

2. **Closed by corrective test.** The pre-death checkpoint now drives continuous and materialized-restored branches through canonical `apply_estate`, comparing world/context snapshots and estate decisions. The existing final-state roundtrip remains useful but is no longer the only continuation evidence.

3. **P2 — app fixture lacks negative/no-mutation matrix.** Existing simulation estate tests cover several typed dispositions, but TASK-044's app acceptance requires observable blocked outcomes in the task boundary. Required: expose/report at least active-work, sole-member-economy and conflicting-decision/no-mutation cases in focused TASK-044 evidence, or explicitly narrow the acceptance to simulation-owner coverage.

4. **P1 — enabling the stage is not request provenance.** `AutonomousPolicyStage::Estate` accepts `PopulationEventKind::Death` in the generic simulation adapter, but TASK-044 does not use that adapter or preserve a typed policy outcome. Required: add a bounded Estate policy request/provenance report and test its selected Sim/cause/stage before the canonical estate commit, or narrow the task contract from autonomous death policy to an explicit opt-in estate fixture.

## Corrective impl evidence — 2026-08-25

- `build_autonomous_death_policy` now deterministically selects a live Adult, verifies the existing supported estate decision, and emits typed Estate-stage Death request provenance without taking ownership of population or lifecycle mutation.
- `AutonomousDeathEstateReport` now exposes policy evidence and app-level active-work, sole-member-economy and conflicting-decision no-mutation outcomes. Negative scenarios use isolated existing persistence restore boundaries and are evaluated before the supported death transition.
- `cargo fmt --all` and `cargo check --workspace --all-targets` passed. Tests remain deferred to the next explicit `test` stage.

## Test evidence — 2026-08-25

- `cargo test -p replatform-app death_estate`: 3/3 passed.
- `cargo test --workspace`: app 36, performance 6, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3; all integration tests and doc-tests passed.
- `cargo run -p replatform-app --bin replatform-headless -- --death-estate-risk` passed with `deceased=SimId(1)`, `beneficiary=Some(SimId(2))`, `RetainHouseholdAssets`, `applied=true`, `idempotent_reapply=true`, `active_sims=1`, `historical_sims=1`, `economy_balance=Money(25)`.
- Focused assertions cover Estate-stage Death request provenance and no-mutation evidence for active work, sole-member economy and conflicting decision. Next explicit stage is `review`.

## Review result — 2026-08-25

- **APPROVED.** The former provenance finding is closed: the bounded app-owned policy selects a canonical Adult and exposes an Estate-stage `AutonomousPolicyRequest` with `PopulationEventKind::Death` before the canonical `apply_estate` mutation.
- The former app-level negative-evidence finding is closed: focused assertions verify typed ActiveWork and SoleMemberEconomy outcomes plus ConflictingDecision rejection, with unchanged isolated state in each case.
- No new canonical-owner, persistence-continuation, default-activation or unsupported-inheritance findings were identified. Next explicit stage is `quality`.

## Quality evidence — 2026-08-25

- `cargo fmt --all -- --check` passed.
- `cargo check --workspace --all-targets` passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` passed.
- `cargo test --workspace` passed: app 36, performance 6, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3, all integrations and doc-tests.
- Default headless passed with Tick `1728015`, replay hash `4934821821064291360`, replay digest `3058953503623088730`.
- Opt-in `--death-estate-risk` passed with deceased `SimId(1)`, beneficiary `Some(SimId(2))`, `RetainHouseholdAssets`, applied/idempotent results, active=1, historical=1 and economy `Money(25)`.
- `git status --short` could not run because this directory is not a Git repository. Next explicit stage is `docs`.

## Documentation result — 2026-08-25

### Implemented boundary

TASK-044 now provides one explicit opt-in Adult death → existing `RetainHouseholdAssets` estate → lifecycle retirement path. The app-owned policy adapter deterministically selects the canonical eligible Sim and exposes an Estate-stage `AutonomousPolicyRequest` with `PopulationEventKind::Death` provenance. `apply_estate` remains the canonical mutation owner; the fixture does not enqueue a competing population mutation, delete Sims directly or redistribute assets directly.

The report exposes active/historical population, beneficiary, disposition, idempotent replay, economy/home state, lifecycle/estate/population validity, policy provenance and isolated negative evidence for ActiveWork, SoleMemberEconomy and ConflictingDecision. Save/restore and compact/materialize continuation resume from the pre-death checkpoint and compare the canonical estate/lifecycle result.

### Changed surfaces

- `crates/app/src/death_estate.rs` — bounded policy adapter, checkpoint, report and negative evidence.
- `crates/app/src/lib.rs` — public app-boundary exports.
- `crates/app/src/bin/headless.rs` — explicit `--death-estate-risk` smoke boundary; default runtime remains unchanged.
- `crates/app/src/test_modules/death_estate.rs` — deterministic, provenance, negative/no-mutation and continuation regressions.
- `docs/dev/tasks/TASK-044.md`, `docs/dev/roadmap.md`, `docs/PROJECT_MAP.md` — workflow and evidence record.

### Residual risks and non-claims

- No probabilistic mortality model, demographic balancing or long-running death-rate characterization is claimed.
- Cross-household inheritance, empty-household cleanup, adoption, taxes/market and broader estate dispositions remain out of scope.
- GUI authority, production-scale SLA/resource behavior, concurrent writers and deployment/platform guarantees remain unverified; they remain routed to the residual-risk workstreams.
- Git diff/status audit is unavailable because the workspace directory has no Git metadata.

No unresolved TASK-044 review findings remain. The task is ready for the explicit `done` transition.
| quality | - [x] | completed | 2026-08-25 | Formatter, workspace check, Clippy, workspace tests, default headless and opt-in death-estate smoke passed. Git status unavailable because the directory has no Git metadata. Next explicit stage is docs |
| docs | - [x] | completed | 2026-08-25 | Final bounded contract, canonical ownership, changed surfaces, quality evidence and residual risks documented. No unresolved TASK-044 findings remain; next explicit transition is done |
| done | - [x] | completed | 2026-08-25 | TASK-044 закрыта после полного `spec → impl → test → review → quality → docs → done` workflow. Bounded opt-in death→estate→lifecycle path, policy provenance, negative/no-mutation evidence, continuation и quality evidence завершены; residual mortality, inheritance, GUI, scale and concurrency risks остаются non-claims |
