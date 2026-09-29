---
id: TASK-048
title: "Generational Production-Scale Evidence"
status: done
current_step: done
step_status: completed
updated: 2026-08-26
---

# Цель

Получить versioned production-scale characterization для TASK-043 workloads с declared thresholds, repeatability и explicit unavailable dimensions; production SLA не заявлять без deployment profile.

Dependencies: TASK-043, TASK-046, TASK-047.

# Verified baseline

- `crates/app/src/bin/performance.rs` is the existing benchmark owner. It runs bounded Active/NearBackground/Background scheduler workloads, a synthetic historical-summary matrix `[0, 1_000, 10_000, 100_000, 1_000_000]`, deterministic seed/configuration and an opt-in `--assert` gate.
- The current report is schema v5 and exposes host wall-clock `elapsed_micros`, local threshold metadata, invariant/threshold violations and an explicit unavailable-counter list. It marks `production_sla=unverified` and does not measure peak memory, production historical no-tick or deployment portability.
- TASK-043 proves a deterministic 500-Sim/100-year generational fixture with continuation/provenance evidence, but its story runner is not a resource benchmark and does not establish a production SLA.
- Existing evidence is synthetic/local characterization. Source code, compilation and passing tests do not establish behavior on production hardware, deployment topology, memory pressure or concurrent execution.

# Target contract

TASK-048 will produce a versioned, repeatable local characterization artifact for the declared TASK-043-sized workload and the existing historical matrix. The artifact must distinguish:

- measured host-local elapsed time and bounded counters;
- declared local threshold gates used only for regression detection;
- unavailable resource/deployment dimensions;
- production SLA and portability claims, which remain unverified.

The benchmark remains opt-in and report-only. It must not mutate gameplay constants, add a balancing controller, or become a runtime scheduler path.

# Scope / out of scope

В scope:

- extend the existing performance report/configuration with an explicit versioned generational production-scale characterization profile;
- run a declared 500-Sim-equivalent local workload with the existing bounded scheduler phases and a repeat/equal-seed comparison;
- preserve the historical matrix and local threshold gate from TASK-046;
- report elapsed time, invariant/queue/work bounds and repeatability, with unavailable dimensions explicitly named;
- add focused boundary tests and a CLI smoke artifact.

Вне scope:

- production SLA, cloud/hardware portability, peak RSS/heap, CPU/IO attribution or capacity planning;
- real 2k/10k/100k production deployment claims;
- full TASK-043 story semantics inside the performance harness, GUI, concurrent writers, cross-lot navigation or balance tuning;
- automatic threshold calibration from the host under test;
- changing simulation policy constants or default runtime behavior.

# Ownership and architecture decision

The existing app performance binary remains the evidence owner and delegates state transitions to simulation/autonomy owners. No new benchmark framework, trait, persistence schema or runtime controller is needed. The report schema/configuration is the only cross-boundary contract. A local threshold is a test gate, not a deployment promise; resource dimensions that cannot be measured safely in the current harness remain typed `unavailable` markers.

The supported workload is deliberately named `generational-local-characterization-v1` and carries source fixture/config metadata. It is a workload proxy for the bounded TASK-043 shape, not a claim that every generational domain transition is represented in the performance loop.

# Scope Ledger

| Surface | Canonical owner | Supported TASK-048 contract | Evidence | Explicit non-claim |
| --- | --- | --- | --- | --- |
| Workload construction | app performance harness + simulation scheduler | bounded 500-Sim-equivalent local profile with declared Active/NearBackground/Background split, years/ticks and seed | versioned config and printed report metadata | no production deployment workload or full story semantics |
| Historical scaling | app performance harness | retain `[0, 1_000, 10_000, 100_000, 1_000_000]` synthetic historical matrix and assert no historical runtime visits | per-case counters, invariant gate and repeat comparison | no production catalog/no-tick or memory proof |
| Measurement | host process boundary | wall-clock elapsed measurement with local threshold gate and repeatability | schema fields, threshold violations and equal-seed report comparison | no universal latency/SLA or hardware portability |
| Resource dimensions | current harness limitations | expose unavailable peak memory, CPU/IO attribution and deployment counters explicitly | bounded unavailable-counter list | no inferred capacity planning |
| Runtime safety | simulation/autonomy owners | preserve canonical phase ordering, bounded queues and invariant validation | workspace tests, CLI smoke and zero violations | no concurrency or multi-process safety claim |

# Acceptance criteria

- The report schema/profile is versioned and identifies source task, fixture, seed, workload split, years, sample ticks and measurement mode.
- The declared local profile exercises a 500-Sim-equivalent bounded workload and an equal-seed repeat; reports compare semantic counters and invariant outcomes without comparing nondeterministic wall-clock values for equality.
- `--assert` evaluates every declared case against the versioned local elapsed-time gate and invariant/boundedness gates; it cannot pass while a declared local threshold is exceeded.
- Historical matrix behavior remains explicit: increasing synthetic historical count does not increase runtime historical visits or produce invariant violations.
- Unavailable resource/deployment dimensions remain visible and are not converted into zero or production claims.
- Default headless/runtime behavior and existing TASK-043 story evidence remain unchanged.
- Focused tests cover schema/config validation, threshold boundary, repeat semantics and unavailable-marker emission; CLI smoke records the exact profile and zero violations.

# Verification plan

## Spec

This contract, Scope Ledger, profile name, measurement semantics, threshold policy and non-claims are fixed here. Product code/tests remain unchanged.

## Impl

Modify only the existing performance harness/report and its opt-in CLI boundary. Keep the local gate versioned and deterministic; do not add deployment-specific assumptions or alter simulation owners.

## Test

Run focused performance-bin tests for profile metadata, equal-seed semantic comparison, threshold boundaries, historical no-tick counters and unavailable markers. Run the performance CLI with `--assert`, then the workspace suite if the affected target warrants it.

## Review / quality / docs

Review that local characterization is not presented as production SLA, that every declared threshold is applied, and that unsupported resource/deployment dimensions remain explicit. Run repository quality and record exact matrix output and residual risks.

## Review findings — 2026-08-25

1. **P1 — the declared generational profile is not enforced.** In `crates/app/src/bin/performance.rs:89-105`, `--generational-local` sets the 500-Sim-equivalent `16/16/468`, 100-year profile, but later `--active`, `--near-background`, `--background` or `--years` arguments overwrite those values while `profile=generational-local-characterization-v1` and `source_task=TASK-048` remain. For example, `--generational-local --background 64` reports the generational profile while executing 96 Sims. Required: reject conflicting overrides, or make profile selection/configuration order explicit and ensure metadata matches the executed workload; add CLI/config regression coverage.
2. **P2 — the repeated measurement is outside the threshold gate.** The repeat reports are built at `crates/app/src/bin/performance.rs:361-376`, but `threshold_violations` at line 391 is computed only from the first `reports` vector. A slow equal-seed repeat can therefore report `Equal-seed semantic repeat: true` and exit successfully under `--assert` despite exceeding the declared local elapsed-time threshold. Required: apply the threshold gate to the repeated reports as well, or explicitly exclude repeat wall-clock from the contract and report that exclusion; add a boundary regression.

## Corrective implementation — 2026-08-25

- `--generational-local` now rejects later `--active`, `--near-background`, `--background`, `--years`, `--ticks` and `--seed` overrides, preventing profile metadata from diverging from the executed workload.
- The equal-seed repeat now returns its own threshold-violation count; `--assert` includes both primary and repeat measurements in the total threshold gate.
- `cargo check -p replatform-app --bin replatform-performance` passed.
- `cargo fmt --all -- --check` reports only formatting differences in the test block added during the prior test stage; no tests were changed or run during this impl correction.

## Corrective repeat review result — 2026-08-26

- **APPROVED.** The generational profile is locked after selection; conflicting workload and seed overrides fail before execution instead of producing mismatched metadata.
- Primary and equal-seed repeat measurements now both contribute to the elapsed-time threshold gate; repeat threshold violations are explicitly printed.
- Focused 9/9, invalid-override CLI, generational/default assert and workspace evidence are consistent. No new ownership, contract, production-claim or default-runtime findings were identified.
- Next explicit stage is `quality`.

## Documentation result — 2026-08-26

TASK-048 delivers an opt-in, versioned local characterization profile rather than a production SLA:

- `generational-local-characterization-v1`, schema `6`, source `TASK-048`;
- bounded 500-Sim-equivalent scheduler workload proxy with `16/16/468` Active/NearBackground/Background split, seed `42`, 100 years and synthetic historical-summary matrix;
- equal-seed semantic repeat comparison that excludes nondeterministic wall-clock values;
- primary and repeat elapsed-time threshold gates, invariant counts and explicit unavailable resource/historical dimensions;
- locked profile overrides: conflicting workload or seed flags fail with typed configuration error and exit code `2`;
- default `replatform-performance --assert` profile remains TASK-046-backed and unchanged.

Quality evidence recorded for this task is: formatting check, workspace check, Clippy with `-D warnings`, quiet workspace tests, focused performance tests `9/9`, generational and default `--assert` runs, and invalid-override CLI rejection. The generational run reported equal-seed semantic repeat `true`, zero primary/repeat threshold violations and zero invariant violations.

The following remain explicit non-claims or residual scope: production SLA, cloud/hardware portability, deployment-scale CPU/IO/peak-memory counters, production historical catalog behavior, full TASK-043 story semantics in this scheduler proxy, GUI behavior, concurrent-writer guarantees, cross-lot navigation and broader gameplay balance. Git status could not be inspected because Git metadata is unavailable in the workspace.

No product code or tests were changed during the docs stage. Next explicit transition is `done`.

# Open decisions

1. The initial local threshold is a regression gate selected for the repository's bounded characterization environment; changing it or introducing a deployment SLA requires a separate accepted decision and profile version.
2. Peak memory and platform resource counters remain unavailable until a supported measurement boundary and reproducible environment are specified; TASK-048 must not approximate them from elapsed time.
3. TASK-048 measures a bounded scheduler workload proxy for TASK-043's population shape. Integrated story progression remains evidenced by TASK-043/TASK-045, not silently claimed by this benchmark.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-25 | Verified TASK-046 performance harness and TASK-043/TASK-045 characterization boundaries; selected versioned local workload proxy, threshold/unavailable semantics, Scope Ledger and explicit production non-claims. Product code/tests unchanged; next explicit transition is impl |
| impl | - [x] | completed | 2026-08-25 | Corrective impl locks `generational-local-characterization-v1` against later workload/seed overrides and includes repeated reports in the elapsed-time threshold gate, emitting repeat-threshold violations. Default profile/runtime owners remain unchanged. `cargo check -p replatform-app --bin replatform-performance` passed; tests remain deferred to the explicit test stage |
| test | - [x] | completed | 2026-08-26 | Corrective performance-bin tests pass 9/9, including locked profile override rejection and repeated threshold aggregation. `cargo fmt --all -- --check` passes. Generational `--assert` reports schema=6, source=TASK-048, profile `generational-local-characterization-v1`, 16/16/468, years=100, repeat=true, 0 primary/repeat threshold violations. `--generational-local --background 64` rejects with exit code 2. Default `--assert` remains 0 violations. `cargo test --workspace --quiet` passes: app 38, performance 9, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3 plus integrations/doc-tests. Next explicit stage is repeat review |
| review | - [x] | completed | 2026-08-26 | APPROVED. Generational profile overrides are rejected with typed CLI configuration failure; repeated reports contribute to the threshold gate and are surfaced separately. Focused 9/9, CLI and workspace evidence passes; no new findings. Next explicit stage is quality |
| quality | - [x] | completed | 2026-08-26 | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, Clippy `--workspace --all-targets --all-features -- -D warnings` and `cargo test --workspace --quiet` pass. Generational `--assert` reports schema=6, source=TASK-048, profile `generational-local-characterization-v1`, 16/16/468, years=100, repeat=true, 0 primary/repeat threshold and invariant violations. Default `--assert` preserves TASK-046 profile with 0 violations. Conflicting `--generational-local --background 64` rejects with exit code 2. Unavailable counters remain explicit; production SLA/resource dimensions remain unverified. Git status unavailable because no Git metadata. Next explicit stage is docs |
| docs | - [x] | completed | 2026-08-26 | Documented supported profile contract, exact quality evidence and residual non-claims; roadmap and PROJECT_MAP synchronized. No product code/tests changed. Next explicit transition is done |
| done | - [x] | completed | 2026-08-26 | TASK-048 закрыта после полного `spec → impl → test → review → quality → docs → done` workflow. Versioned local production-scale characterization и exact evidence сохранены; production SLA/resources, GUI, concurrency, cross-lot navigation, broader balance и full TASK-043 semantics остаются явными residual non-claims |
