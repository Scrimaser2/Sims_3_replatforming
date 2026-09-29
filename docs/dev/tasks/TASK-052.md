---
id: TASK-052
title: "Generational Gameplay Balance Characterization"
status: done
current_step: done
step_status: completed
updated: 2026-08-26
---

# Цель

Собрать observational gameplay-balance characterization для generational progression across declared seeds/horizons без hidden controller, equilibrium target или automatic tuning.

Dependencies: TASK-041, TASK-043, TASK-045, TASK-047.

## Основание и verified baseline

- `crates/app/src/autonomous_century.rs` уже предоставляет bounded deterministic 500-Sim/100-year runner с checkpoint reports, career/relationship/birth/death/estate counters, pending/failed/deferred events, household sizes, genealogy edges, save-size observations, equal-seed repeat и save/restore continuation.
- `crates/app/src/story_progression.rs` агрегирует часть этих counters и явно маркирует production-scale как `Unverified`; его `preconditions` не являются runtime provenance и не должны входить в balance numerator.
- `crates/app/src/generational_risk.rs` маркирует gameplay balance как `ObservationOnly`; это routing/disposition evidence, а не balance measurement.
- TASK-041..045 доказали отдельные causal policy paths, но их single-fixture totals не доказывают rates, distributions, sensitivity across seeds или balance quality.
- В текущем simulation evidence нет утверждённого population equilibrium, target age structure, desired event rate, starvation target или product balance budget.

## Task-local contract

Implement one opt-in, versioned observational balance report over explicitly declared seeds and horizons. The report observes existing autonomous-century/generational outputs and must not alter policy decisions, inject corrective events, tune parameters automatically or claim that observed values are desirable.

### Positive characterization path

1. Validate a bounded manifest containing schema version, a non-empty explicit seed list, bounded population size, explicit year horizons and checkpoint cadence.
2. Run the existing generational/century owner path independently for each seed/horizon; retain source task/fixture provenance and distinguish declared setup from runtime-applied events.
3. Record per-run and aggregate observations: active/newborn/adult/elder counts, births/deaths/estate outcomes, career assignments, relationship transitions, household count/size distribution, genealogy edges, pending/failed/deferred events, invariant violations and save-size bounds where available.
4. Derive transparent denominators and rates only from observed counters (for example events per simulated year or per active-Sim-year); preserve raw counts so consumers can recompute rates.
5. Repeat each declared seed and compare semantic reports/checkpoints, excluding only host timing and other explicitly branch-specific telemetry. Characterize sensitivity across seeds without ranking a seed as “correct”.
6. Exercise a save/restore or compact/materialize continuation at the declared checkpoint for at least one manifest run and compare semantic observations with uninterrupted execution.

### Negative and integrity paths

- invalid schema, empty seeds, zero horizon, excessive horizon/population/checkpoint count or duplicate seed declarations return typed manifest rejection without running the fixture;
- malformed source output, invariant violations or provenance overflow produce an explicit typed/non-verified disposition rather than silently dropping observations;
- repeated and checkpoint comparisons must detect semantic divergence and must not be replaced by replay hash alone;
- changing the report must not mutate canonical world/context, policy configuration or event ledgers beyond the existing owner runner’s declared fixture execution;
- host wall-clock/resource observations remain characterization-only and unavailable dimensions stay explicit; no production SLA is inferred.

## Ownership and non-claims

- `simulation` and existing policy modules remain owners of lifecycle, genealogy, household, career, relationship and event semantics; `app` owns only manifest validation, orchestration, aggregation and reporting.
- Reuse `AutonomousCenturyManifest`/`run_autonomous_century_scenario` and existing persistence continuation boundaries unless a separately approved architecture decision is required.
- No hidden population controller, automatic parameter tuning, equilibrium detector, corrective birth/death injection, target-fitting or product-balance verdict is allowed.
- This task does not claim player-experience quality, fairness, retention, economic balance, starvation measurement where no canonical metric exists, production-scale performance, GUI behavior, concurrency safety, cross-lot travel or complete demographic realism.

## Scope Ledger

| Surface | In scope | Evidence required | Explicitly out of scope |
| --- | --- | --- | --- |
| Seeds/horizons | bounded explicit matrix with repeatability | manifest, per-run observations, aggregate raw counts/rates, equal-seed comparison | arbitrary workload scale or universal seed coverage |
| Generational outcomes | observed lifecycle, genealogy, household, career, relationship and birth/death/estate counters | owner provenance, checkpoint series, runtime-applied distinction | desired equilibrium or normative balance verdict |
| Distributions | household sizes and lifecycle/event distributions available from existing reports | raw bins/counts and deterministic aggregation | statistically powered population claim or player telemetry |
| Failure/starvation | existing failed/deferred/pending event causes and any canonical starvation metric if available | typed cause counts and explicit unavailable marker | invented starvation proxy or corrective recovery |
| Continuation | one declared save/restore or compact/materialize split plus equal-seed repeat | semantic state/report equality excluding declared telemetry | crash, concurrent writer or network durability guarantee |
| Integrity | bounded manifest rejection and no hidden mutation/tuning | negative tests and report disposition | automatic tuning or policy redesign |

## Proposed report contract

- Versioned schema/provenance: `schema_version`, `source_task`, `fixture_id`, manifest and declared seed/horizon matrix.
- Per-run observations retain raw counters, denominators, checkpoint rows, invariant/failure status and explicit unavailable metrics.
- Aggregate fields expose repeatability, continuation equality, seed sensitivity and characterization disposition (`Verified`, `TypedFailure`, `Unavailable`/`Deferred` as appropriate).
- Report output and headless CLI are opt-in; default runtime remains unchanged.

## Verification plan

- Focused app tests for valid bounded manifests, invalid/duplicate declarations, equal-seed semantic comparison, checkpoint continuation, deterministic aggregation, provenance/setup exclusion and no-tuning/no-mutation behavior.
- Focused tests for rate denominators, distribution aggregation, failure-cause classification and explicit unavailable starvation metrics where applicable.
- Opt-in headless smoke with a small declared seed/horizon matrix and a larger bounded characterization matrix; output must include schema/source/fixture, raw observations, disposition and non-claims.
- Full repository quality workflow and final documentation of observed values, unavailable dimensions and residual risks.

## Acceptance

- A versioned/provenance-bearing opt-in report characterizes at least two declared seeds and two bounded horizons using existing owner outputs.
- Raw counts and transparent denominators are available for every reported rate; distribution bins are deterministic and setup events are excluded from runtime rates.
- Equal-seed repeat and one checkpoint continuation compare semantic observations and fail closed on divergence.
- Invalid manifests and unavailable metrics are typed/explicit; no hidden controller, automatic tuning or normative equilibrium claim is introduced.
- Quality evidence and residual non-claims are recorded separately from TASK-041..045 causal evidence.

## Implementation — 2026-08-26

- Added app-owned `gameplay_balance` module with versioned `GameplayBalanceManifest`, per-run checkpoint/raw-counter observations, transparent event-rate denominator, equal-seed repeatability, checkpoint-continuation status, seed-sensitivity characterization and explicit `starvation_metric: None` availability marker.
- The default manifest declares seeds `[42, 43]`, horizons `[10, 100]`, 500 Sims and 10 checkpoints; validation rejects invalid schema, empty/duplicate seeds, invalid horizons, oversized matrix/population or checkpoint bounds.
- The runner delegates lifecycle/genealogy/household/career/relationship/birth/death/estate semantics to `run_autonomous_century_scenario`; it performs no corrective mutation or tuning. Headless exposes opt-in `--generational-gameplay-balance`; default runtime remains unchanged.
- Corrected seed sensitivity to compare the same horizon across different seeds, and duplicate detection to reject non-adjacent repeats. `cargo fmt --all -- --check` and `cargo check -p replatform-app --all-targets` pass; tests remain deferred.

## Test evidence — 2026-08-26

- `cargo test -p replatform-app`: 41 library tests, focused `gameplay_balance` integration tests 3/3 and all existing app integration suites passed.
- Focused tests verify version/source/fixture, 2×2 observation matrix, raw-count/denominator rate reconstruction, equal-seed repeatability, checkpoint continuation, zero invariant violations, typed empty-horizon rejection and non-adjacent duplicate-seed rejection.
- `cargo run -p replatform-app --bin replatform-headless -- --generational-gameplay-balance` exits 0 with schema `1`, source `TASK-052`, fixture `replatform-app-generational-balance-v1`, `disposition=Verified`, `seeds=2`, `horizons=2`, `observations=4`, `equal_seed_repeatable=true`, `checkpoint_continuation_equal=true`, `seed_sensitivity_observed=false`, `setup_events_excluded=true` and `starvation_metric=None`.
- `seed_sensitivity_observed=false` is an observed result for this bounded matrix, not a claim that all seeds behave identically; starvation remains explicitly unavailable because no canonical metric exists.
- Следующий явный этап: `review`.

## Review findings — 2026-08-26

1. **P1 — deterministic distributions are not actually reported.** The report retains checkpoint rows and only final `household_count`/`max_household_size`; it does not expose deterministic bins or counts for household-size/lifecycle/event distributions required by the task acceptance and Scope Ledger.
2. **P2 — failure-cause breakdown is absent.** `failed_events` and `deferred_events` are aggregate totals copied from the century checkpoint. No typed cause counts or explicit cause-unavailable marker is exposed, so consumers cannot characterize failure causes as required by the verification plan.

Review disposition: **CHANGES REQUESTED**. Add bounded deterministic distribution bins and typed failure-cause aggregation (or an explicit unavailable marker), then repeat test and review.

## Corrective implementation 2 — 2026-08-26

- `AutonomousCenturyCheckpointReport` and balance observations now preserve deterministic household-size bins `(size, count)` derived from canonical household membership.
- The balance report exposes `failure_cause_breakdown_available=false` as an explicit unavailable marker because the existing century boundary provides aggregate failure totals but no canonical cause ledger for this characterization; no invented proxy is added.
- Headless output includes the unavailable marker. `cargo fmt --all -- --check` and `cargo check -p replatform-app --all-targets` pass; repeat test is next.

## Repeat test evidence 2 — 2026-08-26

- `cargo test -p replatform-app --test gameplay_balance`: 3/3 passed.
- Focused assertions verify deterministic household-size bins, bin-count reconstruction of `household_count`, max-size consistency, explicit `failure_cause_breakdown_available=false`, equal-seed repeatability, checkpoint continuation and typed manifest rejection.
- Failure-cause detail and starvation remain explicitly unavailable rather than inferred. Следующий явный этап: `review`.

## Repeat review — 2026-08-26

- **APPROVED.** Deterministic household-size bins are derived from canonical membership and preserved through checkpoint observations; failure-cause detail is explicitly unavailable at the existing owner boundary rather than represented by an invented proxy.
- The report remains observational-only: equal-seed/checkpoint evidence, raw counters/denominators, seed sensitivity observation and no-tuning boundaries are explicit. `seed_sensitivity_observed=false` is not a normative claim.
- Следующий явный этап: `quality`.

## Corrective implementation — 2026-08-26

- `AutonomousCenturyCheckpointReport` now exposes deterministic household-size bins `(size, count)` derived from canonical household membership; balance observations preserve these bins rather than inferring a distribution from max size.
- Gameplay-balance report now exposes `failure_cause_breakdown_available=false` as an explicit unavailable marker because the existing century boundary exports only aggregate failed/deferred counts and no canonical cause ledger for this characterization.
- Headless output includes the unavailable marker. No policy, tuning or corrective mutation was added; tests remain deferred.

## Quality evidence — 2026-08-26

- Full repository workflow passed: `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace`.
- Workspace tests passed across app (41 library tests), performance (9), asset adapter (3), autonomy (14), navigation (18), persistence (70), presentation (8), simulation (117), world (3), plus app integration suites: cross-lot (1), daily-life (6), durable-storage crash (1), gameplay-balance (3) and simulation interactions (11). All repository doc-tests passed.
- Opt-in smoke passed: `cargo run -p replatform-app --bin replatform-headless -- --generational-gameplay-balance` exited 0 and reported schema `1`, source `TASK-052`, fixture `replatform-app-generational-balance-v1`, `disposition=Verified`, 2 seeds, 2 horizons and 4 observations; equal-seed repeatability and checkpoint continuation were true.
- The smoke output also reported `seed_sensitivity_observed=false`, `setup_events_excluded=true`, `starvation_metric=None` and `failure_cause_breakdown_available=false`; these remain bounded observations/explicit unavailable dimensions, not normative balance claims.
- Repository metadata check remains unavailable: `git status --short` reports that the working directory is not a Git repository.
- Следующий явный этап: `docs`.

## Documentation result — 2026-08-26

TASK-052 delivers a bounded, opt-in observational characterization of the existing generational/autonomous-century owner path. The report is versioned and provenance-bearing, preserves raw counters and checkpoint observations, derives transparent event-rate denominators, compares equal-seed repeats and checkpoint continuation, and exposes deterministic household-size bins. The default runtime and gameplay policy remain unchanged; no hidden controller, equilibrium target, automatic tuning or corrective mutation was introduced.

### Verified surfaces

- The declared default matrix is 2 seeds × 2 horizons with 500 simulations and 10 checkpoints, producing 4 observations.
- Equal-seed repeatability and checkpoint continuation are verified by focused tests and the opt-in headless smoke.
- Household-size bins are reconstructed from canonical household membership and remain consistent with reported household counts and maximum size.
- Invalid manifests, including empty horizons and non-adjacent duplicate seeds, are rejected through the typed validation path.
- Full repository quality checks, workspace tests/doc-tests and the opt-in headless smoke passed on 2026-08-26.

### Unverified surfaces and residual risks

- This is characterization evidence, not a balance verdict. No normative equilibrium, fairness, retention, economy, player-experience or broader gameplay-balance conclusion is established.
- Production-scale behavior remains unverified; the bounded 500-simulation matrix does not establish capacity, latency, memory, long-run stability or operational telemetry behavior.
- GUI window launch and interactive GUI behavior remain outside this headless evidence.
- Concurrent execution, cancellation, contention and cross-run isolation remain unverified for this report path.
- Cross-lot navigation and behavior spanning multiple lots remain outside the single-owner characterization contour.
- Starvation has no canonical metric in the current owner boundary and is therefore reported as `None`; no proxy metric was invented.
- Failure-cause breakdown is explicitly unavailable (`failure_cause_breakdown_available=false`) because the existing owner boundary exports aggregate failed/deferred totals without a canonical cause ledger.
- `seed_sensitivity_observed=false` is only the result of this bounded matrix and must not be interpreted as seed invariance.

Recommended follow-up is to create separate tasks for production-scale characterization, GUI launch/interaction verification, concurrency and cancellation behavior, cross-lot navigation, and broader gameplay-balance design/measurement. These should define their own runtime evidence and acceptance criteria rather than expanding TASK-052's observational claim.

Следующий явный переход workflow: `done` после подтверждения пользователя.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-26 | Inspected existing century/story/generational reports and TASK-047 routing. Defined bounded seed/horizon matrix, raw-count/rate/distribution observations, equal-seed and checkpoint comparisons, typed invalid/unavailable paths, ownership, Scope Ledger and explicit no-tuning/non-claims. Product code/tests unchanged; next explicit transition is impl |
| impl | - [x] | completed | 2026-08-26 | Added versioned bounded seed/horizon balance report, raw checkpoint observations, transparent rates, repeat/continuation/sensitivity fields, typed manifest validation and opt-in headless path. No policy/tuning/default-runtime changes; fmt/check pass. Next explicit transition is test |
| test | - [x] | completed | 2026-08-26 | App library 41/41, focused gameplay-balance integration 3/3 and existing app integration suites pass; opt-in smoke reports 4 observations with Verified repeat/continuation evidence and explicit sensitivity/unavailable markers. Next explicit transition is review |
| review | - [x] | completed | 2026-08-26 | APPROVED. Distribution bins and explicit failure-cause unavailability are verified; observational/no-tuning scope remains bounded. Next explicit transition is quality |
| quality | - [x] | completed | 2026-08-26 | Full fmt/check/clippy/workspace-test/doc-test workflow and opt-in gameplay-balance smoke passed; explicit unavailable/non-claim markers preserved. Repository `git status --short` is unavailable because this directory is not a Git repository. Next explicit transition is docs |
| docs | - [x] | completed | 2026-08-26 | Recorded verified characterization surfaces, exact quality evidence, explicit unavailable dimensions and residual risks; no product code/tests changed. Next explicit transition is done |
| done | - [x] | completed | 2026-08-26 | Closed after quality and docs completion; verified evidence, explicit non-claims and residual risks are recorded. Repository metadata remains unavailable because `git status --short` reports no Git repository |
