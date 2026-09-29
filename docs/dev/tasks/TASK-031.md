---
id: TASK-031
title: "Population Residual Risk Closure"
status: done
current_step: done
step_status: completed
updated: 2026-08-24
---

# Цель

Закрыть или явно принять остаточные риски TASK-022: production-scale workload, topology freshness, GUI/runtime integration и автономные social/career/economy/story transitions.

# Scope

- зафиксировать bounded workload matrix и deterministic continuation evidence;
- определить owner и freshness/invalidation semantics для runtime topology;
- принять или реализовать GUI/runtime integration boundary;
- принять product policy для social, career, economy и story transitions либо расширить typed delegation seam;
- документировать unsupported/deferred outcome и exit criteria для каждой residual surface.

# Code-first baseline

- TASK-022 population processing is bounded by `max_transitions_per_step`, pending/applied/failed capacities and explicit active-Sim/household bounds. The current performance binary exercises activity/work and synthetic HistoricalSummary dimensions, but does not run a production-scale populated population ledger matrix.
- Runtime topology is represented by `DistrictLayout.lots` and is passed into headless through `PopulationPolicy.known_lots`; the policy is serialized with population state. There is no topology generation/version/freshness token or invalidation handshake between streaming/district ownership and population events.
- `crates/presentation` owns a separate fixed-tick projection/demo runtime and does not register the headless scheduler's population Background adapter. GUI launch requires GPU and current presentation tests cover projection/fixed cadence, not population continuation or event outcomes.
- Social, work and economy modules remain canonical owners. TASK-022 exposes `Deferred` typed outcomes for these domains, but no accepted autonomous population policy or product content exists for them.
- Save and compacted validation now checks population ledger invariants and additive defaults; populated pending/applied/failed continuation across a long-lived workload is not yet characterized by a dedicated evidence fixture.

Facts above are grounded in TASK-022 implementation/evidence, `population.rs`, `DistrictLayout`, headless/performance wiring, presentation projection tests and persistence validators. They do not establish production-scale latency, memory, GUI behavior or topology freshness guarantees.

# Target contract

1. Every residual surface has a named owner and an explicit decision: implemented, unsupported, deferred or blocked by missing product/environment authority.
2. A deterministic workload matrix exercises populated pending/applied/failed ledgers at an accepted scale, with per-step transition bound, queue capacities, failure counts, replay digest/state continuation and memory/latency observations where the harness can measure them. Synthetic HistoricalSummary results must remain labelled synthetic.
3. Topology input has an explicit freshness contract: the source, version/epoch, invalidation behavior, stale-event outcome and no-mutation guarantee are documented and tested. A stale known-lot set must not authorize a home mutation.
4. GUI/presentation has an explicit boundary. Either population state is projected and advanced through an accepted integration path with deterministic evidence, or GUI population progression is recorded as unsupported/deferred with no implied runtime guarantee.
5. Social/career/economy/story transitions remain caller-owned until product policy is accepted. Deferred typed outcomes must remain deterministic, bounded and free of duplicate domain ledgers; any implementation extension requires a separate decision and compatibility review.
6. Save/replay/compaction continuation evidence preserves population event IDs, pending/applied/failed outcomes and policy/topology metadata, or explicitly records the unsupported surface without changing existing contracts.
7. No internal locking, detached tasks, multi-process coordination, distributed authority or demographic tuning is introduced by residual-risk closure.

# Decisions and open questions

- **Workload owner:** extend the existing performance harness or add a population-specific headless fixture; do not treat current synthetic HistoricalSummary counters as production proof.
- **Topology owner:** district/streaming owns lot truth; population consumes a caller-supplied immutable snapshot with freshness metadata. Exact epoch representation and stale-event policy are open.
- **GUI boundary:** current presentation population progression is deferred pending an explicit supported-runtime decision; projection-only tests do not count as simulation integration evidence.
- **Domain policy:** social, career, economy and story autonomous transitions are deferred. The accepted baseline is typed no-op/terminal outcome, not inferred behavior.
- **Compatibility:** any persisted topology epoch, workload fixture schema or new population event payload requires additive serde defaults and a compatibility decision.

# Scope Ledger

| Seam / surface | Owner | Decision | Evidence needed |
| --- | --- | --- | --- |
| `crates/app/src/bin/performance.rs` population workload | app/performance + simulation population | pending | bounded matrix, deterministic continuation, resource counters |
| `DistrictLayout` → `PopulationPolicy.known_lots` | world/streaming + simulation population | pending | freshness/epoch and stale mutation rejection |
| `crates/presentation` population runtime | presentation/app | deferred | explicit supported/unsupported decision and integration evidence |
| `social.rs`, `work.rs`, `economy.rs` autonomous population events | canonical domain owners | deferred | product policy before implementation |
| save/replay/compaction populated continuation | persistence + simulation | pending | long-lived ledger roundtrip/replay fixture |

# Verification plan

- inspect and document the accepted workload dimensions before implementing a benchmark;
- add focused regressions only for an accepted topology freshness contract and persisted continuation shape;
- run equal-seed/equal-policy workload continuation and assert bounded ledgers, deterministic IDs/outcomes and no stale home mutation;
- run presentation boundary evidence or record a tested unsupported/deferred decision;
- run repository quality workflow after review, then document exact evidence and unverified surfaces.

## Impl result

- `PopulationPolicy` теперь переносит optional monotonic `topology_epoch` вместе с `known_lots` в additive serde state.
- Добавлен `MoveHomeAtEpoch` event boundary: queued move применяется только при совпадении event epoch, current policy epoch и known-lot set; stale/missing topology завершается typed `StaleTopology`/`UnsupportedTransition` без mutation.
- Legacy `MoveHome` сохранён для compatibility; он не получает freshness claim и остаётся caller-owned boundary.
- Выполнено `cargo check --workspace --all-targets` — passed. Focused tests для freshness остаются отдельным `test` этапом.

## Impl correction result

- Legacy `MoveHome` теперь получает `StaleTopology`, если policy уже использует topology epoch; compatibility deserialization сохранена, но stale mutation запрещена.
- `PopulationState.last_topology_epoch` и `validate_population` блокируют epoch rollback или снятие epoch после его принятия; processing обновляет last-seen generation только монотонно.
- `MoveHomeAtEpoch` с отсутствующим epoch теперь завершается `MissingTopologyEpoch`.
- Выполнено `cargo check --workspace --all-targets` — passed. Correction tests ожидают отдельного `test` перехода.

## Final result

TASK-031 закрыла подтверждённый topology freshness residual slice для TASK-022. Population policy теперь хранит additive topology epoch, epoch-bound home moves требуют explicit evidence, legacy moves invalidируются при активном epoch, rollback/removal epoch блокируется через last-seen generation, а stale/unknown topology завершается typed failure без mutation.

## Evidence

- `cargo check --workspace --all-targets` — passed during implementation.
- `cargo test -p replatform-simulation population` — passed, 19 focused correction tests.
- `cargo fmt --all -- --check` — passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed.
- `cargo test --workspace --quiet` — passed; simulation suite 86 tests, persistence 47, performance 4, integration/doc tests without failures.

## Residual decisions

- Production-scale population workload matrix и long-lived populated ledger continuation remain unverified and require a future bounded harness decision.
- GUI/presentation population integration remains deferred; projection tests do not imply supported GUI simulation authority.
- Autonomous social/career/economy/story transitions remain typed deferred outcomes pending product policy.
- Internal locking, multi-process coordination, distributed authority и demographic tuning remain out of scope.

## Repeat review result — APPROVED

- Legacy `MoveHome` is rejected whenever a topology epoch is active, so compatibility deserialization no longer authorizes stale mutation.
- `last_topology_epoch` plus `validate_population` reject epoch rollback and removal before event processing; accepted generations advance monotonically.
- `MoveHomeAtEpoch` requires explicit epoch evidence and rejects missing/mismatched/stale topology without mutation.
- Focused and workspace tests cover all correction boundaries. Remaining workload, GUI and autonomous domain policy surfaces remain explicit residual ownership for TASK-031 scope rather than hidden behavior.
- No code was changed during review. Quality may proceed.

## Review findings — CHANGES REQUESTED

1. **P1 — legacy `MoveHome` bypasses freshness invalidation.** `apply_event` checks epoch only for `MoveHomeAtEpoch`; a queued legacy `MoveHome` can still mutate against the current `known_lots` after `PopulationPolicy.topology_epoch` changes. The task contract requires stale topology not to authorize home mutation. Legacy compatibility should remain deserializable, but processing must reject it when a freshness epoch is configured, or explicitly migrate it to an epoch-bound event before execution.
2. **P1 — topology epoch is not monotonic/owned.** `topology_epoch` is a public mutable `Option<u64>` and `validate_population` does not reject rollback or missing epoch transitions. A caller can restore an older epoch and make an old event match again. Add an owner operation/validation rule that only accepts strictly increasing generations (with an explicit initial state) and rejects rollback before processing.
3. **P2 — `MoveHomeAtEpoch { topology_epoch: None }` can pass when policy epoch is also `None`.** That variant then has no freshness evidence despite being the freshness-aware event type. Either require `Some(epoch)` for the variant or classify it as unsupported.

No code was changed during review. An explicit `impl` correction transition is required before quality can proceed.

# Out of scope

Internal locking, multi-process coordination, multiplayer authority, arbitrary story graph engine и demographic tuning без product decision.

# Acceptance

- каждая residual surface имеет owner, decision (`implemented`, `unsupported` или `deferred`) и evidence;
- workload evidence подтверждает bounded processing и deterministic continuation на принятом масштабе;
- topology freshness не допускает stale home mutation;
- GUI/runtime boundary явно покрыта evidence или исключена из supported runtime;
- social/career/economy/story behavior не меняется без принятой policy;
- существующие save/serde contracts не изменяются без compatibility decision.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-24 | Code-first baseline, residual owners, target contract, Scope Ledger, decisions и verification plan зафиксированы; product code/tests не изменялись |
| impl | - [x] | completed | 2026-08-24 | Закрыты legacy invalidation bypass, epoch rollback и missing epoch evidence; `cargo check --workspace --all-targets` прошёл |
| test | - [x] | completed | 2026-08-24 | 19 focused correction regressions и `cargo test --workspace --quiet` прошли; simulation suite 86 tests |
| review | - [x] | completed | 2026-08-24 | APPROVED: legacy invalidation, monotonic epoch guard and mandatory event epoch закрыты |
| quality | - [x] | completed | 2026-08-24 | `cargo fmt --all -- --check`, Clippy `--workspace --all-targets --all-features -- -D warnings` и `cargo test --workspace --quiet` прошли |
| docs | - [x] | completed | 2026-08-24 | Final result, quality evidence и residual decisions зафиксированы в task/roadmap/PROJECT_MAP |
| done | - [x] | completed | 2026-08-24 | TASK-031 закрыта после spec, impl, test, approved review, quality и docs; residual workload/GUI/domain policy surfaces явно deferred/unverified |
