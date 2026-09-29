---
id: TASK-068
title: "End-to-End Social Funnel Causal Reconciliation"
status: done
current_step: done
step_status: completed
updated: 2026-09-28
---

# Цель

Свести подтверждённые observations TASK-066 и TASK-067 с существующими downstream metrics TASK-065 и решить, локализован ли первый causal bottleneck на пути social → relationship/family continuation.

# Основание и зависимости

TASK-065 ранжирует normalized observed shortfalls, но текущие кандидаты имеют `Unresolved` / `measurement gap`; такой ranking не подтверждает причинность. Нужны согласованные определения eligibility, interaction attempts/completions и downstream qualification/transition outcomes.

Зависит от TASK-066 и TASK-067. Если разрыв остаётся до получения достаточного runtime evidence, результатом будет явно ограниченный следующий diagnostic task, а не механика по предположению.

# Предварительный scope

- Проверить совместимость denominators, temporal windows, per-seed aggregation и continuation state всех funnel stages.
- Сопоставить потери с typed runtime outcomes и canonical owner; отделить policy/eligibility, mechanism, capacity, missing mechanic и measurement gap.
- Подтвердить только первый bottleneck, причинно подтверждённый observations; определить минимальное направление следующей product task.
- Не корректировать coefficients и не выбирать remote social как обязательную механику без evidence.

# Критерии результата

- Не называть текущие cross-stage count ratios conversion rates, пока event identity/cohort, единицы и temporal window не совпадают.
- Сохранять отдельно per-seed × horizon observations: repeated actor visits, pair completions, positive relationship transitions, family-policy decisions/requests, household owner outcomes, Birth events и unique runtime-born identities.
- Causal conclusion имеет status `Confirmed` только при прослеженной runtime event/identity chain и owner-level cause; иначе остаётся `Unresolved`/`Deferred` с конкретным отсутствующим наблюдением.
- В отсутствие связанного cohort evidence не создавать gameplay implementation direction; отдельная instrumentation задача допустима только как обоснованный следующий шаг.

# Вне scope

Повторное создание TASK-065 report, unrelated household/estate cleanup, balance tuning, GUI и production-scale demographic claims.

## Spec result — 2026-09-24

### Проверенная текущая реализация

- `crates/app/src/demographic_characterization.rs::advance_profile` исполняет bounded профиль с 500 Sims / 100 households, 10 checkpoints на horizon и relationship policy с `max_candidates=8`, `max_pairs_per_step=2`. `social_eligibility_candidates` суммирует `relationship.candidates_considered` на каждом checkpoint. По TASK-066 это repeated actor-candidate visits, не unique Sims и не interaction attempts.
- `relationship_interactions` суммирует `relationship.completed`, то есть completed pair interactions. `relationship_qualified` суммирует только эти completions, у которых post-interaction disposition positive. Поэтому `relationship_rate_bps = relationship_qualified / social_eligibility_candidates` и edge `social_to_interaction` сравнивают несовпадающие единицы и не являются conversion evidence.
- `crates/app/src/relationship_policy.rs` diagnostics различает selection visits и dispatch attempts/start rejection/pending/completion/advance failure. TASK-066 bounded smoke исторически показал во всех 9 профилях 80 candidate visits, 80 actors without local target, 0 pairs/starts/completions. TASK-067 smoke не выбрал пар и сообщил dispatch revalidation failure 0. Это разные bounded runs/stages; нулевые dispatch failures при нуле attempts не объясняют отсутствие пары.
- `relationship_to_family` сравнивает positive completion events с family decisions. `crates/app/src/household_policy.rs::advance_autonomous_family_formation_policy` делает максимум одно решение за вызов, повторно выбирая уже существующий positive cross-household relationship из собственного bounded candidate pool. Decision не обязана относиться к новому interaction текущего checkpoint; это не cohort conversion.
- `family_to_household` сопоставляет family-policy join decisions с накопленными applied `HouseholdJoin`, `CohabitationSplit` и `SplitHousehold` events из population ledger. Это несопоставимые transition categories и temporal populations. `household_to_birth` сравнивает household event count с Birth events без parent/household cohort linkage или общего temporal window.
- Runtime-born counters дают unique IDs для birth/adult/policy participant/G2+ observations, но итоговое отношение `runtime_born_policy_participants → runtime_g2_births` агрегирует численности без подтверждённой per-parent causal join между participated Sims и subsequent children. Child с предком в genealogy не доказывает, что его parent был participant из input cohort.
- TASK-065 bounded result: `runtime_born=0`, `runtime_born_policy_participants=0`, `G2+=0`; TASK-066/067 smoke не имели pair completions. Следовательно, downstream generational causal bottleneck этим evidence не локализуется. Статусы `Unresolved`/`Deferred` должны сохраняться.

### Принятый task-local contract

- Числа с разными единицами/cohort/window остаются раздельными descriptive observations. Не интерпретировать `bottleneck_candidates` rank, `loss_bps` или `*_rate_bps` как causal ranking/conversion, если stage input/output не связаны identity или canonical event relation.
- Для допустимой конверсии документировать exact event unit, unique/repeated semantics, actor/target/parent identity relation, observation window, checkpoint aggregation и seed/horizon границы; считать переход только на связанной когорте и отнести rejected/pending/applied outcome к canonical owner.
- Не объединять relationship policy snapshots и population event ledgers в одну временную выборку без event-time/identity reconciliation. Zero attempts означает отсутствие наблюдаемого dispatch outcome, а не успешный dispatch или downstream failure.
- Сохранить opt-in/headless-only characterization, default runtime, policy order/budgets, canonical simulation owners, serialization/persistence и существующие bounded harness semantics. На spec не меняются product code/tests.
- Текущие bounded runs не подтверждают positive runtime-born-to-G2+ cohort и не разрешают выбрать product bottleneck. Следующим допустимым направлением после отдельного `impl` approval может быть минимальная app-owned identity/event reconciliation для causal observation, если она опирается на существующие canonical IDs/events без дублирования ledger. Gameplay tuning/mechanic не обоснованы.

### Scope и ownership

- In scope: definitions/provenance для candidate visits, pair dispatch outcomes, positive relationship transitions, household-policy decisions, population owner outcomes, Birth events и runtime-born identity chain; per-seed × horizon interpretation.
- Existing owners: `app::relationship_policy` — selection/dispatch observation; `app::household_policy` — bounded household decision/request; `simulation::social` — relationship state/transitions; `simulation::population` — queued/applied/failed population events; `simulation::household` — household mutations; `simulation::genealogy` / `simulation::lifecycle` — ancestry and life-stage state.
- Out of scope: изменение policy/eligibility, dispatch lifecycle, family or Birth semantics; scheduler/caller redesign; balancing; cross-household/remote mechanics; persistence schema; GUI; production-scale or demographic-realism claims.

### Explicit module-size exception

`demographic_characterization.rs` вырос до 1,442 строк в рамках TASK-068, а `test_modules/demographic_characterization.rs` после test stage — до 497 строк. Не проводить широкую декомпозицию в corrective impl: вынос отчетных типов/aggregation и тестов затронет public re-exports и несколько ownership/test boundaries; это отдельная behavior-preserving задача. Текущие изменения ограничены узкими projection helpers. Новые outcome/BirthRequest regressions в следующем test stage размещать в отдельном `demographic_funnel` test module, а не расширять существующий крупный модуль.

`bin/headless.rs` составляет 1,499 строк; TASK-068 добавляет только bounded per-profile и summary CLI вывод funnel evidence в существующий demographic characterization path. Решение: оставить этот output в текущем headless target; extraction/разделение крупного entrypoint выходит за behavior scope и оформляется отдельной behavior-preserving задачей. Это explicit исключение для порога 1,200 строк; отдельная декомпозиция сейчас не требуется.

### Acceptance и verification plan

- Для каждого proposed funnel edge указаны numerator/denominator type, unique/repeated identity semantics, event-time/window, cohort key, canonical owner и причины, по которым сравнение допустимо либо запрещено.
- Source-level regressions различают repeated/current transition qualification и carried-forward/Positive→Positive outcomes; owner-applied household and BirthRequest projection покрыты focused tests без смешения event counts и identity-linked cohorts.
- Любой итоговый report сохраняет per-seed × horizon boundaries, deterministic aggregation, explicit zero-attempt/zero-denominator/unavailable states и provenance truncation; не повышает `Confirmed` без event/identity trace.
- Existing TASK-065/066/067 outputs используются только как historical bounded evidence, не выдаются за единый runtime run. На текущем spec-stage новых команд, runtime smoke или tests не запускалось; product code/tests не менялись.

### Вывод и residual boundaries

Diagnostic funnel теперь сохраняет identity-linked relationship transition, family-policy, owner-applied household join и runtime-born/BirthRequest observations в границах каждого seed × horizon. Текущие bounded profiles всё ещё не выбирают interaction pairs и не дают runtime-born cohort; первый causal bottleneck остаётся `Unresolved`, generational continuation — `Deferred`. Gameplay mechanic/balancing direction не обоснованы.

Проверены deterministic source-level projection, production family-formation/BirthRequest fixtures, полный workspace quality и opt-in headless CLI. Не проверялись production workloads, GUI, длительные runtime loads, другие platforms/features сверх заданных Cargo quality commands и ненулевая runtime causal cohort. Отсутствие observed pairs/births в smoke не является доказательством их невозможности вне bounded fixture.

### Итог реализации и документации — 2026-09-28

- `crates/app/src/demographic_characterization.rs`: additive `DemographicFunnelEvidence`/family outcome projection; household policy outcomes остаются разделёнными по queued/already-present/rejected, links для conversion разрешены только для Positive transition текущего checkpoint с совпадающими pair/tick. Runtime-born parent participation связан с последующими owner-applied Birth/BirthRequest child IDs через event time и genealogy parents.
- `crates/app/src/bin/headless.rs`: opt-in per-profile и summary вывод новых evidence; default headless output/replay остаётся прежним. Для >1,200-строчного файла зафиксировано scoped исключение: узкий CLI output остаётся в текущем target; entrypoint extraction вынесен в отдельную behavior-preserving задачу.
- `crates/app/src/lib.rs`: additive re-exports публичных report/evidence types. Persistence schema, saved simulation state и gameplay policy/eligibility не менялись.
- `crates/app/src/test_modules/demographic_characterization.rs` и `crates/app/src/test_modules/demographic_funnel.rs`: production scenario и focused regressions для same-checkpoint attribution, stale/Positive-preserving no-link, household outcome projection, BirthRequest unique child/event-time/parent matching.
- Quality после последней source edit: `cargo fmt --all -- --check`; `cargo check --workspace --all-targets`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; `cargo test --workspace`; `cargo run -p replatform-app --bin replatform-headless`; `cargo run -p replatform-app --bin replatform-headless -- --demographic-characterization`; `git diff --check` — всё прошло.
- Полный workspace tests/doc-tests прошёл без failures (app 84, performance 9, simulation 131, остальные unit/integration suites green). Default replay: Tick `1728015`, hash `4934821821064291360`, digest `628143981352285991`. Demographic opt-in: 9 profiles, `repeated_equal=true`, `continuation_equal=true`, `invariants=0`; positive pairs/completions/runtime-born cohort — 0. Это подтверждает bounded execution и стабильность report, но не causal conversion в runtime.
- Два независимых post-correction reviewers вынесли `APPROVE`, peer disagreement отсутствовал. Запрошенный model override `gpt-6-luna/high` интерфейсом не подтверждён; фактические модели неизвестны.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-09-24 | Source audit выявил несопоставимые units/cohorts/windows: repeated actor visits vs dyadic completions, carried-forward relationship state vs family decisions, mixed household event kinds vs decisions/Birth counts, and unlinked runtime-born participant/G2+ totals. Historical bounded runs contain no dispatch pairs/runtime-born cohort. First causal bottleneck remains Unresolved; gameplay task/direction не обоснована. No commands/tests/runtime rerun; product code/tests unchanged. Explicit next transition: impl. |
| impl | - [x] | completed | 2026-09-28 | Пользователь явно вернул blocked quality finding в impl. `clippy::obfuscated_if_else` заменён на явный `if children.len() == 1 { children } else { Vec::new() }`; это behavior-preserving выражение. `cargo fmt --all -- --check`, `cargo check -p replatform-app --all-targets` и `cargo clippy -p replatform-app --all-targets --all-features -- -D warnings` прошли. Тесты не запускались. Предыдущие `test`, `review` и `quality` относятся к кандидату до этого изменения и помечены устаревшими; следующий переход к repeat `test` ожидает явного подтверждения. |
| test | - [x] | completed | 2026-09-28 | После Clippy-only impl correction `cargo test -p replatform-app demographic_funnel --lib -- --test-threads=1` прошёл 12/12 (72 filtered), а `cargo test -p replatform-app --lib -- --test-threads=1` прошёл 84/84. `git diff --check` прошёл. Test source не менялся; regression по same-checkpoint link, carried-forward ID и Positive-preserving interaction повторно зелёная. Полный workspace suite ранее прошёл до behavior-preserving expression correction и не повторялся, так как изменения ограничены `replatform-app`. Следующий явный переход — repeat review. |
| review | - [x] | completed | 2026-09-28 | Два независимых агента вынесли `APPROVE` без findings на post-Clippy-correction candidate; в peer rebuttal disagreement не осталось. Оба подтвердили checkpoint/tick association, регрессию, Clippy fix и headless exception. Full workspace suite после source edit не повторялся; focused funnel 12/12 и app lib 84/84 прошли после исправления. Review read-only; binding и остаточные ограничения записаны ниже. Следующий явный переход — `quality`. |
| quality | - [x] | completed | 2026-09-28 | После Clippy correction повторный полный quality workflow прошёл: `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace`, default headless smoke, demographic characterization smoke и `git diff --check`. Workspace tests/doc-tests без failures; app 84, performance 9, simulation 131; все integration suites прошли. Default headless: Tick `1728015`, replay hash `4934821821064291360`, digest `628143981352285991`. Demographic: 9 profiles, `repeated_equal=true`, `continuation_equal=true`, `invariants=0`; pairs/completions/runtime-born остались 0, поэтому подтверждён только bounded report/CLI execution, не causal cohort. Следующий явный переход — `docs`. |
| docs | - [x] | completed | 2026-09-28 | Зафиксированы additive API/report behavior, ownership and unchanged persistence/default runtime boundaries, точные quality/test/review evidence, headless size exception и остаточный `Unresolved`/`Deferred` causal result. PROJECT_MAP и roadmap синхронизированы; `git diff --check` прошёл после documentation edits. Следующий явный переход — `done`. |
| done | - [x] | completed | 2026-09-28 | TASK-068 закрыта после завершения всех подтверждённых workflow gates. Additive causal report, полный quality evidence и независимое post-correction review задокументированы; первый bottleneck остался `Unresolved`, поскольку demographic smoke не наблюдал пары/runtime-born cohort. Product/runtime causal tuning не заявлялся. |

### Supplemental independent review (2026-09-28)

По запросу пользователя два агента независимо проверили один candidate binding (HEAD `92af0ac62310a16a00539812973f7bad64ef7c59`, tracked diff SHA-256 `2e1b77b21d0e328073b3f4a86211515581ca0d0abd5c4c95f872a0ef624c909d`; все заявленные scope hashes совпали) и провели peer rebuttal. Оба verdict `CHANGES REQUESTED`, finding severity `important`: family decision association нестабилен. Без нового interaction carried-forward Positive decision может получить старый qualification ID; после Positive→Positive interaction `last_interaction` меняется и такой decision теряет link. Оба согласились, что это одна зависимость от нерелевантного промежуточного interaction. Reviewer предпочёл transition-only association для conversion funnel: link только при новом Positive transition в том же checkpoint, поздний outcome остаётся unlinked. Persistent origin lineage допустима лишь как отдельно названная descriptive метрика с явными окном и cohort semantics. Critic подтвердил, что `AlreadyPresent` связывается helper-ом в regression на том же tick, но production `run_profile` не доказывает повтор этого исхода на следующем checkpoint; этот пример не расширяет finding. `impl` применил transition-only semantics: qualification ID map стала checkpoint-local, недоступна для carried-forward policy outcomes; test-stage regression ещё требуется. Запрошенный model override `gpt-6-luna/high` оба агента подтвердить не смогли (интерфейс не показывал модель); их фактическая модель неизвестна. Во время review файлы/tests не менялись и тесты/runtime не запускались; binding был проверен каждым агентом до и после review.

Post-correction review: reviewer и critic независимо проверили HEAD `92af0ac62310a16a00539812973f7bad64ef7c59`, base tree `84cd528ebdbe7684cfaf4bb26e0c3717f77eb968`, tracked diff SHA-256 `10f8669e1c010ee2269c1cad7271336363167a3fb94520428b632ea57923e66f` и все task-scope hashes до и после inspection. Оба verdict `APPROVE`. Reviewer подтвердил, что regression на старом relationship tick упала бы при прежней association, и что Positive→Positive no-link тоже проверен. Его один `minor` finding: требуется зафиксировать решение по >1,200-строчному `headless.rs`; critic согласился, что порог применим, но explicit исключение и отдельная будущая behavior-preserving decomposition task являются достаточным remedy, без влияния на verdict. Task-local exception внесён после review; source/test candidate не менялся. Tests не запускались в review (в тестовом этапе отдельно прошли 12/12). Runtime и full quality не проверялись. Запрошенный `gpt-6-luna/high` override интерфейсом не подтверждён; фактические модели неизвестны.

Repeat review after Clippy correction: reviewer и critic независимо проверили HEAD `92af0ac62310a16a00539812973f7bad64ef7c59`, base tree `84cd528ebdbe7684cfaf4bb26e0c3717f77eb968`, tracked diff SHA-256 `28d7a479c3dac198ab216899bc858703595c3a5dbc96d0b66c94370dd0bb6c8e` и все девять source/task hashes до и после inspection. Оба verdict `APPROVE`, findings нет. В peer rebuttal подтвердили transition-only current-checkpoint association, no-link для carried-forward и Positive→Positive, явный Clippy `if/else`, и task-local headless size exception. Caveat: full workspace suite после expression-only source edit не повторён, но focused funnel `12/12` и app lib `84/84` выполнены на новом candidate; agents сочли это ограничением verification, не defect. Отсутствие positive pairs/runtime-born cohort в smoke сохраняет causal conclusion `Unresolved`, как требует task. Тесты не запускались во время review; запрошенный `gpt-6-luna/high` override не подтверждён обоими агентами, фактические модели неизвестны. После verdict source/test не менялись; только task/roadmap workflow records дополнены.

Quality attempt: `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo test --workspace`, `cargo run -p replatform-app --bin replatform-headless`, `cargo run -p replatform-app --bin replatform-headless -- --demographic-characterization` и `git diff --check` прошли. Default headless сохранил Tick `1728015`, replay hash `4934821821064291360`, digest `628143981352285991`. Demographic smoke дал 9 profiles, `repeated_equal=true`, `continuation_equal=true`, `invariants=0`; как и в исторических runs, pairs/completions и runtime-born cohort отсутствовали, поэтому smoke подтверждает только bounded report/CLI execution. Строгий Clippy завершился code 101: `clippy::obfuscated_if_else` в `demographic_characterization.rs:1494`, относится к TASK-068 и запрещён `-D warnings`. В quality код не исправлялся; пользователь затем явно подтвердил возврат к impl, где выражение заменено. Предыдущие test/review evidence для source/test файлов устарели и требуют повтора.

Repeat quality after return to impl: `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace`, both headless smoke commands and `git diff --check` all passed. Full workspace tests/doc-tests had no failures (app 84, performance 9, simulation 131, all other unit/integration suites green). Default headless result remains Tick `1728015`, replay hash `4934821821064291360`, digest `628143981352285991`. Demographic smoke: 9 profiles, `repeated_equal=true`, `continuation_equal=true`, `invariants=0`; no social pairs/completions/runtime-born cohort were produced, so causal runtime claims remain unverified. No source changes occurred after these checks.
