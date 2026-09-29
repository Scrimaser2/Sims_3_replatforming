---
id: TASK-019
title: "Economy и Ownership"
status: done
current_step: done
step_status: completed
updated: 2026-08-23
---

# Цель

Ввести bounded deterministic household economy: money, income, expenses, ownership и acquisition/disposal.

## Scope

Canonical account/resource owner, typed transactions, object ownership, affordability/failed purchase, semantic income/expense events и persistence/compaction representation.

## Out of scope

Macro-economy, prices market simulation, trading AI, networking и speculative accounting abstractions.

## Зависимости

TASK-017, TASK-018, TASK-013/014.

## Acceptance

- transaction has deterministic ordering, explicit owner and terminal failure;
- no negative/duplicated balances unless explicit rule;
- ownership references remain valid across household changes and save/load;
- repeated event delivery is idempotent or rejected visibly;
- active/background semantic work produces equivalent canonical accounting result.

## Verification / risks

Ledger/property tests, failure injection and persistence round-trip. Security/abuse review is required if external inputs ever control transactions.

## Verified baseline

- `HouseholdId` is the only existing household identity; TASK-017 adds a shared home-lot reference, not money, inventory or property shares.
- TASK-018 owns deterministic careers, assignments, schedules and typed terminal work effects, but deliberately has no wage/economy consumer. Economy must consume canonical work transitions without changing work ownership.
- `WorldObject` currently owns stable `ObjectId` and object kind/topology references; it has no ownership field. `DistrictLayout` owns static lots/buildings and does not represent household property rights.
- `SavePayload`/`CompactedSnapshot` already provide versioned, validated persistence boundaries. Existing save/replay/compaction schemas and deterministic ordering are compatibility-sensitive.
- No external transaction API, network input, market, inventory or multi-process accounting boundary exists. This task stays in simulation/persistence semantics and does not introduce one.

## Spec contract

### Ownership and module boundaries

1. `simulation` is the canonical owner of household accounts, economic transaction state, ownership references and transition application. `autonomy` may read affordability/ownership facts but does not mutate the ledger. `world` remains owner of object identity and topology. `persistence` owns encoding, migration, validation and compact/materialize wiring. `app` owns deterministic fixtures and orchestration only.
2. The account owner is `HouseholdId`; Sims do not receive independent balances in this task. A household transfer is a future explicit operation, not an implicit side effect of Sim or household changes.
3. Ownership is a bounded `ObjectId -> HouseholdId` reference set. Every referenced object must exist in the restored world; one object has at most one owner. Property ownership does not imply residence, and a home-lot reference does not imply ownership.

### Canonical money and transaction semantics

1. Money is an integer minor-unit value; no floating-point arithmetic, implicit rounding or locale-dependent formatting is allowed. Balances and transaction amounts are non-negative; debits fail atomically when funds are insufficient or arithmetic would overflow.
2. A transaction has a stable `TransactionId`, `Tick`, explicit `HouseholdId`, typed direction (`Income`/`Expense`), positive amount, semantic source and terminal outcome. Canonical application order is `(tick, transaction_id)` using stable map/set ordering; callers cannot depend on insertion order.
3. Delivery uses a stable idempotency key for semantic events. Re-delivery of an already-applied key is a visible idempotent result (no second balance/ownership mutation); conflicting reuse of a key is a typed rejection. Failed transactions do not mutate balance, ownership or applied-event state.
4. Acquisition is one atomic domain operation: validate object/owner/amount, apply expense, then publish ownership; any failure leaves both account and ownership unchanged. Disposal/transfer is explicit and never infers a refund or sale price.
5. Work income is a consumer of the existing canonical work transition/effect key. Active and background processing must converge on the same economic event key and result; the economy must not infer wages from wall-clock cadence or duplicate a completed work transition.

### Boundedness and validation

- Account, ownership, transaction/idempotency and retained-event collections require named capacities and deterministic overflow failures; no unbounded transaction log is introduced for MVP.
- Validation rejects duplicate account/ownership/transaction IDs, unknown households/Sims/objects, non-positive amounts, invalid source references, ownership references to missing objects and inconsistent balance/transaction state.
- Household deletion/merge is out of this task unless an explicit typed lifecycle operation is added; silent orphan accounts or owned objects are forbidden. Existing household validation remains authoritative.

### Persistence and replay compatibility

1. Economy state is additive in `SimulationContextSnapshot` and `CompactedSnapshot`, with defaults representing an empty economy for legacy payloads. Existing save/replay/compacted schema versions remain unchanged unless implementation proves an incompatible wire shape; any bump requires a separate migration decision.
2. Save and compact validation must check stable IDs, household/object references, capacities, duplicate idempotency keys and canonical ownership/account invariants before restore/materialization.
3. Economy records participate in canonical replay digest ordering. Legacy payloads with no economy fields decode to empty economy and must retain their previous simulation behavior; no fabricated income/expense events are created during migration.

## Scope ledger

| Boundary | In scope | Explicitly deferred |
| --- | --- | --- |
| Household account and bounded ledger | integer balances, typed income/expense, deterministic/idempotent application | banks, credit, interest, taxation |
| Object ownership | one household owner, acquisition/disposal/transfer validation | market valuation, landlord/tenant, co-ownership |
| Work handoff | canonical completion-to-income consumer | labor market, employer simulation, wage negotiation |
| Runtime cadence | active/background equivalence for canonical events | real-time UI, network delivery, concurrent writers |
| Persistence | additive save/compaction/replay representation and validation | cloud/database adapter, arbitrary legacy artifacts |
| Security | typed validation at domain boundary | untrusted external API/authentication/abuse controls |

## Acceptance additions

- Two equal-seed runs with the same ordered economic inputs produce identical balances, ownership and replay digest.
- Insufficient funds, overflow, duplicate/conflicting event, unknown owner/object and invalid transfer are terminal typed outcomes with no partial mutation.
- Replaying the same income/expense or acquisition event does not change state twice; a conflicting payload using the same idempotency key is rejected visibly.
- Save/load and compact/materialize preserve balances, ownership, applied-event state and next transaction identity; legacy payloads without economy state restore an empty economy.
- A work completion processed through Active and Background paths yields one equal income result and no duplicate transaction.

## Verification plan

- deterministic ledger/property tests for ordering, non-negative balances, overflow and idempotency;
- acquisition/disposal/transfer tests with unknown references, duplicate ownership and atomic failure injection;
- active/background equivalence test driven by the existing work transition/effect boundary;
- save/load, compact/materialize, legacy-default and replay-digest regressions;
- full workspace quality workflow after implementation; no external/security claims without an actual external input boundary.

## Residual risks after spec

- Wage values and work-to-income mapping remain product decisions to encode as deterministic definitions, not inferred from current work schedules.
- Household merge/split, death/aging, inheritance, inventory consumption and market pricing remain future ownership/lifecycle tasks.
- Persistence compatibility is bounded by current schema fixtures; broad real-world legacy artifacts remain unverified.
- Concurrent transaction writers, network delivery and external economic inputs remain out of scope.

## Final result and operational boundary

TASK-019 реализовала bounded deterministic economy для household-owned accounts и object ownership без расширения в market simulation. `simulation::economy` владеет integer `Money`, explicit accounts, ordered/idempotent transactions, atomic acquisition/disposal/transfer, persisted ledger-wide transaction IDs и configured work-income settlement через общий `advance_work_system` path. Active/Background completion использует один canonical work transition key и не создаёт повторный income event.

Persistence boundary additive: economy state входит в `SimulationContextSnapshot` и `CompactedSnapshot`, legacy payloads без economy fields получают empty state, а populated `failed_events`/`work_income` проходят deterministic pair-list/map validation и save/compaction roundtrip. Unknown references, zero amounts, duplicate/conflicting events, invalid work sources и capacity violations отклоняются до restore/materialization.

Quality evidence: fmt check, Clippy с `--workspace --all-targets --all-features -- -D warnings`, полный workspace test/doc-test suite; simulation 55 и persistence 43 unit tests. Корректирующие циклы закрыли JSON map-key compatibility, explicit-account invariant, Active/Background handoff, collision-safe auto IDs, failure-cause persistence и compact synthetic-context validation.

Residual risks: wage tables/product balancing, household merge/split/death/inheritance, inventory consumption, market/landlord semantics, untrusted external inputs and concurrent transaction writers remain future scope. No bank/credit/tax/network/distributed accounting guarantee is implied.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-23 | Проверены Household/WorldObject/Work/Persistence boundaries; зафиксированы household-owned integer ledger, typed/idempotent transactions, atomic acquisition, work income handoff, bounded validation, additive persistence/replay compatibility, Scope Ledger и verification plan. Product code и tests не изменялись |
| impl | - [x] | completed | 2026-08-23 | Добавлены `simulation::economy` с bounded household accounts, integer money, typed/idempotent transactions, atomic ownership operations и work-completion income handoff; `SimulationContextSnapshot`/`CompactedSnapshot` получили additive economy state и persistence validation. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; тесты не изменялись и не запускались по контракту impl |
| test | - [x] | completed | 2026-08-23 | Добавлены economy regressions: simulation 4/4 для ledger/idempotency, atomic failure, ownership и work-income handoff; persistence 2/2 для save/compaction и legacy default. Исправлен обнаруженный JSON-key дефект через deterministic pair-list codec с duplicate-key rejection. `cargo test --workspace` прошёл: simulation 53, persistence 42, остальные crates/doc-tests без failures, код 0 |
| review | - [ ] | in_progress | 2026-08-23 | CHANGES REQUESTED: work-income API не подключён к `advance_work_system`; `apply_transaction` создаёт account неявно через default balance; economy validation не проверяет двустороннюю transaction/event consistency и source/key/work references; повторный `open_account` возвращает неподходящий `DuplicateTransaction` |
| quality | - [x] | completed | 2026-08-23 | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` и `cargo test --workspace` прошли; simulation 55, persistence 43, durable storage и doc-tests включены в evidence |
| docs | - [x] | completed | 2026-08-23 | Зафиксированы final implementation/evidence, corrective history, persistence compatibility, operational ownership boundary и residual product/lifecycle risks; roadmap и PROJECT_MAP актуализированы |
| done | - [x] | completed | 2026-08-23 | TASK-019 закрыта после review, quality и docs; остаточные wage/product, lifecycle, inventory/market, external-input и concurrent-caller risks переданы в TASK-030 |

### Corrective cycle

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| impl (corrective) | - [x] | completed | 2026-08-23 | Добавлены explicit `UnknownAccount`/`DuplicateAccount`, configured work-income settlement в `advance_work_system`, failed-event marker и двусторонняя transaction/event/source/work validation. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; тесты ожидают повторного запуска |
| test (corrective) | - [x] | completed | 2026-08-23 | Focused simulation economy 5/5 и persistence economy 2/2 прошли; добавлена regression на одноразовый configured work-income settlement через `advance_work_system`. Полный workspace test/doc-test suite прошёл: simulation 54, persistence 42, код 0 |
| review (corrective) | - [ ] | in_progress | 2026-08-23 | CHANGES REQUESTED: automatic settlement derives global `EconomicTransactionId` directly from `ScheduleId`, allowing collisions with external transactions; settlement errors are collapsed into `InvalidWorkCompletion` instead of preserving the typed failure cause |
| impl (corrective 2) | - [x] | completed | 2026-08-23 | Добавлен persisted ledger-wide `next_transaction_id` allocator для auto-settlement; settlement сохраняет mapped typed failure code вместо схлопывания ошибок. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; тесты ожидают повторного запуска |
| test (corrective 2) | - [x] | completed | 2026-08-23 | Simulation economy 6/6 и persistence economy 2/2 прошли; regressions подтверждают collision-safe auto transaction allocator и сохранение typed `UnknownAccount` failure. Полный workspace test/doc-test suite прошёл: simulation 55, persistence 42, код 0 |
| review (corrective 3) | - [ ] | in_progress | 2026-08-23 | CHANGES REQUESTED: populated `failed_events` still uses `EconomicEventKey` as a JSON map key without pair-list codec; populated failure-ledger persistence is unverified and expected to fail encoding |
| impl (corrective 3) | - [x] | completed | 2026-08-23 | Добавлен deterministic pair-list codec для populated `failed_events` с duplicate-key rejection. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; нужен persistence roundtrip test |
| test (corrective 3) | - [x] | completed | 2026-08-23 | Persistence economy 3/3 и simulation economy 6/6 прошли; populated `failed_events` и `work_income` подтверждены save/compaction roundtrip. Полный workspace test/doc-test suite прошёл: simulation 55, persistence 43, код 0 |
| review (corrective 4) | - [x] | completed | 2026-08-23 | Review approved after corrective cycles: persisted failure/source and work-income validation, complete typed settlement mapping, collision-safe transaction allocator and populated compact roundtrip are covered; residual product/lifecycle/external-input scope remains explicit |
| impl (corrective 4) | - [x] | completed | 2026-08-23 | Добавлены validation persisted work-failure keys и work-income definitions; failure mapping расширен для `OutOfOrder` и transaction capacity. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; тесты ожидают обновления fixture и запуска |
| test (corrective 4) | - [ ] | in_progress | 2026-08-23 | Focused persistence test обнаружил `InvalidSnapshot("invalid compacted economy state")`: synthetic compact validation не переносит `work_definitions` в context перед economy validation. Исправление требует corrective impl; workspace test не продолжен после focused failure |
| impl (corrective 5) | - [x] | completed | 2026-08-23 | `validate_compacted` теперь переносит `work_definitions`, `work_schedules` и `applied_work_transitions` в synthetic context перед economy validation. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; ожидается повторный test |
| test (corrective 5) | - [x] | completed | 2026-08-23 | Persistence economy 3/3 и simulation economy 6/6 прошли; populated work-income и failure-ledger compact roundtrip подтверждены. Полный workspace test/doc-test suite прошёл: simulation 55, persistence 43, код 0 |
| review (final) | - [x] | completed | 2026-08-23 | Без новых code findings; corrective allocator, failure codec, semantic validation и Active/Background work settlement согласованы с acceptance. Ожидается quality |
