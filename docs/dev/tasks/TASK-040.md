---
id: TASK-040
title: "Autonomous Birth Residual Risk Closure"
status: done
current_step: done
step_status: completed
updated: 2026-08-24
---

# Цель

Закрыть остаточные риски TASK-036 отдельным decision-driven scope: определить границы runtime activation, production-scale birth workload, concurrency/persistence guarantees и дальнейшей fertility/household/death semantics без расширения birth policy неявно.

# Проверенный baseline и ownership

TASK-036 реализует default-disabled bounded birth slice: два adult parent в одном household, Positive relationship, deterministic SimId ordering, canonical fresh-ID allocation, parent-aware genealogy/lifecycle mutation, cooldown ledger и additive save/compaction validation.

Quality evidence TASK-036: fmt, Clippy `-D warnings`, workspace tests/doc-tests, default headless и bounded performance smoke проходят; это не доказывает production SLA, memory/latency ceiling, concurrent writers, real power-loss recovery, GUI authority или safe default activation.

Проверенные boundaries:

- `AutonomousBirthConfig` и Birth stage остаются opt-in; default runtime не генерирует autonomous births.
- Population/lifecycle/genealogy — canonical mutation owners; persistence storage сообщает `SerializedCallerOnly`, а durable crash harness не доказывает concurrent-writer или real power-loss guarantees.
- Performance harness использует synthetic/prepopulated workload и явно маркирует production historical/no-tick surfaces как unverified; его invariant count `0` не является production SLA.
- Presentation проецирует canonical state и не является gameplay authority.

# Residual risk ledger

| Risk | Current disposition | Required decision/evidence |
| --- | --- | --- |
| Default-disabled activation | deferred | explicit product/runtime rollout contract and enabled smoke |
| Production-scale workload | unverified | bounded large-population benchmark with memory/latency/queue metrics |
| Concurrency/multiple writers | unsupported | ownership/serialization contract or explicit single-writer boundary |
| Power-loss and storage platform behavior | unverified | crash/recovery matrix for supported storage profile |
| GUI authority and presentation | out of scope | projection-only invariant or separate interaction decision |
| Fertility/pregnancy/genetics | out of scope | separate product/domain spec; no hidden model in current policy |
| Household formation, adoption, inheritance and death/estate coupling | out of scope | separate lifecycle/economy ownership decisions |

# Scope

- Assess whether the current bounded two-parent slice can be enabled in an explicit fixture/runtime mode.
- Define measurable workload bounds and continuation/recovery evidence.
- Preserve single canonical mutation owner and serialized-caller storage contract unless a separate architecture decision is approved.
- Keep fertility, genetics, pregnancy, household formation, adoption, inheritance and estate coupling out of scope unless explicitly adopted in spec.

# Target contract

## Activation

- Birth remains disabled by default. Any enabled behavior must use an explicit opt-in fixture/runtime flag, named configuration and bounded trace.
- Activation acceptance requires equal-seed deterministic decisions, save/load continuation and an explicit rollback/disable disposition. No automatic production rollout is implied.

## Workload and observability

- Benchmark dimensions are explicit: active/near-background/background population, candidate/pair/request/event/cooldown bounds, years/ticks and save/trace sizes.
- Report observed wall-clock/memory/queue metrics only when the harness can measure them; unavailable metrics remain marked unverified rather than inferred from Rust safety or passing tests.
- Synthetic/prepopulated and production-generated workloads are separate support profiles.

## Storage and writers

- Preserve `SerializedCallerOnly` unless a separate architecture task approves writer coordination.
- Save/compaction/crash evidence must identify supported host/filesystem profile and distinguish graceful process restart from power-loss durability.
- Concurrent writers, network filesystems and Windows behavior remain unsupported/unverified unless separately demonstrated.

## Domain boundaries

- GUI remains projection-only.
- Fertility randomness, pregnancy, genetics, adoption, household formation, inheritance and estate/death coupling require separate owner/contract decisions and are not added as residual-risk “fixes” to TASK-036.

# Acceptance

- Each residual risk has an explicit disposition: closed with evidence, assigned to a separate task, or accepted as unsupported.
- Enabled birth fixture, equal-seed continuation and save/load evidence exist if activation is approved.
- Workload benchmark reports configured population, candidate/request/event/cooldown bounds and observed resource metrics without claiming universal SLA.
- Storage/concurrency support matrix is explicit; no GUI or implicit demographic semantics are inferred from the birth event.
- Roadmap and PROJECT_MAP preserve residual ownership and exact evidence.

# Verification plan

- `spec`: inspect activation, benchmark, persistence/storage, presentation and lifecycle boundaries; classify every residual.
- `impl`: add only explicit opt-in fixture/support-matrix/benchmark instrumentation approved by this contract; preserve default runtime and canonical owners.
- `test`: equal-seed activation/continuation, save/load, bounded workload, malformed/unsupported profile and explicit no-concurrency/no-GUI evidence.
- `review`: check no implicit production activation, no SLA overclaim, no second mutation owner and no hidden fertility/demographic semantics.
- `quality`: repository fmt, Clippy, workspace tests/doc-tests and relevant smoke/benchmark matrix.
- `docs`: record exact evidence, supported profiles and remaining accepted/assigned risks.

# Spec decisions

- Keep production activation disabled; only an explicit opt-in fixture may exercise autonomous births until a later product rollout decision.
- Treat workload output as characterization unless real resource metrics and a declared support envelope are available.
- Preserve single-writer/`SerializedCallerOnly` storage semantics; concurrent-writer coordination is a separate architecture scope.
- Keep GUI projection-only and defer fertility/pregnancy/genetics, adoption, household formation, inheritance and estate coupling to separate tasks.

## Фактический результат и evidence

Реализован и проверен только explicit opt-in support slice:

- `crates/app/src/birth_risk.rs` предоставляет bounded fixture для двух adult Sims в одном household с Positive relationship и включает только Birth stage внутри fixture.
- `replatform-headless --birth-risk` является явным CLI smoke entrypoint; обычный headless runtime не получил implicit activation.
- Report измеряет planned unique parent candidates, pending requests, applied/failed events, newborn ID, genealogy edges, canonical SimId order и population validity.
- Тесты подтверждают equal-seed determinism, default-disabled поведение на eligible pair и save/load round-trip с равным продолжением.

Проверенные команды и результаты:

- `cargo fmt --all -- --check` — passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed.
- `cargo test --workspace` — passed: app 13, performance 4, persistence 63, simulation 111, navigation 18, autonomy 14, presentation 5, world 3, integration/doc-tests без failures.
- `cargo run -p replatform-app --bin replatform-headless -- --birth-risk` — passed: candidates=2, requests=1, applied=1, child=3, genealogy_edges=2.
- `cargo run -p replatform-app --bin replatform-headless` — passed: tick `1728015`, replay hash `4934821821064291360`, digest `9440468563749438768`.
- Bounded performance smoke `--active 16 --near-background 16 --background 64 --years 10 --ticks 20 --assert` — 0 invariant violations; unavailable resource metrics remain explicitly marked by the harness.

## Residual-risk disposition после TASK-040

- Explicit opt-in activation: closed for fixture/smoke evidence; production rollout remains deferred.
- Synthetic workload characterization: partially evidenced by existing bounded smoke; production-scale latency, memory and SLA remain unverified.
- Multiple writers/concurrency: unsupported; `SerializedCallerOnly` and single canonical mutation owner remain the support boundary.
- Storage: graceful save/load continuation is covered; real power-loss durability, network filesystems and concurrent writers remain unverified/unsupported.
- GUI: projection-only; no GUI authority or interaction semantics were added.
- Fertility, pregnancy, genetics, adoption, household formation, inheritance and estate/death coupling: explicitly deferred to separate domain tasks.

# Dependencies

TASK-036, TASK-032, TASK-020, TASK-021, TASK-035, TASK-038.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-24 | Verified TASK-036 activation, benchmark, storage, crash-recovery, GUI and lifecycle boundaries. Accepted explicit opt-in activation evidence, separate synthetic/production workload profiles, SerializedCallerOnly support matrix and explicit residual dispositions; rejected implicit rollout, SLA overclaim, concurrent-writer expansion, GUI authority and hidden fertility/household/death semantics. Product code/tests unchanged; impl awaits explicit transition |
| impl | - [x] | completed | 2026-08-24 | Candidate observability now derives from the actual planned BirthRequest parent set instead of a hardcoded value. `cargo check --workspace --all-targets` passed; tests were not changed or run. Default runtime and canonical mutation owners remain unchanged |
| test | - [x] | completed | 2026-08-24 | Strengthened default-disabled test with two adult Sims, same household and Positive relationship; added save/load round-trip followed by equal continuation comparison. `cargo test -p replatform-app birth_risk` passed: 3/3 tests; no failures |
| review | - [x] | completed | 2026-08-24 | APPROVED. Candidate metric is measured from planned requests; default-disabled eligible-pair coverage and save/load continuation tests close prior findings. No new scope, ownership or unsupported-claim findings |
| quality | - [x] | completed | 2026-08-24 | `cargo fmt --all -- --check` passed after formatter normalization; Clippy `--workspace --all-targets --all-features -- -D warnings` passed; `cargo test --workspace` passed (app 13, performance 4, persistence 63, simulation 111, navigation 18, autonomy 14, presentation 5, world 3, integration and doc-tests without failures); `cargo run -p replatform-app --bin replatform-headless -- --birth-risk` passed with candidates=2, requests=1, applied=1, child=3, genealogy_edges=2; default headless passed with tick 1728015, replay hash 4934821821064291360, digest 9440468563749438768; performance smoke reported 0 invariant violations |
| docs | - [x] | completed | 2026-08-24 | Recorded final implementation result, exact quality/smoke evidence and residual-risk dispositions. Production rollout, production-scale SLA, concurrent writers, real power-loss durability, GUI authority and broader demographic semantics remain explicitly deferred or unsupported |
| done | - [x] | completed | 2026-08-24 | TASK-040 closed after spec → impl → test → review → quality → docs → done. Explicit opt-in birth-risk fixture, measured observability, eligible-pair default-disabled coverage, save/load continuation and full quality evidence are complete; deferred/unsupported residual risks remain documented |
