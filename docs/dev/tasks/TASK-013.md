---
id: TASK-013
title: "Historical Compaction и Save Growth"
status: done
current_step: done
step_status: completed
updated: 2026-08-22
---

# Цель

Доказать, что persistence size зависит от meaningful current state и significant history, а не от ticks, routes, transient actions или temporary deltas.

## Scope

Active/near/background/historical lifecycle, compact stable-ID summary, canonicalization/compaction transient transitions, significant event policy, deterministic materialization of runtime/derived state и synthetic equal-final-state comparison.

## Out of scope

Filesystem atomic replacement (TASK-014), genealogy gameplay (TASK-021), proprietary content и replay history persistence.

## Зависимости

TASK-010..012, TASK-007.

## Acceptance

- Historical state не содержит action/route/reservation/GOAP/presentation/cache/scheduler runtime без доказанной необходимости;
- stable IDs и content IDs позволяют rebuild runtime/derived state;
- два мира с одинаковым meaningful final state и разным transient churn после compaction имеют близкий save size;
- significant events сохраняются только по explicit gameplay policy;
- save growth assertions отделяют meaningful history от simulation ticks.

## Verification / risks

Versioned snapshot fixtures, compaction idempotence, corrupted/reference validation и size comparison. Риск: premature history policy; открытые categories фиксируются как decisions, не угадываются.

## Проверенное текущее состояние

- `crates/persistence/src/lib.rs` содержит v1 `SavePayload`/`SaveEnvelope`: `WorldState`, `SimulationContextSnapshot`, optional district и streaming state кодируются одним JSON payload с checksum и validation.
- `WorldState.sims` содержит stable Sim identity, motives и action queues; `WorldState.movements` содержит transient route/movement state. `SimulationContextSnapshot` содержит activity/due/background indexes, social/emotion aggregates, interaction dedup state и RNG cursor.
- `encode` сериализует текущий `SavePayload` без compaction/canonicalization stage; отдельного historical summary, significant-event policy или save-growth report нет.
- `SimulationTrace` bounded и не является source of truth; replay history persistence в TASK-013 не добавляется.
- Existing validation уже проверяет ID references, action queue shape, social ranges, bounded interaction state и district/streaming invariants, но не владеет compacted artifact contract.
- TASK-012 доказал только synthetic HistoricalSummary characterization; production historical/catalog representation остаётся не verified и является частью TASK-013 scope.
- `git status --short` недоступен: workspace без Git metadata; diff audit ограничен.

## Архитектурное решение

### Отдельный compacted artifact

TASK-013 добавляет отдельный typed/versioned `CompactedSnapshot` и codec/report boundary в `persistence`. Existing `SavePayload`/`SaveEnvelope` остаются continuation snapshot: их semantics не меняются, action queues и runtime state не удаляются silent compaction-ом. `CompactedSnapshot` — archival/measurement artifact, который нельзя передавать в обычный `restore` как полноценный continuation payload без явного materialization step.

Compacted artifact содержит:

- отдельную schema/version и `SIMULATION_VERSION`;
- canonical simulation tick и seed/continuation metadata, если они нужны для deterministic materialization;
- stable-ID meaningful state: Sims/households/objects/topology, current motives/positions и explicit activity-level summary;
- domain-owned historical summaries, а не full runtime records for Historical entities;
- typed significant events selected by an explicit policy fixture;
- canonical checksum/validation data;
- no action queues, active movement routes, reservation guards, GOAP planner state, presentation/cache state, bounded trace, runtime leases or scheduler indexes unless a decision explicitly classifies a field as meaningful state.

`CompactedSnapshot` owns wire representation; `simulation`/`world` remain owners of domain meaning and stable-ID invariants. `persistence` owns codec, migration/version validation, compaction orchestration and size report. `app` owns synthetic equal-final-state fixtures and report presentation. TASK-014 owns filesystem atomic replacement and durable storage.

### Materialization and idempotence

Compaction is a pure candidate transformation: input state is not mutated until the compacted artifact validates. Materialization from a compacted artifact creates deterministic empty/rebuilt runtime structures (for example, no active action/movement queue and no stale reservation lease) and validates references before publication. It must not call wall-clock, global randomness or external IO.

Running compaction twice on the same canonical materialized state yields equivalent compacted fields and equivalent encoded size modulo the fixed checksum/envelope representation. Meaningful state must survive materialization; transient churn must not.

### Significant-event policy

TASK-013 does not infer a product history taxonomy from current trace events. The policy is an explicit typed input to compaction fixtures, with stable event ID/tick/kind/subject/content references and deterministic ordering. The initial task policy distinguishes `meaningful` events retained by the fixture from `transient` events intentionally dropped; categories not represented by an accepted fixture remain open and are not silently persisted.

## Сохранённые contracts и compatibility

- Existing v1 `SavePayload` JSON shape, checksum, `encode/decode/restore` behavior, `SavePayloadV0 -> SavePayload` migration and `ReplayFixture` remain unchanged unless a separate compatibility decision is recorded.
- `SimulationTrace::replay_hash()` and `ReplayDigest` remain unchanged; compacted artifacts are not replay event logs.
- No filesystem/database/atomic replacement work is included; compacted bytes remain in-memory test artifacts in TASK-013.
- A compacted artifact has an explicit version and rejects unknown/incompatible versions before materialization; no reinterpretation as current `SavePayload`.

## Architectural options

| Вариант | Механизм | Решение |
| --- | --- | --- |
| A. Mutate `SavePayload` in place | Remove transient fields before normal save | Rejected: silent loss of continuation state and breaks existing save contract. |
| B. Separate typed `CompactedSnapshot` | Dedicated archival/measurement schema plus explicit materialization | **Chosen**: preserves continuation saves, makes omissions reviewable and supports size/idempotence tests. |
| C. Full event-log compaction | Persist/replay all trace/history events | Rejected: trace is bounded diagnostics, replay history persistence is out of scope and growth becomes history-dependent. |
| D. Filesystem/database compaction service | Durable storage owns compaction and replacement | Deferred to TASK-014; no durable boundary is needed to prove pure compaction semantics. |

## Scope ledger

| Seam / path | Status | Responsibility / evidence |
| --- | --- | --- |
| `crates/persistence/src/**` | covered | `CompactedSnapshot`, policy validation, compact/materialize, codec/version/checksum and size report |
| `crates/simulation/src/**` | covered | Domain-owned stable/runtime distinction, historical summary and deterministic materialization invariants |
| `crates/world/src/**` | narrow integration | Stable topology/object/region fields and canonical ordering; no renderer residency or filesystem IO |
| `crates/app/src/bin/**` | narrow integration | Synthetic churn fixtures, equal-final-state comparison and human-readable report |
| `crates/navigation/src/**` | characterization only | Prove route/reservation state is transient and excluded from compacted artifact; no navigation redesign |
| `crates/autonomy/src/**` | characterization only | Prove planner/GOAP runtime is excluded; no new planner policy |
| `crates/presentation/**` | out of scope | Presentation state/cache is excluded from compacted artifact |
| filesystem/database/atomic replacement | out of scope | TASK-014 |
| genealogy/gameplay/proprietary content/replay history persistence | out of scope | TASK-021 or later tasks |

## Acceptance уточнение

- `compact -> encode -> decode -> materialize` preserves stable IDs, meaningful current state and explicit retained significant events.
- Action queues, movement routes, reservations, GOAP/planner runtime, presentation/cache, trace and scheduler indexes are absent from the compacted artifact unless a field is explicitly classified meaningful by the accepted policy fixture.
- Compaction is deterministic and idempotent; invalid references, malformed policy, incompatible versions and corrupted bytes fail before target/live state mutation.
- Two synthetic worlds with equal meaningful final state and different transient churn produce equivalent materialized meaningful state and close compacted encoded sizes; raw un-compacted size may differ and is reported separately.
- Size growth comparison varies ticks/transient churn independently from meaningful state and significant-event count; no claim is made about production workload or final storage backend.
- Existing `SavePayload`/`SaveEnvelope`, replay hash/digest and presentation consumers remain compatible.

## Verification plan

- Typed fixture tests for active/near/background/historical summaries, stable IDs, canonical ordering and retained significant events.
- Compaction idempotence and deterministic encoded-byte/size tests.
- Equal-final-state comparison with different action/movement/reservation/transient churn and different tick counts.
- Negative tests for dangling references, invalid ranges, malformed/unknown policy, corrupt bytes and incompatible compacted schema; assert no mutation of source/target state.
- Roundtrip/materialization continuation characterization where the compacted artifact intentionally rebuilds empty runtime state; compare meaningful state, not transient queues.
- Existing `cargo test --workspace`, fmt/check/Clippy and headless evidence remain repository quality gates after implementation.
- No filesystem atomicity, crash recovery, GUI, production SLA or statistically representative save workload claim.

## Фактический результат

- `crates/persistence/src/lib.rs` получил отдельный versioned `CompactedSnapshot`, canonical compaction, checksum codec, validation, deterministic materialization и compacted size report.
- Continuation `SavePayload`/`SaveEnvelope`, `encode/decode/restore`, replay contracts и streaming save behavior не изменялись.
- Compacted artifact сохраняет stable current state, topology, activities/social aggregates, RNG cursor, domain-provided historical summaries и explicit significant events; action queues, movement routes, scheduler indexes, interaction dedup, runtime leases и streaming state в materialized continuation не переносятся.
- Historical summaries используют отдельный stable-ID set; significant events могут ссылаться на current или historical IDs. Compaction canonicalizes summary/event ordering and does not mutate source payload.
- Regression coverage: transient churn exclusion, raw-vs-compacted size separation, round-trip/materialization, idempotence after materialization, corrupted bytes, dangling references и incompatible schema/simulation versions.

## Evidence

- `cargo fmt --all -- --check` — passed.
- `cargo check --workspace` — passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed.
- `cargo test --workspace` — passed; persistence crate: 19 tests, all workspace unit-tests and doc-tests passed.
- Headless smoke — passed; tick `1728003`, replay hash `15389113175737531848`, replay digest `15874612351675628047`.
- `git status --short` не выполнен успешно: workspace не содержит Git metadata.

## Unverified surfaces и residual risks

- Production historical/catalog ownership and migration from a real long-lived population are not verified; fixtures provide the accepted typed boundary only.
- Size measurements are synthetic and compare in-memory JSON encodings; production distribution, compression, storage backend, durability and crash recovery remain TASK-014 or later scope.
- The compacted artifact intentionally drops runtime queues, routes, scheduler indexes, reservations, presentation/cache state and streaming leases; any future field classified meaningful requires a new explicit contract and regression coverage.
- No GUI, production workload SLA or statistically representative save-growth benchmark was claimed.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-22 | Зафиксированы SavePayload/runtime baseline, отдельный CompactedSnapshot contract, compaction policy, ownership, compatibility, acceptance, Scope Ledger и verification plan; product code/tests не изменялись |
| impl | - [x] | completed | 2026-08-22 | Historical summaries получили отдельный stable-ID set; significant events могут ссылаться на historical IDs; добавлены idempotence/schema-version regressions и rustdoc public API. `cargo fmt --all -- --check` и `cargo check --workspace` прошли; formal test transition ожидает подтверждения |
| test | - [x] | completed | 2026-08-22 | Review correction подтверждён: persistence 19 tests, полный `cargo test --workspace` и все doc-tests прошли; покрыты historical-ID boundary, idempotence, schema/version rejection и прежние compaction regressions |
| review | - [x] | completed | 2026-08-22 | APPROVED: historical stable-ID boundary исправлен; idempotence/schema-version regressions и rustdoc добавлены; SavePayload/restore compatibility сохранена; persistence 19 tests и workspace tests/doc-tests прошли. Production-scale workload, durable storage и production historical catalog остаются residual risk вне scope |
| quality | - [x] | completed | 2026-08-22 | `cargo fmt --all -- --check`, `cargo check --workspace`, Clippy `--workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` и headless smoke прошли; tick `1728003`, replay hash `15389113175737531848`, replay digest `15874612351675628047`. Git metadata отсутствует |
| docs | - [x] | completed | 2026-08-22 | Зафиксированы фактический compaction contract, changed contours, quality evidence, unverified production surfaces и residual risks; обновлены `docs/PROJECT_MAP.md` и roadmap |
| done | - [x] | completed | 2026-08-22 | TASK-013 закрыт: spec, impl, test, review, quality и docs завершены; CompactedSnapshot contract и regression evidence зафиксированы, residual production boundaries переданы в последующие задачи |
