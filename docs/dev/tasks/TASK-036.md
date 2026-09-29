---
id: TASK-036
title: "Autonomous Birth Policy"
status: done
current_step: done
step_status: completed
updated: 2026-08-24
---

# Цель

Добавить ограниченную deterministic policy, которая формирует birth intent только из eligible canonical state и передаёт его существующей population → lifecycle/genealogy boundary. Policy не создаёт `Sim`, не выделяет `SimId` и не мутирует доменные структуры напрямую.

# Проверенный baseline и ownership

- `lifecycle.rs` хранит persisted `birth_tick`/`LifeStage`, поддерживает idempotent birth и проверяет atomic failure. Отсутствие lifecycle record не считается adult-состоянием.
- `genealogy.rs` — bounded owner parent-child edges; `register_birth_with_parents` проверяет distinct/known parents, cycles и вызывает lifecycle boundary до записи edges.
- `population.rs` — owner delivery для `PopulationEventKind::Birth`, prospective `max_active_sims`, event identity и typed failure mapping. Текущий `Birth` с полным `Sim` остаётся explicit content/fixture command и не подходит как policy-owned allocator contract.
- `policy.rs` предоставляет bounded candidate/request orchestration, enabled stages, owner-side event IDs и additive persisted policy queue, но concrete Birth eligibility пока не реализована.
- `social.rs` уже вычисляет canonical `relationship_disposition`; для первого slice policy использует только `Positive` и не создаёт новую relationship model.
- `Sim.household` определяет membership; TASK-035 закрепил household/population ownership для split/move и запретил orphan membership. Birth не создаёт новый household и размещает ребёнка в общем household родителей.

Эти факты не доказывают существование fresh-ID allocator, autonomous birth semantics, pregnancy/death model или production-scale fairness.

# Target contract

## Eligibility и deterministic selection

- Первый slice поддерживает ровно двух distinct active parents с canonical sorted pair `[min SimId, max SimId]`.
- Оба родителя обязаны иметь lifecycle record и быть `LifeStage::Adult` на текущем `Tick`; `Newborn`, `Elder`, отсутствующая запись, self-pair и retired parent не eligible.
- Родители должны принадлежать одному household. Household capacity проверяется до mutation через явный birth-policy limit `max_household_members`; `None` означает отсутствие дополнительного birth-specific лимита, но не отменяет population limit.
- Relationship eligibility — только `relationship_disposition == Positive`; affinity/trust/respect thresholds остаются owned by `social.rs`. Policy не выводит родство, партнёрство или fertility из иных полей.
- Кандидаты сортируются по `SimId`; scan и pair enumeration ограничены именованными `max_parent_candidates`, `max_pairs_per_step` и `max_births_per_step`. Бюджет расходуется только после всех eligibility checks для пары.
- Один и тот же ordered pair не выпускает autonomous birth повторно до истечения `cooldown_ticks`. Семантический ключ включает ordered parents и target/birth tick; повторная оценка, replay или duplicate queue не должны порождать второй child.

## Intent и canonical mutation

- Birth policy возвращает typed intent с ordered parents, common household, requested birth tick и policy key. Она не создаёт child `Sim`, не выбирает ID и не меняет lifecycle, genealogy, population, household, economy или relationship state.
- В population boundary добавляется additive `BirthRequest`/эквивалентный typed event, а существующий full-`Sim` `Birth` сохраняется для backward-compatible explicit content/replay.
- Population/lifecycle canonical boundary выделяет fresh stable `SimId` collision-safely против active Sims и lifecycle records, без reuse. Legacy state без allocator metadata получает deterministic next value `max(existing IDs) + 1`; exhaustion/capacity — typed failure.
- Child создаётся canonical owner в общем household родителей с deterministic newborn defaults: fresh ID, заданный household, reset actions/motives/needs по существующим defaults; parent runtime state не клонируется как скрытое наследование. Genetics, economy, inventory и inheritance не добавляются.
- Mutation делегируется `register_birth_with_parents`; genealogy, lifecycle, active population и household invariants либо обновляются согласованно, либо failure оставляет canonical state без изменений.

## Limits, failures и continuation

- Authoritative active-population bound — существующий `PopulationPolicy.max_active_sims`; lifecycle/genealogy capacities и household bound проверяются prospective до mutation.
- Outcomes должны различать как минимум `Ineligible`, `PolicyBoundExceeded`/cooldown, `PopulationLimit`, `HouseholdCapacity`, `UnknownParent`/`UnknownHousehold`, `LifecycleRejected`, `GenealogyRejected`, `Duplicate` и allocator exhaustion. Existing typed population failure mapping расширяется additive, без broad silent no-op.
- Persisted autonomous birth config/state и pending intents добавляются с `serde(default)` и bounded validation. Legacy save/compacted payloads без новых полей означают disabled/empty birth policy; checksum compatibility не расширяется неявно.
- Save/load и compaction/replay сохраняют config, allocator continuation, pending intent and semantic cooldown/applied keys. Equal canonical state, seed and config produce equal ordered intents, allocated IDs, resulting genealogy/household state and bounded trace.

# Scope Ledger

| Seam | Owner | Decision | Evidence |
| --- | --- | --- | --- |
| eligibility/parent selection | new bounded birth policy over read-only canonical state | one two-adult, same-household, positive-relationship slice; SimId ordering and explicit budgets | `LifeStage`, `relationship_disposition`, bounded policy planner |
| birth intent/idempotency | autonomous policy + population event ledger | typed `BirthRequest`, semantic ordered-pair key and cooldown; no child object in policy | existing owner-side event IDs/duplicate outcomes |
| fresh ID and child construction | population/lifecycle canonical boundary | persisted monotonic collision-safe allocator; deterministic newborn defaults | current full-`Sim` Birth lacks allocator and is explicit-content-only |
| lifecycle/genealogy mutation | `lifecycle.rs` + `genealogy.rs` | preserve `register_birth_with_parents` and atomic checks | existing parent-aware birth regressions |
| active population bound | population coordinator | preserve prospective `max_active_sims` and typed capacity outcome | existing Birth delivery |
| household placement | household/population owner | common parent household only; no new household or orphan membership | TASK-035 membership/split ownership |
| persistence/replay | persistence owner | additive defaulted fields, bounded validation and continuation evidence | existing policy snapshot/compaction compatibility |

# Out of scope

Random fertility, pregnancy duration, genetic simulation, age-model changes, marriage/partnership graph, parent inference, adoption, multi-household placement, household formation, inheritance/economy transfer, demographic balancing, death/estate effects, GUI authority, concurrent writers, fairness/SLA guarantees and unbounded population scans.

# Dependencies

TASK-032, TASK-020, TASK-021, TASK-035.

# Acceptance

- Explicit enabled fixture deterministically selects eligible two-adult positive same-household parents within configured budgets and emits a typed birth intent.
- Intent is applied only through canonical population → lifecycle/genealogy boundary; fresh `SimId`, newborn defaults, genealogy edge, household membership and active count are observable and consistent.
- Ineligible parents, different households, non-positive relationships, capacity/limit failures, duplicate/replayed intents and cooldown rejection leave canonical state unchanged and return typed outcomes.
- Equal initial state/seed/config yields equal ordered decisions, IDs, resulting canonical state, save/load continuation and bounded trace; pending birth intent survives save/compaction.
- Existing explicit full-`Sim` Birth fixtures and legacy payloads remain readable; new fields default disabled/empty and malformed persisted intent/state is rejected before restore.
- Candidate, pair, request, event and allocator state are bounded; no policy path scans beyond configured candidate budget or silently hides rejected outcomes.

# Verification plan

- `spec`: complete ownership, allocator, child initialization, eligibility, semantic deduplication, persistence and residual-risk decisions. Product code/tests unchanged.
- `impl`: add only additive birth config/state, typed intent/event, canonical allocator/child construction and explicit opt-in fixture wiring; do not change tests.
- `test`: focused regressions for ordering/bounds, all eligibility gates, cooldown/idempotency, fresh-ID collision/legacy continuation, atomic population/household/lifecycle/genealogy failures, newborn defaults, save/load/compaction and equal-run continuation.
- `review`: verify one mutation owner, no policy-created `Sim`/ID, no hidden demographic balancing, typed failure preservation, bounded scans and no orphan household membership.
- `quality`: repository formatter, Clippy, workspace tests/doc-tests, default headless smoke and explicit enabled birth smoke. Do not claim production-scale, concurrency, GUI or deployment guarantees.
- `docs`: record exact commands/results, changed files, supported host, unverified surfaces and residual risk disposition.

# Spec decisions

- Use deterministic eligibility rather than random fertility: two adults, positive canonical relationship, same household, explicit capacity and cooldown.
- Introduce a typed birth request because the existing full-`Sim` Birth event would force policy-layer child construction and ID allocation.
- Make fresh `SimId` allocation and newborn construction canonical-owner responsibilities; IDs are monotonic, collision-safe and never reused.
- Keep birth policy default-disabled and opt-in until enabled runtime semantics have dedicated fixture and continuation evidence.
- Do not add household formation, partnership inference, genetics or economy/inheritance behavior as implicit consequences of birth.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-24 | Verified lifecycle/genealogy atomic birth, population bound/event ownership, generic autonomous orchestration, canonical relationship eligibility and TASK-035 household ownership. Accepted a disabled-by-default bounded two-adult same-household Positive slice with typed BirthRequest, canonical monotonic fresh-ID allocation, deterministic newborn defaults, cooldown/idempotency and additive continuation; rejected random fertility, genetics, hidden balancing, new household formation and direct policy mutation. Product code/tests unchanged; impl awaits explicit transition |
| impl | - [x] | completed | 2026-08-24 | Added additive `BirthRequest`, bounded deterministic birth-intent generation, defaulted `AutonomousBirthConfig`, canonical collision-safe monotonic SimId candidate allocation, deterministic newborn construction, household/population/lifecycle/genealogy delegation, runtime opt-in generation and save/compaction checksum compatibility. `cargo check --workspace --all-targets` passed. Tests were not changed or run; test stage is next |
| test | - [x] | completed | 2026-08-24 | Added canonical-order guard and malformed cooldown-ledger regressions; focused policy 18/18 and persistence 4/4 pass. Final `cargo test --workspace` passes: app 10, performance 4, persistence 63, simulation 111, navigation 18, autonomy 14, presentation 5, world 3, integration/doc-tests without failures. Repeat review is next |
| review | - [x] | completed | 2026-08-24 | APPROVED. Canonical SimId order is established and enforced by runtime planner guards plus save/compaction validation; cooldown ledger capacity, known endpoints and non-future ticks are validated. Prior review findings are closed. Quality is next |
| quality | - [x] | completed | 2026-08-24 | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo test --workspace` passed. Workspace evidence: app 10, performance 4, persistence 63, simulation 111, navigation 18, autonomy 14, presentation 5, world 3, integration/doc-tests without failures. Default headless passed: tick `1728015`, replay hash `4934821821064291360`, digest `9440468563749438768`. Bounded performance smoke `--active 16 --near-background 16 --background 64 --years 10 --ticks 20 --assert` passed with 0 invariant violations; residual production-scale/activation/concurrency/GUI risks remain assigned to follow-up |
| docs | - [ ] | in_progress | 2026-08-24 | Recording final implementation, quality evidence, changed surfaces and residual-risk ownership |
| done | - [x] | completed | 2026-08-24 | TASK-036 закрыта после полного workflow `spec → impl → test → review → quality → docs → done`; bounded opt-in birth policy, canonical allocation/mutation, continuation validation и quality evidence завершены. Residual risks assigned to TASK-040 |

## Final result

TASK-036 реализует default-disabled bounded Autonomous Birth Policy:

- policy выбирает только двух distinct adult Sims с canonical Positive relationship и общим household;
- candidate/pair/request work bounded, а canonical SimId order enforced at runtime and save/compaction boundaries;
- policy emits typed `BirthRequest` without creating a child or allocating an ID;
- population boundary allocates collision-safe monotonic `SimId`, constructs deterministic newborn defaults and delegates atomic parent-aware lifecycle/genealogy mutation;
- apply-time eligibility, population/household limits, cooldown and bounded successful-birth ledger are enforced before mutation;
- save/compaction retain additive birth config/ledger, reject oversized or semantically invalid cooldown state and preserve legacy checksum compatibility.

## Final evidence

Executed on the repository host:

- `cargo fmt --all -- --check` — passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed.
- `cargo test --workspace` — passed: app 10, performance 4, persistence 63, simulation 111, navigation 18, autonomy 14, presentation 5, world 3, integration/doc-tests without failures.
- Default headless smoke — passed: tick `1728015`, replay hash `4934821821064291360`, replay digest `9440468563749438768`.
- Bounded performance smoke `--active 16 --near-background 16 --background 64 --years 10 --ticks 20 --assert` — passed with 0 invariant violations.

## Changed surfaces

- `crates/simulation/src/policy.rs` — birth config, bounded intent generation, canonical-order guard and cooldown lookup.
- `crates/simulation/src/population.rs` — `BirthRequest`, canonical allocator/newborn construction, apply-time eligibility and typed outcomes.
- `crates/simulation/src/types.rs` — additive birth config/ledger persistence and canonical SimId-order helper.
- `crates/persistence/src/save.rs` and `crates/persistence/src/compacted.rs` — additive continuation, checksum compatibility and semantic birth-ledger validation.
- `crates/simulation/src/test_modules/policy.rs`, `crates/persistence/src/test_modules/save.rs`, `crates/persistence/src/test_modules/compaction.rs` — deterministic, atomicity, ordering and malformed-artifact regressions.
- `docs/dev/tasks/TASK-036.md`, `docs/dev/roadmap.md`, `docs/PROJECT_MAP.md` — workflow and evidence history.

## Residual-risk disposition

- Default activation, production-scale SLA/memory/latency, concurrent writers, storage/power-loss matrix and GUI authority remain unverified or unsupported.
- Fertility randomness, pregnancy, genetics, adoption, household formation, inheritance and death/estate coupling remain explicitly out of scope.
- These risks are assigned to [TASK-040](TASK-040.md), pending `spec/ready`; TASK-036 makes no claim beyond the bounded opt-in slice and executed evidence above.

## Review findings

`CHANGES REQUESTED`.

1. **P1 — fresh allocator does not exclude lifecycle-only IDs.** `next_sim_id_candidate` includes `context.lifecycle.records` when calculating the high-water mark, but collision-checks only `world.sims` (`crates/simulation/src/population.rs:254-267`). A restored/retired record can occupy the selected candidate when `next_sim_id` points at that ID; the subsequent birth then reaches lifecycle duplicate/conflict instead of providing a collision-safe fresh ID. Required: validate the candidate against active Sims and lifecycle records (and add max/exhaustion coverage).

2. **P1 — birth generation and generic plan use different candidate bounds/order.** `build_autonomous_birth_requests` sorts and truncates by `autonomous_birth.max_parent_candidates` (`crates/simulation/src/policy.rs:215-227`), but the scheduler validates those requests against `build_autonomous_policy_plan`, which takes the raw `world.sims` prefix using `autonomous_policy.max_candidates_per_stage` (`crates/simulation/src/policy.rs:327, 492-505`). A valid birth pair can therefore be generated and then rejected as `CandidateNotInPlan`, including when the two configured budgets differ or world vector order is not SimId order. Required: share one bounded canonical birth plan/eligibility boundary and prove configured-boundary equality.

3. **P1 — apply-time BirthRequest does not revalidate policy eligibility.** Population application checks pair shape, active existence, common household, capacity and population bound (`crates/simulation/src/population.rs:436-480`), but not lifecycle adult stage, positive relationship, or cooldown. A queued/persisted request can execute after a parent becomes ineligible, and a manually queued request can bypass the birth policy entirely. Required: revalidate the canonical birth contract at the mutation boundary, with atomic no-mutation regressions for stage/relationship/cooldown changes between enqueue and apply.

4. **P2 — cooldown scans all population ledgers and counts failed requests.** Closed by corrective impl: cooldown now uses bounded persisted `autonomous_birth_last` and only successful births update it.

## Corrective implementation

- `next_sim_id_candidate` now rejects both active and lifecycle-record collisions.
- Birth candidate generation and generic policy validation share explicit SimId ordering and the effective minimum candidate budget.
- `BirthRequest` apply revalidates adult stage, positive relationship, cooldown and bounded successful-pair ledger before mutation; only successful births advance cooldown.
- `autonomous_birth_last` is additive/defaulted and retained through save/compaction; compile check passed with `cargo check --workspace --all-targets`.
- Tests were not changed or run during corrective impl; repeat `test` and `review` are required.

## Second corrective implementation

- Added `has_canonical_sim_order` and runtime guard; planners refuse non-canonical world ordering instead of making representation-dependent decisions.
- Save and compaction reject unsorted Sims and validate cooldown ledger endpoints against active/lifecycle IDs plus non-future ticks.
- `cargo check --workspace --all-targets` passed. Repeat test is required; tests were not changed or run in this corrective impl.

## Repeat review result

`CHANGES REQUESTED`.

5. **P1 — candidate planning still scans and sorts the full runtime population.** `build_autonomous_birth_requests` collects every eligible `world.sims` entry before sorting/truncating (`crates/simulation/src/policy.rs:216-232`), and the shared generic plan similarly collects all active IDs before sorting/truncating (`crates/simulation/src/policy.rs:158-180`). This violates the declared bounded candidate search for large populations even though the final vectors are capped. Required: use an owner-provided bounded SimId-ordered iterator/index or establish a bounded canonical ordering boundary without a full population scan.

6. **P2 — persisted `autonomous_birth_last` has no save/compaction capacity validation.** Closed by second corrective impl/test: save and compaction now reject ledgers above the 4,096-entry bound, with focused regressions.

## Second repeat review result

`CHANGES REQUESTED`.

7. **P1 — bounded prefix is not a canonical SimId ordering boundary.** The planners now call `.take(budget)` before sorting (`crates/simulation/src/policy.rs:158-180, 216-232`). This bounds work, but if `WorldState.sims` is represented in a different vector order, lower SimIds outside the prefix are excluded and equal logical populations can produce different parent decisions. No owner invariant or validation establishes that `WorldState.sims` is already globally SimId-sorted. Required: provide a bounded canonical SimId index/iterator or establish and validate the vector-order invariant; add a reordered-large-population regression.

8. **P2 — cooldown ledger semantic endpoints are not validated on restore.** Save/compaction now validate only entry count; they do not verify that each `RelationshipKey` refers to known active/lifecycle Sims or that its tick is within the valid timeline. A malformed but bounded artifact can occupy cooldown capacity or suppress a future pair for unrelated IDs. Required: validate ledger key endpoints/ticks before restore and add malformed-key/tick regressions.

## Final repeat review result

`APPROVED`.

The canonical SimId-order invariant is now enforced at the planner boundary and rejected by save/compaction validation; malformed cooldown keys, unknown endpoints, future ticks and oversized ledgers are rejected before restore. Focused and workspace test evidence covers the corrective paths. Remaining residuals are default-disabled activation, production-scale SLA/fairness, concurrent writers, GUI authority and broader fertility/household/death semantics explicitly out of scope.
