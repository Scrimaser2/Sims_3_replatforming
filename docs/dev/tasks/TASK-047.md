---
id: TASK-047
title: "Generational Residual Risk Closure"
status: done
current_step: done
step_status: completed
updated: 2026-09-28
---

# Цель

Зафиксировать versioned residual-risk disposition and evidence-routing contract for risks, оставшиеся после TASK-043 Generational Autonomous Continuation. Фактическое workstream evidence выполняется в dedicated TASK-048..052.

# Основание и verified baseline

- TASK-043 доказала bounded causal parent-social → autonomous BirthRequest → genealogy/lifecycle newborn → Adult → ordinary Career/social/Household continuation.
- TASK-043 доказала pre-Adult и downstream save/restore, compact/materialize continuation, canonical Household apply и default-disabled runtime.
- TASK-046 покрывает аналогичные risk workstreams в контексте TASK-041; эта задача не переиспользует её evidence молча и должна явно разделить scope, workload и provenance.
- Production-scale SLA, GUI launch/full authority, concurrent/multi-process writers, cross-lot social navigation и broader balance targets остаются unverified/deferred.

# Target contract

- Каждый risk получает отдельный owner, measurable boundary, workload/config, evidence artifact route и residual disposition.
- Production-scale evidence остаётся characterization и не превращается в SLA без approved deployment profile.
- GUI либо подтверждает read-only projection/fixed-tick authority boundary для generational state, либо фиксирует typed unsupported/deferred outcome.
- Concurrency явно сохраняет supported writer model, duplicate/conflict/recovery semantics; safe Rust не считается доказательством concurrent correctness.
- Cross-lot generational social continuation использует существующие navigation/reservation/coordinator owners с bounded route, stale/unloaded/no-route/retry/cleanup evidence.
- Balance характеризует rates, distributions, starvation/failure causes и sensitivity across declared seeds/horizons; hidden population controller и automatic tuning запрещены.

# Scope / out of scope

В scope: versioned risk matrix for TASK-043 surfaces, evidence provenance/routing, explicit unsupported/deferred dispositions and opt-in headless reporting. Workstream execution is routed to TASK-048..052.

Вне scope: silent production SLA, renderer-owned mutation, unrestricted multi-writer safety, global social planner, hidden demographic controller, new romance/family law и automatic balance tuning.

# Ownership и dependencies

- Production scale: existing app performance/headless harness and domain owners.
- GUI: `crates/presentation`; simulation/world remain authoritative.
- Concurrency: persistence/storage/coordinator boundaries; current `SerializedCallerOnly` contract remains default.
- Cross-lot: app `InteractionCoordinator` plus navigation routes/reservations; social mutation remains in simulation.
- Balance: app evidence/reporting over simulation/autonomy outputs.

Dependencies: TASK-041, TASK-043, TASK-046 and existing performance, presentation, persistence and navigation owners.

# Verified current behavior and gaps

- TASK-043 exposes an explicit bounded `--generational-risk` headless fixture and a downstream checkpoint before Household commit; default runtime remains disabled. Its quality evidence is deterministic fixture evidence, not deployment-scale proof.
- The performance harness emits versioned host wall-clock characterization with `production_sla=unverified` and `resource_thresholds=unavailable`; this task must not silently upgrade that result to a production SLA.
- `crates/presentation` maps canonical simulation state into a read-only `PresentationSnapshot` and has fixed-cadence/projection tests, but GUI launch and full generational runtime authority are not verified.
- Persistence explicitly reports `WriterCoordinationPolicy::SerializedCallerOnly`; crash/recovery and duplicate-generation behavior are covered, while same-slot concurrent and multi-process writers remain unsupported/unverified.
- Navigation owns loaded-region macro routes, leases, reservations and bounded movement. Existing app social fixtures are same-lot; cross-lot social continuation through the generational path is not implemented/evidenced.
- No approved population equilibrium or balance target exists. Balance work must remain characterization-only until a product decision supplies targets.

# Spec decisions

1. **One task, five ledgers.** Production scale, GUI, concurrency, cross-lot and balance each receive a separate owner, contract, workload, evidence and residual disposition. Evidence from TASK-046 may be referenced but cannot be reused as TASK-047 proof without matching scope and provenance.
2. **Characterization before promotion.** Production-scale and balance outputs are versioned reports over declared seeds, populations and horizons. Host-local timings, memory observations and synthetic populations remain explicitly labeled; no SLA or equilibrium claim is inferred.
3. **GUI boundary first.** The supported contract is read-only projection and fixed-tick synchronization from canonical generational state. Renderer mutation or GUI-launched full gameplay is out of scope unless separately approved and evidenced.
4. **Serialized writers remain the baseline.** The task may characterize deterministic rejection/recovery for unsupported concurrent writers, but may not claim multi-writer safety or introduce implicit locking without an explicit architecture decision.
5. **Cross-lot uses existing owners.** A minimal supported path is one bounded macro-route/lease/reservation social continuation with stale topology, unloaded region, no-route, retry and cleanup outcomes. Social mutation remains in simulation and no global planner is added.
6. **Balance observes, it does not tune.** Reports expose transition rates, household/lifecycle outcomes, starvation and failure causes across equal-seed repeats. No hidden population controller, hardcoded target or automatic corrective mutation is allowed.

# Scope Ledger

| Risk | Canonical owner | TASK-047 supported boundary | Evidence | Explicit non-claim |
| --- | --- | --- | --- | --- |
| Production scale | app performance/headless + domain owners | Versioned generational workload matrix with boundedness and repeatability gates | workload/config, elapsed/resource fields available in environment, invariant/queue/save bounds | no deployment SLA, cloud/hardware portability or universal peak-memory claim |
| GUI/runtime | `crates/presentation`; simulation authoritative | Read-only generational projection and fixed-tick boundary, or typed deferred result | projection immutability, cadence, child/lifecycle/household mapping | no renderer authority or GUI launch/platform guarantee |
| Concurrency | persistence/storage/coordinator | Serialized-caller contract, duplicate/conflict/recovery and unsupported concurrent-writer evidence | writer policy, typed rejection, crash/recovery and continuation records | no same-slot multi-process/thread safety claim |
| Cross-lot | navigation + app coordinator; simulation social owner | One bounded cross-lot social continuation through route/lease/reservation owners | route, stale/unloaded/no-route/retry/cleanup, save/restore and provenance | no unrestricted global social routing or cross-lot balance claim |
| Gameplay balance | app evidence + simulation/autonomy outputs | Versioned observational characterization across seeds/horizons | rates, distributions, starvation/failure causes, equal-run comparison | no equilibrium target, automatic tuning or demographic controller |

# Verification plan

## Spec

This stage establishes the ledger above and separates TASK-047 evidence from TASK-046. No product code or tests are changed.

## Impl

Implement only approved seams through existing owners. Keep default runtime and unsupported boundaries unchanged unless the ledger explicitly promotes a contract.

## Test

Add focused positive/negative/no-mutation, continuation, stale topology, unsupported writer, projection and characterization regressions as applicable to each workstream.

## Review / quality / docs

Review claims against evidence, run the full repository quality workflow plus declared workload/smoke checks, and document verified, characterized, unsupported and unverified surfaces separately.

# Acceptance / verification

- Spec/impl produces a versioned Scope Ledger separating TASK-041 and TASK-043 evidence and routing workstream execution to TASK-048..052.
- Focused tests cover negative/no-mutation, stale topology, unloaded region, bounded retry/cleanup, duplicate/conflicting writer and continuation behavior where supported.
- Production characterization declares workload sizes, thresholds and unavailable resource dimensions without SLA claims.
- GUI evidence proves projection immutability/fixed cadence or records an explicit typed boundary.
- Balance report uses equal-seed repeatability and declared horizons without hardcoded equilibrium targets or corrective mutation.
- Full repository quality workflow and final residual-risk report are recorded.

# Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-25 | Verified TASK-043 residual surfaces, separated TASK-046 evidence, selected five risk ledgers with canonical owners, measurable boundaries and explicit non-claims. Product code/tests unchanged; next explicit transition is impl |
| impl | - [x] | completed | 2026-08-25 | Added versioned/provenance-bearing `generational_risk` dispositions (`schema_version`, source task and fixture ID), exported `generational_residual_risk_report`, and routed actual workstream closure to TASK-048..052. Opt-in headless output now emits contract metadata; default runtime and canonical owners are unchanged. `cargo fmt --all` and `cargo check --workspace --all-targets` passed; tests deferred |
| test | - [x] | completed | 2026-08-25 | Focused generational tests pass 6/6, including schema/source/fixture metadata assertions. Opt-in headless emits `risk_schema=generational-risk-v1`, `risk_source=TASK-043`, fixture ID and all five dispositions. `cargo test --workspace` passes all suites/doc-tests: app 33, performance 6, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3 and integrations without failures |
| review | - [x] | completed | 2026-08-25 | APPROVED. TASK-047 scope is explicitly narrowed to versioned/provenance-bearing residual disposition and evidence routing; actual workstream evidence is delegated to TASK-048..052. Schema/source/fixture metadata and all five dispositions are regression-tested; no closure claim is made for the delegated risks. Next explicit stage is quality |

## Review findings — 2026-08-25

1. **P1 — implementation labels risks but does not close or characterize them.** `crates/app/src/generational_risk.rs` returns fixed dispositions and the headless path prints them, but it does not execute or report production-scale workload thresholds, GUI/runtime authority, concurrency duplicate/conflict/recovery behavior, cross-lot route/lease/reservation continuation or broader balance rates/distributions. The task acceptance requires measurable evidence per Scope Ledger; `cargo test` proves only that the labels are stable. Required: implement at least one approved evidence boundary per workstream, or split the workstreams into dedicated follow-up tasks and explicitly narrow TASK-047 to risk disposition reporting.

2. **P2 — risk report is not versioned/provenance-bearing.** `GenerationalResidualRiskReport` has no schema/version, workload/config identity or evidence references, so future changes could alter dispositions without a comparable artifact. Required: add a versioned report contract with fixture/config provenance and explicit evidence status before claiming closure.

## Corrective review result — 2026-08-25

The scope was narrowed to disposition/evidence routing, the report now carries `schema_version`, `source_task` and `fixture_id`, and dedicated TASK-048..052 follow-ups own actual production-scale, GUI, concurrency, cross-lot and balance evidence. Previous findings are resolved for the narrowed contract.
| quality | - [x] | completed | 2026-08-25 | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets` and `cargo clippy --workspace --all-targets -- -D warnings` pass. `cargo test --workspace` passes all suites/doc-tests (app 33, performance 6, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3 and integrations). Opt-in headless smoke emits `generational-risk-v1`, source `TASK-043`, fixture ID and all five dispositions. Delegated workstream risks remain unclaimed and routed to TASK-048..052 |
| docs | - [x] | completed | 2026-08-25 | Recorded narrowed disposition/evidence-routing scope, version/source/fixture provenance, exact quality evidence and explicit non-claim that production-scale, GUI, concurrency, cross-lot and balance risks are not closed here; delegated to TASK-048..052 |
| done | - [x] | completed | 2026-08-25 | TASK-047 закрыта. Workflow `spec → impl → test → review → quality → docs → done` завершён для versioned/provenance-bearing residual disposition и evidence routing. TASK-048..052 владеют фактическим production-scale, GUI, concurrency, cross-lot и gameplay-balance closure; TASK-047 не заявляет их закрытыми |
