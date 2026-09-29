---
id: TASK-042
title: "Autonomous Household Progression"
status: done
current_step: done
step_status: completed
updated: 2026-08-25
---

# Цель

Связать развившиеся relationships с autonomous household split/formation/move decisions, чтобы изменение household composition стало следствием истории мира, а не synthetic cohabitation precondition.

# Основание и verified baseline

- `TASK-035` реализовал canonical split/home transition boundary с topology epoch validation и atomic membership update, но `TASK-038` не доказывает autonomous household transition.
- Membership canonical через `Sim.household`; home references находятся в `SimulationContext.household_homes`; economy accounts/objects принадлежат household и не переносятся implicit.
- `simulation::population` уже владеет `SplitHousehold`/move events и typed failure outcomes; policy не должна мутировать `WorldState`, economy или topology напрямую.

# Target contract

- Explicit household policy выбирает bounded eligible relationship/household case из canonical state и формирует deterministic request.
- Commit проходит через существующий population/topology boundary с precondition и commit-time validation, atomic no-partial-transition и typed unsupported result.
- Source membership, destination household/home, topology epoch и economy ownership явно определены; no fake merge, co-ownership, tenancy или implicit balance/object transfer.
- Repeated requests are idempotent/conflict-safe; save/compaction/replay preserve household/home state and validate all references.
- Default runtime remains unchanged until an explicit fixture/rollout decision.

# Scope / out of scope

В scope: один минимальный supported progression path (например bounded split + destination home), policy provenance, interaction with relationship eligibility, persistence and continuation evidence.

Вне scope: general household merge, adoption, marriage law, tenancy/landlord market, inheritance transfer, economy redesign, GUI authority и population balancing controller.

# Ownership и зависимости

Policy ownership — app/autonomy; household membership and transition — `simulation::population`/household/topology owners; economy remains household-owned. Dependencies: TASK-017, TASK-019, TASK-034/041, TASK-035.

# Acceptance / verification

- Не seeded cohabitation: deterministic fixture получает eligible relationship from social progression и выполняет один supported household transition.
- Unloaded/stale topology, invalid membership, capacity, duplicate/conflicting request paths не мутируют частично.
- Continuous vs save/load continuation, canonical SimId ordering и provenance совпадают; economy accounts/objects не изменяются неявно.
- Focused and workspace quality evidence фиксирует unsupported paths отдельно.

# Verified current behavior

- `crates/app/src/relationship_policy.rs` produces deterministic relationship history and causal interaction reports, but is explicitly local/same-lot and has no household mutation path.
- `crates/simulation/src/household.rs::split_household` is the canonical atomic transition. It requires sorted non-empty `member_ids`, leaves at least one source member, a fresh destination household, known destination lot, matching topology epoch, capacity bounds, valid household state and valid economy state before mutation.
- `crates/simulation/src/population.rs` owns the durable `PopulationEventKind::SplitHousehold` queue, deterministic event ordering, deduplication/conflict handling, typed failure mapping and save/compaction-visible ledgers.
- `crates/simulation/src/policy.rs` has a bounded `Household` stage and accepts `SplitHousehold` requests, but its generic plan currently exposes active SimIds rather than relationship-qualified household candidates; no autonomous household request builder is wired.
- `crates/persistence` preserves pending household split events and validates Sim/household/home references during save and compaction. Existing tests do not prove a relationship-caused split followed by continuous/save-load continuation.
- Economy validation checks references and transaction consistency but does not require every household to have an account. Existing split semantics do not transfer accounts or objects implicitly; the new policy must preserve this behavior explicitly.

## Selected supported transition

The minimal supported path is a bounded **one-member household split caused by an eligible positive relationship**:

1. Inspect canonical Sim order and consider at most `max_candidates_per_stage` live Sims.
2. Select a pair of live Sims in the same source household with canonical positive `RelationshipDisposition`, distinct IDs and at least one other source member.
3. Select the higher `SimId` as the sole member moving to a fresh destination household. Select the lowest known, currently unassigned `LotId` as destination home; if no such lot exists, produce no request.
4. Allocate a fresh destination `HouseholdId` through the existing population/event identity boundary and enqueue one `SplitHousehold` request at the current tick.
5. Commit only through `process_due_events` and `split_household`; no policy-side mutation of `WorldState`, household homes, economy accounts/objects, topology or relationships.

The path is opt-in through existing autonomous policy configuration. Default runtime remains unchanged. No account, object, balance, co-ownership, tenancy or source-home transfer is performed by this task.

# Spec decisions

1. **One member, one split, one step.** Multi-member and repeated cascade behavior are deferred.
2. **Relationship eligibility is positive and same-household.** Request generation requires canonical positive disposition; commit-time validation remains authoritative.
3. **Destination selection is deterministic and topology-bound.** Use the lowest unassigned known lot and next fresh household ID; missing lots, stale epoch, occupied destination, capacity and invalid references produce no-request or typed failure outcomes.
4. **Economy is preservation-only.** Source accounts/objects remain with the source household. The destination receives no implicit account, object, balance or transfer ledger.
5. **Existing owners remain canonical.** Policy emits `AutonomousPolicyRequest`; population owns event identity, deduplication, commit, failure and persistence.
6. **Opt-in and deterministic continuation.** The default autonomous policy stays disabled. Equal-seed runs and save/load continuation must produce equal request/provenance/state outcomes.

# Scope Ledger

| Surface | Canonical owner | Supported contract | Evidence | Explicit non-claim |
| --- | --- | --- | --- | --- |
| Relationship eligibility | app relationship policy + simulation social state | positive same-household pair, canonical order, bounded scan | equal-seed report; negative/neutral/unknown rejection | no new social semantics or cross-lot planner |
| Household request | app/autonomy policy stage | one higher-ID member, fresh household, lowest unassigned known lot, current epoch | request shape, idempotency/conflict and no-mutation tests | no direct world/economy/topology mutation |
| Population commit | simulation population/household | existing `SplitHousehold` atomic commit and typed failures | applied transition, stale/unloaded/capacity/membership failures | no merge, adoption, tenancy or unrestricted planner |
| Persistence/continuation | persistence save/compaction + replay | pending/applied event, homes/membership and provenance survive roundtrip | continuous vs save/load equal state/report | no schema migration or account/object transfer |

# Acceptance additions

- Enabled fixture starts from a relationship progression outcome rather than a cohabitation-only precondition; report identifies pair, selected member, source/destination household, destination home, topology epoch and event ID.
- Equal-seed repeats and save/load continuation preserve household membership/home mappings, event provenance and economy account/object ownership.
- Negative cases prove no partial mutation for neutral/unknown relationship, source-only household, duplicate/conflict, occupied/unloaded/stale destination, invalid membership and capacity exhaustion.
- The default policy-disabled path remains unchanged.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-25 | Verified relationship, household/population, topology, persistence and economy boundaries. Selected one opt-in bounded positive same-household relationship → one-member split → deterministic known-home transition; defined ownership, no-mutation, idempotency, continuation, provenance, Scope Ledger and residual non-claims. Product code/tests unchanged; next transition requires explicit impl approval |
| impl | - [x] | completed | 2026-08-25 | Corrective impl runs existing relationship policy/coordinator first, then bounded simulation social Greet progression until positive disposition; no relationship state is pre-seeded. The causal interaction ID is carried into the household report/headless output before split. `cargo fmt --all -- --check` and `cargo check -p replatform-app --all-targets` passed; repeat tests deferred |
| test | - [x] | completed | 2026-08-25 | Repeat corrective test 2 asserts causal social interaction provenance and positive disposition in the executable fixture. `cargo fmt --all -- --check` passed; focused `cargo test -p replatform-app household_policy` passed 7/7; `cargo test --workspace` passed all workspace unit/integration/doc tests (app 27, performance 6, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3); headless `--household-risk` smoke passed with `relationship_interaction=Some(InteractionId(101))`, queued event 0, 2 households and destination member SimId(2) |
| review | - [x] | completed | 2026-08-25 | APPROVED. Rechecked executable opt-in runtime path, no pre-seeded relationship, causal social progression provenance, positive-disposition gate, commit-time occupied-home rejection, atomic duplicate-home behavior, default-disabled boundary and reported test/smoke evidence. No new important/critical findings |

## Repeat review finding — 2026-08-25

1. **P1 — the opt-in fixture still bypasses social progression.** `crates/app/src/household_policy.rs:194-200` directly inserts a positive `RelationshipState`, and `run_autonomous_household_scenario` immediately builds the split request at line 203. The task acceptance explicitly requires a deterministic fixture to obtain relationship eligibility from the existing social progression, not a pre-seeded relationship/cohabitation precondition. Required: run the existing relationship policy/coordinator path first, assert its causal completion/provenance, then invoke household policy from the resulting state; add a regression proving the split is absent before social progression and present after it.

## Review findings — 2026-08-25

1. **P1 — the implemented policy has no production/fixture runtime caller.** `crates/app/src/household_policy.rs:133-160` is only referenced by `crates/app/src/test_modules/household_policy.rs`; the scheduler path (`advance_autonomous_policy_system`) never builds a household request, and existing opt-in headless/autonomous-century fixtures do not enable or invoke this app adapter. Relationships cannot cause a household transition in an executable application scenario; only direct test/API invocation can do so. Required: wire the selected opt-in fixture/runtime boundary to call the adapter before the population phase, with default policy behavior unchanged, and add an observable end-to-end regression.

2. **P1 — destination-home uniqueness is checked only during request generation, not commit.** `crates/app/src/household_policy.rs:98-106` selects an unassigned lot, but `crates/simulation/src/household.rs:148-187` accepts any known lot and inserts it without checking whether another household already owns that home. A second queued/conflicting split or topology/state change between request and commit can therefore assign the same lot to multiple households while returning success. Required: enforce destination-home uniqueness at the canonical population/household commit boundary and add a duplicate-home negative test proving no partial mutation.

## Финальный результат

TASK-042 реализует один bounded opt-in progression path: existing social progression формирует positive same-household relationship, household policy выбирает higher `SimId`, создаёт fresh destination household, назначает lowest currently unassigned known lot и ставит `SplitHousehold` через существующий autonomous policy/population boundary. Commit остаётся у `simulation::household`/`population`; destination-home uniqueness проверяется на commit boundary с typed `OccupiedHomeLot` failure. Economy accounts, objects, balances, topology и source home не переносятся implicit.

Изменённые product surfaces:

- `crates/app/src/household_policy.rs` — bounded request builder, policy adapter и explicit headless fixture с existing coordinator/simulation-owned social progression;
- `crates/app/src/lib.rs` — app re-export;
- `crates/app/src/bin/headless.rs` — explicit `--household-risk` opt-in boundary; default headless path unchanged;
- `crates/simulation/src/household.rs` и `crates/simulation/src/population.rs` — commit-time occupied-home invariant и typed failure mapping;
- `crates/app/src/test_modules/household_policy.rs` — deterministic, negative, persistence-continuation, runtime-provenance и duplicate-home regressions.

Verified quality evidence:

- `cargo fmt --all -- --check`;
- `cargo check --workspace --all-targets`;
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`;
- `cargo test --workspace`: app 27, performance 6, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3, integration/doc-tests без failures;
- default `replatform-headless`: tick `1728015`, replay hash `4934821180526127122`, replay digest `3058953503623088730`;
- opt-in `replatform-headless --household-risk`: `relationship_interaction=Some(InteractionId(101))`, queued event 0, 2 households, destination member `SimId(2)`.

Residual risks and explicit non-claims: production-scale/SLA and memory characterization, GUI authority, concurrent writers, cross-lot navigation, broader household/generational/death/estate semantics and broader gameplay balance remain unverified, deferred or unsupported. Git metadata audit is unavailable because this workspace has no Git repository metadata. No additional product code was changed during the docs stage.
| quality | - [x] | completed | 2026-08-25 | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, and `cargo clippy --workspace --all-targets --all-features -- -D warnings` passed. `cargo test --workspace` passed: app 27, performance 6, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3, integration/doc-tests without failures. Default headless smoke passed with tick `1728015`, replay hash `4934821180526127122`, replay digest `3058953503623088730`; household-risk smoke passed with `relationship_interaction=Some(InteractionId(101))`, queued event 0, 2 households and destination member SimId(2). Production-scale, GUI, concurrency, cross-lot and broader balance remain residual/unverified |
| docs | - [x] | completed | 2026-08-25 | Final result, changed product surfaces, canonical ownership, exact quality/runtime evidence and residual risks are recorded above. No product code changed during docs; next explicit transition is done |
| done | - [x] | completed | 2026-08-25 | Full `spec → impl → test → review → quality → docs → done` workflow completed. Bounded opt-in relationship-progression household split, commit-time home uniqueness, provenance, persistence continuation and quality evidence are complete; production-scale, GUI, concurrency, cross-lot and broader balance remain explicit residual risks |
