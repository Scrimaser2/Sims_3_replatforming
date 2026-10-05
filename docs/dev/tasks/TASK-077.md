---
id: TASK-077
title: "Career and Household Economy Slice"
status: done
current_step: done
step_status: completed
updated: 2026-10-05
---

# Цель

Замкнуть минимальный бытовой career/economy loop: schedule, work, income, household account и observable household consequence.

# Зафиксированный контракт spec

## Исходный запрос и целевое поведение

Сохранить исходную цель: alpha Sims получают детерминированные career/work назначения и расписания; завершённая работа ровно один раз начисляет корректный доход на household account; состояние и причинная связь переходят через save/load; неуспешные, недоступные и прерванные исходы остаются типизированными. Наблюдаемое последствие в границах текущей задачи — изменение household balance и соответствующая income transaction. Не вводить расходы или покупательную петлю.

## Проверенное текущее поведение

- `crates/simulation/src/work.rs`: work definition, assignment, schedule, `due_work`, детерминированная обработка due schedule и terminal transitions уже существуют. `WorkStatus` различает `Completed`, `Missed`, `Interrupted`, `Unavailable`; work effects индексируются `WorkTransitionKey`.
- `crates/simulation/src/career.rs`: выключенная по умолчанию bounded autonomous career policy выбирает definitions в каноническом порядке и назначает ограниченное число eligible Sims; назначение атомарно создаёт первую schedule через `assign_career_and_schedule`.
- `crates/simulation/src/economy.rs`: household-owned account хранится в `SimulationContext.economy`; settlement завершённой работы выводит сумму из зарегистрированного work income/wage revision, household берётся из текущего Sim membership, transaction связывается с `WorkCompleted` event key. `applied_events` и `failed_events` обеспечивают однократность terminal settlement в текущей модели. Ошибки представлены `EconomicFailureCode`.
- `crates/simulation/src/types.rs`, `crates/persistence/src/compacted.rs`, `crates/persistence/src/save.rs`: assignment, definition, schedule, due queue, work effects, economy balances, transactions, wage configuration и event indexes входят в snapshot/restore/compacted materialization и проходят structural validation. Это source-level evidence; оно само по себе не доказывает alpha runtime continuity.
- `crates/app/src/career_risk.rs` и `crates/app/src/test_modules/career_risk.rs`: opt-in 500-Sim risk fixture уже наблюдает assignment, completed schedules, income event count, balance, save/restore continuation и invariants. Этот fixture сводит Sims в один household и не является 10-Sim/несколькими-household alpha slice.
- `crates/simulation/src/test_modules/work.rs`, `crates/simulation/src/test_modules/economy.rs`, `crates/persistence/src/test_modules/{work,economy}.rs`: существуют unit/roundtrip regressions на work lifecycle, income settlement, duplicate application и persisted state. Полные alpha acceptance criteria пока не покрыты одним end-to-end app fixture.
- `crates/app/src/alpha_neighborhood.rs`: отдельный авторский fixture создаёт 10 Sims и несколько households; он не регистрирует work/economy definitions и accounts. Career-risk harness не переиспользует этот fixture.

## Решение по границе реализации

Реализовать отдельный opt-in app-level 10-Sim career/economy alpha slice на существующих `simulation` и `persistence` API. Использовать авторские 1–2 work definitions, bounded deterministic assignment/schedule и account для каждого household, задействованного fixture. Не активировать карьерную policy в default runtime. Не менять domain ownership: career/work lifecycle и economic invariants остаются в `replatform-simulation`; serialization/restore — в `replatform-persistence`; app owns fixture wiring/report only. Новые traits, dependencies и shared-state/concurrency механизмы не требуются.

Income задаётся authored fixture configuration, а не выводится из длительности расписания или wall clock. Household destination определяется актуальным `Sim.household` на completion согласно текущему API. Acceptance проверяет одну completed schedule → одну income transaction/event и соответствующий balance delta; повторная обработка того же completed event не меняет ledger или balance. Failure в settlement остаётся typed outcome и не считается доходом.

## Неизменяемые контракты и побочные эффекты

- Default runtime/replay и сохранённый выключенным default карьерный policy не меняются.
- Simulation tick, deterministic ordering, typed work outcomes, account ownership, transaction chronology, event-key idempotency, save envelope/version и legacy serde defaults сохраняются; schema migration не предполагается без обнаружения необходимости в impl.
- Не добавлять рынок труда, покупки, строительство, налоги, balancing, GUI или production activation.
- Alpha balance является bounded fixture consequence, не свидетельством полноценной экономики, финансового реализма или production runtime behavior.

## Объём и критерии приёмки

В scope: авторские 1–2 career/work definitions; assignment части из 10 Sims и семантические расписания; завершение через существующий deterministic work system; однократная income transaction на правильный household; observable balance delta; typed unavailable/interrupted/failed outcomes; save/restore continuation с теми же work/economy state и итогом.

Acceptance:

1. Alpha fixture из 10 Sims повторяется при одном seed с одинаковыми assignment/schedule/economy outputs; ровно 4 Sims получают назначение в пределах bounded policy, назначения представлены минимум в двух households.
2. Каждая completed schedule для которой work income/account доступны имеет ровно один соответствующий income event/transaction, правильные household, source, amount и balance delta; незавершённые исходы не создают доход.
3. Повторный scheduler pass / повторная обработка completed event не добавляет transaction и не меняет balance.
4. Save→restore (и, если fixture использует compacted path, materialize) на split до/после settlement продолжает в то же состояние, что continuous run; household balances, transactions, event keys, assignments, schedules и effects совпадают.
5. Missing account/definition или явное interruption/unavailable сохраняет typed outcome, не создавая успешный income event; validator принимает согласованные состояния и отвергает проверяемые нарушения.

## Проверочный план для следующих этапов

- `test`: новые минимальные app-level regressions на детерминированный 10-Sim/multi-household alpha loop, точное число/адресацию доходов, повторную обработку и save/restore continuation; использовать существующие targeted work/economy/persistence tests как regression evidence, не расширять без причины.
- `review`: проверить event ↔ transaction ↔ balance accounting, повторную обработку, выбранный household, deterministic ordering, failure mapping, serialized compatibility, default-runtime isolation и соответствие Scope.
- `quality`: только установленный project workflow после завершённых test/review этапов и отдельного разрешения каждого перехода; opt-in smoke и baseline replay сравнение не доказывают GUI/production поведение.

## Открытые вопросы и residual limits

Блокирующего продуктового вопроса не выявлено. Точный состав work definitions, wage amounts, assignment budget и alpha report поля — детали bounded authored fixture, если acceptance выше соблюдается и нет новых public/domain contracts. Нет наблюдаемого production runtime evidence; задача проверяет локальную alpha harness. Concurrency, GUI, household spending и долгосрочная экономическая устойчивость остаются за scope.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-10-02 | Изучены project map, workflow task/architect, work/economy/career/persistence и 10-Sim alpha ownership. Зафиксирован opt-in 10-Sim contract; без product code и test изменений. |
| impl (предыдущий corrective pass) | - [x] | completed | 2026-10-05 | По явному переходу пользователя после `CHANGES REQUESTED` добавлено сравнение post-settlement continuation: continuous и restored ветки выполняют одинаковый дополнительный scheduler step, затем сравниваются world и context snapshots. CLI требует новый флаг результата. `rustfmt --edition 2021 crates/app/src/career_economy_alpha.rs crates/app/src/bin/headless.rs`, `cargo check -p replatform-app --all-targets` и `git diff --check` прошли. Behavioral tests и smoke не запускались. Предыдущие test/review receipts устарели для текущего candidate. |
| impl (quality lint correction) | - [x] | completed | 2026-10-05 | Параметры accounting/continuation сгруппированы во внутренний `CareerEconomyAlphaEvidence`; `build_report` принимает четыре аргумента вместо одиннадцати, без изменения публичного report или поведения. `rustfmt --edition 2021 crates/app/src/career_economy_alpha.rs`, `cargo check -p replatform-app --all-targets` и `git diff --check` прошли. Tests не изменялись и не запускались на impl. Предыдущие test/review/quality receipts устарели; следующий шаг — explicit `test`. |
| impl (review correction) | - [x] | completed | 2026-10-05 | Completed schedule теперь повторно помещается в `due_work` перед вторым `advance_work_system`; terminal schedule не получает новый transition, но settlement вызывается повторно и проходит `applied_events` idempotency guard. Отсутствие completed schedule даёт typed fixture error. `rustfmt --edition 2021 crates/app/src/career_economy_alpha.rs`, `cargo check -p replatform-app --all-targets` и `git diff --check` прошли. Tests не менялись/не запускались. Нужны новые explicit `test` и `review`; acceptance 5 negative validator regressions должны быть добавлены на test этапе. |
| impl (первичный) | - [x] | completed | 2026-10-02 | Добавлен app-level 10-Sim/4-household fixture с 4 bounded deterministic assignment, work-income settlement, household balances, interrupted/unavailable outcomes, duplicate-pass idempotency и pre/post-settlement save/restore сравнениями; добавлен opt-in `--career-economy-alpha`. `rustfmt` для трёх затронутых Rust-файлов, `cargo check -p replatform-app --all-targets` и `git diff --check` прошли. Тесты и CLI smoke не запускались и ожидают `test`. |
| test (validator and duplicate replay corrections) | - [x] | completed | 2026-10-05 | Added negative validator regressions: unknown `ScheduleId` in `due_work` is rejected by `validate_work_state`, and account for unknown `HouseholdId` is rejected by `validate_economy_state`; both valid baselines are accepted. `cargo test -p replatform-app career_economy_alpha --lib`: 4/4 passed (113 filtered). `cargo run -p replatform-app --bin replatform-headless -- --career-economy-alpha`: 10 Sims, 4 assignments/completions/income events, 1 interrupted, 1 unavailable, income 1000, balances H1=750/H2=250/H3=0/H4=0; pre/post restore and post-settlement continuation flags true. `git diff --check` passed. Source/test SHA-256: `career_economy_alpha.rs` `d9bcba0ec2dc563b72fa9b1eb3bd78b251991d3ce07a7ec9213e9f406667a339`; test module `1134d1eba6ebf628a26b5ef183550b23d450a7b37cb96d0b4d52a339fee775ac`. Full workspace/quality not rerun. Awaiting explicit `review`; previous review/quality verdicts apply to prior candidates only. |
| test (post-lint correction, stale after review correction) | - [x] | completed | 2026-10-05 | Focused `cargo test -p replatform-app career_economy_alpha --lib`: 2/2 passed (113 filtered). Opt-in `cargo run -p replatform-app --bin replatform-headless -- --career-economy-alpha`: sims=10, assignments/completions/income_events=4, interrupted=1, unavailable=1, total income=1000, balances H1=750/H2=250/H3=0/H4=0; all three continuation/restore flags true. Candidate source SHA-256 `crates/app/src/career_economy_alpha.rs`: `8840de906d0e1950bd3cfc5a038a02fc2a4ea6e722aa1a8636a7d6187d6e5051`. Default runtime/full workspace tests not rerun after lint-only correction. Awaiting explicit `review`; prior approval is stale for this candidate. |
| test (candidate ff27720, stale after lint correction) | - [x] | completed | 2026-10-05 | Повторный test открыт явным переходом пользователя; regression теперь утверждает `post_settlement_continuation_equal`. `cargo test -p replatform-app career_economy_alpha --lib`: 2/2 passed (113 filtered). `cargo run -p replatform-app --bin replatform-headless -- --career-economy-alpha`: sims=10, assigned/completed/income_events=4, interrupted=1, unavailable=1, income=1000, balances H1=750/H2=250/H3=0/H4=0; pre-settlement continuation, post-settlement restore equality и post-settlement continuation equality=true. Default runtime, GUI и full workspace suite не проверялись. Предыдущий review остаётся устаревшим для этого candidate; ожидается explicit переход к review. Исторический receipt предыдущего candidate: добавлены два app-level regressions на income/household accounting и равный seed. `cargo test -p replatform-app career_economy_alpha --lib`: 2/2 passed (113 filtered). `cargo run -p replatform-app --bin replatform-headless -- --career-economy-alpha`: sims=10, assigned/completed/income_events=4, interrupted=1, unavailable=1, income=1000, balances H1=750/H2=250/H3=0/H4=0, pre/post restore equality true. Тесты подтверждают 4 unique completed-work settlement и без дохода для interrupted/unavailable; state validators passed. GUI, production runtime и full app/workspace suite не запускались. |
| review (candidate 0d68b3e) | - [x] | completed | 2026-10-05 | Два независимых blind `gpt-6-luna high` review проверили commit `0d68b3ed9e61e4f86aa609a61096fe7c21b015fa` относительно parent `1280e6d8863e6a22f688f82060d4edeb2b765df1`; оба initial verdict `APPROVED`, затем reciprocal critique друг друга и оба сохранили `APPROVED`. Findings нет: duplicate replay повторно доходит до settlement и applied-event guard сохраняет полный economy state; validator regressions принимают валидный fixture и отвергают unknown due schedule и account unknown household; serialization/schema и default runtime не меняются. Reviewer отметил residual проверки адресации каждого transaction household по отдельности; source lookup по актуальному Sim household проверен, но явной per-transaction map assertion в app fixture нет. GUI, production runtime, compacted materialization и полный workspace не проверялись в review; тесты не запускались по инструкции. |
| review (commit 1280e6d, returned) | - [x] | completed | 2026-10-05 | Candidate-bound blind primary review by two independent `gpt-6-luna high` agents; initial verdicts split (`APPROVED` / `CHANGES REQUESTED`), then reciprocal critique converged on `CHANGES REQUESTED` due P2 acceptance gap: TASK-077 acceptance 5 requires rejecting tested invalid states, but app tests only assert validators accept valid fixture (`test_modules/career_economy_alpha.rs:66-67`); repository search found no negative `validate_work_state` or `validate_economy_state` regression. Add bounded invalid-state cases for both validators or explicitly change acceptance via task owner. A second initial P2 on duplicate processing was downgraded in critique: `advance_work_system` reruns after due queue drained (`career_economy_alpha.rs:138-145`), so the alpha flag is vacuous and overstates app-level evidence; however existing simulation economy test calls `apply_work_income` twice for the same key and checks `AlreadyApplied`/unchanged balance, satisfying domain idempotency evidence. Reviewers recommend correcting the alpha report/test claim if the task returns to impl. Candidate commit `1280e6d8863e6a22f688f82060d4edeb2b765df1`, base `00637215d639d8889c6617335d9569989c3cf74b`; no code/tests run or edits made in review. |
| review (candidate ff27720, stale after lint correction) | - [x] | completed | 2026-10-05 | Два независимых blind reviewer `gpt-6-luna high` проверили candidate commit `ff2772094797ccf06c0e385ba922fc107b3e515c` относительно parent `00637215d639d8889c6617335d9569989c3cf74b`; каждый подтвердил hashes пяти затронутых файлов. Оба verdict `APPROVED`, actionable findings нет. В reciprocal critique reviewer согласились, что post-settlement restored и continuous ветки продолжаются на одинаковом scheduler step и совпадают. Caveats: fixture duplicate pass вызывается после опустошения due queue; прямой replay того же settlement event не проверен alpha-тестом, хотя существующий simulation economy test повторяет `apply_work_income` с тем же ключом и проверяет неизменность баланса. Compacted materialization не используется; negative validator regression, default runtime, GUI и полный workspace не проверялись. Кандидат не менялся во время review. |
| review (первичный, prior candidate) | - [x] | completed | 2026-10-05 | Исторический verdict `CHANGES REQUESTED` ниже относится к prior candidate: два независимых blind review `gpt-6-luna high`, затем reciprocal critique; candidate bound к HEAD `00637215d639d8889c6617335d9569989c3cf74b` и семи сверенным file hashes. Итог `CHANGES REQUESTED`: acceptance 4 требует post-settlement save/restore continuation сравнить с непрерывной веткой, а текущий сценарий проверяет только state equality после restore. По acceptance 3 root принимает повторный scheduler pass как достаточный буквальный сценарий; второй reviewer возражал, что очередь уже пуста и settlement key не переигрывается. Direct event-key settlement replay остаётся непроверенным residual. Второе исходное minor замечание о post-settlement continuation подтверждено как evidence gap. Код не менялся. Для исправления требуется explicit back-transition к `impl`. |
| quality (candidate ff27720, stale) | - [x] | completed | 2026-10-05 | Исторический quality run для старого candidate: fmt/check/workspace tests/default и opt-in headless smoke прошли, Clippy остановился на `too_many_arguments` в `build_report`; lint устранён subsequent impl, receipts stale. |
| quality (candidate 0d68b3e) | - [x] | completed | 2026-10-05 | Для commit `0d68b3ed9e61e4f86aa609a61096fe7c21b015fa`: `cargo fmt --all -- --check` прошёл; `cargo check --workspace --all-targets` прошёл; `cargo clippy --workspace --all-targets --all-features -- -D warnings` прошёл; `cargo test --workspace --quiet` прошёл (app lib 117/117, performance 9/9, simulation 131/131, остальные показанные unit/integration/doc-test suites без failures; bounded demographic characterization занял 498.93s); default `cargo run -p replatform-app --bin replatform-headless` прошёл: tick 1728015, replay hash 4934821821064291360, digest 628143981352285991; opt-in `cargo run -p replatform-app --bin replatform-headless -- --career-economy-alpha` прошёл: 10 Sims, 4 assignments/completions/income events, interrupted 1, unavailable 1, income 1000, balances H1=750/H2=250/H3=0/H4=0, все continuation flags true. `git diff --check` прошёл. GUI, production runtime и compacted materialization не проверялись; per-transaction household mapping остаётся review evidence limit. Product/source files не менялись на quality. |
| docs | - [x] | completed | 2026-10-05 | Зафиксированы итоговый opt-in alpha slice, изменённые файлы, candidate commit `0d68b3ed9e61e4f86aa609a61096fe7c21b015fa`, schema/default-runtime invariants, independent review и полные quality/test/smoke evidence. Указаны limits: GUI, production, compacted materialization, concurrency и явная per-transaction household mapping assertion. Roadmap и Project Map синхронизированы; ожидание отдельного `done`. |
| done | - [x] | completed | 2026-10-05 | Полный workflow `spec -> impl -> test -> review -> quality -> docs -> done` закрыт по явному подтверждению пользователя. Критерии alpha slice, independent review, full quality и остаточные/unverified surfaces сверены и записаны; commit результата ожидается отдельной командой в этой сессии. |

## Workflow state

| Этап | Состояние |
|---|---|
| spec | completed |
| impl | completed |
| test | completed |
| review | completed |
| quality | completed |
| docs | completed |
| done | completed |

Текущий этап: `done / completed`; TASK-077 закрыта после полного workflow. Реализация остаётся opt-in; GUI, production runtime, compacted materialization, concurrency и per-transaction household mapping assertion остаются явно unverified/residual.

## Итог реализации

TASK-077 реализована как opt-in app-level career/economy alpha scenario на 10 Sims и 4 households. `crates/app/src/career_economy_alpha.rs` связывает bounded deterministic assignment/schedule с существующим work scheduler и household income settlement; `crates/app/src/bin/headless.rs` предоставляет запуск через `--career-economy-alpha`, а `crates/app/src/lib.rs` подключает scenario module. Сценарий проверяет assignment, completed/interrupted/unavailable outcomes, доход и balances, save/restore до и после settlement, одинаковое продолжение restored/continuous веток и повторную обработку completed schedule через applied-event idempotency guard. `crates/app/src/test_modules/career_economy_alpha.rs` проверяет повторяемость по seed, accounting/continuation outputs и принятие валидного состояния с отклонением unknown due schedule и account для unknown household.

Candidate commit: `0d68b3ed9e61e4f86aa609a61096fe7c21b015fa` (`test(app): cover career economy replay and validators`). Его итоговый diff относительно TASK-077 исходной базы `00637215d639d8889c6617335d9569989c3cf74b` затрагивает app headless wiring, alpha scenario, app tests и этот Project Map. Schema/versioned save contracts, domain ownership и default runtime activation не менялись; alpha scenario запускается только по явному CLI flag.

Проверки candidate: focused test 4/4 и opt-in smoke прошли на `test`; два независимых `gpt-6-luna high` reviewer одобрили candidate после reciprocal critique; `quality` прошёл `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --quiet`, default headless smoke и повторный opt-in smoke. Полный workspace run включал app lib 117/117, performance 9/9, simulation 131/131 и остальные unit/integration/doc-test suites без failures; demographic characterization занял 498.93s. Default replay зафиксирован на tick 1728015, replay hash 4934821821064291360 и digest 628143981352285991. Alpha smoke сообщил 10 Sims, 4 assignments/completions/income events, 1 interrupted, 1 unavailable, доход 1000, balances H1=750/H2=250/H3=0/H4=0; pre-settlement continuation, post-settlement restore equality и post-settlement continuation equality true.

Остаточные ограничения: GUI/player behavior, production runtime, compacted materialization и concurrency не проверялись. App fixture не утверждает отдельной связью каждую transaction с household конкретного Sim; review сверил source lookup по актуальному Sim household, но per-transaction mapping assertion остаётся полезным усилением. Alpha balance — bounded fixture evidence, не полноценная экономика или production guarantee.

# Зависимости

TASK-076.

# Scope

- один-два alpha career/work definition;
- assignment и semantic schedule для Sims;
- work completion → income transaction;
- household economy/account continuity;
- typed unavailable/interrupted/failure outcomes.

# Acceptance

- часть Sims получает deterministic work assignment;
- completed work создаёт ровно одну корректную income transition;
- household/economy state продолжает работать после save/load;
- duplicate settlement не создаёт повторный доход.

# Out of scope

Полный рынок труда, покупки, строительство, налоги и экономический баланс.
