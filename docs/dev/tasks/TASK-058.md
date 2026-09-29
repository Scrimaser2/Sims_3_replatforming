---
id: TASK-058
title: "Autonomous Society Integrated Continuation"
status: done
current_step: done
step_status: completed
updated: 2026-08-27
---

# Цель

Создать bounded opt-in integrated world, где repeated generation chains возникают из ordinary canonical state без authored future births/deaths/household transitions и без seeded near-positive relationship shortcut.

## Основание и verified baseline

- TASK-045/052 дают observational reports, но их вход и отдельные causal paths ещё не доказывают self-supporting autonomous society.
- TASK-053…057 выделяют missing consumers/semantics; эта задача — только интеграционный evidence boundary, не новый domain owner.

## Task-local contract

- Старт: bounded population, explicit homes/topology, fixed seed/config, no authored future main events; declared setup отделяется от runtime provenance.
- Доказать repeated local/remote social → relationship → cohabitation → birth → aging → next-generation participation и параллельную aging → mortality → estate/household aftermath chain.
- Сравнивать raw counters, transparent denominators, causal provenance, distributions, typed failures, equal-seed repeat и pre-transition save/restore/compact continuation.
- Existing gameplay-balance report используется как observation-only instrument; no controller, equilibrium target, automatic corrective event or constant tuning.

## Ownership, scope и non-claims

App owns only fixture/orchestration/reporting; all domain modules remain canonical owners. Dependencies: TASK-045, TASK-052, TASK-053, TASK-054, TASK-055, TASK-056, TASK-057.

Вне scope: production SLA, GUI authority/full UX, multi-writer persistence, new deep social mechanics, generalized inheritance, demographic realism и product balance verdict.

## Acceptance / verification

- At least two runtime transitions of the main causal classes are observed, with no synthetic future event injection and provenance distinguishing setup/runtime.
- N+1 participates through the same eligible policy consumers as its parents; terminal household state remains valid.
- Equal-seed repeat and checkpoint continuation are semantic-equal; invariants, queues, persistence bounds and typed unsupported cases are explicit.
- Report classifies bottleneck as mechanism, eligibility/policy, constant, missing mechanic or measurement gap; it does not auto-fix.

## Spec result — 2026-08-27

The supplied `NEXT_PHASE_AUTONOMOUS_SOCIETY.md` is treated as the desired target and decomposition brief, not as evidence that the repository already supports the complete graph. Current code and closed task records remain authoritative for existing behavior.

### Verified current boundary

- `crates/app/src/autonomous_century.rs` provides the existing bounded 500-Sim/100-year runner, but its fixture declares one near-positive relationship pair and its scheduler enables Career, Relationship and Birth only. It does not provide an integrated remote-social, household-transition or mortality run.
- `crates/app/src/story_progression.rs` explicitly excludes the near-positive pair from runtime provenance and reports Death/Estate as deferred. Reusing that report unchanged would therefore not prove this task's no-shortcut or mortality claims.
- `crates/app/src/remote_social.rs`, `household_policy.rs` and `mortality_risk.rs` expose separate opt-in app boundaries with owner delegation, but no single orchestration path composes them into one causal world.
- The current household policy selects a Positive pair only when both Sims already share a household and emits a bounded `CohabitationSplit` that moves one member out. It does not currently prove cross-household cohabitation/merge semantics. Account, object and ownership transfer remain outside that path.
- The existing simulation policy builders and population/lifecycle/estate paths already provide bounded policy requests, typed outcomes, canonical ordering, Natural mortality, lifecycle aging and persistence continuation boundaries. TASK-053…057 evidence covers these separately, not their integrated repeated use.

### Decisions

1. **App-owned evidence boundary.** Add only an app-owned integrated fixture/orchestrator and versioned report. Simulation, autonomy, navigation/world, population, household, lifecycle, genealogy, economy, estate and persistence remain canonical owners; no second gameplay controller or shadow state ledger is allowed.
2. **Declared setup is minimal and provenance-separated.** The fixture may create a bounded initial population, explicit households/homes/topology, traits, lifecycle records, activity state and configuration. It must not enqueue future Birth, Death, Household, Career or Social events, pre-seed a near-positive relationship, or mutate canonical state outside existing owner APIs. Setup provenance is stored separately and excluded from runtime causal counters.
3. **Compose existing consumers in scheduler order.** The implementation may enable existing bounded Relationship/Remote Social, Household, Birth, Career and Mortality paths and call the existing navigation/coordinator and population delivery boundaries. It must preserve the established phase ordering and bounded request/retry/capacity limits. A missing consumer or incompatible owner contract is reported as a typed/deferred edge, not bypassed with direct mutation.
4. **No invented cohabitation semantics.** The report must distinguish the currently supported same-household split from the desired cross-household cohabitation edge. If the integrated run cannot produce the latter through a canonical owner, classify it as `missing_mechanic` or `policy/eligibility bottleneck`; do not infer merge, account transfer, inheritance or co-ownership behavior.
5. **Repeated-chain acceptance is causal, not merely final-state based.** At least two runtime transitions are required for each claimed main class, with bounded provenance linking policy decision, subject(s), request/event identity, canonical owner and typed outcome. A single birth or a final genealogy edge is insufficient evidence of a repeated autonomous chain.
6. **Continuation is pre-transition.** For at least one declared checkpoint before a material transition, compare uninterrupted execution with save/restore and, where the path participates, compact/materialize continuation. Equality covers canonical world/context, population ledgers, lifecycle/genealogy, relationships, households/homes, work/economy, estate decisions, transient cleanup, report buckets and provenance; host-only telemetry is excluded explicitly.
7. **Observation-only interpretation.** The report records raw counts, denominators, distributions, typed failures/deferred outcomes and unavailable dimensions. It may classify a bottleneck as mechanism, eligibility/policy, constant, missing mechanic or measurement gap, but never tunes constants, injects corrective events or declares balance/equilibrium.
8. **Opt-in and bounded profile.** The integrated runner and headless command are opt-in, versioned and bounded by fixed seeds, steps/checkpoints, population, provenance and queue capacities. Default headless output/runtime and existing standalone characterization commands remain unchanged.

### Scope Ledger

| Surface | Canonical owner | TASK-058 supported claim | Explicit non-claim |
| --- | --- | --- | --- |
| Fixture/orchestration | `app` | declared setup, scheduler composition, report and provenance labels | gameplay ownership, direct canonical mutation |
| Local/remote social | social owner + navigation/coordinator | repeated bounded attempts and typed outcomes through existing paths | new social mechanics or remote shortcut mutation |
| Relationship → household | social + household/population | observe supported split/transition or classify cross-household cohabitation gap | merge, asset/account transfer, inheritance |
| Birth/genealogy/lifecycle | simulation population/genealogy/lifecycle | runtime BirthRequest/commit, aging and N+1 eligibility through normal consumers | authored future births, genetics or age recalibration |
| Mortality/estate | policy + population + estate/lifecycle | parallel Elder mortality and valid/typed estate-household aftermath | mortality tuning, demographic target, generalized estate law |
| Work/economy | work/economy owners | observe downstream career/income outcomes where reached | productivity/economic balance verdict |
| Persistence/replay | persistence + simulation snapshots | pre-transition save/restore and participating compact/materialize semantic equality | multi-writer, crash/power-loss, older-binary forward reading |
| Characterization | app report | raw counters, transparent denominators, distributions, causal bottleneck classification | invented starvation/failure proxies or automatic remediation |

### Acceptance and verification plan

- Valid bounded manifest: fixed explicit seed list, initial population/topology, horizon/checkpoints, per-stage budgets and provenance cap; invalid schema, zero/oversized values, duplicate seeds and capacity overflow fail typed and before fixture execution.
- No-shortcut proof: initial runtime ledger contains no future main events and no near-positive relationship; setup records are excluded from runtime provenance and numerators.
- Causal funnel report: local/remote candidates, travel/arrival/interaction outcomes, relationship transitions, household transitions, BirthRequest/applied birth, lifecycle stage changes, next-generation policy participation, mortality/estate outcomes, pending/applied/failed/deferred events, household/lifecycle distributions and invariant status where canonical boundaries expose them.
- Repetition gates: at least two runtime transitions for the claimed social/relationship/household/family classes and at least two lifecycle/death/estate transitions for any mortality claim; otherwise report the exact typed/deferred bottleneck and do not mark the edge verified.
- N+1 gate: a runtime-born Sim must reach the same policy eligibility/consumer boundary as its parents after canonical aging; setup Sims and authored facts are not substitutes.
- Determinism/continuation: equal-seed repeat plus pre-transition save/restore and participating compact/materialize branches compare semantic state, report and provenance, not replay hash alone.
- Negative/integrity coverage: unsupported cohabitation/transfer, stale topology, invalid lifecycle eligibility, failed estate commit and capacity/retry boundaries preserve canonical state and transient cleanup, or are explicitly marked unavailable at the owner boundary.
- Opt-in headless smoke and full repository quality are required in later stages; this spec stage changes only task/roadmap documentation.

### Explicit open risks

- The current same-household `CohabitationSplit` implementation may be insufficient for the brief's cross-household cohabitation causal edge. This task must produce evidence/classification before any separate owner-level mechanic is proposed.
- Existing `AutonomousCentury` uses semantic fast-forward and a fixed fixture; the integrated runner must not silently present it as ordinary repeated autonomous-world evidence.
- Failure-cause detail and starvation may remain unavailable if no canonical owner ledger exists; no proxy may be invented.
- Production-scale demographic validity, GUI authority, concurrent/distributed writers, cancellation, broad inheritance/asset transfer and older-binary forward reading remain outside scope.

## Documentation result — 2026-08-27

### Final implemented boundary

TASK-058 provides an app-owned, opt-in and bounded integrated characterization runner. It composes existing social, remote-social, household, population, lifecycle, mortality, estate and persistence owners without adding a second domain controller or persistence schema. The runner reports bounded typed provenance, per-seed observations, per-edge status, continuation results and an observation-only bottleneck/disposition.

### Changed surfaces

- `crates/app/src/integrated_society.rs`: manifest validation, bounded fixture/orchestration, typed provenance, per-seed aggregation, checkpoint save/restore and compact/materialize continuation.
- `crates/app/src/relationship_policy.rs` and `crates/app/src/lib.rs`: bounded completion records for complete relationship provenance and public app re-export.
- `crates/app/src/bin/headless.rs`: opt-in `--autonomous-society` output; default headless behavior remains unchanged.
- `crates/app/src/test_modules/integrated_society.rs`: focused continuation, manifest-boundary, per-seed and provenance regressions.

### Evidence

- `cargo fmt --all -- --check`: passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: passed.
- `cargo test --workspace`: passed; app 49, performance 9, persistence 72, simulation 126, navigation 18, autonomy 14, presentation 8, world 3 and asset-adapter 3, plus integration/doc-tests.
- Default headless smoke passed with Tick `1728015`, replay hash `4934821821064291360` and replay digest `628143981352285991`.
- Opt-in autonomous-society smoke passed with 2 seeds, 32 steps, 4 local interactions, 4 relationships, 8 natural deaths, 8 estate outcomes, all continuation flags true and 0 invariant violations.

### Residual risks and non-claims

- The default fixture does not exercise remote arrival, cross-household cohabitation, Birth or N+1 participation; those edges remain explicitly `Deferred`, with `MissingMechanic` classification for the current household boundary.
- The report is characterization evidence, not a production-scale demographic, balance, equilibrium, GUI, distributed-writer, crash-recovery or older-binary compatibility claim.
- Compact continuation intentionally receives no streaming runtime state when materialized; the current fixture has no remote transition, so this dimension is not claimed as exercised.
- Git audit commands remain unavailable because this workspace has no Git metadata.

## Журнал этапов

## Repeat test 3 result — 2026-08-27

- `cargo fmt --all -- --check`: passed.
- `cargo test -p replatform-app integrated_society`: 3 passed, 0 failed; the per-seed regression now requires repeat, save/restore and compact/materialize flags to be true for every declared seed.
- `cargo run -p replatform-app --bin replatform-headless -- --autonomous-society`: exited 0 with `seeds=2`, `steps=32`, `local_interactions=4`, `relationships=4`, `natural_deaths=8`, `estate_outcomes=8`, all continuation flags `true`, `invariants=0`, `bottleneck=MissingMechanic`, `disposition=Deferred`.
- `cargo test -p replatform-app`: 49 library tests, 9 performance-bin tests, all app integration tests and doc-tests passed; no failures.
- Remote, cross-household, Birth and N+1 edges remain explicitly deferred; this test run does not upgrade those claims.
- `git status --short` remains unavailable because the workspace has no Git metadata.

## Repeat test 2 result — 2026-08-27

- `cargo fmt --all -- --check`: passed.
- `cargo test -p replatform-app integrated_society`: 3 passed, 0 failed. New regression coverage verifies terminal/multiple checkpoint rejection and one typed provenance record per completed relationship interaction, alongside suffix report/provenance continuation and compact/materialize behavior.
- `cargo run -p replatform-app --bin replatform-headless -- --autonomous-society`: exited 0 with `seeds=2`, `steps=32`, `local_interactions=4`, `relationships=4`, `natural_deaths=8`, `estate_outcomes=8`, `repeated_equal=true`, `checkpoint_continuation_equal=true`, `compact_continuation_equal=true`, `invariants=0`, `bottleneck=MissingMechanic`, `disposition=Deferred`; remote, cross-household, Birth and N+1 edges remain deferred.
- `cargo test -p replatform-app`: 49 library tests, 9 performance-bin tests, all app integration tests and doc-tests passed; no failures.
- `git status --short` remains unavailable because the workspace has no Git metadata.

## Repeat review 2 result — 2026-08-27

**CHANGES REQUESTED**

1. **[P2] Per-seed continuation flags are always false and contradict the verified aggregate flags.** `aggregate_reports` copies `repeated_equal`, `checkpoint_continuation_equal` and `compact_continuation_equal` from each `run.report` (`crates/app/src/integrated_society.rs:310-312`), but `run` initializes those fields to `false` and only the top-level report is populated after the first-seed comparison (`integrated_society.rs:249-255, 748-750`). As a result, the public `per_seed` rows report failed/unverified continuation for every seed even when the top-level report is `true`; consumers cannot distinguish “not evaluated” from “failed”. Required: either compute continuation evidence per seed and populate each row, or remove these fields/use an explicit `NotEvaluated` representation.

The previous P1 findings are closed by inspection and repeat tests: suffix report/provenance equality is checked, terminal/multiple checkpoints are rejected, every relationship completion has typed provenance, save/restore and compact branches consume their own runtime-state inputs, and edge classification aggregates all seeds. The remaining P2 required corrective impl 3.

## Corrective impl 3 result — 2026-08-27

- Continuation checks now execute independently for every declared seed; each `AutonomousSocietySeedReport` receives actual repeat, save/restore and compact/materialize results.
- Top-level continuation flags now require all seed-level checks to pass, so aggregate and per-seed evidence cannot disagree.
- `cargo fmt --all` and `cargo check -p replatform-app --all-targets` passed. Repeat tests remain deferred to the explicit `test` transition.

## Test result — 2026-08-27

- `cargo fmt --all -- --check`: passed after the test-stage assertion/fixture correction.
- `cargo test -p replatform-app integrated_society`: 2 passed, 0 failed; covers valid bounded integrated report, setup/runtime separation, equal-seed and save/restore/compact continuation, zero invariant violations, missing-mechanic classification and invalid schema/duplicate/checkpoint manifest rejection.
- `cargo test -p replatform-app`: 48 library tests passed; all app binary tests, integration suites and doc-tests passed.
- `cargo run -p replatform-app --bin replatform-headless -- --autonomous-society`: exited 0 with schema `1`, fixture `replatform-app-autonomous-society-v1`, 2 seeds, 32 steps, 2 local interactions, 1 relationship transition, 0 household transitions, 0 births, 4 Natural deaths, 4 estate outcomes, 0 failed/pending events, equal save/restore and compact continuation `true`, invariants `0`, `bottleneck=MissingMechanic`, `disposition=Deferred`.
- The smoke verifies the bounded evidence boundary and valid parallel mortality/estate aftermath, but does not claim a complete autonomous generational chain: the current fixture has no cross-household cohabitation consumer and therefore no runtime Birth/N+1 transition. This is recorded as an explicit measurement outcome, not hidden setup or tuning.
- `git status --short` remains unavailable because the workspace has no Git metadata.

## Review result — 2026-08-27

**CHANGES REQUESTED**

1. **[P1] Checkpoint and compact continuation are not actually continuation tests.** In `crates/app/src/integrated_society.rs:122-163`, the checkpoint is serialized from a fresh fixture before any step; `run` ignores its `_checkpoint` argument, never uses `manifest.checkpoints`, and always executes the full `manifest.steps` from the restored initial state. The `checkpoint_continuation_equal` and `compact_continuation_equal` flags therefore compare another full run from the initial state, not execution resumed after a pre-transition checkpoint. Required: execute to a declared checkpoint, snapshot/restore and compact/materialize there, resume only the remaining suffix, and compare suffix state/report/provenance against uninterrupted execution.
2. **[P1] Causal provenance is reduced to an aggregate integer.** The report field `provenance` is only a count derived from counters (`integrated_society.rs:420-439`); it does not retain policy decision, subject(s), request/event identity, canonical owner or typed outcome. The implementation consequently cannot prove the required causal funnel or distinguish setup from runtime at event level. Required: add a bounded typed provenance record/capacity/overflow path, populated at existing policy and population owner boundaries, or explicitly downgrade the relevant causal dimensions to unavailable/deferred.
3. **[P1] The default integrated fixture never exercises remote social, household transition, birth or N+1 participation, while the bottleneck classification is too broad.** All Sims are initialized in the same lot and in separate one-member households (`integrated_society.rs:209-288`), yielding the observed `remote_attempts=0`, `household_transitions=0`, `births=0`, `next_generation=0`. The report labels this generally as `MissingMechanic`, although zero remote attempts is a fixture/topology/eligibility outcome and the current household policy's same-household split cannot be reached with the chosen setup. Required: either build a canonical setup that exercises the supported local/remote and same-household paths, or expose per-edge typed `Unavailable/Deferred` classifications so the smoke cannot be read as integrated causal evidence.
4. **[P2] Seed matrix output is misleadingly aggregated.** `runs` executes every declared seed, but only `runs.first().report` is returned (`integrated_society.rs:106-111,157-163`); the report sets `seeds` to the matrix length while all counters/provenance/booleans represent only the first seed. Required: preserve bounded per-seed reports and deterministic aggregate raw counters, or narrow the manifest/report contract to one seed.

The tests and smoke are useful evidence for bounded manifest validation, invariant-preserving mortality/estate execution and deterministic replay of the current fixture, but they do not close the integrated autonomous-society acceptance criteria. No code changes were made during review. Corrective `impl` is required before quality.

## Repeat test result — 2026-08-27

- `cargo fmt --all -- --check`: passed after the compact-continuation comparison correction.
- `cargo test -p replatform-app integrated_society`: 2 passed, 0 failed; verifies checkpoint suffix continuation, compact/materialize semantic continuation, bounded typed provenance/per-seed aggregation, setup/runtime separation, per-edge deferred outcomes and invalid manifest rejection.
- `cargo run -p replatform-app --bin replatform-headless -- --autonomous-society`: exited 0 with `seeds=2`, `steps=32`, `local_interactions=4`, `relationships=2`, `remote_attempts=0`, `remote_arrivals=0`, `households=0`, `births=0`, `next_generation=0`, `natural_deaths=8`, `estate_outcomes=8`, `failed=0`, `pending=0`, all continuation flags `true`, `invariants=0`, `bottleneck=MissingMechanic`, `disposition=Deferred`.
- `cargo test -p replatform-app`: 48 library tests, 9 performance-bin tests, all app integration tests and doc-tests passed; no failures.
- The compact comparison excludes only the persistence layer's intentionally cleared `applied_interactions` transient ledger. Remote, cross-household, Birth and N+1 edges remain explicitly deferred/unavailable at the current owner boundary.
- `git status --short` remains unavailable because the workspace has no Git metadata.

## Corrective impl 2 result — 2026-08-27

- Added semantic report/provenance comparison against an uninterrupted checkpoint suffix for save/restore and compact/materialize branches.
- Checkpoint validation now requires exactly one non-terminal checkpoint, preventing ignored declarations and empty-suffix continuation claims.
- Added a bounded completion record at the relationship owner boundary so every completed interaction in a step contributes typed provenance.
- Save/restore now consumes persisted district and streaming state; compact/materialize consumes the compacted district and explicitly permits absent compacted streaming as a transient unavailable input.
- Aggregate edge statuses and bottleneck classification now derive from all declared seeds instead of only the first seed.
- `cargo fmt --all` and `cargo check -p replatform-app --all-targets` passed. Tests remain deferred to the explicit `test` transition.

## Quality lint correction impl result — 2026-08-27

- Replaced the Clippy-reported `iter().any(...)` with `contains(...)` in `aggregate_edge_status`; no behavior change intended.
- `cargo fmt --all` and `cargo check -p replatform-app --all-targets` passed. Full quality workflow remains pending the explicit `quality` transition.

## Quality result — 2026-08-27

- `cargo fmt --all -- --check`: passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: passed.
- `cargo test --workspace`: passed; app 49, performance 9, persistence 72, simulation 126, navigation 18, autonomy 14, presentation 8, world 3, asset-adapter 3, integration tests and doc-tests all passed.
- `cargo run -p replatform-app --bin replatform-headless`: default smoke passed with Tick `1728015`, replay hash `4934821821064291360`, replay digest `628143981352285991`.
- `cargo run -p replatform-app --bin replatform-headless -- --autonomous-society`: opt-in smoke passed with schema `1`, fixture `replatform-app-autonomous-society-v1`, 2 seeds, 32 steps, 4 local interactions, 4 relationships, 8 natural deaths, 8 estate outcomes, all continuation flags `true`, invariants `0`, `MissingMechanic` / `Deferred` for incomplete remote, cross-household, Birth and N+1 edges.
- `git status --short` remains unavailable because the workspace has no Git metadata.

## Repeat review 3 result — 2026-08-27

**APPROVED**

- The remaining P2 is closed: continuation checks execute for every declared seed, and each per-seed report receives truthful repeat, save/restore and compact/materialize flags.
- Top-level continuation flags are the all-seed aggregate and no longer contradict per-seed evidence.
- No new blocking findings were identified. Deferred remote, cross-household, Birth and N+1 edges remain explicit.

## Repeat review result — 2026-08-27

**CHANGES REQUESTED**

1. **[P1] Continuation flags still do not verify report/provenance equality.** In `crates/app/src/integrated_society.rs:226-230`, save/restore and compact branches are accepted when only final `world` and `SimulationContextSnapshot` compare equal. The task-local contract explicitly requires report buckets and provenance to compare as part of continuation. `run` also reports only the resumed suffix, so a divergence in counters or typed provenance can be hidden while the flag remains `true`. Required: compare the intended semantic report/provenance projection for uninterrupted, restored and compacted suffix executions, excluding only explicitly branch-specific telemetry.
2. **[P1] A public manifest can make continuation vacuous.** `validate_manifest` accepts a checkpoint equal to `manifest.steps` (`integrated_society.rs:342-355`), while `run(..., checkpoint_step, manifest.steps)` then executes an empty suffix (`integrated_society.rs:195-203`). This allows `checkpoint_continuation_equal` and `compact_continuation_equal` to pass without exercising any post-checkpoint transition, violating the pre-transition continuation acceptance criterion. Required: require checkpoints strictly before the horizon and reject duplicate/ignored checkpoint declarations, or explicitly define and test a non-empty continuation split.
3. **[P1] Typed provenance is incomplete for multi-completion steps.** The runner increments `local_interactions` by `relationship.completed` but records at most one relationship provenance event from `last_completed_pair`/`last_completed_interaction` (`integrated_society.rs:484-499`). With the configured `max_pairs_per_step=2`, a step can produce two canonical interactions while only one causal record is retained. Required: collect every completed interaction at the owner boundary, or downgrade the relationship provenance/causal claim when the owner exposes only a last-item field.
4. **[P1] Persistence continuation bypasses persisted district/streaming state.** The checkpoint is encoded with `snapshot(..., None, None)` (`integrated_society.rs:190-192`), and both resumed branches pass the original fixture's `checkpoint_district`/`checkpoint_streaming` back into `run` (`integrated_society.rs:195-225`). Thus the continuation result does not exercise restored `SavePayload.district`/`streaming`, and compact materialization's `district`/empty streaming state is not the runtime input used for the suffix. Required: persist and consume the branch's restored district/streaming state where those boundaries participate, or mark the dimensions explicitly unverified and exclude them from the continuation claim.
5. **[P2] Aggregate edge classification is still first-seed-only.** `aggregate_reports` correctly sums counters and preserves `per_seed`, but copies `bottleneck` and all edge statuses from `runs.first()` (`integrated_society.rs:325-338`). A seed-sensitive outcome can therefore be reported with aggregate counters from all seeds and a classification/status belonging only to seed 42. Required: derive aggregate statuses/bottleneck from all per-seed reports, or expose the classification only in each per-seed row.

The repeat tests and smoke are valid evidence for deterministic final canonical state, bounded execution, typed event storage and the current mortality/estate path, but these findings prevent review approval. Corrective `impl` and repeat `test` are required before `quality`.

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-27 | Code-first проверены исходный brief, PROJECT_MAP, existing century/story/balance reports, remote-social/household/mortality app seams и canonical simulation/persistence owners. Зафиксированы app-only integrated evidence boundary, setup/runtime provenance separation, no-authored-event/no-shortcut rules, repeated causal-chain gates, pre-transition continuation, explicit same-household split versus missing cross-household cohabitation classification, Scope Ledger и non-claims; product code/tests не изменялись. Следующий явный переход — impl |
| impl | - [x] | completed | 2026-08-27 | Quality lint correction completed: replaced `iter().any(...)` with `contains(...)` in `aggregate_edge_status`; `cargo fmt --all` and `cargo check -p replatform-app --all-targets` passed. Full quality workflow remains pending the explicit `quality` transition. |
| test | - [x] | completed | 2026-08-27 | Repeat test 3 passed: focused integrated-society suite 3/3, full app suite, opt-in smoke and format check. Per-seed continuation flags are truthful; incomplete causal edges remain explicitly deferred. Next explicit transition — review |
| review | - [x] | completed | 2026-08-27 | Repeat review 3: APPROVED. Corrective impl 3 closes the per-seed continuation inconsistency; no new blocking findings. Next explicit transition — quality |
| quality | - [x] | completed | 2026-08-27 | Quality passed: fmt check, Clippy `-D warnings`, full workspace tests/doc-tests, default headless smoke and opt-in autonomous-society smoke. Deferred remote/cross-household/Birth/N+1 edges remain explicit. Next explicit transition — docs |
| docs | - [x] | completed | 2026-08-27 | Final implemented boundary, changed surfaces, exact quality evidence and residual non-claims documented. Next explicit transition — done |
| done | - [x] | completed | 2026-08-27 | TASK-058 закрыта: bounded opt-in integrated characterization, typed provenance, per-seed continuation, persistence checks, quality evidence and residual non-claims documented. |
