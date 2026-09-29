---
id: TASK-067
title: "Interaction Dispatch and Outcome Diagnosis"
status: done
current_step: done
step_status: completed
updated: 2026-09-24
---

# Цель

Понять, что происходит с отобранной social policy парой: начинается ли coordinator request, доходит ли до завершённого interaction и какие typed причины объясняют остановку.

# Основание и зависимости

TASK-065 локализовала только unresolved shortfall между social eligibility и interaction. В `crates/app/src/relationship_policy.rs` уже есть counters `started`, `completed`, `failed`, но coordinator объединяет часть отказов в общий счётчик. `crates/app/src/interaction.rs` владеет локальным interaction lifecycle и same-lot validation; navigation/reservation и scheduler влияют на фактическое завершение.

Зависит от TASK-066: использовать согласованные определения входного eligible/candidate множества, иначе conversion rates несопоставимы.

# Предварительный scope

- На `spec` проследить selected pair → coordinator start → route/reservation/arrival → social apply → completion и recovery.
- Зафиксировать существующие typed outcomes и места, где причины сейчас схлопываются или не наблюдаются.
- При последующем одобрении добавить только bounded diagnostic evidence на app boundary; не переносить coordinator ownership и не менять поведение отказов.
- Определить no-mutation и transient cleanup expectations для каждой измеряемой неуспешной ветки.

## Spec result — 2026-09-24

### Проверенное текущее поведение

- TASK-066 завершена; используемые definitions — bounded pair после фильтров/cooldown, а не исходный eligibility denominator. Её вывод не переинтерпретируется как causal conversion rate.
- `crates/app/src/relationship_policy.rs::advance_autonomous_relationship_policy_with_diagnostics` на каждую уникальную не-cooldown пару повторно проверяет live eligibility, вызывает `InteractionCoordinator::start`, затем ровно один раз вызывает `advance` только после успешного start. Legacy report считает успешный start как `started`; successful `Some(outcome)` как `completed`; pre-start revalidation error, любой start error, `advance` error и `advance -> Ok(None)` схлопываются в `failed`. Причина и stage отказа не сохраняются.
- `crates/app/src/interaction.rs::InteractionFailure` предоставляет typed app outcomes: validation/busy/history/position, route (`NoRoute`, `InvalidRoute`, `ReservationBlocked`), lifecycle (`ParticipantMoved`, `LostReservation`, `Interrupted`), retry exhaustion и wrapped `SocialInteractionFailure`. `InteractionCoordinator::start` может отказать до activation, а route failure очищает pair state. Успешный start устанавливает active interaction; при отличающихся позициях он также начинает reserved movement.
- `InteractionCoordinator::advance` возвращает `Ok(None)` пока movement продолжается; terminal aborts возвращают typed error, а social apply возвращает completion либо `InteractionFailure::Social(...)`. Abort/completion очищают coordinator transient state/reservations; normal pending branch оставляет lifecycle active для последующего advance.
- В policy caller единственный вызов `advance` означает, что текущий вызов не продолжает pending lifecycle. Следующий policy вызов сначала пытается новый `start`; если предыдущий interaction ещё active, этот start получает `ParticipantBusy`, и сам policy этот interaction повторно не продвигает. Это source-level lifecycle gap, не runtime-wide наблюдение.
- `crates/app/tests/sim_to_sim_interactions.rs` отдельно покрывает local completion, no-route без social mutation, moved target, interruption, lost reservation и scheduler-driven repeated advance. `crates/app/src/test_modules/relationship_policy.rs` проверяет policy на fixture, где пара colocated; она не проверяет pending movement через policy boundary и exact typed failure breakdown. `crates/simulation/src/social.rs::apply_social_interaction` валидирует IDs/context/lot/duplicate до эффекта и возвращает typed social failures.
- `AutonomousRelationshipReport` — публичный non-serialized app report. `crates/app/src/demographic_characterization.rs` агрегирует его на bounded profiles/checkpoints. Текущий source/run не доказывает production occurrence или частоту описанного pending path. В `crates/app/Cargo.toml` нет специальной feature-конфигурации для relationship diagnostics.
- `git status --short` недоступен: workspace directory не содержит Git metadata. В этой spec правятся только task/roadmap/project-map harness docs.

### Принятый task-local contract

- На этапе impl добавить отдельный opt-in diagnostics result/API на app boundary по образцу TASK-066. Использовать один существующий policy pass и его реальные результаты; не запускать второй selection/dispatch pass. Существующие function callers и legacy `AutonomousRelationshipReport` сохраняют контракт и значения.
- Различать `attempted` (unique non-cooldown pair, дошедшая до final live-eligibility revalidation), `started` (coordinator start принят), `completed` (получен `Some(InteractionOutcome)`), `pending` (`advance -> Ok(None)`) и terminal `failed`. Отдельно считать stage: policy revalidation, coordinator start, coordinator advance; сохранять typed `InteractionFailure`/wrapped social cause в фиксированном bounded breakdown без полного списка событий на пару.
- `pending` не считать terminal failure в новом diagnostics result. Оно означает только, что этот вызов вернул `Ok(None)`; результат не обещает, что последующий scheduler/caller продвинет coordinator или что interaction завершится.
- Диагностика остаётся app-owned, bounded верхней границей policy pair budget, детерминированной и ephemeral. Не добавлять persistence/save schema, replay source of truth, новый coordinator owner, retry/route behavior, policy selection changes, gameplay tuning либо GUI/API surface.
- Существующие legacy report и call sites продолжают работать без opt-in; новые observations доступны только явно выбранному diagnostic caller (включая bounded characterization при необходимости). Не менять `InteractionCoordinator::start/advance/interrupt`, cleanup, reservations, social apply semantics или управление scheduler.
- ADR не требуется: направление и ownership остаются в существующем app relationship-policy/coordinator boundary; выбранное расширение локально, additive и обратимо.

### Acceptance / verification plan

- Точные regressions на app boundary различают attempted/start-rejected/started-pending/started-completed/advance-terminal-failed и проверяют attribution фактической `InteractionFailure` к owning stage; pending не увеличивает terminal failure в новой diagnostics выдаче.
- Минимальная матрица покрывает colocated completion, delayed movement (`Ok(None)`), no-route или reservation/start rejection, moved/lost-reservation/interruption advance failure и social apply failure, где достижимо через существующие owners. Для отказов проверяются отсутствие social mutation и coordinator/reservation/movement cleanup там, где lifecycle terminal; pending явно сохраняет active/reservation state.
- Equal-input diagnostics детерминированы; disabled/legacy API сохраняет прежний report, поведение и default runtime. Existing coordinator-focused regressions остаются зелёными.
- Запустить focused app policy/coordinator tests, затем только обоснованные app/workspace проверки по установленному quality этапу. Opt-in characterization smoke может подтвердить формат/агрегацию bounded runtime наблюдений; его output не служит доказательством полного причинного lifecycle или production частот.

### Open questions / residual boundaries

- Product/runtime вопрос вне принятого diagnostics scope: кто должен повторно вызывать `advance` для pending interaction, созданного именно relationship policy, и должен ли этот поток поддерживать движение на несколько ticks? До отдельного подтверждённого scope TASK-067 только маркирует pending; ownership/lifecycle defect не исправляет.
- Внутренние social failure variants могут быть недостижимы после coordinator validation при текущем синхронном вызове; diagnostics должна сохранять attribution без синтетического утверждения, что каждая причина воспроизводима обычным relationship path.
- Реальное production распределение start/route/advance outcomes, scheduler integration всех callers, длительные runtime нагрузки и поведение GUI не подтверждены этой source-level spec.

Product code и tests на `spec` не менялись. Следующий переход `impl` требует отдельного явного подтверждения пользователя.

# Критерии результата

- Отличимы attempted, started, completed и failed interactions.
- Ошибки разделены по фактическим владельцам/причинам настолько, насколько это поддерживает runtime.
- Нулевое число завершённых interactions различимо между отсутствием попыток, отказом старта, незавершённым lifecycle и потерей измерения.
- Default behavior, coordinator contracts и persistence schema сохраняются, если отдельное решение не потребуется.

# Вне scope

Eligibility denominator и policy candidate accounting (TASK-066), relationship/family/Birth downstream decisions (TASK-068), новая navigation/social mechanic, tuning и GUI.

## Итог документации — 2026-09-24

### Реализованная граница

TASK-067 добавляет opt-in app-level dispatch diagnostics поверх relationship-policy/coordinator path. Diagnostics различает attempted, pre-start revalidation rejection, coordinator start rejection, pending, completion и terminal advance failure; typed start/advance failure maps агрегируются в bounded demographic profile. Legacy relationship report/call path и default runtime остаются без изменений. В demographic CLI и summary используется одинаковый ключ `dispatch_policy_revalidation_failed`. Persistence и serialized schema не менялись.

### Затронутые поверхности

- `crates/app/src/relationship_policy.rs`: opt-in diagnostics result и typed attribution start/advance outcomes.
- `crates/app/src/demographic_characterization.rs`: bounded per-profile aggregation.
- `crates/app/src/bin/headless.rs`: per-profile и summary output, включая единый revalidation counter label.
- `crates/app/src/test_modules/relationship_policy.rs` и `crates/app/src/test_modules/demographic_characterization.rs`: focused dispatch/aggregation regressions; `crates/app/tests/sim_to_sim_interactions.rs` даёт coordinator lifecycle integration coverage.

Исходная Git-база до TASK-067 недоступна, поэтому этот список описывает подтверждённые task-related surfaces, а не восстановленный diff-файл-лист.

### Проверки и review

- Focused test stage: `cargo test -p replatform-app dispatch_diagnostics` — 3/3; `cargo test -p replatform-app --test sim_to_sim_interactions` — 11/11.
- `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` — passed, включая doc-tests.
- Default headless replay: Tick `1728015`, replay hash `4934821821064291360`, digest `628143981352285991`.
- `--demographic-characterization`: 9 profiles, repeat/continuation `true`, invariant violations `0`; точный `dispatch_policy_revalidation_failed=0` выведен во всех 9 profile records и summary. Pairs/completions не наблюдались.
- Два независимых source-snapshot reviewers одобрили commit `92af0ac62310a16a00539812973f7bad64ef7c59`, findings отсутствуют. Они обменялись review и согласовали, что policy-boundary тест terminal advance error остаётся residual: такой отказ не имеет естественного injection между синхронными start/advance вызовами; существующие coordinator tests покрывают lifecycle failures.

### Остаточные ограничения

- Review закреплён за точным commit/tree посредством ручной проверки Git hashes и tracked-tree cleanliness; стандартного `check-candidate` инструмента нет. Новый Git был создан как root snapshot, поэтому review не подтверждает исторический diff TASK-067 относительно неизвестной исходной базы.
- Demographic smoke — bounded output/aggregation evidence. В нём не было пар, поэтому он не подтверждает end-to-end causal conversion или production outcome frequencies.
- Policy-level terminal advance failure attribution проверена source review, но не отдельным сквозным policy regression: текущая синхронная граница не предоставляет естественного fault injection между start и advance. Pending interaction lifecycle ownership, production-wide caller/scheduler behavior и GUI остаются вне verified boundary.
- Промежуточная Git-история содержит один commit с `docs/dev/roadmap.md`, добавленный по ошибке при создании snapshot; файл исключён из текущего tracked tree и сохранён локально. История не переписывалась.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-09-24 | Зафиксированы app dispatch path, typed failure owners, single-advance pending lifecycle gap, additive bounded diagnostics contract и focused verification. Product code/tests не менялись; runtime smoke не запускался, Git metadata отсутствует. |
| impl | - [x] | completed | 2026-09-24 | Initial implementation added the triple-return dispatch diagnostics API, typed bounded start/advance failure maps and per-profile demographic aggregation/CLI output. Corrective impls print the exact `dispatch_policy_revalidation_failed` label in both per-profile and summary output. `cargo fmt --all -- --check` and `cargo check -p replatform-app --all-targets` passed after the final label correction. No tests changed or run in impl. Git metadata unavailable. |
| test | - [x] | completed | 2026-09-24 | `cargo test -p replatform-app dispatch_diagnostics` 3/3; `cargo test -p replatform-app --test sim_to_sim_interactions` 11/11; `cargo run -p replatform-app --bin replatform-headless -- --demographic-characterization` emitted exact `dispatch_policy_revalidation_failed=0` in all 9 per-profile records and summary, with profiles=9, repeated/continuation=true, invariants=0. No pairs were selected, so smoke verifies bounded CLI output/aggregation only, not production causality. Git metadata unavailable. |
| review | - [x] | completed | 2026-09-24 | Two independent reviewers approved candidate snapshot `92af0ac62310a16a00539812973f7bad64ef7c59` (tree `84cd528ebdbe7684cfaf4bb26e0c3717f77eb968`); no actionable findings. Both manually verified commit/tree and clean tracked worktree before source inspection and again before verdict. They cross-critiqued reports: disagreement over missing policy-level terminal-advance mapping test resolved as documented residual, because the contract says to cover reachable branches and synchronous policy has no natural injection between start/advance; coordinator tests cover lifecycle failures, source confirms mapping. No tests rerun by reviewers. Residuals: no historical pre-task base/diff; no standard `check-candidate` utility (manual hash/tree binding used); production frequencies and pending lifecycle ownership remain unverified/out of scope. Intermediate history contains `docs/dev/roadmap.md` in one commit from a staging mistake; the file is removed from current tree and remains local/untracked. Next explicit transition is `quality`. |
| quality | - [x] | completed | 2026-09-24 | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` и `cargo test --workspace` прошли без failures, включая doc-tests. Default `cargo run -p replatform-app --bin replatform-headless`: Tick 1728015, replay hash 4934821821064291360, digest 628143981352285991. `cargo run -p replatform-app --bin replatform-headless -- --demographic-characterization`: 9 profiles, repeated/continuation true, invariants 0; exact `dispatch_policy_revalidation_failed=0` во всех профилях и summary. No pairs/completions were observed, so this remains bounded output/aggregation evidence, not production causal evidence. Tracked Git tree remains clean; review was bound to snapshot `92af0ac`. Next explicit stage is docs. |
| docs | - [x] | completed | 2026-09-24 | Зафиксированы фактическая diagnostics boundary, task-related implementation/test surfaces, exact test/quality evidence, независимый review outcome, review/candidate provenance и residual non-claims. PROJECT_MAP актуализирован. Исторический TASK diff и production causal evidence не заявляются. Следующий явный переход — `done`. |
| done | - [x] | completed | 2026-09-24 | TASK-067 закрыта после явного подтверждения пользователя. Все workflow stages завершены; diagnostics scope, quality/review evidence и остаточные ограничения зафиксированы. TASK-068 остаётся отдельной `spec` задачей. |
