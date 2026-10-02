---
id: TASK-076
title: "Needs, Traits, Emotions and Autonomy Integration"
status: done
current_step: done
step_status: completed
updated: 2026-10-02
---

# Цель

Собрать существующие motives, traits, emotions и autonomy в один наблюдаемый alpha gameplay loop, чтобы Sim принимал решения, похожие на Sims 3.

# Зависимости

TASK-075.

# Scope

- минимальный набор needs/traits/emotions для alpha;
- priority rules между needs, traits, emotions и текущим action;
- action chain не менее трёх шагов;
- bounded queue, interruption и recovery semantics;
- explainable decision diagnostics для выбранного Sim.

# Acceptance

- 10 Sims выполняют deterministic autonomous decisions без stuck state;
- одинаковый seed даёт одинаковые decisions/effects;
- изменение need/trait/emotion меняет decision через существующие owner boundaries;
- каждая decision имеет typed diagnostic reason.

# Out of scope

Полный trait catalog, сложная moodlet-система, generic AI framework и unrestricted GOAP search.

## Подтверждённое текущее поведение

- `crates/simulation/src/types.rs`: `Sim` хранит `hunger` и `social_need` как `Motive`; `SimulationContext` владеет `traits` и `emotions` по `SimId`. `TraitKind`/`Traits` и пять `EmotionKind` уже определены.
- `crates/autonomy/src/lib.rs`: `Planner::choose_daily_decision` продолжает queued/running action или movement, затем отдаёт `ReturnHome` при несовпадении lot, иначе использует существующие hunger/rest и social intent ветки. `choose_plan` оценивает hunger, наличие fridge/bed, а hunger-план состоит из `SelectFood -> PrepareEat -> Eat` с пределом `MAX_PLAN_LENGTH = 3`. Explanation пока содержит `f32` factors, optional goal и строковые rejection reasons; trace переводит их в числовые события.
- `crates/simulation/src/social.rs`: `apply_social_interaction` читает traits обеих сторон и меняет canonical relationship/emotion state; эмоции имеют intensity и optional expiry. Это остаётся canonical mutation boundary.
- `crates/simulation/src/actions.rs`: action queue владеет lifecycle; interrupt/recover операции и trace уже существуют. Planner не должен непосредственно мутировать world, выполнять actions или дублировать movement/navigation ownership.
- `crates/persistence/src/save.rs` и `crates/persistence/src/compacted.rs`: traits/emotions уже входят в save/restore и compact/materialize state с валидацией диапазонов и Sim references. Текущий контракт не требует нового persistence schema.
- `crates/autonomy/src/test_modules/daily_life.rs` подтверждает только planner-level трехшаговый hunger plan, ContinueCurrent и ReturnHome. Runtime исполнение интегрированного 10-Sim loop этим источником не подтверждено.

## Целевой контракт spec

- Сценарий TASK-076 использует существующие hunger/social needs, существующие trait dimensions и emotions, произведённые через simulation social owner; новые parallel stores или прямые policy writes не вводятся.
- Autonomy остаётся read-only planner: он выдаёт bounded decision/action intent; canonical action, social и navigation owners выполняют эффекты и сообщают typed success/failure/recovery outcomes.
- Alpha decision имеет структурированный typed reason для выбранного решения и отказов кандидатов. Диагностика детерминирована и связана с Sim/tick; текущие string labels/numeric trace сами по себе acceptance не закрывают.
- Для проверяемого alpha loop существует последовательность как минимум из трёх действий, ограниченная конечными бюджетами планирования/очереди. Активное действие не дублируется; interruption, retry/recovery и terminal outcomes определены через существующий action lifecycle.
- Изменения need влияют через Motive snapshot/value-at-time; traits и эмоции влияют только на соответствующие decision/interaction rules внутри существующего owner boundary. Изменение входа должно давать объяснимое решение, но не обещает, что произвольное изменение любого trait/emotion всегда меняет выбор.
- 10-Sim fixture с фиксированными входом и seed даёт одинаковые решения и эффекты при повторе и не оставляет Sim в бесконечном активном/прерванном состоянии. Это bounded fixture evidence, не production workload/SLA evidence.
- Интеграция остаётся opt-in alpha scenario; default headless/runtime replay и существующие save/serialized contracts сохраняют текущую семантику. Save/restore или compact/materialize continuation проверяется, если сценарий добавляет durable state; предпочтительно не добавлять такого состояния.

## Ownership и границы

| Инвариант / операция | Владелец | Граница TASK-076 |
| --- | --- | --- |
| Motive, action lifecycle, trace | `simulation` | читать motive; исполнять/прерывать только через существующие simulation APIs |
| Traits, emotions, relationships | `simulation::social` и `SimulationContext` | planner читает snapshot; interaction owner остаётся единственным mutator |
| Candidate scoring, plan, typed decision explanation | `autonomy` | чистое детерминированное решение, конечный поиск и bounded plan |
| Интеграция 10 Sims и opt-in запуск | `app` | orchestration/fixture; без второго владельца domain state |
| Persistence/compaction | `persistence` | без schema change, если не появится обязательное durable состояние |

Single-threaded serialized runtime подтверждён устройством текущих API только как implementation shape; отдельные concurrent planner callers и production runtime guarantees не устанавливаются этой задачей. Новый async/concurrency primitive не требуется по текущим данным.

## Совместимость и side effects

- Не менять serde формы `Sim`, `SimulationContext`, save envelope и compacted snapshot.
- Не менять default runtime/replay, существующие interaction outcomes, action effect timing или route/reservation semantics.
- Не добавлять зависимости, generic AI abstraction, unbounded queue/search, second owner для эмоций/traits или прямые writes из autonomy.
- Сценарные effects проходят через существующие domain owners; одинаковый seed и идентичные входные snapshots дают одинаковые выбор и outcomes.

## Проверка и ограничения evidence

В test/quality стадиях: focused autonomy decision/diagnostic и interruption/recovery regressions; 10-Sim opt-in run с repeated-seed decision/effect equality и stuck-state accounting; save/restore и compact/materialize continuation для затронутого durable state; далее установленный task-approved workspace workflow и default-runtime replay comparison. В рамках spec команды тестирования не запускались. GUI/player behavior, production-scale behavior, fairness/balance и concurrent callers остаются unverified.

## Решения и открытые вопросы

- Зафиксировано: opt-in fixture для TASK-076; default runtime сохраняется. Это согласуется с границей alpha characterization и не объявляет политику готовой к production activation.
- Зафиксировано: needs ограничены имеющимися hunger/social need; trait/emotion набор переиспользуется без расширения каталога.
- Открытых продуктовых вопросов, блокирующих имплементацию в этом bounded scope, не выявлено. Численные веса/пороги и точный набор typed reason variants являются локальной реализацией утверждённого поведения, если они остаются детерминированными, объяснимыми и bounded.

## Итог документации

TASK-076 реализована в commit `c22b8f84535ad8e56c500bea50720f229e990f56` (`fix(autonomy): recover interrupted plans safely`). `crates/autonomy` добавляет typed recovery intent для interrupted front action в diagnostic planner API, admission guard для `existing queue + complete plan <= MAX_ACTION_QUEUE_LENGTH`, typed `NoFoodObject` candidate/decision reason при сохранении legacy string labels. App alpha path вызывает canonical simulation recovery API, считает recovery success/failure и печатает counters; default replay остался прежним. Добавлены три planner regressions для recovery intent, переполнения очереди на частично занятом queue и typed отсутствующего food object.

Изменённые product/test файлы: `crates/autonomy/src/lib.rs`, `crates/autonomy/src/test_modules/daily_life.rs`, `crates/app/src/daily.rs`, `crates/app/src/autonomy_alpha.rs`, `crates/app/src/bin/headless.rs`. Workflow evidence сохранён выше; full workspace quality прошёл. Default headless replay наблюдался на Tick `1728015`, hash `4934821821064291360`, digest `628143981352285991`. Повторные alpha outputs равны: 10 Sims/10 decisions, 5 meals, 2 social interactions, 0 stuck, decision digest `6243274113576745297`, effect digest `7619528076852525525`.

Два независимых `gpt-6-luna high` reviewers оценили один commit и взаимно проверили выводы; consensus `APPROVED`, actionable findings в opt-in alpha scope нет. Обсуждался default scheduler path: он сохраняет прежнее поведение и не использует diagnostic recovery intent, поэтому fast-forward-created `Interrupted` action может оставаться на front. Это принято как вне scope согласно opt-in/default-preservation contract. В `advance_daily_step` присутствует recovery match arm, но текущий default planner его не выдаёт. Alpha fixture не inject-ит Interrupted action, поэтому app recovery integration branch не проверен end-to-end; planner intent и simulation owner recovery проверяются отдельными тестами.

Quality: `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --quiet` и `git diff --check` прошли. Workspace suite: app lib 113/113 (525.58s), performance 9/9, simulation 131/131 и оставшиеся unit/integration/doc-test targets без failures. Opt-in report smoke и default headless smoke прошли. Не заявляются GUI/player behavior, production-scale behavior, fairness/balance, concurrent callers или app recovery end-to-end.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-10-02 | Проверены ownership, planner/action/social/persistence контракты; bounded opt-in 10-Sim contract и verification plan записаны; code/tests не менялись. |
| impl | - [x] | completed | 2026-10-02 | По трём findings: diagnostic planner отдаёт `RecoverInterrupted` для Interrupted front, alpha integration вызывает simulation recovery API и учитывает recovery outcomes; admission cap проверяет текущую очередь + весь план против лимита 3; no-food refusal получает typed candidate/decision reason, сохраняя legacy string. Проверки: `cargo fmt --all` и `cargo fmt --all -- --check` прошли; `cargo check -p replatform-autonomy -p replatform-app --all-targets` прошёл; `git diff --check` прошёл. Тесты не менялись и не запускались. Review/test evidence предыдущего candidate stale. |
| test | - [x] | completed | 2026-10-02 | Добавлены planner regressions: interrupted front -> typed recovery intent, queue length 1 + трехшаговый plan отклоняются, missing fridge даёт typed candidate/decision refusal. `cargo test -p replatform-autonomy`: 20/20; `cargo test -p replatform-simulation actions`: 8/8, включая recovery owner lifecycle; `cargo test -p replatform-app ten_sim_autonomy_scenario_repeats_decisions_and_owner_effects`: 1/1. Два `cargo run -p replatform-app --bin replatform-headless -- --autonomy-alpha` дали идентичный report: 10 Sims/10 decisions, 5 meals, 2 social effects, 0 stuck, decision digest `6243274113576745297`, effect digest `7619528076852525525`. Default headless: Tick `1728015`, replay hash `4934821821064291360`, digest `628143981352285991` (совпадает с baseline). `cargo fmt --all -- --check`, `git diff --check` прошли. Alpha fixture не вводит interrupted action, поэтому recovery counters runtime остаются 0; planner intent и simulation owner проверены отдельно, app recovery integration runtime path не exercised. Полный workspace suite не запускался. |
| review | - [x] | completed | 2026-10-02 | Candidate `c22b8f84535ad8e56c500bea50720f229e990f56`; два независимых review на `gpt-6-luna high` и reciprocal critique завершены. Оба нашли, что default `advance_daily_step` не восстанавливает Interrupted front, но после сопоставления с task contract признали это вне TASK-076: recovery относится к opt-in alpha path, а default runtime semantics должны сохраниться. Consensus: `APPROVED`, actionable findings по принятому scope отсутствуют. Residual: app alpha recovery arm не exercised end-to-end, т.к. fixture не inject-ит Interrupted action; тестируются planner intent и simulation owner отдельно. Reviewer agent также счёл daily recovery arm unreachable/лишним в default path, но не runtime defect.
| quality | - [x] | completed | 2026-10-02 | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --quiet` и `git diff --check` прошли. Полный workspace suite: app lib 113/113 (525.58s), performance 9/9, simulation 131/131, остальные unit/integration/doc-test targets без failures. Default headless smoke прошёл: Tick `1728015`, replay hash `4934821821064291360`, digest `628143981352285991`. Opt-in `--autonomy-alpha` smoke прошёл: 10 Sims/10 decisions, 5 completed meals, 2 social interactions, 0 stuck; decision digest `6243274113576745297`, effect digest `7619528076852525525`; recovery counters 0, т.к. fixture не содержит interrupted actions. App recovery integration end-to-end остаётся unverified по review residual. Незатронутые `.DS_Store` и `target/` оставлены. Следующий переход к `docs` требует отдельного подтверждения.
| docs | - [x] | completed | 2026-10-02 | Добавлен итог реализации с commit и изменёнными файлами, фактические test/quality/replay evidence и ограничения; Project Map и roadmap синхронизированы. App recovery integration end-to-end и поведение при default scheduler interruptions оставлены явно в residual scope. |
| done | - [x] | completed | 2026-10-02 | TASK-076 закрыта после завершения `spec -> impl -> test -> review -> quality -> docs`; commit реализации `c22b8f8` и quality evidence зафиксированы. Финальные task, roadmap и Project Map изменения вошли в отдельный documentation commit; незатронутые `.DS_Store` и `target/` не включались.

## Workflow

| Этап | Состояние |
|---|---|
| spec | completed |
| impl | completed |
| test | completed |
| review | completed |
| quality | completed |
| docs | completed |
| done | completed |

Текущий этап: `done / completed`; TASK-076 закрыта по полному workflow. Реализация и итоговые workflow-документы сохранены в отдельных commits.
