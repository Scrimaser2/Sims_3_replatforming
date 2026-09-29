---
id: TASK-055
title: "Relationship-Driven Cohabitation"
status: done
current_step: done
step_status: completed
updated: 2026-08-26
---

# Цель

Связать canonical relationship progression с autonomous cohabitation/household transition, чтобы household change возникал из runtime relationship history, а не из seeded structural fixture.

## Основание и verified baseline

- TASK-034/041 доказали bounded relationship progression; TASK-035 доказала household split/formation/move policy boundary.
- `simulation::household` владеет атомарным structural transition; `population` владеет request queue/deduplication.
- Economy accounts, objects и ownership не переносятся автоматически при смене household.

## Task-local contract

- Определить минимальный relationship-qualified cohabitation decision и передать его existing household transition owner.
- Проверить membership, homes, topology epoch, capacity и stale relationship в commit path; failure не оставляет частичных household/economy changes.
- Не добавлять общий household graph, marriage/adoption/family law или implicit economy transfer.

## Spec result — 2026-08-26

### Verified current behavior and gap

- `simulation::social` остаётся canonical owner relationship state: `RelationshipState` хранит affinity/trust/respect/tension, `interaction_count` и `last_interaction`; `relationship_disposition` вычисляет `Positive` по canonical thresholds. `apply_social_interaction` — единственная mutation boundary, а successful interaction попадает в bounded persisted dedup history.
- `app::relationship_policy` выполняет bounded local interaction через `InteractionCoordinator`, который владеет transient participant/reservation/navigation claims и делегирует social mutation в simulation. Политика default-disabled, ограничена canonical ordering, local participants, pair budget и cooldown.
- `app::household_policy::build_autonomous_household_split_request` уже выбирает same-household positive pair, проверяет live Adult/Elder eligibility, source size, free known lot и topology epoch, затем queue-ит существующий `SplitHousehold`. `simulation::population` и `simulation::household` владеют event identity, validation и atomic membership/home mutation.
- Текущий `SplitHousehold` не несёт relationship qualification, поэтому queued request после relationship regression не может отличить relationship-caused cohabitation от обычного explicit split и не делает commit-time stale relationship check. Existing TASK-035 explicit split semantics должны остаться совместимыми.
- Economy accounts и object ownership индексированы `HouseholdId`; household split не должен фабриковать destination account или переносить source balance/object ownership.

### Decisions

1. **One bounded cohabitation slice.** A relationship-qualified transition is one `SplitHousehold`: a positive canonical pair from the same source household selects the higher `SimId` as the member moving to a new household/home. No merge, empty-household creation or implicit partner/family inference.
2. **Qualification is canonical and observable.** The autonomous builder requires `RelationshipDisposition::Positive`, an existing relationship history with a successful interaction timestamp, same-household membership, live policy eligibility and current topology/capacity facts. The scenario must start with an empty relationship and reach `Positive` through runtime social interactions; a seeded structural household fixture is not acceptance evidence.
3. **Reuse the existing event owner.** Extend `SplitHousehold` with additive optional relationship qualification metadata (canonical pair, and the minimum observed relationship tick if needed by the implementation) rather than creating a second cohabitation graph or duplicating household mutation. Legacy split events without qualification metadata retain TASK-035 explicit-split semantics; autonomous cohabitation events carry it.
4. **Commit-time relationship revalidation.** Before `split_household` can mutate `WorldState` or `household_homes`, population delivery must revalidate qualified pair identity, source membership, current `Positive` disposition, live member eligibility, destination household/home, topology epoch and all existing household/economy invariants. A stale/non-positive relationship returns a typed deterministic ineligible/rejected outcome and leaves canonical world, relationship, household, economy and event state unchanged except failed-event bookkeeping.
5. **Atomicity and idempotency.** Candidate selection remains read-only; population owns event IDs, semantic deduplication and one atomic transition. Duplicate identical delivery is idempotent, conflicting event reuse is rejected, and capacity/unknown-member/household/lot/topology/economy failures remain typed and non-mutating.
6. **Persistence and replay.** Optional qualification fields use additive default-compatible serialization. Save/load and compact/materialize preserve pending qualified split continuation and the relationship state required for revalidation; restored equal-seed/checkpoint branches compare relationship, household/home, population provenance, economy ownership/accounts and invariants.
7. **Explicit non-claims.** This task does not define marriage, adoption, kinship, family law, co-ownership, landlord/tenant rules, economy transfer, fertility, mortality, cross-lot social travel, default activation, GUI authority or concurrent/distributed writer behavior.

## Ownership and Scope Ledger

| Surface | Canonical owner | In scope | Evidence required | Explicit non-claim |
| --- | --- | --- | --- | --- |
| Relationship qualification | `simulation::social` | read-only positive/history facts and commit revalidation input | runtime interaction progression and stale regression | new relationship graph or family inference |
| Cohabitation decision | `app::household_policy` | deterministic bounded pair/member/home selection and request metadata | non-seeded progression queues supported split | direct canonical household/economy mutation |
| Membership/home transition | `simulation::household` | reuse atomic split owner and existing validation | valid transition and no-mutation failures | merge/co-ownership/home law |
| Event delivery | `simulation::population` | additive qualified split metadata, typed revalidation, deduplication | duplicate/conflict/capacity/stale cases | second event ledger or caller-owned IDs |
| Economy | `simulation::economy` | pre/post invariant and ownership-preservation evidence | accounts/objects unchanged on split and rejection | implicit transfer or destination account creation |
| Persistence/replay | `persistence` + simulation snapshots | additive continuation of pending qualified split | save/load and compact/materialize equality | durable/concurrent/distributed guarantees |

## Acceptance / verification plan

- Start with two same-household Adult/Elder Sims and no relationship entry; execute the existing runtime relationship policy until canonical interaction history reaches `Positive`, then build, queue and apply exactly one qualified split.
- Verify deterministic `SimId` ordering, selected member, destination household/home and event provenance across equal-seed runs; repeat after save/restore and compact/materialize at the queued-event boundary.
- Revalidate stale relationship, changed membership, dead/ineligible member, occupied/unknown home, stale topology, destination/capacity and invalid economy state before mutation; assert typed failure plus unchanged world, household homes, relationship state, accounts, ownership and pending/applied ledgers apart from terminal failed-event bookkeeping.
- Verify identical event replay is idempotent and conflicting event identity is rejected; preserve legacy unqualified `SplitHousehold` behavior from TASK-035.
- Add characterization counters that separate relationship starvation/no-positive progression from household transition rejection, rather than treating a missing transition as one undifferentiated failure.
- Run focused social/household/population/persistence tests, then the repository quality workflow and an opt-in headless scenario. Default autonomous stages remain disabled.

## Residual risks intentionally preserved

The existing relationship model records bounded aggregate history, not an authoritative semantic log proving who initiated cohabitation or whether a relationship was “seeded”; acceptance therefore requires an empty-start runtime progression fixture, while persisted aggregate fields remain the canonical contract. Production-scale fairness, GUI behavior, concurrent/distributed execution, durable crash recovery and broader family/economy law remain unverified or deferred.

## Implementation result — 2026-08-26

- Added `PopulationEventKind::CohabitationSplit` as a dedicated, additive event variant. It carries the existing atomic split payload plus canonical `RelationshipKey` and observed `relationship_tick`; legacy `SplitHousehold` construction and semantics remain unchanged.
- `app::household_policy` now emits `CohabitationSplit` only when the same-household pair is `Positive` and has a recorded successful interaction timestamp. Selection remains deterministic: canonical candidate order, bounded pair scan, higher `SimId` moves, explicit free lot and topology epoch.
- `simulation::population` now handles qualified cohabitation through the existing `split_household` owner. Before mutation it revalidates canonical pair ordering, pair/member liveness, source membership, current `Positive` disposition, relationship timestamp, household bound, topology and the existing household/economy invariants. Failures return typed `Ineligible`/existing population codes before canonical mutation.
- Policy stage validation and candidate matching accept the new event variant without adding a second registry or direct app-side mutation. Persistence remains serde-compatible for existing events; new qualified events are represented explicitly and validated through the existing event-shape/pending-event boundaries.
- `cargo fmt --all` and `cargo check --workspace --all-targets` pass. Tests and Clippy remain deferred to their explicit workflow stages.

## Test result — 2026-08-26

- Focused `cargo test -p replatform-app household_policy -- --nocapture` passed `9/9`, covering deterministic qualified request selection, runtime queue/apply, save/load continuation, stale lifecycle/relationship rejection, no-mutation economy preservation and the opt-in runtime path.
- Focused `cargo test -p replatform-simulation population -- --nocapture` passed `21/21`, preserving legacy split, population idempotency, topology and typed failure regressions.
- `cargo test --workspace --quiet` passed without failures: app `44`, simulation `120`, persistence `70`, navigation `18`, autonomy `14`, presentation `8`, world `3`, performance `9`, integration tests and doc-tests green.
- Tests were allowed to update existing app fixture expectations for the new qualified event and add the stale-relationship regression; no production code was changed during the test stage.

## Review result — 2026-08-26

**CHANGES REQUESTED.**

1. **P1 — qualified cohabitation can move extra unqualified members.** `CohabitationSplit` checks that the higher relationship participant is included in `member_ids`, but does not require the one-member payload defined by this task (`member_ids == [relationship_pair.1]`). A crafted or malformed queued event can therefore use one positive pair as qualification while moving additional unrelated household members. Required: enforce the exact one-member canonical payload at event shape, pending validation and commit-time apply, and add a no-mutation regression for extra-member rejection. Existing generic `SplitHousehold` must retain its TASK-035 multi-member semantics. No code changes were made during review; corrective impl and repeat test require explicit approval.

## Corrective implementation result — 2026-08-26

- `CohabitationSplit` event shape now requires exactly one sorted moving member and requires it to be the higher `SimId` in `relationship_pair`.
- Pending-event persistence validation applies the same exact payload rule before accepting a qualified cohabitation event.
- Commit-time population apply rejects extra, missing or wrong moving members as typed `Ineligible` before invoking the existing atomic `split_household` owner.
- Generic `SplitHousehold` remains unchanged and continues to support TASK-035 multi-member semantics.
- `cargo fmt --all` and `cargo check --workspace --all-targets` pass. Corrective tests are deferred to the explicit repeat `test` stage.

## Repeat test result — 2026-08-26

- Added `cohabitation_split_rejects_extra_member_without_partial_mutation`; it passes and proves a crafted qualified event is terminally `Ineligible` without changing world, household homes, relationship state or economy.
- Focused `cargo test -p replatform-app household_policy -- --nocapture` passed `10/10`; focused `cargo test -p replatform-simulation population -- --nocapture` passed `21/21`.
- `cargo test --workspace --quiet` passed without failures: app `45`, simulation `120`, persistence `70`, navigation `18`, autonomy `14`, presentation `8`, world `3`, performance `9`, integration tests and doc-tests green.
- Generic `SplitHousehold` multi-member regressions remain green; repeat review is ready.

## Repeat review result — 2026-08-26

**APPROVED.** The corrective implementation enforces the one-member qualified cohabitation payload (`[relationship_pair.1]`) at event shape, pending persistence validation and commit-time apply. The new extra-member regression proves typed `Ineligible` rejection with unchanged world, household homes, relationship state and economy; existing generic multi-member `SplitHousehold` behavior remains green. No new blocking findings. Quality is the next explicit stage.

## Quality result — 2026-08-26

- `git status --short` remains unavailable because this working directory has no accessible Git metadata; no diff-based claim is made.
- `cargo fmt --all -- --check` passed.
- `cargo check --workspace --all-targets` passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` passed after the lint-only test assertion correction (`contains_key`).
- `cargo test --workspace --quiet` passed without failures: app `45`, simulation `120`, persistence `70`, navigation `18`, autonomy `14`, presentation `8`, world `3`, performance `9`, integration tests and doc-tests green.
- `cargo run -p replatform-app --bin replatform-headless -- --household-risk` exited `0` and reported `relationship_interaction=Some(InteractionId(101))`, `queued_event=Some(PopulationEventId(0))`, `households=2`, `destination_members=[SimId(2)]`.
- Quality completed; docs is the next explicit stage.

## Docs result — 2026-08-26

### Итог

TASK-055 реализует bounded relationship-driven cohabitation: runtime social progression формирует canonical `Positive` relationship, household policy создаёт qualified `CohabitationSplit`, а population commit boundary повторно проверяет relationship, liveness, membership, topology, capacity и household/economy invariants перед существующим atomic split owner. Legacy generic `SplitHousehold` semantics сохранены.

### Изменённые артефакты

- `crates/simulation/src/population.rs` — dedicated `CohabitationSplit`, deterministic subject identity, exact one-member shape/persistence/apply validation и stale relationship rejection.
- `crates/simulation/src/policy.rs` — stage acceptance и candidate matching для qualified event.
- `crates/app/src/household_policy.rs` — relationship-history-qualified deterministic request generation.
- `crates/app/src/test_modules/household_policy.rs` — runtime, continuation, stale relationship и extra-member no-mutation regressions; lint-only assertion correction.
- `docs/dev/**`, `docs/PROJECT_MAP.md` — workflow/evidence synchronization.

### Evidence

- Focused app household policy: `10/10`; simulation population: `21/21`.
- `cargo fmt --all -- --check`, `cargo check --workspace --all-targets` и `cargo clippy --workspace --all-targets --all-features -- -D warnings` — pass.
- `cargo test --workspace --quiet` — pass: app `45`, simulation `120`, persistence `70`, navigation `18`, autonomy `14`, presentation `8`, world `3`, performance `9`, integration/doc-tests green.
- `cargo run -p replatform-app --bin replatform-headless -- --household-risk` — exit `0`; relationship interaction `InteractionId(101)`, queued event `0`, `2` households, destination member `SimId(2)`.
- Git metadata unavailable (`git status --short` fails with `not a git repository`); no diff-based claim is made.

### Residual risks

Relationship state remains a bounded aggregate and does not prove semantic origin beyond the empty-start runtime fixture. Merge, marriage/adoption/family law, co-ownership, economy transfer, fertility, mortality, production-scale fairness, GUI authority, concurrent/distributed writers and durable crash recovery remain outside this task.

Документация завершена; следующий явный переход — `done`.

## Ownership, scope и non-claims

Relationship mutation остаётся social owner; household membership/transition — `simulation::household`/population; economy остаётся household-owned; app только orchestrates evidence. Dependencies: TASK-019, TASK-034, TASK-035, TASK-041, TASK-054.

## Acceptance / verification

- Не seeded relationship progression приводит к одному или нескольким supported cohabitation transitions.
- Duplicate/conflict/capacity/stale-topology cases typed and atomic; accounts/objects unchanged unless existing policy says otherwise.
- Equal-seed and checkpoint save/restore continuation compare relationship, household/home, provenance and invariant state.
- Characterization separates relationship starvation from household transition rejection.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-26 | Code-first проверены social owner, relationship mutation/history, household split owner, population delivery, topology/capacity и economy ownership. Зафиксированы runtime-positive qualification, additive qualified `SplitHousehold` metadata, commit-time stale revalidation, atomic/no-mutation failures, legacy split compatibility, continuation evidence и explicit non-claims; product code и tests не изменялись. Следующий явный переход — impl |
| impl | - [x] | completed | 2026-08-26 | Добавлен dedicated `CohabitationSplit` event с canonical relationship pair/tick; household policy строит его только для runtime-observable Positive relationship, population revalidates relationship, liveness, membership, topology/capacity и economy invariants перед existing atomic split owner, а corrective impl ограничивает qualified payload ровно `[relationship_pair.1]` на shape/persistence/apply boundaries. Legacy `SplitHousehold` сохранён. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; repeat tests/Clippy ожидают явных переходов. Следующий явный переход — test |
| test | - [x] | completed | 2026-08-26 | Initial focused app household policy `9/9` and simulation population `21/21` passed; corrective repeat focused app policy `10/10` and population `21/21` pass, including extra-member typed no-mutation rejection. Repeat `cargo test --workspace --quiet` passes with app `45`, simulation `120`, persistence `70`, navigation `18`, autonomy `14`, presentation `8`, world `3`, performance `9` and remaining integration/doc-tests green. Generic multi-member `SplitHousehold` compatibility remains green. Следующий явный переход — repeat review |
| review | - [x] | completed | 2026-08-26 | Initial review: **CHANGES REQUESTED** because qualified `CohabitationSplit` permitted additional moving members. Corrective impl enforced exact `[relationship_pair.1]` payload across shape/persistence/apply; repeat test added typed no-mutation evidence. Repeat review: **APPROVED**; generic multi-member `SplitHousehold` remains compatible. Следующий явный переход — quality |
| quality | - [x] | completed | 2026-08-26 | `cargo fmt --all -- --check`, workspace all-target check, Clippy `-D warnings`, full workspace tests and opt-in `--household-risk` smoke passed. Workspace suites are green (app `45`, simulation `120`, persistence `70`, navigation `18`, autonomy `14`, presentation `8`, world `3`, performance `9`, integration/doc-tests); smoke confirms runtime relationship interaction, queued cohabitation event, 2 households and destination member `SimId(2)`. Git metadata remains unavailable. Следующий явный переход — docs |
| docs | - [x] | completed | 2026-08-26 | Зафиксированы bounded relationship-driven cohabitation contract, `CohabitationSplit`, canonical runtime-positive qualification, commit-time/stale/no-mutation validation, legacy split compatibility, exact quality/headless evidence и residual risks. Следующий явный переход — done |
| done | - [x] | completed | 2026-08-26 | Полный workflow завершён после явного перехода `done`. Relationship-driven cohabitation, qualified `CohabitationSplit`, commit-time revalidation, corrective one-member validation, focused/full tests, review, quality, headless smoke и документация зафиксированы; residual risks сохранены. |

## Закрытие

TASK-055 закрыта после полного workflow. Реализованный bounded cohabitation slice завершён; дальнейшие terminal household lifecycle, mortality и integrated continuation вопросы переданы в TASK-056..058.
