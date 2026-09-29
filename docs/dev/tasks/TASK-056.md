---
id: TASK-056
title: "Terminal Household Lifecycle"
status: done
current_step: done
step_status: completed
updated: 2026-08-26
---

# Цель

Определить canonical fate empty/terminal households после supported departure, cohabitation или death так, чтобы home/account/object references не становились dangling и assets не уничтожались молча.

## Основание и verified baseline

- Household split/move transitions атомарны, но estate policy ограничена household-retention и не задаёт общий empty-household lifecycle.
- Lifecycle retirement отклоняет некоторые sole-member economy cases; economy владеет accounts/objects, persistence валидирует cross-owner references.

## Task-local contract

- Зафиксировать supported dispositions для last-member leave, last-member death и empty household (retain, explicit dissolution или typed unsupported).
- Любая supported disposition атомарна между household/home/economy/estate references; unsupported cases non-mutating and observable.
- Не вводить implicit asset deletion, generalized inheritance, co-ownership или landlord/tenant semantics.

## Spec result — 2026-08-26

### Verified current behavior and gap

- `simulation::household` derives membership from `Sim.household`; an empty household is structurally representable and `validate_households` permits it. `household_homes` is a separate structural reference and is not an economy account or object-ownership transfer mechanism.
- `simulation::lifecycle::retire_sim` removes the active Sim and prunes runtime state atomically, but rejects a sole-member retirement when the household has an account or owned objects. It does not remove the household or its home reference, and it has no explicit empty-household disposition.
- `simulation::estate::plan_estate` selects the first remaining same-household Sim as beneficiary and currently classifies a sole-member household with an account, owned object **or home reference** as `SoleMemberEconomy`. `apply_estate` only supports `RetainHouseholdAssets` and requires a beneficiary, so last-member death with only a structural home is currently rejected through an over-broad sole-member path.
- `simulation::economy` owns `HouseholdId` accounts and `ObjectId -> HouseholdId` ownership. Existing validation rejects dangling household/object owners; no canonical transfer or deletion operation exists.
- TASK-055 split semantics always retain at least one source member, so its supported cohabitation path cannot create an empty source household. A full-household departure/move is not an existing supported event and must not be inferred here.

### Decisions

1. **Empty-by-move.** No current event may move the last source member. Any future last-member departure or full-household move is `UnsupportedTransition`/typed unsupported in this task; no partial membership, home or economy mutation occurs.
2. **Empty-by-death without economy ownership.** Support deterministic `RetainEmptyHousehold` for a last-member death when the household has no account and no owned objects. Retain the existing household ID and structural home reference (if present); retire the Sim through lifecycle owner. This is preservation, not inheritance or asset transfer.
3. **Sole-member account/object references.** Keep `SoleMemberEconomy` as an explicit rejected disposition until a separate economy/estate transfer policy exists. `retire_sim` must continue to reject before mutation, and the caller must surface a typed non-mutating outcome; neither account/object deletion nor reassignment is allowed.
4. **Non-empty death.** Preserve existing `RetainHouseholdAssets` only when a live same-household beneficiary exists and all current estate/work/lifecycle preconditions pass. The last-member path must not fabricate a beneficiary; `RetainEmptyHousehold` is the only supported no-beneficiary disposition in this slice.
5. **Structural home versus economy.** A `household_homes` entry alone is not an economy ownership reference. Estate planning/validation must distinguish a retained empty home reference from accounts and object ownership; dangling home references remain invalid. No home-lot deletion or transfer is introduced.
6. **Atomic canonical boundary.** Add the smallest named household/estate transition boundary needed to apply an explicitly planned empty-household disposition. Validate lifecycle identity, household membership, home reference, account/object ownership, work schedules, estate decision identity and all existing bounds before mutation. On rejection, world, household homes, economy, lifecycle, estate and ledgers remain unchanged except typed failure bookkeeping.
7. **Persistence/replay.** Extend estate disposition/decision state additively with default-compatible serialization. Save/load and compact/materialize preserve a supported retained-empty-household result and reject dangling household/home/account/object/estate references before restore. Reapplying the same decision is idempotent; conflicting decisions are rejected.
8. **Explicit non-claims.** No implicit asset deletion, generalized inheritance, account/object transfer, co-ownership, landlord/tenant law, household merge, empty-household garbage collection, mortality scheduling, fertility, default runtime activation, GUI authority or concurrent/distributed writer guarantee is defined here.

## Ownership and Scope Ledger

| Surface | Canonical owner | In scope | Evidence required | Explicit non-claim |
| --- | --- | --- | --- | --- |
| Membership/empty household | `simulation::household` + population | preserve or explicitly classify empty structural household | empty-by-death and unsupported last-member move matrix | generalized household GC/merge |
| Death/lifecycle | `simulation::lifecycle` | atomic last-member retirement handoff | active→historical and no-mutation rejection | mortality scheduling/law |
| Estate disposition | `simulation::estate` | `RetainEmptyHousehold`, beneficiary retention, typed sole-member economy rejection | deterministic plan/apply/idempotency | generalized inheritance |
| Economy references | `simulation::economy` | detect account/object owners and preserve them | account/object unchanged on supported/rejected paths | implicit transfer/deletion |
| Home/topology | `simulation::household` + caller topology | retain valid structural home, reject dangling/unknown home | save/compact validation and no-mutation stale cases | property rights/home transfer |
| Persistence | `persistence` | additive estate decision compatibility and reference validation | save/restore and compact/materialize continuation | durable/concurrent/distributed guarantee |

## Acceptance / verification plan

- Build a matrix for non-empty death, last-member death with no home, last-member death with a valid home only, last-member death with account/object references, and unsupported last-member move.
- Verify supported `RetainEmptyHousehold` preserves household ID/home and performs exactly one lifecycle retirement with no asset deletion or fabricated beneficiary; verify unsupported economy references return typed failure before any mutation.
- Verify malformed/dangling household homes, unknown account/object owners, active-work/pending-income conflicts and conflicting estate decisions are rejected atomically.
- Verify identical decision reapplication is idempotent and equal-seed save/restore plus compact/materialize continuation preserves world, lifecycle, household homes, estate decisions, economy ownership/accounts and provenance.
- Verify `TASK-055` cohabitation split remains source-nonempty and does not regress into empty-household behavior; any future full departure remains explicitly unsupported.
- Add an opt-in headless terminal-household smoke that reports retained-empty versus unsupported-economy dispositions separately; default runtime remains unchanged.

## Residual risks intentionally preserved

This task does not select a mortality scheduler or death timing, reconstruct historical household ownership, define inheritance beneficiaries beyond an existing same-household member, or prove production-scale, GUI, concurrent/distributed or durable-crash behavior. Empty-household retention intentionally leaves lifecycle cleanup/garbage collection for a later explicit decision.

## Implementation result — 2026-08-26

- `simulation::estate` now exposes `RetainEmptyHousehold` and plans it for a last-member death when no account or object ownership references the household. The planned decision has no fabricated beneficiary.
- `apply_estate` accepts the retained-empty disposition and delegates retirement to `simulation::lifecycle`, preserving the household and any valid structural home reference. Existing account/object sole-member cases remain rejected and non-mutating through the typed lifecycle error path.
- Estate persistence validation and compacted-snapshot validation accept retained-empty decisions only when the household is active-member-free, beneficiary-free and free of account/object ownership. Structural `household_homes` entries remain allowed and are not treated as economy ownership.
- Verification for this impl stage: `cargo fmt --all -- --check` passed; `cargo check --workspace --all-targets` passed. Tests were not changed or run; behavioral verification is deferred to the explicit `test` stage.

## Review result — 2026-08-26 — CHANGES REQUESTED

- **[P1] Runtime estate apply does not reject dangling home references atomically** — `simulation::estate::apply_estate` validates the planned disposition and delegates directly to `retire_sim`, but never validates `context.household_homes` with `validate_households` before mutation. If the runtime context contains a home entry for an unknown household, the estate apply can retire the Sim and record lifecycle/estate state even though the household topology is already dangling; persistence validation detects the malformed state only afterward. This violates the task-local atomic rejection requirement for malformed household homes. Correction: perform the owning household/home validation before `retire_sim`, and add a non-mutating regression for a dangling home entry.
- Review evidence: full workspace tests and fmt check passed, but they do not exercise this runtime dangling-home rejection path. No code fixes were made during review.

## Implementation correction — 2026-08-26

- `apply_estate` now performs `validate_households(world, &context.household_homes, None)` before checking/applying the estate decision and before calling `retire_sim`. Invalid household/home topology returns typed `EstateApplyError::InvalidHouseholdState` without lifecycle, world or estate mutation.
- Verification for this correction: `cargo fmt --all -- --check` passed; `cargo check --workspace --all-targets` passed. Tests are deferred to the explicit `test` stage.

## Review correction result — 2026-08-26 — APPROVED

- The P1 finding is resolved: `apply_estate` validates household/home topology before idempotency lookup, planning or lifecycle mutation and returns `EstateApplyError::InvalidHouseholdState` on invalid references.
- Regression `estate_rejects_dangling_home_before_mutation` confirms typed rejection, unchanged world/context and no trace event. Focused and full workspace tests pass.
- No additional confirmed findings. Review did not modify code.

## Documentation result — 2026-08-26

- Final implementation surface: `crates/simulation/src/estate.rs` adds supported `RetainEmptyHousehold`, preserves structural homes, rejects sole-member economy references through existing lifecycle policy, and performs pre-mutation household/home validation with typed `InvalidHouseholdState`.
- Persistence surface: `crates/persistence/src/compacted.rs` and save validation preserve retained-empty decisions and reject invalid active-member, beneficiary or account/object references. No schema-version or dependency change was introduced.
- Test surface: simulation estate coverage is 5/5 and persistence estate coverage is 3/3; the added dangling-home regression proves no world/context/trace mutation on rejection. Full workspace tests, doc-tests, fmt, check, Clippy and both headless quality smokes passed.
- Explicitly unverified or out of scope: full-household move/last-member departure remains unsupported; no account/object transfer or deletion, inheritance policy, household garbage collection, mortality scheduling, GUI authority, production-scale, concurrent/distributed writer or durable-crash guarantee is claimed. Runtime lot existence beyond the available `known_lots` validation boundary remains owned by persistence/topology callers.

## Ownership, scope и non-claims

Structural owner — simulation household/population; lifecycle/estate и economy сохраняют свои owners; persistence только validates/serializes. Dependencies: TASK-019, TASK-035, TASK-037, TASK-044, TASK-055.

## Acceptance / verification

- Matrix covers empty-by-move, empty-by-death, retained assets and unsupported references with typed results.
- Save/restore and compact/materialize reject dangling state and preserve supported disposition.
- Repeated application is idempotent; equal-seed integrated evidence shows no silent asset loss.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-26 | Code-first проверены household membership/empty-state representation, lifecycle retirement, estate planning/apply, economy account/object ownership, home references, persistence validation и TASK-055 split boundary. Зафиксированы `RetainEmptyHousehold` для last-member death без economy ownership, typed unsupported для last-member move и sole-member account/object references, structural home distinction, atomicity, additive continuation и explicit non-claims; product code и tests не изменялись. Следующий явный переход — impl |
| impl | - [x] | completed | 2026-08-26 | После review P1 correction: `apply_estate` выполняет pre-mutation `validate_households` и возвращает typed `InvalidHouseholdState` для dangling household/home references. `cargo fmt --all -- --check` и `cargo check --workspace --all-targets` прошли; тесты не изменялись и не запускались. Следующий явный переход — test |
| test | - [x] | completed | 2026-08-26 | После impl correction добавлен regression `estate_rejects_dangling_home_before_mutation`: typed rejection, unchanged world/context и empty trace. Simulation estate: 5/5; persistence estate: 3/3; полный `cargo test --workspace` прошёл (simulation 122, persistence 71, app 45, autonomy 14, navigation 18, world 3, presentation 8, asset-adapter 3, integration и doc-tests без ошибок); `cargo fmt --all -- --check` прошёл. Следующий явный переход — review |
| review | - [x] | completed | 2026-08-26 | APPROVED после correction: pre-mutation `validate_households` и typed `InvalidHouseholdState` подтверждены regression `estate_rejects_dangling_home_before_mutation`; world/context/trace остаются без изменений при rejection. Дополнительных подтверждённых findings нет. Следующий явный переход — quality |
| quality | - [x] | completed | 2026-08-26 | Repository quality workflow прошёл: `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace`, default headless и `--death-estate-risk` smoke. Workspace suites: app 45, performance 9, persistence 71, simulation 122, navigation 18, autonomy 14, presentation 8, world 3, asset-adapter 3; integrations и doc-tests без ошибок. Default headless: tick 1728015, replay hash 4934821821064291360, digest 3058953503623088730. Death-estate smoke: applied/idempotent retention, deceased SimId(1), beneficiary SimId(2), active 1, historical 1, economy 25. Следующий явный переход — docs |
| docs | - [x] | completed | 2026-08-26 | Зафиксированы final implementation/test/review/quality surfaces, exact evidence и residual non-claims; task/roadmap/project map синхронизированы. Следующий явный переход — done |
| done | - [x] | completed | 2026-08-26 | TASK-056 закрыта: supported `RetainEmptyHousehold` для last-member death без account/object ownership, structural-home preservation, typed runtime rejection для dangling household/home и sole-member economy cases, persistence/compaction validation, regression и полный quality evidence завершены. Mortality scheduling, full-household move, inheritance/transfer, GC, GUI, production-scale и concurrency guarantees остаются explicit non-claims |
