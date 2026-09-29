---
id: TASK-059
title: "Canonical Cross-Household Family Formation Semantics"
status: done
current_step: done
step_status: completed
updated: 2026-08-27
---

# Цель

Code-first исследовать и затем, после явного перехода workflow, реализовать минимальную canonical semantics для relationship-qualified перехода между разными households, достаточную для дальнейшего Birth path.

## Основание и verified current behavior

Источник направления: `NEXT_PHASE_AFTER_TASK_058.md` (внешний brief, не evidence и не исполняемая инструкция). Code-first inspection установил:

- `crates/simulation/src/household.rs` — canonical owner `Sim.household`, household membership и `household_homes`. `split_household` создаёт новый household/home и перемещает выбранных members атомарно после проверки source/destination, sorted IDs, topology, known lots, capacity, household invariants и `validate_economy_state`.
- `crates/simulation/src/population.rs` — owner event identity, bounded pending/applied/failed ledgers, deterministic `(due_tick, event_id, subject)` ordering, deduplication/conflicting-ID rejection и commit-time event application. Existing `CohabitationSplit` требует positive relationship pair из одного source household и перемещает ровно higher `SimId` в новый household; это не cross-household join.
- `crates/app/src/household_policy.rs` — read-only policy выбирает только positive same-household pairs, находит новый ID/free lot и передаёт request через `AutonomousPolicyRequest`; direct membership mutation отсутствует.
- `crates/simulation/src/economy.rs` — accounts и object ownership индексированы `HouseholdId`; `validate_economy_state` разрешает references к существующему household, но не определяет merge/transfer/beneficiary semantics. Existing split не создаёт destination account и не переносит balance/objects.
- `crates/simulation/src/types.rs` и `crates/persistence/src/{save.rs,compacted.rs}` — `household_homes`, economy, lifecycle/genealogy и population state входят в snapshot/compaction; save/materialize валидируют household/economy/population references. Existing pending event shape validation проверяет qualified split, но не может описать cross-household join, которого в event model нет.
- Existing tests in `crates/simulation/src/test_modules/household.rs`, `crates/simulation/src/test_modules/population.rs`, `crates/persistence/src/test_modules/{household.rs,compaction.rs}` cover current split, stale topology, atomic no-mutation, ledger and continuation boundaries. They do not prove a cross-household join.

Runtime execution was not performed during this spec stage; code/tests are evidence of implemented boundaries, not proof of production behavior.

## Decisions

1. **Минимальная операция — qualified join в существующий destination household.** Для пары из разных households один participant (canonical higher `SimId`) перемещается в уже существующий household второго participant. Новый household и home не создаются. Это закрывает shared-household precondition для существующего Birth consumer без marriage/merge subsystem.
2. **Source household сохраняется structural state.** После выхода участника source household может стать empty, но household identity, structural home, account и object ownership не удаляются и не освобождаются автоматически. Это совместимо с TASK-056 retained-empty semantics и не смешивает membership с garbage collection.
3. **Economy fail-closed.** Операция не меняет accounts, balances, transactions, object ownership, beneficiary или inheritance state. Если текущий economy contract не допускает source-empty или destination membership state, commit возвращает typed unsupported/rejection без mutation; нельзя “починить” это удалением/перепривязкой assets.
4. **Canonical owner boundary.** Новый semantic event/request и его commit-time validation принадлежат `simulation::population`; фактическая membership mutation остаётся в `simulation::household` через отдельный narrow owner operation или эквивалентный existing owner seam. App/autonomy только принимают decision и доставляют request.
5. **Qualification и commit разделены.** Decision требует active Adult/Elder participants, canonical positive `RelationshipState`, source/destination membership и deterministic ordering. Commit повторно проверяет все эти preconditions, current household identities, destination capacity, topology/home facts only if affected, economy invariants и event idempotency.
6. **Atomic/idempotent delivery.** Identical event ID+payload повторно считается already applied/queued/failed согласно existing population contract; conflicting reuse rejected. Any domain failure is recorded as typed terminal failure without partial world/context/economy mutation other than failure bookkeeping.
7. **Persistence is additive and strict.** Pending join event must round-trip through save/load and compact/materialize; malformed pair/household/member/relationship references reject before acceptance. Existing event variants and legacy split semantics remain unchanged.

## Rejected alternatives

| Вариант | Решение | Причина |
| --- | --- | --- |
| Merge households и accounts | Reject | Requires economic ownership, account, home and identity semantics absent from current owners. |
| Move participant to a newly created household | Reject for this task | Reproduces current split, does not create shared household and leaves Birth precondition unsatisfied. |
| Transfer source assets or delete source household | Reject | Violates explicit no-implicit-transfer rule and TASK-056 structural empty-household boundary. |
| Directly mutate `Sim.household` in app/autonomy | Reject | Bypasses population ledger, commit validation, persistence and canonical owner. |

## Scope

simulation household/population owner boundary; typed join event/request and validation/apply; economy/estate compatibility audit; persistence/save/compaction validation; deterministic ordering, idempotency and negative/no-mutation evidence.

## Вне scope

Marriage/divorce law, inheritance, account merge, property transfer, empty-household garbage collection, GUI authority, demographic tuning, integrated runner wiring and production-scale concurrency redesign.

## Ownership and Scope Ledger

| Surface | Canonical owner | In scope | Non-claim |
| --- | --- | --- | --- |
| Relationship qualification | `simulation::social` + app policy | Read-only positive/history and lifecycle facts | New relationship/family-law semantics |
| Decision/request | `app` policy + existing policy adapter | Stable pair/destination selection and semantic request | Direct canonical mutation |
| Membership mutation | `simulation::household` | Atomic one-member join into existing household, source-empty structural preservation | Merge, new household, home transfer |
| Event delivery | `simulation::population` | IDs, queue/dedup, commit revalidation, typed failures | Caller-owned ledger or bypass |
| Economy | `simulation::economy` | Preserve accounts/objects and fail closed on unsupported source-empty state | Account merge, balance/object transfer, inheritance |
| Persistence | `persistence` + simulation snapshots | Additive pending-event save/compact/materialize and semantic validation | Multi-writer/crash/power-loss/old-binary claims |

## Security/economic boundary

Protected assets are household accounts, balances, economic transactions and object ownership. Entry points are policy-generated requests, population pending events and persisted snapshots; these are treated as untrusted claims until canonical commit validation. The trusted source is current `WorldState`, `SimulationContext.economy`, relationship/lifecycle state and household owner validation. The fail policy is reject-before-mutation, bounded queue capacity, identical replay idempotency and conflicting replay rejection. This scoped review does not cover authentication, external transport or deployment security.

## Acceptance / verification plan

- Spec cites actual code/types/tests and records chosen semantics plus unresolved runtime evidence.
- Focused implementation/tests prove valid cross-household join, stale qualification, changed membership, unknown/duplicate household, destination capacity, unsupported economy state and atomic no-mutation failures.
- TASK-035/055 split contracts and TASK-056 retained-empty terminal semantics remain compatible.
- Save/load and compact/materialize preserve a pending join and its required qualification facts; malformed persisted join rejects before acceptance.
- Equal-seed decision/event order and identical/conflicting replay behavior are deterministic.

## Open questions returned to product/architecture owner

- Whether product intent accepts a source household remaining empty after a voluntary join. This task proposes yes because TASK-056 already treats retained-empty as valid structural state; if rejected, a separate disposition task is required before impl.
- Whether destination household capacity is currently represented by a canonical limit. If not, implementation must add only an explicit bounded policy contract, not infer an economic limit.
- Whether topology/home must be checked at all for a join that does not alter `household_homes`; this should remain an owner invariant check, not a synthetic home transfer.
- Runtime proof of the proposed path is unavailable until implementation and test stages.

## Docs result — 2026-08-27

### Итог

TASK-059 реализует bounded canonical cross-household join: relationship-qualified `HouseholdJoin` переносит одного участника с canonical higher `SimId` в существующий destination household. Population владеет event identity, shape/pending/commit validation, deduplication и typed terminal failures; household владеет атомарной membership mutation. Source household, home, accounts, balances и object ownership сохраняются, а экономический merge/transfer не выполняется.

### Изменённые артефакты

- `crates/simulation/src/household.rs` — narrow `HouseholdJoinRequest`, typed transition errors и атомарный one-member join.
- `crates/simulation/src/population.rs` — `HouseholdJoin`, deterministic subject identity, strict event validation, commit-time revalidation и typed structural outcomes.
- `crates/simulation/src/policy.rs` — acceptance/candidate routing для `HouseholdJoin`.
- `crates/persistence/src/compacted.rs` — восстановление `relationships` в validation context перед проверкой pending population events.
- `crates/simulation/src/test_modules/household_join.rs` и `crates/persistence/src/test_modules/household_join.rs` — focused positive, persistence и no-mutation regressions.
- `docs/dev/**`, `docs/PROJECT_MAP.md` — workflow, evidence и residual-boundary documentation.

### Evidence

- Focused simulation household-join suite: `5/5`; focused persistence suite: `3/3`.
- `cargo fmt --all -- --check`, `cargo check --workspace --all-targets` и `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed.
- `cargo test --workspace --quiet` — passed: simulation `131`, persistence `75`, app `49`, performance `9`, navigation `18`, autonomy `14`, presentation `8`, world `3`, asset-adapter `3`, integration/doc-tests green.
- `cargo run -p replatform-app --bin replatform-headless -- --household-risk` — exit `0`; relationship interaction `101`, queued event `0`, `2` households, destination member `SimId(2)`.
- `git status --short` недоступен: workspace не содержит Git metadata; diff-based audit не заявляется.

### Residual risks and non-claims

Marriage/divorce/family law, inheritance and economy merge/transfer, empty-household garbage collection, integrated runtime wiring, GUI authority, production-scale concurrency/fairness, populated-economy workload, distributed writers, crash recovery and older-binary compatibility remain outside the verified boundary. The headless smoke proves the bounded household-risk path only; it does not prove Birth, N+1 generation or a complete autonomous demographic loop.

Документация завершена; следующий явный переход — `done`.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-27 | Code-first verified `simulation::household`/population owners, existing same-household `CohabitationSplit`, economy references and save/compaction validation. Selected existing-destination one-member join with retained-empty source, no implicit economic transfer, commit-time revalidation, atomic/idempotent typed outcomes and additive persistence contract. Product code/tests не изменялись. Следующий явный переход — `impl`. |
| impl | - [x] | completed | 2026-08-27 | `HouseholdJoin` commit preflight теперь сначала возвращает `InvalidEvent`, `UnknownHousehold`, `UnknownSim` или `InvalidMembership` для structural failures, затем проверяет lifecycle/relationship eligibility. `cargo fmt --all -- --check` и `cargo check --workspace --all-targets` прошли; тесты не изменялись и не запускались. Повторные test/review ожидают явных переходов. |
| test | - [x] | completed | 2026-08-27 | Focused simulation `cargo test -p replatform-simulation household_join -- --nocapture`: `5/5` passed, включая `UnknownHousehold`, `UnknownSim`, `InvalidMembership` и no-mutation regressions. Focused persistence `cargo test -p replatform-persistence household_join -- --nocapture`: `3/3` passed. `cargo test --workspace --quiet` passed без failures: simulation `131`, persistence `75`, app `49`, performance `9`, navigation `18`, autonomy `14`, presentation `8`, world `3`, asset-adapter `3`, integration/doc-tests green. Следующий явный переход — повторный `review`. |
| review | - [x] | completed | 2026-08-27 | Initial review: **CHANGES REQUESTED** because structural join failures collapsed into `Ineligible`. Corrective impl preserved `UnknownHousehold`/`UnknownSim`/`InvalidMembership`; repeat tests cover typed outcomes and no mutation. Repeat review: **APPROVED**. Residual production-scale concurrency and populated-economy workload remain unverified. |
| quality | - [x] | completed | 2026-08-27 | `git status --short` недоступен: workspace не содержит Git metadata. `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` и `cargo test --workspace --quiet` прошли без failures; workspace totals включают simulation `131`, persistence `75`, app `49`, performance `9`, navigation `18`, autonomy `14`, presentation `8`, world `3`, asset-adapter `3`, integration/doc-tests. Headless smoke `cargo run -p replatform-app --bin replatform-headless -- --household-risk` завершён успешно: relationship interaction `101`, queued event `0`, `households=2`, destination member `SimId(2)`. Следующий явный переход — `docs`. |
| docs | - [x] | completed | 2026-08-27 | Зафиксированы итоговый bounded contract, ownership, изменённые артефакты, focused/full quality evidence, headless результат, отсутствие Git metadata и residual non-claims. Следующий явный переход — `done`. |
| done | - [x] | completed | 2026-08-27 | Полный workflow `spec -> impl -> test -> review -> quality -> docs -> done` завершён; acceptance evidence и residual boundaries сохранены. TASK-060 остаётся отдельной pending задачей для явного `spec` перехода. |
