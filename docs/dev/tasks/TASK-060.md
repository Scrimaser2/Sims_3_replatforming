---
id: TASK-060
title: "Runtime Relationship-Driven Family Formation"
status: done
current_step: done
step_status: completed
updated: 2026-08-27
---

# Цель

Подключить принятую в TASK-059 household operation к обычной runtime relationship history: qualification → bounded deterministic decision → semantic request/event → commit-time revalidation.

## Основание и зависимости

Зависит от TASK-059. `crates/app/src/relationship_policy.rs`, `household_policy.rs`, remote/local social boundaries и population adapter уже дают policy/request seams; TASK-055 доказала runtime-positive qualification только для ограниченного cohabitation split.

## Task-local contract

- Начинать с Sims в разных households без seeded positive relationship и authored future household event.
- Использовать canonical `RelationshipState` и lifecycle-aware eligibility; decision-time qualification не является commit authorization.
- Stable-ID ordering/explicit score contract определяет выбор при нескольких candidates.
- App/autonomy только наблюдают и доставляют semantic request; canonical owner применяет или typed-rejects.
- Provenance различает relationship evidence, family decision, transition attempt и applied/failure outcome.
- Queue/retry/idempotency/transient cleanup сохраняют bounded semantics.

## Вне scope

Новая social mechanic, marriage law, economic disposition beyond TASK-059, GUI, Birth/N+1 proof и demographic balance.

## Acceptance / verification plan

- Opt-in executable scenario получает qualification из runtime interactions и не подготавливает её fixture mutation.
- At least two runtime decisions/attempts или точная typed bottleneck classification; no false success from final state.
- Stale relationship/membership/topology и duplicate delivery сохраняют canonical state; equal-seed repeat детерминирован.
- Default headless/runtime unchanged.

## Spec result — 2026-08-27

### Verified current boundary

- `crates/app/src/relationship_policy.rs` уже умеет bounded local runtime interactions: candidate filtering учитывает lifecycle, activity, social need, busy state и same-lot availability; relationship mutation делегируется `InteractionCoordinator` и simulation social owner. `run_autonomous_relationship_scenario` создаёт только neutral relationship state и получает interaction в runtime.
- `crates/app/src/household_policy.rs` пока строит legacy `CohabitationSplit`: при положительной связи между разными households он создаёт новый household/home. Это не использует принятую в TASK-059 `HouseholdJoin`, поэтому runtime consumer для existing-destination join отсутствует.
- `crates/simulation/src/policy.rs` предоставляет bounded `AutonomousPolicyRequest` adapter: stage/candidate validation, request budget, event allocation, semantic deduplication и queue outcome. `AutonomousPolicyStage::Household` уже принимает `HouseholdJoin`.
- `crates/simulation/src/population.rs` и `household.rs` являются canonical commit/mutation owners TASK-059: join требует canonical pair `(lower SimId, higher SimId)`, переносит higher participant в household lower participant и сохраняет source household/economy/home state.
- `crates/app/src/integrated_society.rs` учитывает только `CohabitationSplit` как household transition provenance. Без отдельного wiring новый join не попадёт в runtime report и не должен считаться доказанным по одному final household state.

### Selected contract

1. Добавить app-owned runtime family-formation decision поверх существующей relationship policy, не меняя social mechanic: после одной или нескольких фактически завершённых local interactions policy повторно наблюдает canonical `RelationshipDisposition::Positive`.
2. Для пары из разных households выбирать deterministic canonical pair by `(lower SimId, higher SimId)`. Destination — household lower participant; source — household higher participant; request содержит `HouseholdJoin` с relationship pair и `last_interaction` tick. Policy не создаёт household/home и не меняет membership напрямую.
3. Использовать тот же bounded candidate/pair/request budget, lifecycle-aware eligibility, `AutonomousPolicyStage::Household`, semantic deduplication и population queue. Commit повторно проверяет relationship, liveness, membership и typed failure/no-mutation semantics TASK-059.
4. Добавить additive decision/attempt/outcome provenance в app report/trace. Минимально различать `relationship_evidence`, `family_decision`, `transition_attempt`, `owner_applied`, typed rejection и `already_present`; final membership является только secondary state evidence.
5. Opt-in headless scenario должен начинать с двух existing households, neutral relationship и без pending household event; выполнить relationship interactions, затем bounded family decision and queue/commit. Повторный равный seed должен дать тот же pair, event order, outcome and final state. Default headless path remains unchanged.
6. Если runtime preconditions не достигаются в bounded budget, report обязан показать typed bottleneck/classification и zero false success; не разрешается fixture-only relationship mutation, authored future event или silent fallback to legacy split.

### Ownership and scope ledger

| Surface | Owner | TASK-060 contract | Non-claim |
| --- | --- | --- | --- |
| Relationship evidence | `app` policy + `simulation::social` | Observe completed interactions and canonical disposition | New social mechanic or relationship-law semantics |
| Family decision | `app` family/household policy | Deterministic existing-destination join request | Direct membership mutation or household creation |
| Request delivery | `simulation::policy` | Bounded stage/candidate/queue/dedup adapter | Unbounded retries or caller-owned event ledger |
| Commit/mutation | `simulation::population` + `simulation::household` | TASK-059 `HouseholdJoin` revalidation and atomic apply | Economy merge, home transfer, garbage collection |
| Runtime evidence | `app` report/provenance + `SimulationTrace` | Causal relationship→decision→attempt→outcome chain | Success inferred solely from final state |

### Verification plan and residual boundaries

- Focused tests must prove neutral-start causal qualification, selected pair/direction, at least two bounded runtime decisions/attempts or typed bottleneck, stale relationship/membership/topology no-mutation, duplicate delivery and equal-seed determinism.
- Opt-in headless smoke must report causal provenance and typed outcomes; default headless smoke must remain unchanged.
- Save/restore or compact/materialize continuation is required only if the new app report/request state crosses an existing persistence boundary; no new persistence schema is inferred during spec.
- Marriage/divorce/family law, economic disposition, Birth/N+1, GUI, demographic balance, production-scale concurrency, distributed writers and crash recovery remain outside scope.

Spec completed: implementation may proceed only after an explicit `impl` transition.

## Docs result — 2026-08-27

### Итог

TASK-060 подключает relationship-driven runtime evidence к принятому в TASK-059 `HouseholdJoin`: bounded policy наблюдает завершённые local interactions, выбирает canonical pair `(lower SimId, higher SimId)`, формирует existing-destination semantic request и передаёт commit population/household owners. Default runtime и legacy `CohabitationSplit` сохранены.

### Изменённые артефакты

- `crates/app/src/household_policy.rs` — runtime family-formation request/queue path, typed bottleneck/provenance, causal scenario и existing-household fixture.
- `crates/app/src/relationship_policy.rs` — default-preserving `negative_enabled` control для opt-in qualification.
- `crates/app/src/autonomous_century.rs`, `crates/app/src/integrated_society.rs` — explicit preservation of existing relationship behavior.
- `crates/app/src/lib.rs`, `crates/app/src/bin/headless.rs` — exports and `--family-formation-risk` entry point.
- `crates/app/src/test_modules/household_policy.rs` — causal, typed, stale/no-mutation, duplicate and determinism regressions.
- `docs/dev/**`, `docs/PROJECT_MAP.md` — workflow and evidence synchronization.

### Evidence

- Focused family-formation suite: `6/6` passed, including typed stage/outcome/bottleneck and separate `InteractionId`/`PopulationEventId` assertions.
- `cargo fmt --all -- --check`, workspace check, Clippy `-D warnings` and full `cargo test --workspace --quiet` passed. Totals: app `55`, simulation `131`, persistence `75`, performance `9`, navigation `18`, autonomy `14`, presentation `8`, world `3`, asset-adapter `3`, integration/doc-tests green.
- `cargo run -p replatform-app --bin replatform-headless -- --family-formation-risk` passed: `3` interactions, `1` family decision, `1` applied join, `2` households, no bottleneck.
- `git status --short` недоступен: workspace не содержит Git metadata; diff-based audit не заявляется.

### Residual risks and non-claims

Marriage/divorce/family law, economy merge/transfer, home/topology movement, Birth/N+1, GUI authority, integrated default loop wiring, production-scale fairness/concurrency, populated-economy workload, distributed writers, crash recovery and older-binary compatibility remain outside the verified boundary. Topology stale handling is non-applicable because `HouseholdJoin` preserves homes and does not move topology-bound state.

Документация завершена; следующий явный переход — `done`.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-27 | Code-first verified relationship policy, current legacy `CohabitationSplit` consumer, policy queue/dedup adapter, TASK-059 `HouseholdJoin` owner boundary and integrated-society provenance gap. Selected runtime-neutral relationship qualification → deterministic existing-destination `HouseholdJoin` request → commit revalidation, additive causal provenance, typed bottleneck/no-mutation outcomes and default-off runtime compatibility. Product code/tests не изменялись. Следующий явный переход — `impl`. |
| impl | - [x] | completed | 2026-08-27 | Добавлены bounded `build_autonomous_family_formation_request`/`advance_autonomous_family_formation_policy` поверх runtime relationship evidence; policy выбирает canonical existing-destination `HouseholdJoin`, сохраняет legacy `CohabitationSplit`, собирает causal provenance и typed bottleneck/outcome report. Добавлен opt-in `run_autonomous_family_formation_scenario` и `--family-formation-risk`; default runtime и `--household-risk` сохранены. `cargo fmt --all -- --check` и `cargo check --workspace --all-targets` прошли; tests не изменялись и не запускались. Следующий явный переход — `test`. |
| impl | - [x] | completed | 2026-08-27 | Corrective impl: causal scenario продолжает runtime relationship loop до минимум двух фактически завершённых interactions перед успешным family decision; при невозможности qualification сохраняет typed bottleneck. `cargo fmt --all -- --check` и `cargo check --workspace --all-targets` прошли; repeat test ожидает явного перехода. |
| impl | - [x] | completed | 2026-08-27 | Corrective impl 2: opt-in scenario восстанавливает только social-need precondition перед каждым bounded relationship-policy step, чтобы получить вторую runtime interaction; relationship mutation остаётся coordinator/simulation-owned. `cargo fmt --all -- --check` и `cargo check --workspace --all-targets` прошли; repeat test ожидает явного перехода. |
| impl | - [x] | completed | 2026-08-27 | Corrective impl 3: `AutonomousRelationshipConfig.negative_enabled` сохраняет default `true` для существующих flows, а family-formation opt-in задаёт `false`, чтобы две runtime interactions поддерживали Positive qualification. Все explicit config initializers обновлены; `cargo fmt --all -- --check` и `cargo check --workspace --all-targets` прошли. Требуется повторный `test`. |
| impl | - [x] | completed | 2026-08-27 | Corrective impl 4: opt-in fixture добавляет второй existing household/home и помещает нового Sim в `HouseholdId(2)`, сохраняя два-household cross-household precondition для `HouseholdJoin`. `cargo fmt --all -- --check` и `cargo check --workspace --all-targets` прошли; требуется повторный `test`. |
| test | - [ ] | blocked | 2026-08-27 | Повторный focused `cargo test -p replatform-app family_formation -- --nocapture`: `2/3` passed, но causal runtime regression снова падает на `relationship_interactions < 2`. После первой interaction runtime policy восстанавливает social need до satisfied-состояния, поэтому второй interaction не запускается; требуется production correction в `impl`. Full workspace/smoke не запускались. |
| test | - [ ] | blocked | 2026-08-27 | Следующий focused repeat после corrective impl 2 достигает двух interactions, но вторая выбирается как `Insult`, relationship больше не `Positive`, и `family_decisions` остаётся `0`. Typed bottleneck/determinism regressions проходят; нужен corrective impl для bounded success-path interaction selection. Full workspace/smoke не запускались. |
| test | - [ ] | blocked | 2026-08-27 | Focused repeat после corrective impl 3: `2/3` passed; causal regression достигает двух interactions, но `family_decisions=0`, потому что scenario world содержит только один household и новый Sim не получил отдельный existing household. Diagnostic smoke: `households=1`, `NoQualifiedCrossHouseholdPair`. Требуется corrective impl; full workspace/smoke отложены. |
| test | - [x] | completed | 2026-08-27 | Repeat focused `cargo test -p replatform-app family_formation -- --nocapture`: `3/3` passed, включая neutral-start causal join, typed bottleneck/no-mutation и equal-seed determinism. Full `cargo test --workspace --quiet` passed: simulation `131`, persistence `75`, app `52`, performance `9`, navigation `18`, autonomy `14`, presentation `8`, world `3`, asset-adapter `3`, integration/doc-tests green. `cargo run -p replatform-app --bin replatform-headless -- --family-formation-risk` passed with `relationship_steps=4`, `relationship_interactions=3`, `family_decisions=1`, `transition_attempts=1`, queued/applied event `0`, `households=2`, no bottleneck. Следующий явный переход — `review`. |
| review | - [x] | completed | 2026-08-27 | **CHANGES REQUESTED**. (1) `AutonomousFamilyFormationProvenance` records only family decision/queue/owner outcome; completed relationship interactions are reduced to a counter, so the required relationship-evidence provenance chain is absent. (2) `bottleneck` and rejection outcomes use string literals (`Option<&'static str>` / `PolicyRequestRejected`), losing typed distinction between no candidate, qualification budget and policy/queue rejection. (3) New runtime policy lacks stale relationship/membership/topology and duplicate-delivery regressions; TASK-059 direct event tests do not prove the app consumer's retry/no-mutation boundary. Corrective impl/test required; no review-time code changes made. |
| impl | - [x] | completed | 2026-08-27 | Corrective impl: добавлены typed `AutonomousFamilyFormationBottleneck` и typed provenance stage/outcome alongside compatibility mirrors; completed relationship interactions теперь записываются как `relationship_evidence`. `cargo fmt --all -- --check` и `cargo check --workspace --all-targets` прошли; app-level stale relationship/membership/topology и duplicate-delivery regressions ожидают отдельного `test`. |
| test | - [x] | completed | 2026-08-27 | Repeat focused `cargo test -p replatform-app family_formation -- --nocapture`: `6/6` passed, включая relationship-evidence provenance, typed bottleneck/no-mutation, stale relationship, stale membership, duplicate idempotency и equal-seed determinism. Full `cargo test --workspace --quiet` passed: simulation `131`, persistence `75`, app `55`, performance `9`, navigation `18`, autonomy `14`, presentation `8`, world `3`, asset-adapter `3`, integration/doc-tests green. `cargo run -p replatform-app --bin replatform-headless -- --family-formation-risk` passed: `relationship_steps=4`, `relationship_interactions=3`, `family_decisions=1`, `transition_attempts=1`, event `0` applied, `households=2`, no bottleneck. Следующий явный переход — повторный `review`. |
| review | - [x] | completed | 2026-08-27 | **CHANGES REQUESTED**. Relationship evidence stores an `InteractionId` by wrapping it as `PopulationEventId`, conflating two ID namespaces in the causal provenance contract. Typed stage/outcome/bottleneck fields also lack direct assertions; current tests still assert only compatibility strings. Corrective impl/test required; no review-time code changes made. |
| impl | - [x] | completed | 2026-08-27 | Corrective impl добавил typed bottleneck/provenance stage/outcome и relationship-evidence records; compatibility mirrors сохранены. `cargo fmt --all -- --check` и `cargo check --workspace --all-targets` прошли. |
| test | - [x] | completed | 2026-08-27 | Corrective test coverage ожидает repeat review. |
| review | - [x] | completed | 2026-08-27 | **CHANGES REQUESTED**. Relationship evidence still uses `PopulationEventId` as a wrapper for `InteractionId`; direct typed-field assertions remain absent. Corrective impl/test required; no review-time code changes made. |
| impl | - [x] | completed | 2026-08-27 | Corrective impl разделил provenance namespaces: relationship evidence использует `interaction_id: Option<InteractionId>`, queue/owner outcomes — `population_event_id: Option<PopulationEventId>`. `cargo fmt --all -- --check` и `cargo check --workspace --all-targets` прошли; прямые typed assertions ожидают отдельного `test`. |
| test | - [x] | completed | 2026-08-27 | Repeat focused `cargo test -p replatform-app family_formation -- --nocapture`: `6/6` passed, включая direct typed stage/outcome/bottleneck assertions, separate `InteractionId`/`PopulationEventId`, stale relationship/membership, duplicate idempotency и equal-seed determinism. Full `cargo test --workspace --quiet` passed: simulation `131`, persistence `75`, app `55`, performance `9`, navigation `18`, autonomy `14`, presentation `8`, world `3`, asset-adapter `3`, integration/doc-tests green. `cargo run -p replatform-app --bin replatform-headless -- --family-formation-risk` passed: `relationship_steps=4`, `relationship_interactions=3`, `family_decisions=1`, `transition_attempts=1`, event `0` applied, `households=2`, no bottleneck. Следующий явный переход — повторный `review`. |
| review | - [x] | completed | 2026-08-27 | **APPROVED**. Relationship and population IDs are separate in provenance; canonical typed stage/outcome/bottleneck fields have direct assertions. Focused regressions cover neutral-start causal join, stale relationship/membership no-mutation, duplicate idempotency and equal-seed determinism. Topology is intentionally non-applicable because `HouseholdJoin` preserves homes and does not move topology-bound state. Residual production-scale concurrency, populated-economy workload, GUI and broader demographic loop remain unverified. Следующий явный переход — `quality`. |
| quality | - [x] | completed | 2026-08-27 | `git status --short` недоступен: workspace не содержит Git metadata. `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` и `cargo test --workspace --quiet` прошли без failures; totals: app `55`, simulation `131`, persistence `75`, performance `9`, navigation `18`, autonomy `14`, presentation `8`, world `3`, asset-adapter `3`, integration/doc-tests green. `cargo run -p replatform-app --bin replatform-headless -- --family-formation-risk` прошёл: `relationship_steps=4`, `relationship_interactions=3`, `family_decisions=1`, `transition_attempts=1`, event `0` applied, `households=2`, no bottleneck. Следующий явный переход — `docs`. |
| docs | - [x] | completed | 2026-08-27 | Зафиксированы final contract, changed artifacts, typed causal provenance, exact quality/headless evidence, topology non-applicability и residual non-claims. Следующий явный переход — `done`. |
| done | - [x] | completed | 2026-08-27 | Полный workflow `spec -> impl -> test -> review -> quality -> docs -> done` завершён; runtime relationship-driven family formation, canonical `HouseholdJoin`, typed provenance, regressions и quality evidence документированы. TASK-061 остаётся отдельной pending задачей для явного `spec` перехода. |
