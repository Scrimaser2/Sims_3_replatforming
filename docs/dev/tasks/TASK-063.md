---
id: TASK-063
title: "Longer Demographic Characterization After Autonomous Loop"
status: done
current_step: done
step_status: completed
updated: 2026-08-27
---

# Цель

После verified runtime-generated reproduction path провести bounded multi-seed/10–100-year characterization без подбора «правильных» коэффициентов.

## Основание и gate

Зависит от TASK-062 и не должна обходить его bottleneck. Направление: 500 Sims, несколько seeds/horizons, causal funnel и observation-only interpretation.

## Task-local contract

- Start only after TASK-062 verifies a runtime-generated reproduction path and mortality-side remains intact, либо после явного user-approved reclassification.
- Report population, births/deaths, stage/household distributions, empty households, relationship/family rates, genealogy, estate/economic blocks, seed sensitivity, continuation equality and invariant violations.
- Explain divergent seeds through causal funnel; never tune fertility/mortality or inject compensation.
- Profiles, budgets, provenance and checkpoints bounded/deterministic.

## Вне scope

Population target, equilibrium/balance controller, automatic demographic correction, production SLA and demographic-realism claims.

## Acceptance / verification plan

- Validated multi-seed manifest and semantic continuation evidence.
- Missing metrics explicit `Unavailable`/`Deferred`, never inferred proxies.
- Findings distinguish mechanism, policy/eligibility, constants, missing mechanic and measurement gap.

## Spec result — 2026-08-28

### Gate decision

TASK-062 satisfies the start gate: its opt-in runner reaches runtime relationship → repeated `HouseholdJoin` → Birth → newborn/N+1 and independently records repeated Natural mortality/estate outcomes. Per-seed thresholds, canonical validators, save/restore/compact continuation and default-runtime preservation are covered by tests and quality evidence. TASK-063 may proceed to implementation; it must not reinterpret TASK-062's deferred remote-arrival boundary as verified.

### Bounded characterization contract

- Reuse existing app-owned milestone/characterization seams where compatible; do not create a parallel scheduler, population ledger or demographic controller.
- Use a serializable bounded manifest with declared schema, seeds, horizon profiles, population/household caps, checkpoint positions and report/provenance capacities. Initial target profile is 500 Sims / 100 households with several deterministic seeds and 10-, 50- and 100-year horizons, subject to existing repository bounds.
- Keep fixture setup separate from runtime evidence. No authored future Birth/Death/Household events, seeded qualifying relationships or compensation events may contribute to outcome counters.
- For every seed × horizon, report active population, births, natural deaths, lifecycle stages, household sizes/empty households, relationship and family-formation outcomes, genealogy edges, estate/economy outcomes, pending/applied/failed population events, provenance overflow and canonical invariant violations.
- Compare equal-seed repeats and checkpoint save/restore/compact continuation at the same horizon suffix. Comparisons must use retained semantic state and explicitly document any transient queues omitted by the persistence contract.
- Interpret seed/horizon divergence through the causal funnel: social eligibility → relationship qualification → family/household transition → Birth request/commit → lifecycle/N+1 → mortality/estate. Missing owner metrics remain `Unavailable`/`Deferred`; no proxy may be promoted to a verified metric.

### Scope ledger

| Surface | Owner/evidence | In scope | Explicit non-claim |
| --- | --- | --- | --- |
| Population and lifecycle | simulation population/lifecycle/genealogy | bounded counts, stages, births, deaths and invariant results | demographic realism or equilibrium |
| Household/family | simulation household + app orchestration | household distribution, empty households and runtime family outcomes | balance tuning or generalized cohabitation |
| Social/relationship | social/coordinator/navigation owners | bounded qualification/interaction rates where metrics exist | remote arrival if still deferred |
| Estate/economy | lifecycle/estate/economy owners | typed outcomes and references/validator status | generalized inheritance/property semantics |
| Persistence/replay | persistence snapshots/compaction | deterministic repeat and checkpoint continuation | crash durability, concurrent writers, older-binary compatibility |

### Verification gates and risks

- `Verified` requires each claimed repeated class to meet its threshold per seed and horizon, with zero canonical invariant violations and bounded pending/provenance state.
- A horizon or seed that cannot reach a metric is reported with a typed `Unavailable`/`Deferred` reason, not dropped from aggregation.
- No fertility, mortality, household, relationship or capacity coefficients may be tuned to force a desired demographic shape; any existing fixture parameters must be justified as bounds/setup and recorded.
- TASK-063 remains characterization-only. Findings may open follow-up implementation tasks, but this task cannot close a production demographic risk, establish an equilibrium target or unblock GUI/distributed/concurrency claims.

Spec completed: TASK-062 gate, bounded multi-seed/horizon contract, ownership ledger, continuation requirements, observation-only interpretation and residual boundaries are recorded. Product code and tests were not changed; next explicit transition is `impl`.

## Итог docs — 2026-08-28

### Фактический результат

TASK-063 реализует opt-in bounded demographic characterization поверх существующих app/simulation/persistence seams: 3 deterministic seeds × 3 horizons (10/50/100 лет), 500 Sims и 100 households. Отчёт содержит population/lifecycle/household, relationship/family funnel counters и basis-point rates, genealogy/estate/economy, population ledger counters, bounded provenance с outcomes и typed relationship/family/Birth/remote statuses. Split continuation выполняет persistence encode/decode/restore и compact/materialize; repeat и continuation сравниваются по retained semantic state с документированным исключением transient queues.

Результат не является доказательством demographic realism, equilibrium, production-scale workload или remote arrival. Zero relationship/family metrics корректно остаются `Deferred`, если bounded fixture не достигает соответствующего события.

### Evidence

- `cargo fmt --all -- --check` — passed.
- `cargo check --workspace --all-targets` — passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed.
- `cargo test --workspace --quiet` — passed: app `62`, persistence `75`, simulation `131` и остальные suites/doc-tests.
- Default headless smoke — passed: Tick `1728015`, replay hash `4934821821064291360`, replay digest `628143981352285991`.
- Opt-in demographic smoke — passed: `profiles=9`, `repeated_equal=true`, `continuation_equal=true`, invariants `0`.

### Изменённые артефакты

- `crates/app/src/demographic_characterization.rs` — bounded manifest, runtime policy execution, funnel/rate report, provenance и persistence continuation.
- `crates/app/src/lib.rs` — module wiring/re-exports.
- `crates/app/src/bin/headless.rs` — opt-in `--demographic-characterization` command.
- `crates/app/src/test_modules/demographic_characterization.rs` — manifest, status, provenance, funnel и rate regressions.
- `docs/dev/tasks/TASK-063.md`, `docs/dev/roadmap.md`, `docs/PROJECT_MAP.md` — workflow history and result evidence.

### Unverified surfaces и residual risks

- production-scale population beyond the bounded 500-Sim/100-household profile;
- demographic realism, equilibrium, fertility/mortality tuning and long-run product policy;
- remote arrival/GUI/real-time behavior;
- concurrent writers, distributed execution, crash durability and older-binary compatibility;
- generalized inheritance/property semantics, allocator exhaustion and external event authorization.

These surfaces remain outside TASK-063 acceptance and are not promoted to `Verified` by the passing bounded characterization.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-28 | TASK-062 gate подтверждён runtime-generated reproduction path и independent mortality/estate chain; bounded 500-Sim/multi-seed/10–100-year observation-only contract, ownership ledger, continuation gates и residual boundaries зафиксированы. Product code/tests не изменялись. Следующий явный переход — `impl`. |
| impl | - [x] | completed | 2026-08-28 | Добавлен opt-in `demographic_characterization` wrapper/CLI поверх setup-only 500-Sim/100-household fixture: 3 seeds × 3 horizons (10/50/100 years), per-profile population/stage/household/genealogy/estate/economy/population-ledger metrics, typed Birth/remote statuses, bounded provenance/overflow, deterministic repeat и persistence checkpoint encode/decode/restore + compact/materialize continuation. Optional streaming state, не сохраняемый текущим compaction owner, восстанавливается пустым и не входит в semantic profile comparison. `cargo fmt --all -- --check`, `cargo check -p replatform-app --all-targets` и `--demographic-characterization` smoke прошли: `profiles=9`, `repeated_equal=true`, `continuation_equal=true`, invariants `0`. Tests deferred. |
| test | - [x] | completed | 2026-08-28 | Focused characterization suite `2/2`; `cargo fmt --all -- --check`; полный `cargo test --workspace --quiet` прошёл (app `62`, persistence `75`, simulation `131` и остальные suites/doc-tests); `--demographic-characterization` smoke прошёл: `profiles=9`, `repeated_equal=true`, `continuation_equal=true`, invariant violations `0`. Compaction-specific persistence proof остаётся deferred. Следующий явный переход — `review`. |
| review | - [x] | completed | 2026-08-28 | **CHANGES REQUESTED**: continuation implementation делает только `SimulationContextSnapshot` round-trip без persistence encode/decode, save/restore и compact/materialize; кроме того, report не содержит bounded provenance/overflow evidence. Требуется corrective `impl`/test; код в review не изменялся. |
| impl | - [x] | completed | 2026-08-28 | Corrective impl завершён: split continuation проходит persistence save/restore и compact/materialize; per-profile bounded provenance/overflow добавлены. Optional streaming fallback отражён как compaction boundary; tests выполнены отдельным переходом. |
| test | - [x] | completed | 2026-08-28 | Focused characterization suite `2/2`; `cargo fmt --all -- --check`; полный `cargo test --workspace --quiet` прошёл (app `62`, persistence `75`, simulation `131` и остальные suites/doc-tests); `--demographic-characterization` smoke прошёл: `profiles=9`, `repeated_equal=true`, `continuation_equal=true`, invariant violations `0`. Provenance/overflow assertions и persistence save/restore/compact continuation покрыты; optional streaming fallback остаётся явно bounded compaction boundary. Следующий явный переход — `review`. |
| review | - [x] | completed | 2026-08-28 | **CHANGES REQUESTED**: per-profile report не содержит relationship/family-formation metrics, а provenance покрывает только Birth/Death и не содержит `outcome`; causal funnel для social/relationship/family edges не реконструируется. Требуется corrective `impl`/test; код в review не изменялся. |
| impl | - [x] | completed | 2026-08-28 | Corrective implementation adds relationship-edge/positive-disposition and family-formation outcome metrics, extends bounded provenance with relationship observations, family-formation events and explicit `outcome`. Tests remain unchanged and deferred; next explicit transition is `test`. |
| test | - [x] | completed | 2026-08-28 | Focused characterization test `2/2` passed, including new relationship/family metrics and provenance outcome assertions; `cargo fmt --all -- --check`; full `cargo test --workspace --quiet` passed (app `62`, persistence `75`, simulation `131` and remaining suites/doc-tests); opt-in smoke passed with `profiles=9`, `repeated_equal=true`, `continuation_equal=true`, invariants `0`. Next explicit transition is `review`. |
| review | - [x] | completed | 2026-08-28 | **CHANGES REQUESTED**: family attempts/outcomes are the same applied-event count and omit pending/failed outcomes; relationship provenance uses `last_interaction` tick as `event_id` and the characterization does not execute the relationship/family policy path, so zero metrics are not typed `Deferred`/`Unavailable`. Tests only assert tautological field relationships. Corrective `impl`/test required; no review-time code changes. |
| impl | - [x] | completed | 2026-08-28 | Corrective implementation enables bounded runtime relationship/family policy execution at characterization checkpoints, separates family queued/applied/failed/outcome counters, and represents relationship observations without fabricated event IDs (`event_id: None`). `cargo fmt --all -- --check`, app all-target check and opt-in smoke pass (`profiles=9`, repeat/continuation equal, invariants `0`). Tests remain deferred; next explicit transition is `test`. |
| test | - [x] | completed | 2026-08-28 | Focused characterization tests `2/2` passed; full `cargo test --workspace --quiet` passed (app `62`, persistence `75`, simulation `131` and remaining suites/doc-tests); `cargo fmt --all -- --check` passed; opt-in smoke passed with `profiles=9`, `repeated_equal=true`, `continuation_equal=true`, invariants `0`. No test failures; zero relationship/family outcomes remain an observation to review, not a verified demographic claim. Next explicit transition is `review`. |
| review | - [x] | completed | 2026-08-28 | **CHANGES REQUESTED**: family metrics inspect only `population.pending/applied/failed`, but runtime family policy queues requests in `autonomous_policy_requests`, so queued family transitions can disappear from attempts/provenance. Relationship/family zero results still have no typed `Deferred`/`Unavailable` status, and tests pass vacuously without proving a runtime relationship/family event or queue. Corrective `impl`/test required; no review-time code changes. |
| impl | - [x] | completed | 2026-08-28 | Corrective implementation counts autonomous family policy requests in queued metrics and provenance, and adds explicit relationship/family statuses (`Verified`/`Deferred`) for zero-result interpretation. `cargo fmt --all -- --check`, app all-target check and opt-in smoke pass (`profiles=9`, repeat/continuation equal, invariants `0`). Tests remain deferred; next explicit transition is `test`. |
| test | - [x] | completed | 2026-08-28 | Focused characterization `2/2` passed with relationship/family status and queued/applied outcome assertions; full `cargo test --workspace --quiet` passed (app `62`, persistence `75`, simulation `131` and remaining suites/doc-tests); `cargo fmt --all -- --check` and opt-in smoke passed (`profiles=9`, `repeated_equal=true`, `continuation_equal=true`, invariants `0`). Next explicit transition is `review`. |
| review | - [x] | completed | 2026-08-28 | **CHANGES REQUESTED**: metrics now count policy-queue requests, but provenance records only `autonomous_policy_requests` and applied family events; family events in `population.pending` and `population.failed` have no provenance/outcome records. The test only checks `family_formation` provenance is at least outcomes, so missing queued/failed entries remain invisible. Corrective `impl`/test required; no review-time code changes. |
| impl | - [x] | completed | 2026-08-28 | Corrective implementation adds shared family-event provenance mapping for `population.pending` (`queued`) and `population.failed` (`failed`) alongside applied events. `cargo fmt --all -- --check`, app all-target check and opt-in smoke pass (`profiles=9`, repeat/continuation equal, invariants `0`). Tests remain deferred; next explicit transition is `test`. |
| test | - [x] | completed | 2026-08-28 | Focused characterization `2/2` passed with exact queued/applied/failed family provenance accounting; full `cargo test --workspace --quiet` passed (app `62`, persistence `75`, simulation `131` and remaining suites/doc-tests); `cargo fmt --all -- --check` and opt-in smoke passed (`profiles=9`, `repeated_equal=true`, `continuation_equal=true`, invariants `0`). Next explicit transition is `review`. |
| review | - [x] | completed | 2026-08-28 | **CHANGES REQUESTED**: report now accounts for queued/applied/failed family provenance, but still exposes only absolute relationship/family counts (no denominator/rates) and does not retain upstream social eligibility/relationship-qualification funnel stages. Seed/horizon divergence therefore cannot be normalized or explained through the required causal funnel. Corrective `impl`/test required; no review-time code changes. |
| impl | - [x] | completed | 2026-08-28 | Corrective implementation adds bounded social eligibility, relationship interaction/qualification and family decision counters, plus deterministic basis-point rates with `None` for zero denominators. `cargo fmt --all -- --check`, app all-target check and opt-in smoke pass (`profiles=9`, repeat/continuation equal, invariants `0`). Tests remain deferred; next explicit transition is `test`. |
| test | - [x] | completed | 2026-08-28 | Focused characterization `2/2` passed with funnel-counter and basis-point-rate assertions; full `cargo test --workspace --quiet` passed (app `62`, persistence `75`, simulation `131` and remaining suites/doc-tests); `cargo fmt --all -- --check` and opt-in smoke passed (`profiles=9`, `repeated_equal=true`, `continuation_equal=true`, invariants `0`). Next explicit transition is `review`. |
| review | - [x] | completed | 2026-08-28 | **CHANGES REQUESTED**: `family_formation_rate_bps` uses `family_formation_outcomes`, which includes both applied and failed transitions, as its numerator. The reported rate can therefore treat failures as successful family formation. Test repeats this formula and does not catch the semantic error. Corrective `impl`/test required; no review-time code changes. |
| impl | - [x] | completed | 2026-08-28 | Family success-rate numerator now uses applied transitions only; failed transitions remain represented in the separate outcome/failure metric. `cargo fmt --all -- --check`, app all-target check and opt-in smoke pass (`profiles=9`, repeat/continuation equal, invariants `0`). Tests remain deferred; next explicit transition is `test`. |
| test | - [x] | completed | 2026-08-28 | Focused characterization `2/2` passed with applied-only family success-rate assertion; full `cargo test --workspace --quiet` passed (app `62`, persistence `75`, simulation `131` and remaining suites/doc-tests); `cargo fmt --all -- --check` and opt-in smoke passed (`profiles=9`, `repeated_equal=true`, `continuation_equal=true`, invariants `0`). Next explicit transition is `review`. |
| review | - [x] | completed | 2026-08-28 | **APPROVED**: family success rate uses applied-only numerator; queued/applied/failed provenance and funnel/rate assertions align with report counters; continuation/repeat guarantees remain covered. Residual zero-result and remote boundaries remain explicitly typed/deferred. No review-time code changes. Next explicit transition is `quality`. |
| quality | - [x] | completed | 2026-08-28 | **CHANGES REQUESTED**: fmt/check, full workspace tests, default headless smoke and opt-in demographic smoke passed. Clippy `--workspace --all-targets --all-features -- -D warnings` failed on `advance_profile` having 8 arguments (`clippy::too_many_arguments`) and relationship provenance using `.iter()` instead of `.keys()` (`clippy::iter_kv_map`). Corrective `impl` required; no quality-stage code changes. |
| impl | - [x] | completed | 2026-08-28 | Corrective implementation groups profile advancement parameters in bounded `ProfileAdvanceConfig` and iterates relationship keys directly. `cargo fmt --all` and Clippy `--workspace --all-targets --all-features -- -D warnings` pass. Tests remain deferred; next explicit transition is `test`. |
| test | - [x] | completed | 2026-08-28 | Focused characterization `2/2` passed; full `cargo test --workspace --quiet` passed (app `62`, persistence `75`, simulation `131` and remaining suites/doc-tests); `cargo fmt --all -- --check` passed; default headless smoke passed (`Tick 1728015`, replay hash `4934821821064291360`, replay digest `628143981352285991`); opt-in smoke passed (`profiles=9`, `repeated_equal=true`, `continuation_equal=true`, invariants `0`). Next explicit transition is `review`. |
| review | - [x] | completed | 2026-08-28 | **APPROVED**: `ProfileAdvanceConfig` and direct key iteration are behavior-preserving quality corrections; focused/workspace tests and default/opt-in smokes remain green, and Clippy `-D warnings` passes. Residual remote, zero-result and characterization-only boundaries remain documented. Next explicit transition is `quality`. |
| quality | - [x] | completed | 2026-08-28 | Final quality passed: `cargo fmt --all -- --check`; `cargo check --workspace --all-targets`; Clippy `--workspace --all-targets --all-features -- -D warnings`; full `cargo test --workspace --quiet` (app `62`, persistence `75`, simulation `131` and remaining suites/doc-tests); default headless smoke (`Tick 1728015`, replay hash `4934821821064291360`, replay digest `628143981352285991`); opt-in smoke (`profiles=9`, repeat/continuation equal, invariants `0`). Next explicit transition is `docs`. |
| docs | - [x] | completed | 2026-08-28 | Final characterization result, exact quality evidence, changed artifacts, unverified surfaces and residual risks are documented. Next explicit transition is `done`. |
| done | - [x] | completed | 2026-08-28 | TASK-063 закрыта после завершения spec → impl → test → review → quality → docs: bounded demographic characterization, funnel/rate metrics, complete provenance, deterministic continuation, tests and quality evidence documented. Remote, production-scale, realism/equilibrium, GUI/concurrency/crash-durability and other residual surfaces remain explicitly outside acceptance. |
