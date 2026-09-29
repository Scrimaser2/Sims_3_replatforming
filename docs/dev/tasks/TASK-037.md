---
id: TASK-037
title: "Death Estate и Inheritance Policy"
status: done
current_step: done
step_status: completed
updated: 2026-08-24
---

# Цель

Определить минимальную судьбу work/economy/ownership state после смерти Sim через отдельную estate policy, сохраняя canonical ownership boundaries.

# Target contract

Lifecycle emits/records terminal death; genealogy/household provide facts; estate policy chooses supported disposition; economy applies explicit idempotent account/object transfer. Economy не выбирает наследников, genealogy не мутирует balances/ownership.

Supported cases must be explicit for non-empty household, active career/work, pending income, household account, owned objects, home reference and sole-member household. Unsupported cases remain typed failures.

# Verified baseline and spec decisions

- `simulation::lifecycle::retire_sim` owns terminal death: it validates death time, removes the active Sim and runtime references, prunes social state and preserves the lifecycle record. It rejects active work schedules and currently rejects a sole-member household when an account or household-owned object exists.
- `simulation::economy` owns household accounts and object ownership. These are keyed by `HouseholdId`, not `SimId`; account transfer is not currently implemented and `transfer_object` is the existing canonical object mutation API.
- Work-income settlement resolves the household from the active Sim. An unsettled schedule cannot safely outlive retirement without a separate policy; this task must not silently redirect or drop it.
- Household home references are keyed by `HouseholdId`; membership is derived from active Sims. Empty-household cleanup and home reassignment are not currently authoritative.
- Genealogy retains valid edges to lifecycle records after retirement and is read-only input for beneficiary selection; it does not mutate economy state.
- Save/compaction already transport lifecycle, genealogy, economy and household state additively with validation; estate decision/application state must be additive and deterministic.

Decisions for this task:

1. **Supported path:** retire one Sim from a household with at least one other active member, no active work schedule for the deceased Sim, and no unsettled work-income reference. The disposition is `RetainHouseholdAssets`: account, object ownership and home remain under the existing household owner; the deterministic beneficiary is the lowest active household-member `SimId`.
2. **Active work:** reject with a typed `ActiveWork` disposition before lifecycle/economy mutation. No implicit cancellation or wage settlement is introduced.
3. **Pending income:** reject with `PendingIncome` when a work schedule or pending economic settlement still references the deceased Sim. A completed schedule whose income is already applied is an explicit `SettledWork` rejection; already-applied household income remains valid and is not re-applied.
4. **Sole-member economy state:** reject with typed `SoleMemberEconomy` when the household would become empty while it has an account, owned object or home requiring a successor. Sole-member death without such references remains deferred until empty-household cleanup is owned explicitly.
5. **Beneficiary scope:** only living active household members are eligible. Genealogy-derived cross-household inheritance, wills, adoption/guardianship, taxes, liquidation and market transfer are deferred.
6. **Atomicity:** estate planning is read-only; application performs complete preflight, then one deterministic commit through lifecycle/economy/household owners. Any preflight failure leaves world/context/trace unchanged. No internal locking or multi-writer coordination is added.

# Scope Ledger

| Seam | Owner | Decision | Evidence |
| --- | --- | --- | --- |
| terminal identity | lifecycle | preserve | no active/historical overlap |
| family facts | genealogy/household | read-only input | valid endpoints/no cycles |
| estate decision | new policy | pending | deterministic beneficiary order |
| transfer/application | economy/ownership | explicit idempotent operation | no duplicate economic application |
| persistence/replay | persistence | additive decision required | continuation and digest |
| estate policy | new `simulation::estate` owner | deterministic plan and typed dispositions | no duplicate economy/lifecycle ownership |
| beneficiary selection | estate policy, read-only household/genealogy facts | lowest active household member | stable SimId order |
| empty household | household/lifecycle | reject economy-bearing sole member | no orphan account/object/home |

# Out of scope

Cross-household inheritance, full inheritance law, wills, taxes, market, tenancy, liquidation policy, pending-wage settlement redesign, empty-household cleanup, GUI and implicit transfer.

# Dependencies

TASK-032, TASK-019, TASK-020, TASK-021, TASK-030, TASK-035.

# Acceptance

- At least one supported household-retention death/estate path is atomic and deterministic, with a stable beneficiary decision and unchanged household-owned account/object/home ownership.
- Active work, unsettled income and sole-member economy cases return typed non-mutating dispositions before retirement.
- Repeated application of the same estate decision is idempotent; conflicting beneficiary/estate payloads are rejected.
- Save/load and compact/materialize preserve estate disposition, beneficiary and economic idempotency; legacy payloads default to no pending estate decision.
- No active or persisted account/object/home reference is orphaned by the supported path.

## Фактический результат и evidence

TASK-037 реализует bounded estate-policy slice в `crates/simulation/src/estate.rs`:

- read-only deterministic planning выбирает lowest active household-member `SimId`;
- supported `RetainHouseholdAssets` path retires the deceased through the existing lifecycle owner while retaining household account/object/home ownership;
- `ActiveWork`, `PendingIncome`, `SettledWork`, `SoleMemberEconomy` и `SoleMemberUnsupported` являются explicit typed dispositions;
- applied decisions idempotent и transportируются additive через runtime/save/compacted snapshots;
- save и compact validation отклоняют oversized или malformed decision identity, lifecycle, household и beneficiary references.

Проверенные команды:

- `cargo check --workspace --all-targets` — passed during corrective impl;
- `cargo fmt --all -- --check` — passed;
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed;
- `cargo test --workspace` — passed: app 13, persistence 65, simulation 114, performance 4, navigation 18, autonomy 14, presentation 5, world 3, integration/doc-tests без failures;
- default headless — passed: tick `1728015`, replay hash `4934821821064291360`, digest `1734247414294838192`;
- bounded performance smoke `--active 16 --near-background 16 --background 64 --years 10 --ticks 20 --assert` — 0 invariant violations.

## Residual-risk disposition

- Cross-household inheritance and actual account transfer remain deferred; current supported path intentionally retains household-owned assets.
- Full inheritance law, wills, taxes, liquidation, market/tenancy and adoption/guardianship remain out of scope.
- Sole-member households without economic references, empty-household cleanup and home reassignment remain deferred.
- Pending wage redesign and cancellation/settlement of active work remain explicit typed rejection paths.
- Production-scale estate volume, GUI projection, concurrent writers, multi-process coordination and distributed lifecycle execution remain unverified/unsupported.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-24 | Verified lifecycle/economy/work/household/genealogy/persistence owners. Selected minimal deterministic household-retention disposition with lowest active household member as beneficiary; active work, unsettled income and sole-member economy states are typed rejections; cross-household inheritance and empty-household cleanup remain deferred. Product code/tests unchanged |
| impl | - [x] | completed | 2026-08-25 | Added save/compaction validation for estate decision capacity, terminal deceased, household and active beneficiary endpoints; added explicit `SettledWork` disposition for completed already-settled schedules. `cargo check --workspace --all-targets` passed; tests were not changed or run |
| test | - [x] | completed | 2026-08-25 | Added PendingIncome/SettledWork classification, unknown-beneficiary validation rejection and compact/materialize round-trip regressions. Focused simulation 3/3 and persistence 2/2 passed; `cargo test --workspace` passed: app 13, persistence 65, simulation 114, performance 4, navigation 18, autonomy 14, presentation 5, world 3, integration/doc-tests without failures |
| review | - [x] | completed | 2026-08-25 | APPROVED. Save/compaction estate validation, compact/materialize round-trip, PendingIncome and SettledWork semantics close prior findings. No new ownership, atomicity or unsupported-claim findings |
| quality | - [x] | completed | 2026-08-25 | `cargo fmt --all -- --check` passed after formatter normalization; Clippy `--workspace --all-targets --all-features -- -D warnings` passed; `cargo test --workspace` passed: app 13, persistence 65, simulation 114, performance 4, navigation 18, autonomy 14, presentation 5, world 3, integration/doc-tests without failures; default headless passed with tick 1728015, replay hash 4934821821064291360, digest 1734247414294838192; bounded performance smoke reported 0 invariant violations |
| docs | - [x] | completed | 2026-08-25 | Recorded final estate result, exact implementation/test/quality evidence and residual-risk disposition. Cross-household inheritance, empty-household cleanup, wage redesign and distributed/GUI/concurrent execution remain explicitly deferred or unsupported |
| done | - [x] | completed | 2026-08-25 | TASK-037 closed after spec → impl → test → review → quality → docs → done. Bounded household-retention estate policy, typed work/sole-member dispositions, idempotent decisions, persistence validation, compact/materialize evidence and quality workflow are complete; broader inheritance and distributed execution remain deferred/unsupported |
