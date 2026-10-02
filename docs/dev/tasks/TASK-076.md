---
id: TASK-076
title: "Needs, Traits, Emotions and Autonomy Integration"
status: in_progress
current_step: test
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

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-10-02 | Проверены ownership, planner/action/social/persistence контракты; bounded opt-in 10-Sim contract и verification plan записаны; code/tests не менялись. |
| impl | - [x] | completed | 2026-10-02 | Corrective pass: legacy `choose_daily_decision`/`choose_plan` используют прежние thresholds; dynamic trait/emotion priority и queue cap действуют только через opt-in diagnostic API, используемый alpha fixture. `cargo fmt --all`, `cargo check -p replatform-autonomy -p replatform-app --all-targets` и `git diff --check` прошли. Default replay hash пока не перепроверен; предыдущий результат и mismatch сохранены в test row. |
| test | - [x] | completed | 2026-10-02 | После corrective impl: autonomy focused `6/6`, app alpha `1/1`, simulation action lifecycle `8/8`; opt-in `--autonomy-alpha`: 10 Sims/10 decisions, 5 hunger plans/5 completed meals, 2 social effects, 0 stuck, stable repeated full report. Default headless восстановлен: Tick `1728015`, replay hash `4934821821064291360`, digest `628143981352285991`. `cargo fmt --all -- --check` и `git diff --check` прошли. Предыдущая попытка с hash `2501301136854310787` закрыта corrective impl; полный workspace suite не запускался. |
| review | - [ ] | pending | - | Требует отдельного подтверждения перехода. |
| quality | - [ ] | pending | - | Требует отдельного подтверждения перехода. |
| docs | - [ ] | pending | - | Требует отдельного подтверждения перехода. |
| done | - [ ] | pending | - | Требует отдельного подтверждения перехода. |

## Workflow

| Этап | Состояние |
|---|---|
| spec | completed |
| impl | completed |
| test | completed |
| review | pending |
| quality | pending |
| docs | pending |
| done | pending |

Текущий этап: `test / completed`; следующий переход к `review` требует отдельного подтверждения.
