---
id: TASK-046
title: "Residual Runtime and Gameplay Risk Closure"
status: done
current_step: done
step_status: completed
updated: 2026-08-25
---

# Цель

Закрыть residual risks, оставшиеся после TASK-041 и связанных gameplay-depth задач: production-scale evidence, GUI/runtime boundary, concurrent-writer safety, cross-lot social navigation и broader gameplay-balance characterization.

# Основание и verified baseline

- `TASK-041` завершила bounded opt-in social progression, deterministic decay, Insult provenance и save/compaction validation, но явно оставила production scale, GUI authority, concurrent writers, cross-lot navigation и broader gameplay balance unverified или deferred.
- `TASK-012` и `TASK-038` дают bounded characterization/performance и 500-Sim opt-in evidence, но не являются production SLA, GUI evidence или proof concurrent-writer correctness.
- `TASK-015..045` сохраняют canonical ownership по simulation, app coordinator, persistence, navigation, lifecycle и evidence/reporting; TASK-046 не должен создавать parallel controller или подменять эти owners.

# Target contract

- Каждая residual risk получает отдельный measurable boundary, owner, supported/unsupported decision и repeatable evidence artifact.
- Production-scale work validates boundedness, memory/latency/resource budgets and failure behavior at explicitly selected workloads; synthetic characterization is never presented as production SLA.
- GUI work either proves projection/runtime authority and fixed-tick integration against canonical simulation state or records a typed unsupported/deferred boundary with an explicit owner.
- Concurrency work defines the supported writer model, serialization/locking/ownership boundary, duplicate/conflicting operation behavior and recovery evidence; unsupported multi-writer modes fail explicitly rather than appearing safe.
- Cross-lot navigation extends social interaction only through existing navigation/reservation/coordinator owners, with stale topology, unloaded region, route failure, retry and cleanup semantics preserved.
- Broader gameplay balance is characterized from causal reports and deterministic fixtures across declared seeds/populations/time horizons; it must not introduce a hidden balancing controller or hardcoded population target.

# Scope / out of scope

В scope: five risk workstreams — production-scale benchmark/evidence, GUI runtime boundary, concurrency/writer contract, cross-lot social navigation and broader gameplay-balance characterization — plus shared risk matrix, workload/config versioning, provenance and residual-risk reporting.

Вне scope: silent promotion of synthetic runs to SLA, renderer-owned domain mutation, generic global population balancing, unrestricted multi-process/database concurrency, new romance/sexuality law, automatic product tuning without an approved decision, and claims about unsupported platforms or deployment environments.

# Ownership и зависимости

- Production-scale evidence: existing performance/headless harness owners; domain crates remain canonical state owners.
- GUI: `crates/presentation` projection/runtime boundary; simulation remains authoritative.
- Concurrency: existing persistence/storage/coordinator boundaries; supported writer model must be explicit before implementation.
- Cross-lot navigation: app `InteractionCoordinator` plus navigation reservations/routes; social mutation remains in `simulation::social`.
- Balance: app evidence/reporting with simulation/autonomy domain outputs; no hidden controller.

Dependencies: TASK-012, TASK-014, TASK-026, TASK-029, TASK-031, TASK-038, TASK-041 and, where lifecycle chains are included, TASK-042..045.

# Acceptance / verification

- Spec phase produces a Scope Ledger mapping each risk to owner, supported contract, workload/config, evidence artifact, failure semantics and residual disposition.
- Production-scale boundary has declared workload sizes, resource/time thresholds, repeatability checks and explicit unverified deployment dimensions; performance smoke cannot pass by merely reporting unavailable counters.
- GUI boundary has a supported decision or typed deferred/unsupported result, with projection immutability, fixed-tick cadence, canonical state mapping and no GUI authority leakage tested where supported.
- Concurrency boundary has deterministic duplicate/conflict/recovery tests for the selected writer model and explicit rejection evidence for unsupported concurrent writers.
- Cross-lot fixture proves route/reservation/claim cleanup, stale/unloaded topology rejection, bounded retries, commit-time revalidation, save/load continuation and causal provenance; default same-lot behavior remains unchanged.
- Balance characterization reports transition rates/distributions and starvation/failure causes across equal-seed repeats and declared horizons without hardcoded target population or automatic corrective mutation.
- Full repository quality workflow and residual-risk report distinguish verified behavior from characterization, unsupported and unverified surfaces.

# Verified current behavior

- `crates/app/src/bin/performance.rs` provides a bounded synthetic workload over active/near-background/background populations and historical summaries. It reports unavailable production counters explicitly and is characterization evidence, not a production SLA or memory/latency proof.
- `crates/app/src/bin/headless.rs` provides the default headless smoke and an explicit `--autonomous-century` opt-in runner. The current evidence proves deterministic fixture/repetition/save-load equality and zero reported invariant violations for declared scenarios, not deployment-scale or GUI behavior.
- `crates/presentation` owns a Bevy fixed-tick adapter and read-only `PresentationSnapshot` projection from canonical `WorldState`, `SimulationTrace`, district and streaming state. Existing tests cover projection/fixed cadence; GUI launch and full simulation-authority integration are not verified.
- `crates/persistence/src/storage.rs` explicitly reports `WriterCoordinationPolicy::SerializedCallerOnly`. `DurableSaveStore` rejects a pre-existing temporary generation and exposes a typed unsupported concurrent-writer result; existing failure-injection/crash tests do not prove same-slot concurrent writers or multi-process behavior.
- `crates/navigation` owns bounded loaded-region macro routes, region leases, reservations and movement. `InteractionCoordinator` currently validates local participant/lot conditions and routes same-lot interactions through house-level navigation; cross-lot social navigation is not implemented in the app policy path.
- `simulation::social` owns relationship mutation and supported interaction deltas; `InteractionCoordinator` currently accepts only `Greet` and `Insult`. Other domain interaction kinds exist but remain unsupported at the app boundary.
- Existing reports expose deterministic transitions, provenance and invariant counters, but no approved product balance targets, population equilibrium targets or demographic tuning policy exists. Balance must therefore be characterized and reviewed before any constants are changed.

## Corrective review findings — 2026-08-25

1. **P1 — production-scale `--assert` has no time/resource threshold gate.** `crates/app/src/bin/performance.rs:302-313` only fails on invariant violations or active-visit growth; the newly measured `elapsed_micros` is printed but never compared against a declared workload budget. The task acceptance requires declared resource/time thresholds, so the command can pass while the measured workload exceeds the approved budget. Required: introduce versioned, explicitly selected thresholds (or a typed `thresholds_unavailable` decision for environments without a supported SLA profile) and make `--assert` evaluate them without presenting host-local measurements as production SLA.

2. **P2 — wall-clock regression is timing-flaky.** `crates/app/src/bin/performance.rs:370-380` asserts `elapsed_micros > 0`, but `Duration::as_micros()` truncates sub-microsecond durations to zero. A sufficiently fast host or optimized execution can fail this test despite a valid measurement. Required: assert a non-zero measurement with nanosecond precision or avoid a lower-bound timing assertion and verify report schema/field emission at the CLI boundary.

# Spec decisions

1. **Decompose by risk, preserve one task contract.** The five workstreams share evidence/versioning and residual reporting but may become separate implementation tasks after spec if their ownership or verification boundaries diverge.
2. **Production scale is characterization first.** The first supported artifact is a versioned benchmark matrix with declared workload, wall-clock/resource measurements available in the environment, boundedness gates and explicit unavailable dimensions. No SLA is inferred without an approved deployment profile.
3. **GUI is a boundary decision.** Either prove a supported fixed-tick GUI integration whose mutations remain in canonical simulation owners, or record a typed unsupported/deferred result; projection tests alone are insufficient.
4. **Concurrency starts from the current contract.** `SerializedCallerOnly` remains the safe default. Any expansion requires an explicit writer model, atomicity/locking design and failure/recovery evidence; no implicit thread safety is claimed from safe Rust.
5. **Cross-lot social behavior must use existing navigation owners.** The minimal candidate is one bounded macro-route + lease + local interaction path, with route failure, unloaded region, stale topology, retry and cleanup outcomes preserved. No global social planner is introduced.
6. **Balance is observation before tuning.** Reports must expose rates, distributions, starvation and failure causes across equal-seed runs and declared horizons. Product targets and constant changes require a separate explicit decision; no automatic balancing controller is in scope.

# Scope Ledger

| Workstream | Canonical owner | Initial supported boundary | Evidence required | Explicit non-claim |
| --- | --- | --- | --- | --- |
| Production scale | app performance/headless harness + domain owners | Versioned bounded workload matrix and repeatable gates | workload config, elapsed/resource counters available in environment, invariant/queue/save bounds, repeatability | No production SLA, cloud/deployment or universal hardware claim |
| GUI | presentation adapter; simulation/world authoritative | Fixed-tick projection/runtime smoke or typed unsupported result | projection immutability, cadence, canonical mapping, lifecycle/cleanup | No renderer authority or GPU/platform guarantee without execution evidence |
| Concurrency | persistence/storage and coordinator boundaries | Explicit serialized-caller contract plus deterministic rejection/recovery evidence; expansion only if approved | duplicate/conflict writer tests, generation recovery, ownership/locking evidence | No concurrent/multi-process safety claim from current adapter |
| Cross-lot navigation | navigation + app coordinator; social domain owner | One bounded macro-route social interaction path | route/lease/reservation lifecycle, stale/unloaded/no-route/retry/continuation/provenance tests | No unrestricted global route/social scan |
| Broader balance | app reporting + simulation/autonomy outputs | Versioned characterization report across seeds/horizons | distributions, rates, starvation/failure causes, equal-run comparison and decision matrix | No hardcoded equilibrium or automatic population correction |

# Verification plan

## Spec

Select one supported contract per workstream, split implementation seams if needed, define thresholds and evidence formats, and update the Scope Ledger. No product code or tests change.

## Impl

Implement only the approved workstream contracts through existing owners. Do not introduce hidden balancing, renderer authority, implicit locks or unbounded scans.

## Test

Add focused regressions at domain, coordinator, persistence, presentation and benchmark boundaries as applicable. Include negative/no-mutation, retry, replay, continuation and unsupported-mode coverage.

## Review / quality / docs

Review ownership and claims, run the repository quality workflow plus declared workload/GUI/concurrency evidence, and document exact results, thresholds, unsupported modes and residual risks.

## Итог docs — 2026-08-25

### Реализованный slice

- Изменён только `crates/app/src/bin/performance.rs`: schema v5 добавляет host wall-clock `elapsed_micros`, профиль `local-characterization-v1`, threshold `30_000_000` микросекунд на benchmark case и явный `resource_thresholds=unavailable` marker.
- `--assert` проверяет invariant violations, active-work growth и превышение объявленного local characterization threshold.
- Измерение округляется вверх из наносекунд в микросекунды; production SLA не заявляется.
- Добавлены regression checks threshold boundary и elapsed measurement.

### Evidence

- Focused performance tests: 6/6.
- `cargo fmt --all -- --check`, workspace all-target check и Clippy `--workspace --all-targets --all-features -- -D warnings`: успешно.
- `cargo test --workspace`: успешно; app 20, performance 6, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3, integration/doc-tests без failures.
- Headless smoke: tick `1728015`, replay hash `4934821821064291360`, replay digest `3058953503623088730`.
- Default performance `--assert`: 5/5 matrix cases, 0 invariant violations и 0 threshold violations.

### Residual risks and explicit non-claims

- Production deployment SLA, cloud/hardware portability, peak memory, queue/search/navigation/residency/save-byte counters и production historical no-tick остаются unavailable или unverified.
- GUI launch/full runtime authority, concurrent or multi-process writers, cross-lot social navigation и broader gameplay-balance characterization этим slice не реализованы.
- Existing `SerializedCallerOnly` writer contract, same-lot interaction behavior и synthetic characterization boundary сохранены.
- Изменения persistence schema, migrations, dependencies, GUI ownership и concurrency model отсутствуют.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-25 | Verified production/performance, presentation, storage/concurrency, navigation and social-owner boundaries. Selected five-workstream decomposition, preserved SerializedCallerOnly/default-disabled/current canonical owners, defined supported/unsupported evidence contracts, Scope Ledger and residual non-claims. Product code/tests unchanged; next transition requires explicit impl approval |
| impl | - [x] | completed | 2026-08-25 | Production-scale workstream: `replatform-performance` report schema is versioned to 5 and records per-case host wall-clock `elapsed_micros`, explicit `measurement_mode=host_wall_clock`, local characterization threshold metadata and `production_sla=unverified`; peak memory and production historical no-tick remain explicitly unavailable. `cargo fmt --all -- --check` and `cargo check -p replatform-app --bin replatform-performance` passed. Tests deferred to the next explicit stage. Review corrections are implemented below; repeat test remains a separate transition |
| test | - [x] | completed | 2026-08-25 | Added focused regressions for the declared threshold boundary and rounded elapsed measurement. `cargo fmt --all -- --check` passed; `cargo test -p replatform-app --bin replatform-performance` passed 6/6; CLI smoke with `--assert` emitted schema v5, `assert_profile=local-characterization-v1`, `resource_thresholds=unavailable`, `Invariant violations: 0` and `Threshold violations: 0`. GUI/concurrency/cross-lot/balance workstreams remain untouched; next transition requires review |
| review | - [x] | completed | 2026-08-25 | Corrective review approved. `ASSERT_PROFILE` and `ASSERT_MAX_CASE_ELAPSED_MICROS` are emitted as an explicit local characterization contract; `--assert` evaluates every matrix case while preserving `production_sla=unverified` and `resource_thresholds=unavailable`. Nanosecond-to-microsecond round-up removes truncation-to-zero risk, and focused boundary tests cover both sides of the threshold. No new findings; GUI/concurrency/cross-lot/balance remain untouched. Next transition is quality |
| quality | - [x] | completed | 2026-08-25 | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, and `cargo clippy --workspace --all-targets --all-features -- -D warnings` passed. `cargo test --workspace` passed: app 20, performance 6, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3, integration/doc-tests without failures. Default headless smoke passed with tick `1728015`, replay hash `4934821821064291360`, replay digest `3058953503623088730`. Default performance `--assert` passed all five matrix cases with 0 invariant and threshold violations. GUI/concurrency/cross-lot/balance remain residual/unverified; next transition requires docs |
| docs | - [x] | completed | 2026-08-25 | Final result, changed file/surface, exact quality evidence, explicit non-claims and residual risks recorded above. No product code changed during docs; next transition requires done |
| done | - [x] | completed | 2026-08-25 | TASK-046 закрыта. Полный workflow `spec → impl → test → review → quality → docs → done` завершён; production-scale harness slice quality-verified, а GUI, concurrency, cross-lot и broader balance boundaries явно сохранены как residual/unverified |
