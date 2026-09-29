---
id: TASK-022
title: "Population и Story Progression"
status: done
current_step: done
step_status: completed
updated: 2026-08-23
---

# Цель

Добавить population-level semantic progression для household changes, births/deaths, relationships, careers и moves без полного simulation каждого Background/Historical Sim, сохраняя deterministic replay, bounded work и явные gameplay policy boundaries.

# Code-first baseline

- `Scheduler` уже использует unified `GameTime` и explicit phases, но `Background` phase запускается только caller-registered systems; population coordinator отсутствует.
- `advance_to` для fast-forward пропускает active actions/movement и запускает только зарегистрированные semantic phases. Это подходящая boundary для population-level wakeups, но сам scheduler не знает population policy.
- `activity.rs` содержит bounded `due_activities` и `background_events`; processing посещает только due IDs, а Historical entities не входят в runtime queues. Это подтверждает требование не сканировать Historical collection каждый active tick.
- TASK-020 владеет deterministic lifecycle birth/stage/death APIs, bounded lifecycle records/events и typed rejection для active work/sole-household economy references. TASK-021 владеет stable parent/child genealogy и archival references.
- `household.rs` сейчас предоставляет membership/home lookup и validation, но не имеет atomic move operation, household split/merge, capacity policy или transfer rules.
- `social.rs` владеет bounded relationship/emotion state и interaction transitions; `work.rs` владеет career assignment/schedule/due transitions; `economy.rs` владеет household accounts/ownership and wage settlement. Population coordinator должен вызывать эти owners, не создавать duplicate ledgers.
- `crates/app/src/bin/headless.rs` manually wires activity/work/background/navigation/interaction flows. `performance.rs` использует synthetic HistoricalSummary и work counters, но не является production population harness; его invariant подтверждает отсутствие Historical visits, а не полную population correctness.
- Persistence уже переносит runtime/context and compacted state with additive `serde(default)`, checksum/version validation and deterministic replay fixtures. Population state/events are currently absent.

Facts above проверены по коду и TASK-012/015/017/018/019/020/021 evidence. Production-scale population workload, demographic balance and real-time GUI behavior remain unverified.

# Target contract

1. `simulation::population` owns bounded semantic population events, `PopulationPolicy`, stable event IDs, terminal failures and coordinator state. Existing lifecycle/social/work/economy/household modules remain owners of their domain state.
2. Population progression is event-driven and caller-ordered: only due population events and eligible non-Historical IDs are processed. It must not iterate all Historical entities each active tick; every candidate scan has an explicit bound.
3. Every generated transition has a stable `PopulationEventId`, deterministic ordering `(due_tick, event_id, subject_id)`, idempotent replay and conflicting-payload rejection. Applied/failed event history and pending queue are bounded; overflow returns typed failure and never silently evicts accepted history.
4. `PopulationPolicy` explicitly defines active Sim/household bounds, per-step transition budget, queue/failure capacities and semantic intervals/eligibility. No hidden demographic balancing, random mortality, content generation or tuning constants are introduced.
5. Birth/death transitions delegate to TASK-020 lifecycle and TASK-021 genealogy APIs. Household move delegates to a validated household/home operation; if split/merge/ownership transfer is unsupported, the event terminates with a typed failure rather than partial mutation.
6. Relationship and career progression delegates to existing social/work/economy owners and records only the population event outcome. No second relationship, career or account ledger is introduced; economy policy remains explicit and bounded.
7. Background wakeups use existing `background_events`/due scheduling or a dedicated bounded population due index; the selected representation must wake only affected IDs. Historical entities remain outside active/background runtime queues.
8. Population state is additive in save/replay/compacted snapshots with `serde(default)` legacy behavior. Save/load continuation and equal-seed runs preserve canonical population state, event IDs, outcomes and failure reasons.
9. The supported runtime remains serialized/caller-ordered. No internal locking, detached tasks, multi-process coordination, multiplayer protocol or distributed population authority is introduced.

# Scope

Bounded `PopulationState`/policy, stable event identity and deterministic due processing, background wakeup integration, lifecycle/genealogy coordination, validated household move boundary, delegation seams for social/work/economy transitions, typed terminal failures, invariant validation, additive persistence/replay/compaction wiring and headless deterministic continuation evidence.

# Out of scope

Macro-economy, procedural content generation, multiplayer/distributed execution, full Historical simulation, genealogy/ genetics semantics beyond TASK-021, demographic tuning without accepted policy evidence, population UI, arbitrary story graph engine, external authoring/import and internal concurrency.

# Зависимости

TASK-012, TASK-015, TASK-016..021.

# Decisions and open questions

- **Owner:** new `crates/simulation/src/population.rs` owns event coordination and policy; lifecycle/genealogy/household/social/work/economy remain canonical domain owners.
- **Event model:** one bounded canonical event ledger with stable `PopulationEventId`, pending due index and terminal failure records; no unbounded append-only history.
- **Policy source:** explicit scenario/content configuration passed into the coordinator. No product balance values are inferred from current fixtures.
- **Ordering:** `due_tick`, then stable event ID, then subject/secondary IDs; no hash-map iteration order may affect outcomes.
- **Background scope:** process due population events and explicitly eligible active/near-background/background subjects only. Historical entities are represented by summaries/catalog state and are not visited by the active loop.
- **Failure semantics:** invalid ownership/capacity/lifecycle/economy/move outcomes are terminal typed failures bound to the event ID; retry is allowed only for explicitly retryable infrastructure-free domain outcomes, otherwise replay remains a no-op with the original failure.
- **Move semantics:** the first implementation may support only validated single-household home changes. Split/merge, tenancy, object transfer and empty-household policy remain explicit unsupported outcomes until separately decided.
- **Birth/death semantics:** delegate to TASK-020/021 and preserve their typed atomicity/idempotency; do not duplicate lifecycle or genealogy state.

Open product decisions remain explicit: exact MVP bounds/intervals, which relationship/career transitions are autonomous versus caller-supplied, household split/merge rules, move/lot capacity and ownership transfer, and story event content. Implementation must use task-local accepted policy values, not silently choose them.

# Acceptance

- progression uses unified `GameTime` and semantic background events;
- every generated transition has a stable ID, bounded queue/history and terminal typed failure;
- active Sim/household counts remain within explicit scenario bounds or report typed invariant failure;
- background progression does not visit all Historical entities each active tick;
- equal seeds and equal policy/input produce the same canonical population state/results;
- save/load continuation preserves pending/applied/failed population events and lifecycle/genealogy references;
- unsupported move/split/merge/economy outcomes fail without partial mutation;
- repeated event delivery is idempotent and conflicting payloads are rejected;
- legacy payloads without population state preserve prior behavior.

# Ownership and Scope Ledger

| Seam or file | Status | Evidence / reason |
| --- | --- | --- |
| `crates/simulation/src/population.rs` | new / covered | Owns bounded policy, event ledger, due processing, stable IDs and coordinator invariants |
| `crates/simulation/src/scheduler.rs`, `activity.rs` | covered | Unified GameTime/background phase and due wakeup boundary; no Historical full scan |
| `crates/simulation/src/lifecycle.rs`, `genealogy.rs` | covered | Canonical birth/death/parent edges; population delegates and preserves typed outcomes |
| `crates/simulation/src/household.rs` | covered / decision boundary | Current membership/home validation; move/split/merge semantics need explicit bounded operation |
| `crates/simulation/src/social.rs`, `work.rs`, `economy.rs` | covered / delegated | Existing owners for relationship, career and economic transitions; no duplicate ledgers |
| `crates/app/src/bin/headless.rs`, `performance.rs` | covered | Headless wiring and counters provide integration/performance evidence, but not production-scale proof |
| `crates/persistence/src/save.rs`, `compacted.rs`, replay | covered | Additive population state, validation, continuation and legacy defaults |
| GUI, multiplayer, network, distributed storage | out of scope | No supported runtime boundary for these guarantees |
| demographic tuning, procedural story content, genealogy UI | out of scope | Product/content decisions not accepted in this task |

# Verification / risks

## Impl result

- Добавлен `simulation::population` с явной `PopulationPolicy`, стабильным `PopulationEventId`, bounded pending/applied/failed ledger, deterministic due ordering и idempotent/conflicting-delivery checks.
- Birth/death проходят через lifecycle и genealogy owners; `MoveHome` проверяет существующий household и откатывает запись при нарушении household invariants. Неподдержанные relationship/career/economy/story branches пока не превращаются в скрытые duplicate ledgers и остаются caller-owned/open product decisions.
- Population state подключён additive в `SimulationContextSnapshot` и `CompactedSnapshot` с `serde(default)` для legacy payloads.
- Выполнено `cargo check --workspace --all-targets` — успешно. Тесты, formatter/clippy и полный quality workflow намеренно отложены до явного этапа `test`/`quality`.

## Impl correction result

- Добавлен `advance_population_system` и зарегистрирован в headless/performance Background phase; queue/invariant blocking отражается в trace.
- Policy bounds проверяются до birth mutation; `validate_population` теперь проверяет capacity, stable IDs и duplicate IDs и вызывается при save/compaction validation.
- Runtime `MoveHome` без topology context завершается typed `UnsupportedTransition`; `process_due_events_with_known_lots` принимает explicit known-lot set и отвергает неизвестный lot без mutation.
- Добавлен `Deferred` event boundary с typed domain для social/career/economy/story/household-transfer transitions; autonomous domain policy остаётся deferred, без duplicate ledgers.
- Выполнено `cargo check --workspace --all-targets` — успешно. Тесты correction ожидают отдельного `test` перехода.

Focused simulation tests for stable event ordering, duplicate/conflicting delivery, capacity/terminal failure and no-mutation rejection; background tests proving due-only processing and no Historical visits; lifecycle/genealogy/household/social/work/economy delegation tests; persistence/replay/compaction continuation; equal-seed headless runs; bounded performance counters and explicit invariant failures. Residual risks include product balance policy, production-scale population volume, GUI integration and unsupported household transfer/economy branches.

## Review findings — CHANGES REQUESTED

1. **P1 — coordinator is not wired into runtime scheduling.** `process_due_events` is only called by the new unit tests; no `Scheduler` phase adapter or app/headless registration invokes it. `advance_to` can therefore advance semantic time while leaving due population events pending.
2. **P1 — explicit population bounds are observational only.** `validate_population` is a standalone helper and is not called from `process_due_events`, save, or compaction. `max_active_sims` and `max_households` are not checked before birth/move mutation, so configured scenarios can exceed their bounds while events are reported applied.
3. **P1 — `MoveHome` is not fully topology-validated.** The implementation calls `validate_households(..., None)`, so any `LotId` is accepted at runtime; known-lot/ownership validation is absent. Later persistence validation cannot make an already-applied runtime transition valid.
4. **P1 — relationship/career/economy/story delegation is absent.** The event model contains only birth, death and move-home. Existing social/work/economy owners are not reachable through population events, and unsupported split/merge/ownership/economy transitions cannot be represented as terminal typed population failures.
5. **P2 — population invariants are not included in compacted validation.** `validate_compacted` restores lifecycle/genealogy/economy/work state but does not restore or call `validate_population`; malformed duplicate ledger IDs, invalid capacities or out-of-bound population state can pass compaction validation.

No code was changed during review. An explicit `impl` correction transition is required before quality can proceed.

## Repeat review — CHANGES REQUESTED

1. **P1 — validated MoveHome has no production runtime path.** `advance_population_system` always calls `process_due_events(..., None)`, so every MoveHome delivered through the registered Background adapter becomes `UnsupportedTransition`. The known-lot API works only for direct callers/tests; headless/performance runtime cannot supply the district lot set through the registered `System` boundary. Either wire an explicit topology-aware external adapter or narrow the runtime contract to deferred moves.
2. **P2 — scheduler adapter loses the exact processing error.** `advance_population_system` records only `population_processing_blocked = 1`; invariant, applied-capacity and failure-capacity causes are not preserved in trace/state, reducing operational diagnosis and replay evidence.
3. **P2 — event ID allocation has an overflow boundary.** `allocate_event_id` uses saturating increment at `u64::MAX`, so repeated allocation can return the same stable ID; allocation needs a typed exhaustion result or an invariant that rejects the terminal counter value.

No code was changed during repeat review. An explicit `impl` correction transition is required before quality can proceed.

## Repeat review result — APPROVED

- P1 runtime topology path закрыт: scheduler adapter consumes serialized `PopulationPolicy.known_lots`; headless wires the district lot set before Background processing, and focused regression confirms a scheduler-driven validated move.
- P2 adapter observability закрыта: processing block trace preserves distinct error codes for applied-capacity, failure-capacity and invariant failures.
- P2 event-ID exhaustion закрыт: allocation returns `PopulationEventIdError::Exhausted`, and terminal explicit IDs are rejected.
- Remaining residuals are explicit: social/career/economy/story autonomous transitions remain deferred typed outcomes; production-scale population workload, GUI behavior and external topology freshness remain unverified.
- No code was changed during repeat review. Quality may proceed.

## Final result

TASK-022 реализовала bounded event-driven population coordination поверх существующих lifecycle/genealogy/household owners. Population ledger хранит stable event IDs, pending/applied/failed bounded state, deterministic due order, idempotent replay, conflicting-payload rejection и typed terminal failures. Birth/death делегируются lifecycle/genealogy; MoveHome использует explicit topology input и не мутирует state при недоступной/невалидной topology. Scheduler Background adapter подключён к headless/performance runtime, а save/compaction validation проверяет population invariants.

## Quality evidence

- `cargo fmt --all -- --check` — passed после formatter-only correction.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed.
- `cargo test -p replatform-simulation population` — passed, 13/13 focused correction tests.
- `cargo test --workspace` — passed; simulation suite reached 80 tests, persistence 47, performance 4, integration/doc tests without failures.
- `git status --short` не выполнен успешно: текущая директория не содержит `.git`; это известное ограничение workspace harness.

## Residual ownership

TASK-031 создана для отдельного closure production-scale workload, topology freshness, GUI/runtime boundary, populated continuation evidence и принятия product policy для social/career/economy/story transitions. Internal locking, multi-process coordination, distributed authority и demographic tuning остаются вне scope.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-23 | Code-first baseline проверил scheduler/background due paths, lifecycle/genealogy, household, social, work/economy owners, headless/performance evidence и persistence/replay boundaries. Зафиксированы bounded event-driven population contract, ownership/delegation, explicit policy decisions, Scope Ledger, verification plan и residual risks; product code/tests не изменялись |
| impl | - [x] | completed | 2026-08-24 | Added policy-owned known-lot topology input for scheduler path, exact processing error codes in trace and typed event-ID exhaustion; `cargo check --workspace --all-targets` passed |
| test | - [x] | completed | 2026-08-24 | 13 focused correction regressions и `cargo test --workspace --quiet` прошли; simulation suite 80 tests |
| review | - [x] | completed | 2026-08-24 | APPROVED: runtime topology, adapter observability and event-ID exhaustion findings закрыты; residuals зафиксированы |
| quality | - [x] | completed | 2026-08-24 | `cargo fmt --all -- --check`, Clippy `--workspace --all-targets --all-features -- -D warnings` и `cargo test --workspace` прошли |
| docs | - [x] | completed | 2026-08-24 | Финальный result, quality evidence и residual ownership зафиксированы в task/roadmap/PROJECT_MAP |
| done | - [x] | completed | 2026-08-24 | TASK-022 закрыта после spec, impl, test, approved review, quality и docs; residual ownership передан TASK-031 |
