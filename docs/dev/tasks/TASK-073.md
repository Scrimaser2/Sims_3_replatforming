---
id: TASK-073
title: "Ordinary Demographic Local-Target Availability"
status: done
current_step: done
step_status: completed
updated: 2026-10-01
---

# Цель

Установить, почему обычная bounded demographic characterization не находит eligible local targets даже при full-population candidate execution. Разделить вклад co-location/topology и остальных local-target eligibility predicates, не меняя production social policy.

# Основание и зависимости

TASK-072 завершена. В одинаковых девяти ordinary profiles prefix и full-population diagnostic execution дали ноль local targets/pairs/starts/completions; full-population pass посетил 4,990 кандидатов на profile, а reachability observer сообщил 488 eligible actors outside prefix. Следовательно, расширение candidate set само по себе не локализовало отсутствие пар. Это bounded workload observation, не вывод о production-wide population.

# Проверенное текущее поведение

- `crates/app/src/relationship_policy.rs::eligible_local_targets` выбирает target только если он не actor, live-policy eligible, socially active, разделяет с actor `LotId`, присутствует в `world.sim_positions`, не имеет active movement и не busy (`Queued`/`Running` action). Actor pass дополнительно требует live-policy eligibility, social activity, social need ниже `SOCIAL_NEED_INTENT_THRESHOLD` и отсутствие busy action.
- `relationship_selection_reachability` в том же модуле повторно использует local-target iterator и измеряет prefix и full-population sets без dispatch/mutation. `crates/app/src/demographic_characterization.rs` агрегирует unique eligible actors/targets, selected targets/pairs и ordinary funnel outcomes.
- TASK-072 quality evidence: ordinary characterization — 9 profiles, repeated/continuation equality true, invariants 0; prefix visits 80, expanded visits 4,990/profile, eligible outside actors 488/profile, local targets/pairs/starts/completions 0. Это исторически записанный результат; в рамках TASK-073 runtime повторно не запускался.
- До начала TASK-073 `git status --short` показывал pre-existing modified files `crates/app/src/bin/headless.rs`, `crates/app/src/demographic_characterization.rs`, `crates/app/src/lib.rs`, `crates/app/src/relationship_policy.rs`, `crates/app/src/test_modules/demographic_characterization.rs`, `docs/PROJECT_MAP.md`; untracked `.DS_Store`, `.idea/`, `crates/app/src/demographic_funnel_fixture.rs`, `crates/app/src/test_modules/demographic_funnel.rs`, `crates/app/src/test_modules/demographic_positive_cohort.rs`, `crates/app/src/test_modules/demographic_selection_reachability.rs`, `docs/dev/roadmap.md`, `docs/dev/tasks/TASK-072.md`, `target/`. Они сохранены и не приписываются TASK-073.

# Целевой контракт

- На том же deterministic ordinary workload измерить candidate population и local-target predicate по явным стадиям: actor eligible; target shares lot; target has world position; target has no active movement; target is eligible/socially active/not busy; итоговая unique actor-target edge и canonical pair.
- Учитывать уникальные SimId и пары отдельно от repeated checkpoint visits; для исключений определить детерминированный precedence либо multi-reason counters, чтобы категории не создавали ложную сумму без пояснения.
- Сохранить одинаковые seed, horizon, population, checkpoints и setup между сравниваемыми report paths. Не вводить новую policy или изменять commit/dispatch behavior.
- Если source observations не позволяют различить причины или связать их с нулём пар, сохранить вывод `Unresolved` и назвать недостающие данные.
- Отчёт остаётся opt-in diagnostic evidence и не утверждает production frequency, demographic realism или причинность вне bounded workload.

# Scope

- In scope: task-local аудит distribution/availability наблюдений для local target predicates в app-owned ordinary characterization; спецификация минимального additive diagnostic report, если существующих aggregate недостаточно; identity/time provenance и deterministic repeat/continuation criteria.
- Out of scope: production selection policy, relationship/social eligibility rules, scheduler, cross-lot navigation, household/family/birth behavior, default workload, persistence/save schema, GUI, production-wide causality и broad refactor.

# Критерии приемки

- Наблюдения объясняют eligibility stages и unique actor-target reachability, включая co-location и положение/движение, на одной зафиксированной bounded workload-конфигурации.
- Повторные checkpoint visits не выдаются за distinct actors/targets/edges; детерминированные отчёты имеют repeat и continuation сравнение.
- Нулевые либо положительные observations интерпретируются только в пределах измеренного workload и не подменяют TASK-070 positive fixture.
- Production policy, default runtime semantics и persistence/serialized contracts не меняются.
- Данный spec основан на проверенных predicate implementations и TASK-072 evidence; на spec product code, tests и runtime не меняются. Следующие workflow stages требуют отдельных явных подтверждений.

# План проверки

- Impl после явного подтверждения: минимальный additive/opt-in observer на app characterization boundary, с явными denominators, уникальными identity sets и не меняющими policy predicate owners.
- Test после отдельного подтверждения: focused predicates на различение no-shared-lot, missing-position, movement/busy/inactive/need exclusion и positive local edge; aggregate uniqueness, deterministic repeat/continuation и report serialization/CLI surface если затронут.
- Review/quality/docs выполнять только после отдельных подтверждений; quality следовать актуальному repository workflow и фиксировать точные команды.

# Решения и открытые вопросы

- Рабочее предположение для `task-073 spec`: следующий ограниченный диагностический шаг после TASK-072 — объяснить отсутствие local eligible edges внутри обычного workload, а не менять social behavior.
- Нужно на impl определить, доступны ли необходимые per-Sim observations из текущих characterization checkpoints без сохранения избыточного персонального/дублирующего state; предпочтителен агрегированный report с устойчивыми reason counters и отдельными unique identities лишь там, где нужны linkage assertions.
- Multi-reason versus exclusive first-failure counters — engineering detail для impl: report обязан документировать denominator и overlap semantics.
- Этот task-level architectural choice локален и обратим; ADR не требуется. Владельцы остаются `app::relationship_policy` для selection predicates и `app::demographic_characterization` для bounded report; canonical policy/state owners не меняются.

# Вывод spec

TASK-073 определена как bounded diagnosis нулевой local-target reachability после того, как TASK-072 сравнила prefix с full-population candidate execution без обнаружения targets. Source подтверждает, что local edge требует одновременного выполнения same-lot, position, movement, liveness/activity, social-need и busy predicates; имеющиеся aggregate результаты не показывают, какая из них объясняет отсутствие пары. Spec требует разделить эти stages в ordinary characterization, сохраняя уникальные identities, deterministic provenance, `Unresolved` при недостатке evidence и неизменность production policy. Изменены только локальные task/roadmap/project-map документы; runtime, tests и product code не запускались/не менялись. Следующий переход к `impl` требует отдельного явного подтверждения.

## Итог реализации и evidence

TASK-073 добавила в opt-in ordinary demographic characterization read-only учёт eligible local-target reachability по тем же local-target predicates, которые использует relationship policy. `crates/app/src/relationship_policy.rs` собирает directed `(actor, target)` edge identities и отдельно canonical undirected pair identities после прохождения predicates; `crates/app/src/demographic_characterization.rs` независимо агрегирует оба множества по checkpoints и экспортирует уникальные counters; `crates/app/src/bin/headless.rs` печатает оба значения в reachability report. Production selection/dispatch path, default workload, persistence/save schema и serialized contracts не менялись.

Corrective regression coverage находится в `crates/app/src/test_modules/demographic_selection_reachability.rs`: reciprocal eligibility даёт 2 directed edges и 1 canonical pair; односторонняя eligibility — 1/1; повторное добавление observation не увеличивает ни один unique counter. Независимый corrective review двумя `gpt-6-luna high` reviewers завершился `APPROVED` после взаимного cross-critique; findings нет.

Quality evidence: `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` и `git diff --check` прошли. Первый параллельный `cargo test --workspace --quiet` был прерван (exit 130) после длительного выполнения bounded demographic tests; полный повтор `cargo test --workspace --quiet -- --test-threads=1` завершился с exit 0: app 92/92 (2129.62s), остальные workspace suites и doc-tests — без failures. Default headless smoke прошёл на Tick `1728015`, replay hash `4934821821064291360`, digest `628143981352285991`. Ordinary `--demographic-characterization` smoke прошёл: 9 profiles, `repeated_equal=true`, `continuation_equal=true`, `invariants=0`; в каждом profile 0 eligible local edges/pairs, `same-lot=500`, `positioned=0`.

Эти smoke-наблюдения относятся только к зафиксированному bounded workload и не устанавливают production frequency, demographic realism или production-wide causality. GUI, deployed production runtime, concurrency и другие workload distributions не проверялись. План выполнен с corrective impl/test после review finding; сохранённая в журнале предыдущая review/test история относится к прежнему candidate и явно отмечена там. Persistence migration/serialization изменений нет.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-09-30 | Проверены TASK-072 result, relationship local-target predicates и dirty baseline; зафиксированы bounded diagnostic contract, scope, acceptance и residual unknowns. Product code/tests/runtime не изменялись/не запускались. Следующий переход требует отдельного явного подтверждения. |
| impl (corrective) | - [x] | completed | 2026-09-30 | Закрыт review finding: read-only report теперь отдельно сохраняет directed `(actor,target)` edge identities и canonical undirected eligible pair identities; profile и CLI экспортируют оба счётчика. Предыдущий вывод min/max canonicalized edge был неверен для directed edge count; corrected path нормализует только pair set. Production selection/policy не менялась. `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo check -p replatform-app --bin replatform-headless`, `git diff --check` прошли. Тесты не менялись/не запускались; прошлый test evidence относится к HEAD `0924cc7` и не проверяет новое раздельное считывание. Следующий переход к repeat `test` требует отдельного подтверждения. |
| test (previous candidate) | - [x] | completed | 2026-09-30 | На HEAD `0924cc7` focused 6/6 и ordinary characterization smoke прошли с repeat/continuation equality и 0 invariants. Эти результаты сохраняются как исторические, но report edge/pair split из corrective impl ими не проверен; требуется отдельный repeat-test transition. |
| review (previous candidate) | - [x] | completed | 2026-09-30 | Read-only review candidate: base `8cb77fae81c2936492e075e9cfef36240d97ad97`, HEAD `0924cc747bbeb2bebb6827d1c5893264e25e7bf8`; source/test diff SHA-256 `5f7757dd42f0fd84c19b3bb33bfde4445de57379e13cd4b03147fe7afd6a3ae6`, task contract SHA-256 `9102d8580e7f90bbc3445fa459b41297ff6627a6edee68001e029be7fbcc13f4`. Finding: report stores canonicalized actor-target edges only, so reciprocal directed eligibility collapses into one and cannot satisfy the separate edge/pair contract; CHANGES REQUESTED, no fixes made. Исправление возвращено к impl с явного подтверждения пользователя. |
| test (corrective) | - [x] | completed | 2026-09-30 | `cargo fmt --all -- --check` passed. `cargo test -p replatform-app demographic_selection_reachability --lib -- --test-threads=1`: 6/6 passed. Positive reciprocal fixture asserts 2 directed edges/1 canonical pair; one-way fixture asserts 1/1; repeated observation dedup preserves both counters. Ordinary smoke `cargo run -q -p replatform-app --bin replatform-headless -- --demographic-characterization` passed: 9 profiles, repeated_equal=true, continuation_equal=true, invariants=0; every profile emitted `unique_eligible_local_edges=0`, `unique_eligible_local_pairs=0` and stages same-lot=500, positioned=0. Это bounded workload output only; production-wide frequency/causality не заявляется. `git diff --check` passed. Следующий переход к `review` требует отдельного явного подтверждения. |
| review (corrective) | - [x] | completed | 2026-09-30 | Независимый blind review двумя субагентами `gpt-6-luna high` (reviewer и critic), затем взаимный cross-critique. Оба начальных verdict и оба финальных verdict: `APPROVED`; спорных findings не осталось. Повторная привязка непосредственно перед verdict совпала: base `0924cc747bbeb2bebb6827d1c5893264e25e7bf8`, HEAD `b998daf2adc0a8c733f44479edaea0ef7d1aee5e`, source/test diff SHA-256 `ef7e90259b5dab7857f66e8bdcf3c78fa58df915c7cbf3c4783b035488d79df6`, task target-contract SHA-256 `3d30090d7c7104c149544779adc4e8f79ef8fb5d4f88ba2904d38111f4321644`. Предыдущий finding закрыт: directed edge identities и canonical pair identities независимо собираются, дедуплицируются и выводятся; reciprocal и one-way fixtures различают counts; repeat/continuation включает reachability. Production selection/policy path не менялся. Reviewer agents не редактировали файлы и не запускали tests. Следующий переход к `quality` требует отдельного явного подтверждения. |
| quality | - [x] | completed | 2026-09-30 | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` прошли. Первый `cargo test --workspace --quiet` был остановлен с exit 130 после длительного отсутствия завершения у bounded demographic tests; повтор `cargo test --workspace --quiet -- --test-threads=1` прошёл полностью: app 92/92 (2129.62s), все остальные workspace unit/integration/doc-test binaries также завершились без failures (включая наборы 9, 75, 131, 18 и прочие; суммарно cargo exit 0). `git diff --check` прошёл. Default smoke `cargo run -q -p replatform-app --bin replatform-headless`: Tick 1728015, replay hash 4934821821064291360, digest 628143981352285991. Ordinary TASK-073 smoke `cargo run -q -p replatform-app --bin replatform-headless -- --demographic-characterization` прошёл: profiles=9, repeated_equal=true, continuation_equal=true, invariants=0; во всех профилях 0 eligible local edges/pairs, same-lot=500 и positioned=0. Это ограниченный workload evidence, не production frequency/causality. Formatter/fixer не запускался; pre-existing `?? target/` сохранён. Следующий переход к `docs` требует отдельного явного подтверждения. |
| docs | - [x] | completed | 2026-10-01 | Task result дополнен фактическими изменёнными app modules, identity semantics, unchanged persistence/serialized/default runtime contracts, corrective review/test/quality evidence и residual non-claims. PROJECT_MAP актуализирован: TASK-073 complete по code/review/quality/docs, а 0 edges/pairs сохраняется как bounded ordinary workload result. Roadmap приведён к `docs / completed`. `git diff --check` прошёл; текущий незатреканный `target/` сохранён и не включён. Следующий переход к `done` требует отдельного подтверждения. |
| done | - [x] | completed | 2026-10-01 | Пользователь подтвердил переход `done`. Workflow закрыт после corrective impl/test, двух независимых cross-critiqued `APPROVED` reviews, полного workspace quality и docs reconciliation. Критерии bounded diagnostics и identity dedup покрыты test evidence; default selection/policy и persistence/serialized contracts сохранены. Production frequency/causality и иные workload/runtime surfaces остаются unverified согласно residual limits. `target/` остаётся локальным незатреканным build artifact и не включён в задачу. |
