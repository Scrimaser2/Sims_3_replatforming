---
id: TASK-061
title: "Runtime Birth and N+1 Generational Continuation"
status: done
current_step: done
step_status: completed
updated: 2026-08-27
---

# Цель

После TASK-060 доказать, что canonical shared-household state используется существующим Birth consumer, а runtime-created newborn проходит обычные lifecycle, persistence и N+1 policy boundaries.

## Основание и зависимости

Зависит от TASK-060. `crates/app/src/generational.rs` уже содержит bounded birth → genealogy/lifecycle → Adult → ordinary consumer path; population/lifecycle/genealogy и persistence compaction дают существующие seams. Этот task не создаёт Birth shortcut.

## Task-local contract

- Birth возникает только через существующий `BirthRequest`/population commit boundary после runtime `HouseholdJoin`; app-policy не создаёт Sim, household или genealogy напрямую.
- `BirthRequest` использует canonical household после join, повторно проверяет пару, membership, liveness, Adult eligibility, Positive relationship, capacity/cooldown и создаёт child через `register_birth_with_parents`.
- Newborn получает canonical household, lifecycle birth record и две genealogy edges; ID allocation, ordering, applied/failed ledgers и cooldown остаются owned simulation population boundary.
- После aging newborn достигает обычной Adult eligibility и участвует минимум в одном существующем downstream consumer path без отдельной newborn/N+1 ветки в consumer.
- Continuous, save/load/continue и compact/materialize/continue сравниваются на semantic state: Sims/households/homes, relationships, population ledgers, lifecycle/genealogy, economy/work references и bounded causal provenance. Checkpoints должны иметь non-empty pending/applied suffix там, где continuation заявляется.
- Malformed или stale pending semantic event отвергается до canonical acceptance/mutation; failure остаётся typed и не изменяет world, membership, lifecycle или genealogy.

## Spec result — 2026-08-27

### Verified current boundary

- `crates/app/src/household_policy.rs` и `crates/app/src/relationship_policy.rs` уже формируют runtime relationship evidence и передают `HouseholdJoin` через bounded policy adapter; TASK-060 smoke подтверждает `3` interactions, `1` decision и `1` applied join. Это canonical existing-destination transition, где higher Sim переходит в household lower Sim.
- `crates/simulation/src/population.rs` уже принимает `PopulationEventKind::BirthRequest`. Commit требует ровно двух sorted parents, существующий household, обоих родителей в нём, Adult/liveness, Positive relationship, capacity/cooldown и household-member bound; child получает fresh `SimId`, наследует request household и регистрируется через `register_birth_with_parents`.
- `crates/simulation/src/genealogy.rs` атомарно проверяет parent endpoints, duplicate/self/cycle/capacity и затем делегирует lifecycle registration; `validate_genealogy_state` сохраняет edges после parent retirement. `lifecycle.rs` владеет birth record, stage-at-time и Newborn→Adult transition.
- `crates/app/src/birth_risk.rs` доказывает только opt-in direct birth fixture с двумя Sims в заранее одном household. `crates/app/src/generational.rs` доказывает bounded newborn/adult/career/social/household continuation, но также подготавливает родителей в одном household и не consumes TASK-060 runtime join.
- `crates/persistence/src` already serializes `population`, `lifecycle`, `genealogy`, relationships, household homes, economy/work state and birth cooldown ledger in `SavePayload`/`CompactedSnapshot`; materialization intentionally clears transient queues while retaining semantic state. Existing app tests compare save/restore and compact/materialize continuation for the current generational fixture, not for a joined-household birth.
- Population validation checks pending event shape and semantic references; processing removes a due event and records either `applied` or typed `failed`. This is the existing rejection seam to preserve, not a reason to add a new event format.

### Selected implementation contract

1. Add one opt-in app-owned scenario/checkpoint path that starts with two existing households, obtains the cross-household `HouseholdJoin` from TASK-060 runtime relationship progression, commits it, and only then enables the existing Birth stage. Do not seed a future Birth/Death/Household event and do not mutate membership in the scenario coordinator.
2. Build the Birth request from the post-join canonical state. The selected pair and household direction must be observable in typed provenance; final household membership alone is insufficient evidence. Reuse existing candidate/request budgets, semantic deduplication, queue and commit-time revalidation.
3. Continue the resulting child through the existing lifecycle owner to Adult and one ordinary consumer already supported by the repository (career or local social interaction). The child must remain the same stable ID and retain the two parent edges; no special N+1 consumer branch or fertility/mortality tuning is introduced.
4. Provide bounded causal report data distinguishing join evidence/outcome, BirthRequest queued/applied/failed, newborn identity/stage, Adult transition and downstream participation. If a precondition cannot be reached, return a typed bottleneck and no false success.
5. At minimum compare continuous execution with save/load/continue at a post-join/pre-birth or newborn checkpoint and with compact/materialize/continue at a semantic checkpoint. Compare world/context/report fields relevant to the contract, including households/homes, relationships, population ledgers, lifecycle/genealogy, economy/work references and pending suffix where the selected checkpoint preserves it.
6. Add negative coverage for malformed BirthRequest shape and stale post-join membership/relationship delivery. Rejection must be typed, idempotent where applicable, and leave canonical state unchanged. Preserve default runtime-off behavior and all existing `--birth-risk`, `--generational-risk` and household flows.

### Ownership and scope ledger

| Surface | Owner | TASK-061 contract | Non-claim |
| --- | --- | --- | --- |
| Relationship/household transition | `app` policy + `simulation::population/household` | Consume TASK-060 runtime join and observe typed outcome | New family law, direct membership mutation, topology move |
| Birth decision/request | `simulation::policy` + app opt-in orchestration | Existing Birth stage and bounded `BirthRequest` delivery | New fertility mechanic or authored future event |
| Birth commit | `simulation::population` + `simulation::genealogy` | Fresh child ID, canonical household, parent edges, atomic validation | Genetics, names, demographic equilibrium |
| Lifecycle/N+1 | `simulation::lifecycle` + existing career/social consumer | Newborn→Adult and ordinary participation by stable ID | Mortality tuning, multiple-generation realism, GUI |
| Persistence/continuation | `persistence` existing save/compaction boundaries | Semantic equality across selected checkpoints | New format, distributed writers, crash/power-loss guarantees |
| Runtime evidence | `app` report + `SimulationTrace` | Typed causal chain and bottleneck/no-mutation evidence | Success inferred solely from final population state |

### Verification plan and residual boundaries

- Focused app tests must prove neutral two-household start, runtime join before Birth, post-join BirthRequest direction, child identity/household, two genealogy edges, newborn stage, Adult transition and ordinary downstream participation.
- Negative tests must cover malformed BirthRequest, stale relationship, stale membership and duplicate delivery; assert typed failure and canonical no-mutation. Equal-seed repeated runs must match report, semantic state and causal order.
- Persistence tests must exercise a non-empty checkpoint suffix for save/load continuation and a valid semantic compact/materialize checkpoint. Do not claim transient queue preservation after compaction; verify only the fields materialization is designed to retain.
- Opt-in headless output should expose the causal counts/IDs and reject false success; default headless output and default policy stage set remain unchanged.
- Fertility/mortality tuning, genetics, population equilibrium, multiple-generation realism beyond the single N+1 child, integrated long-horizon society balance, GUI, production scale, concurrency and storage crash guarantees remain unverified/out of scope.

Spec completed: product code and tests were not changed. Implementation may proceed only after an explicit `impl` transition.

## Вне scope

Fertility/mortality tuning, genetics, population equilibrium, multiple-generation realism и новый persistence format без необходимости additive compatibility.

## Docs result — 2026-08-27

### Итог

TASK-061 добавляет opt-in runtime proof полного bounded контура: фактический TASK-060 `HouseholdJoin` → существующий `BirthRequest`/population commit → canonical newborn household и genealogy → lifecycle Newborn→Adult → обычные career/social consumers. Save/load и compact/materialize ветки реально продолжают Adult/downstream path и сравниваются по semantic state.

### Изменённые артефакты

- `crates/app/src/generational.rs` — joined-generational report, typed provenance, runtime scenario и continuation comparison.
- `crates/app/src/test_modules/generational.rs` — runtime, determinism и malformed/stale no-mutation regressions.
- `crates/app/src/bin/headless.rs` — opt-in `--joined-generational-risk` smoke entry point.
- `crates/app/src/lib.rs` — public exports нового сценария/report/provenance.
- `docs/dev/tasks/TASK-061.md`, `docs/dev/roadmap.md`, `docs/PROJECT_MAP.md` — workflow и evidence.

### Evidence

- Focused joined-generational suite: `3/3` passed. Покрыты runtime join→Birth→N+1, equal-seed determinism, полный TASK-060 provenance и malformed/stale BirthRequest no-mutation.
- `cargo fmt --all -- --check` passed.
- `cargo check --workspace --all-targets` passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` passed.
- `cargo test --workspace --quiet` passed: app `58`, simulation `131`, persistence `75`, remaining workspace crates/doc-tests green.
- Default `cargo run -p replatform-app --bin replatform-headless` passed: Tick `1728015`, replay hash `4934821821064291360`, replay digest `628143981352285991`.
- Opt-in `cargo run -p replatform-app --bin replatform-headless -- --joined-generational-risk` passed: join event `0`, birth event `1`, household `HouseholdId(1)`, child `SimId(3)`, Newborn→Adult, downstream `InteractionId(900)`, `save_load_equal=true`, `compact_equal=true`, genealogy edges `2`.
- `git status --short` недоступен: workspace не содержит Git metadata; diff-based audit не заявляется.

### Residual risks and non-claims

Proof remains bounded and opt-in. Fertility/mortality tuning, genetics, names, multiple-generation realism beyond the single N+1 child, demographic equilibrium, integrated default-loop wiring, production-scale fairness/performance, GUI authority, concurrent/distributed writers, crash/power-loss durability and older-binary forward compatibility remain unverified or outside scope. Compaction equality covers retained semantic state after materialization; transient runtime queues are intentionally not claimed as preserved.

Documentation is complete; the next explicit transition is `done`.

## Acceptance / verification plan

- No authored future Birth/Death/Household events; runtime causal chain observable.
- N+1 gate records newborn identity, persistence roundtrip, aging and ordinary participation.
- Pre-transition checkpoint has non-empty suffix; compact/materialize claimed only where runtime state is represented.
- If Birth remains blocked, report typed bottleneck without modifying constants.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-27 | Code-first verified TASK-060 runtime join boundary, existing BirthRequest/genealogy/lifecycle owners, current fixture gap and additive persistence seams. Selected runtime join → canonical BirthRequest → newborn/Adult ordinary consumer continuation, typed causal evidence, no-mutation rejection and save/compact continuation checks. Product code/tests не изменялись. Следующий явный переход — `impl`. |
| impl | - [x] | completed | 2026-08-27 | Добавлен opt-in `run_autonomous_joined_generational_scenario` и `--joined-generational-risk`: фактический TASK-060 `HouseholdJoin` → существующий `BirthRequest` commit → newborn/lifecycle Adult → career/social consumer; save/load и compact/materialize semantic checkpoint flags добавлены. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; behavioral tests/smoke не запускались. Следующий явный переход — `test`. |
| impl | - [x] | completed | 2026-08-27 | Corrective impl после review: restored save/load и compact/materialize branches теперь реально проходят тот же Adult/downstream continuation и сравниваются по semantic state; joined report сохраняет typed causal provenance stages; no-mutation regression проверяет relationships/economy и неизменяемую population state. `cargo fmt --all -- --check` и `cargo check --workspace --all-targets` прошли без warnings; ожидается явный переход к `test`. |
| impl | - [x] | completed | 2026-08-27 | Corrective impl 2: joined report сохраняет полный TASK-060 family provenance с relationship evidence и typed outcomes; semantic continuation comparison дополнен `autonomous_birth_last`, `sim_lots` и `traits`. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; нужен явный repeat `test`. |
| test | - [x] | completed | 2026-08-27 | Focused joined-generational suite `3/3`: runtime join→Birth→N+1, equal-seed determinism and malformed/stale BirthRequest no-mutation. Full `cargo test --workspace --quiet` passed (simulation `131`, persistence `75`, app `58`, remaining suites/doc-tests green). Headless `--joined-generational-risk` passed: join event `0`, birth event `1`, child `SimId(3)`, Newborn→Adult, downstream `InteractionId(900)`, save/load and compact continuation equal, genealogy edges `2`. Следующий явный переход — `review`. |
| test | - [ ] | in_progress | 2026-08-27 | Repeat focused joined-generational, workspace and headless verification after corrective impl. |
| test | - [ ] | in_progress | 2026-08-27 | Repeat verification after corrective impl 2: provenance preservation and expanded semantic continuation comparison. |
| test | - [x] | completed | 2026-08-27 | Repeat focused joined-generational suite `3/3`, full `cargo test --workspace --quiet` and `--joined-generational-risk` smoke passed after corrective impl 2. Full family provenance, expanded semantic continuation comparison, runtime join→Birth→N+1 and malformed/stale no-mutation evidence are green. Следующий явный переход — повторный `review`. |
| test | - [x] | completed | 2026-08-27 | Repeat focused joined-generational suite `3/3`, full `cargo test --workspace --quiet` and `--joined-generational-risk` smoke passed after corrective impl. Restored branches now execute Adult/downstream continuation; report shows join event `0`, birth event `1`, child `SimId(3)`, Newborn→Adult, `InteractionId(900)`, `save_load_equal=true`, `compact_equal=true`, genealogy edges `2`. Следующий явный переход — повторный `review`. |
| review | - [ ] | in_progress | 2026-08-27 | **CHANGES REQUESTED**. Persistence flags проверяют roundtrip/частичное semantic equality, но не фактическое продолжение restored states; joined report отбрасывает TASK-060 typed causal provenance; negative test не сравнивает relationships/economy/population state. Требуется corrective impl/test; review-time code changes не выполнялись. |
| review | - [ ] | in_progress | 2026-08-27 | **CHANGES REQUESTED**. Continuation execution исправлена, но joined report сохраняет только coarse local stages и не переносит детальные TASK-060 relationship-evidence records/typed outcomes. Semantic comparator также пропускает `autonomous_birth_last`, `sim_lots` и `traits`; требуется corrective impl/test. Review-time code changes не выполнялись. |
| review | - [x] | completed | 2026-08-27 | **APPROVED**. Corrective impl переносит полный TASK-060 family provenance с relationship evidence/typed outcomes, а semantic continuation comparator включает `autonomous_birth_last`, `sim_lots` и `traits`; repeat focused/workspace/smoke verification подтверждает поведение. Остаточные production-scale, GUI, concurrency и demographic-equilibrium boundaries документированы. Следующий явный переход — `quality`. |
| quality | - [x] | completed | 2026-08-27 | `cargo fmt --all -- --check`, Clippy `--workspace --all-targets --all-features -- -D warnings`, full `cargo test --workspace --quiet`, default headless and `--joined-generational-risk` smoke all passed. Default runtime: Tick `1728015`, replay hash `4934821821064291360`; opt-in: join event `0`, birth event `1`, child `SimId(3)`, Newborn→Adult, downstream interaction, save/load and compact continuation equal, genealogy edges `2`. Следующий явный переход — `docs`. |
| docs | - [x] | completed | 2026-08-27 | Зафиксированы final runtime chain, changed artifacts, exact test/quality/headless evidence, Git metadata limitation и residual non-claims. Следующий явный переход — `done`. |
| done | - [x] | completed | 2026-08-27 | TASK-061 закрыта после завершения `spec -> impl -> test -> review -> quality -> docs -> done`; bounded joined runtime Birth/N+1, persistence continuation, evidence и residual boundaries зафиксированы. |
