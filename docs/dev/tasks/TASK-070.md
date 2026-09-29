---
id: TASK-070
title: "Positive Cohort Evidence for the Demographic Funnel"
status: done
current_step: done
step_status: completed
updated: 2026-09-29
---

# Цель

Проверить, что identity-linked demographic funnel действительно считает ненулевую causal chain на bounded положительном fixture, сохраняя production characterization результаты отдельно от fixture evidence.

# Основание и зависимости

TASK-068 определила, что текущие 9 bounded demographic profiles не выбирают пары и не создают runtime-born cohort; поэтому первый bottleneck остаётся `Unresolved`, а generational continuation — `Deferred`. Это отсутствие положительных наблюдений не проверяет корректность aggregation/projection на ненулевых входных данных. В TASK-068 supplemental review также закреплено, что family decision можно связывать только с новым Positive transition той же пары в том же checkpoint; carried-forward state и Positive→Positive interaction не являются новой qualification.

Зависимости: TASK-065..068. Текущий opt-in/headless characterization остаётся диагностическим и не обосновывает gameplay tuning.

# Проверенное текущее поведение

- `crates/app/src/demographic_characterization.rs` владеет app-level bounded per-seed/per-horizon report и identity-linked funnel projections; данные отчёта не являются canonical simulation state и не сохраняются в persistence.
- Семантика causal links зависит от InteractionId, canonical pair, checkpoint/tick, PopulationEventId, BirthRequest parents/birth tick и owner-applied population events. Успешный report projection сам по себе не доказывает, что положительная цепочка представлена в executable workload.
- `crates/app/src/test_modules/` содержит отдельную test boundary для demographic funnel projections. Исторический demographic smoke даёт повторяемость/continuation и ноль invariant violations, но не создаёт positive pair completion или runtime-born cohort.
- На момент начала TASK-070 worktree уже был dirty: `crates/app/src/bin/headless.rs`, `crates/app/src/demographic_characterization.rs`, `crates/app/src/lib.rs`, `crates/app/src/test_modules/demographic_characterization.rs`, `docs/PROJECT_MAP.md`, untracked `crates/app/src/test_modules/demographic_funnel.rs`, `.codex/`, `.idea/`, `AGENTS.md`, `.DS_Store`, `docs/dev/`, `target/`. Эти артефакты сохранены; текущее task-spec не приписывает их изменения TASK-070 и не включает их в evidence.

# Целевой контракт

- Добавить отдельный deterministic bounded positive fixture/characterization path, который проходит существующие canonical owners и создаёт проверяемые ненулевые identity-linked transition → family-policy → population-owner outcome observations; для generational slice — runtime-born participant → subsequent applied BirthRequest child, если fixture может это доказать без подмены owner semantics.
- Каждая связь сохраняет точные IDs, event time/checkpoint и per-seed boundary. Family decision связывается только с новым Positive transition этой пары в текущем checkpoint. Carried-forward Positive, Positive→Positive и mismatched pair/tick остаются unlinked.
- BirthRequest projection учитывает только уникального child, подтверждённого согласованными lifecycle/genealogy owner records и event birth tick; не преобразует BirthRequest в Birth event и не считает неоднозначных детей.
- Fixture evidence явно помечается как bounded fixture evidence и не смешивается с обычным demographic profile, production/runtime observations или summary denominators.
- Default runtime, существующий opt-in workload, policy order/budgets, canonical simulation/household/population/genealogy/lifecycle owners, serialized/persistence contracts и TASK-068 unresolved production conclusion остаются неизменны.

# Scope и ownership

- In scope: app-owned deterministic fixture orchestration, additive report projection/output при необходимости, focused tests для nonzero causal chain и отрицательных/unlinked cases.
- Existing owners: `app::relationship_policy` и `app::household_policy` для policy observations; `simulation::social` для relationship transitions; `simulation::population` / `simulation::household` для queued/applied/failed outcomes; `simulation::genealogy` / `simulation::lifecycle` для child identity и ancestry.
- Out of scope: изменение eligibility/policy, interaction lifecycle, household/Birth mechanics, scheduler, population capacity, persistence schema, gameplay tuning, cross-household/remote behavior, GUI, production-scale или demographic-realism claims, широкая декомпозиция `headless.rs`/`demographic_characterization.rs`.

# Acceptance criteria

- Fixture даёт минимум одну ненулевую relationship transition и одну проверенную downstream owner outcome; если generational slice включён, он даёт минимум одну identity-linked subsequent BirthRequest child. Все звенья прослеживаются по canonical IDs/events и времени.
- Regression cases доказывают отсутствие link для carried-forward Positive, Positive→Positive, иной пары, несовпадающего tick/checkpoint, неоднозначного child и дублированного event; дубликаты не увеличивают уникальные cohort counts.
- Report/CLI отделяет fixture от обычных seed × horizon profiles, сохраняет deterministic repeat и не переименовывает event counts в conversion rates без общего identity-linked denominator.
- Обычный demographic profile остаётся прежним по execution contract; persistence/save schema и default runtime не меняются.
- Spec/implementation/test/review/quality/docs evidence сообщает точные команды и результаты; отсутствие production positive cohort остаётся явно unverified и не заменяется fixture результатом.

# План проверки

- Focused `demographic_funnel` tests: positive end-to-end fixture projections и negative identity/time/outcome cases.
- Повтор focused app tests и установленного repository quality workflow после явных переходов.
- Запустить fixture path и обычный `--demographic-characterization` отдельно; сравнить deterministic fixture result, ordinary bounded result и default headless behavior. На `spec` новых тестов/команд/runtime запусков не выполнялось.

# Scope Ledger

| Workstream | In scope | Owner | Excluded |
| --- | --- | --- | --- |
| Positive transition → family decision | Да | app characterization + existing social/household policy owners | Carried-forward attribution, gameplay policy changes |
| Family request → canonical owner result | Да | existing population/household owners | New event semantics or ledger |
| Runtime-born participant → BirthRequest child | Conditional, only when owner evidence is unambiguous | existing population/genealogy/lifecycle owners | Fabricated Birth event, ambiguous genealogy |
| Fixture/report boundary | Да | app/headless characterization | Mixing fixture with ordinary profile or production claims |
| Runtime/persistence behavior | Нет | existing canonical owners | Schema/default runtime/policy changes |

# Вывод spec

Зафиксирован узкий следующий шаг: положительный deterministic fixture проверяет ненулевые causal projection paths, которых не достигают текущие bounded profiles, не меняя unresolved production conclusion. Текущие dirty source/test artifacts сохранены и не приняты как TASK-070 implementation evidence. Product code/tests не изменялись в рамках данного spec; следующая стадия — `impl` и требует отдельного явного подтверждения.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-09-28 | TASK-068 residual reviewed; defined a deterministic positive fixture with canonical identity/event links, strict checkpoint/tick semantics, separate fixture reporting, scope ledger and non-claims. Existing dirty artifacts preserved and excluded from TASK-070 evidence; no product code/tests or runtime checks changed. Next transition requires explicit approval. |
| impl | - [x] | completed | 2026-09-29 | Узкая formatting correction в `headless.rs`: import ordering приведён к workspace rustfmt; CLI relationship-risk assertion возвращён к каноничному краткому layout после того, как предыдущий direct rustfmt изменил его формат. No runtime semantics changed, no test module edited. `cargo fmt --all -- --check`, `cargo check -p replatform-app --all-targets` и `git diff --check` прошли. Предыдущая 13/13 test result и repeat review hash-bound к до-format кандидату; хотя behavioral semantics unchanged, повторить `test`, затем `review` и `quality` по explicit gates. |
| test | - [x] | completed | 2026-09-29 | Повтор на актуальном formatting candidate: `cargo test -p replatform-app demographic_funnel --lib -- --test-threads=1` — 13/13 passed. Повторно покрыты canonical/reversed pair, distinct same-tick pair → `None`, wrong tick, existing identity/time/child-negative projections, positive runtime-born chain и deterministic fixture. Formatter-only имплементация не меняет runtime semantics. `git diff --check` прошёл; следующий этап — явный `review`. |
| review | - [x] | completed | 2026-09-29 | Два независимых `gpt-6-luna high` reviewer/critic проверили hash-bound candidate и перекрёстно раскритиковали отчёты друг друга. Оба APPROVED, actionable findings и разногласий нет; lock совпал. Critic отметил, что parent vector проверяется до report и участие child фиксируется его ID/event/tick/count, а InteractionId→positive tick следует из bounded fixture control-flow; это не acceptance findings. Tests не запускались в review. Следующий этап — quality, требуется явный переход. |
| quality | - [x] | completed | 2026-09-29 | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, Clippy, полный workspace suite, positive fixture CLI, обычный characterization CLI, default headless и `git diff --check` прошли. Точные результаты записаны в quality section ниже. Следующий этап — `docs`, требуется явный переход. |
| docs | - [x] | completed | 2026-09-29 | Зафиксированы итоговое bounded fixture behavior, task-owned changed surfaces, no persistence/default-runtime change, focused/review/quality evidence и production/platform residual limits. Обновлены `docs/PROJECT_MAP.md` и roadmap snapshot. Следующий этап — `done`, требуется явное подтверждение. |
| done | - [x] | completed | 2026-09-29 | Пользователь подтвердил закрытие после завершения spec/impl/test/review/quality/docs. Bounded positive-cohort fixture и verification/evidence закрыты; production-positive causality и другие residual boundaries остаются unverified и переданы как ограничения, а не закрытые claims. |

### Независимый review (2026-09-29)

**Verdict: CHANGES REQUESTED.**

- **Important — отсутствует runtime-born cohort chain.** `demographic_funnel_fixture.rs` берёт пару, созданную `run_autonomous_family_formation_scenario`, затем вручную вставляет каждому `SimLifecycle { birth_tick: 0, stage: Adult }`. В later BirthRequest один/оба parent IDs сопоставляются с interaction pair и tick, но fixture не доказывает, что эти родители были созданы canonical applied Birth/BirthRequest owner в этом workload. Наблюдаемый child является runtime-born, но он не участвует в последующей relationship/policy цепочке. Поэтому этот slice не удовлетворяет target contract runtime-born participant → subsequent owner-applied BirthRequest child. Исправление: включить owner-born Sim в adulthood/later participation/follow-on BirthRequest chain; либо сузить fixture и явно отложить generational slice в task после отдельного spec decision.
- **Не blocker после peer critique — InteractionId/Positive transition.** В отчёте нет прямого `before`/`after` assertion для выбранного InteractionId. Reviewer и critic независимо подтвердили control-flow доказательство для этого fixture: пары нет в новом context до Greet, traits/context дают минимальный положительный monotonic affinity delta, первые два взаимодействия ниже threshold 20, и family formation loop останавливается на первом checkpoint, где после как минимум двух completions пара Positive. Поэтому выбранное последнее completion ID соответствует положительному переходу в ограниченном fixture. Явная regression на before/after и positive-preserving outcome остаётся полезным coverage, но reviewers не считают её установленным behavioral defect.

Initial review residual before corrective implementation: production positive cohort, production causality and runtime-born subsequent generation were not confirmed; GUI/platform matrix and broader workspace quality also remained unverified. Review did not run tests or edit source.

### Независимый post-test review (2026-09-29)

**Verdict: CHANGES REQUESTED [minor].**

- **Не покрыта отдельная пара.** TASK-070 требует показать, что link отсутствует для иной пары. `demographic_funnel_links_canonical_pair_regardless_of_interaction_direction` проверяет matching pair, reversed direction и другой tick, но не distinct pair на том же tick. Critic поднял finding; reviewer независимо сверил acceptance criterion и согласился после peer critique. Это coverage gap, не наблюдаемый defect: `positive_interaction_for_pair_tick` использует exact normalized-pair lookup. Required correction: проверить `None` для другой пары при том же tick.
- Два агента согласились, что corrected runtime-born chain корректна: owner-applied первый BirthRequest → adulthood через lifecycle owner → downstream Greet → второй owner-applied BirthRequest с runtime-born Sim среди parents; unique child определяется по lifecycle/genealogy и birth tick. Explicit before/after Positive assertion оставлена как residual coverage, не finding.
- Candidate binding совпал перед review и непосредственно перед verdict: HEAD `92af0ac62310a16a00539812973f7bad64ef7c59`; status SHA-256 `fb3045a6485030c5dddd3a21dbd01d0d4d9d7ac88965f9cd572f75fd62d43585`; tracked diff SHA-256 `52af5ee06741d2c347594f137a654c65cefd54131065c79c7492be7b03ef6cea`; checked source/test/task files совпали. Reviewеры не запускали тесты и не редактировали файлы.

### Возврат к impl после review (2026-09-29)

Пользователь подтвердил `impl`. Проверка exact normalized-pair lookup подтвердила ожидаемое production поведение; код не менялся, поскольку finding касается только отсутствующего test assertion. По workflow тесты остаются исключительно этапом `test`; переход к нему ожидает явного подтверждения.

### Repeat review после distinct-pair regression (2026-09-29)

**Verdict: APPROVED; no findings.** Два независимых агента на `gpt-6-luna high` сначала вынесли отдельные оценки, затем поспорили о finding critic насчёт отсутствующих parent IDs в отчёте. Critic отозвал его: fixture fail-closed проверяет exact runtime-born `child_id` среди second request parents и report сохраняет тот же child ID, event ID, event tick и participation count; reviewer согласился, что parent vector был бы удобством, но не acceptance defect. Same-tick distinct-pair assertion закрывает предыдущий minor coverage finding.

Candidate lock перед verdict: HEAD `92af0ac62310a16a00539812973f7bad64ef7c59`; status SHA-256 `fb3045a6485030c5dddd3a21dbd01d0d4d9d7ac88965f9cd572f75fd62d43585`; full tracked diff SHA-256 `ae20fe240266e3f7a9782b33925d3195b9c97a5459fc6a1fb96732adf2e6af2b`. Agents did not edit or rerun tests. Production causality/cohort behavior, GUI/platform matrix and workspace-wide quality remain unverified.

### Quality attempt (2026-09-29)

- `cargo fmt --all -- --check` — failed with formatting suggestions in already-dirty `crates/app/src/bin/headless.rs`: import group ordering and an unrelated existing assertion layout. No formatter write was run; workspace and task harness prohibit reformatting unrelated dirty changes.
- `cargo check --workspace --all-targets` — passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed.
- `cargo test --workspace` — passed; app 85, performance 9, simulation 131, all shown unit/integration/doc-test targets passed.
- `cargo run -p replatform-app --bin replatform-headless -- --demographic-positive-cohort` — passed; first BirthRequest event 1 tick 9 creates SimId(3), adulthood tick 11, downstream interaction 2009 tick 20, second BirthRequest event 2 tick 21 creates SimId(5), participant count 1, deterministic repeat true.
- `cargo run -p replatform-app --bin replatform-headless -- --demographic-characterization` — passed; 9 profiles, repeat/continuation true, invariant count 0; runtime-born cohort 0 and G2+ 0, status Deferred.
- `cargo run -p replatform-app --bin replatform-headless` — passed; Tick 1728015, replay hash 4934821821064291360, digest 628143981352285991.
- `git diff --check` — passed. Quality remains in progress until formatter state is resolved; no runtime or test code changed during quality.

### Возврат к impl после formatter failure (2026-09-29)

Пользователь подтвердил `impl`. Узкий formatting correction canonicalized import groups в dirty headless binary и вернул relationship-risk assertion к rustfmt layout. `cargo fmt --all -- --check`, `cargo check -p replatform-app --all-targets`, `git diff --check` прошли; runtime behavior/test logic не менялись. До повторного `test`, `review`, `quality` необходимо получить отдельные явные переходы.

### Повторный test после formatter-only correction (2026-09-29)

Пользователь явно подтвердил `test`. `cargo test -p replatform-app demographic_funnel --lib -- --test-threads=1` прошёл: 13 passed, 0 failed. Исторический workspace quality остаётся потенциально устаревшим до отдельного quality gate.

### Повторный независимый review и peer critique (2026-09-29)

**Verdict: APPROVED; no findings.** Два независимых агента `reviewer` и `critic` на `gpt-6-luna high` сначала отдельно проверили один post-test candidate, затем получили отчёты друг друга и выполнили перекрёстную критику. Оба подтвердили отсутствие actionable findings и отсутствие разногласий. Critic отдельно отметил, что second BirthRequest parent vector проверяется fixture до формирования отчёта, а отчёт хранит участвовавший runtime-born child ID, event ID/tick и число участников; явное сохранение полного parent vector было бы удобством, не acceptance-дефектом. Он также уточнил, что связка последнего positive InteractionId и interaction tick опирается на control-flow сценария, тогда как HouseholdJoin проверяется по event ID, canonical pair и relationship tick. Эти уточнения не меняют verdict.

Candidate lock совпал у обоих независимых reviewers и перед фиксацией результата: HEAD `92af0ac62310a16a00539812973f7bad64ef7c59`; status SHA-256 `fb3045a6485030c5dddd3a21dbd01d0d4d9d7ac88965f9cd572f75fd62d43585`; tracked diff SHA-256 `46279f682985a40cf50eb6ef38134e3b49a3989dc71d49ee17d7540cfab4cc27`; все указанные в lock hashes исходников, тестов и task docs совпали. Agents не редактировали файлы и не запускали тесты. Review завершён; следующий этап — `quality` и требует отдельного подтверждения.

### Повторный quality (2026-09-29)

- `cargo fmt --all -- --check` — passed.
- `cargo check --workspace --all-targets` — passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed.
- `cargo test --workspace` — passed; app 85, performance 9, simulation 131, все остальные crate/integration targets и doc-tests завершились без ошибок.
- `cargo run -p replatform-app --bin replatform-headless -- --demographic-positive-cohort` — passed: bounded fixture reports pair `(SimId(1), SimId(2))`, `InteractionId(3)` at tick 8, applied `HouseholdJoin` event 0, first applied `BirthRequest` event 1 at tick 9 creating `SimId(3)`, adulthood tick 11, downstream interaction 2009 at tick 20, subsequent applied `BirthRequest` event 2 at tick 21 with runtime-born participant (`participants=1`), repeat equality true.
- `cargo run -p replatform-app --bin replatform-headless -- --demographic-characterization` — passed: 9 profiles, repeat/continuation equal, invariants 0; ordinary path remains `runtime_born=0`, `g2_plus=0`, `generational_status=Deferred`, positive interactions 0.
- `cargo run -p replatform-app --bin replatform-headless` — passed: Tick `1728015`, replay hash `4934821821064291360`, replay digest `628143981352285991`.
- `git diff --check` — passed. No formatter/fixer writes were run. Dirty worktree artifacts remain present; quality commands did not add or revert source changes.

Quality completed. The next explicit transition is `docs`.

## Результат TASK-070

Добавлен app-owned bounded positive-cohort fixture с отдельной CLI опцией `--demographic-positive-cohort` и report schema `demographic-positive-cohort-v1`. Fixture проходит existing scenario/policy/population owners: положительная пара `(SimId(1), SimId(2))` связывается с `InteractionId(3)` и applied `HouseholdJoin`; первый owner-applied `BirthRequest` создаёт runtime-born `SimId(3)`, который проходит lifecycle до Adult, участвует в последующем interaction и входит в parents следующего applied `BirthRequest`. Child projections требуют единственную согласованную lifecycle/genealogy запись и совпадающий birth tick. Fixture report/repeat остаётся отдельным от обычных seed × horizon profiles и production evidence.

Затронутые task-owned surfaces: `crates/app/src/demographic_funnel_fixture.rs` (fixture orchestration/report), `crates/app/src/demographic_characterization.rs` (identity-linked projections/outcomes), `crates/app/src/bin/headless.rs` и `crates/app/src/lib.rs` (opt-in CLI/export), а также отдельные test modules `crates/app/src/test_modules/demographic_funnel.rs` и `crates/app/src/test_modules/demographic_positive_cohort.rs`. В существующем demographic characterization test module добавлено coverage для aggregate projections. Persistence/schema/migration, canonical simulation owners, default runtime и ordinary characterization execution contract не менялись.

**Verification:** focused funnel tests `13/13`; independent review by two `gpt-6-luna high` agents with mutual cross-critique: APPROVED/no findings; repeat quality: fmt check, workspace check, Clippy `-D warnings`, workspace tests (app 85, performance 9, simulation 131, remaining crate/integration/doc-test targets passed), both characterization CLIs, default headless and `git diff --check` all passed. Positive fixture repeat equality is true. Default output remains Tick `1728015`, replay hash `4934821821064291360`, digest `628143981352285991`.

**Residual boundaries:** ordinary 9-profile demographic characterization still has zero positive interactions/runtime-born participants and reports `Deferred`; the fixture demonstrates projection/owner-chain behavior only for its bounded deterministic case. Production positive-cohort frequency, production causal funnel validity, gameplay tuning implications, GUI/platform matrix, production-scale concurrency and demographic realism/equilibrium were not verified. No persistence migration or default runtime change was made.

TASK-070 закрыта после завершения всех подтверждённых workflow stages. Production-positive cohort behavior, production causality и перечисленные residual surfaces остаются явно unverified.
