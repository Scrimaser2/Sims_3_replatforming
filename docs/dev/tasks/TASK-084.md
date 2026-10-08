---
id: TASK-084
title: "100-Sim / 1-Year Engineering Gate"
status: in_progress
current_step: test
step_status: completed
updated: 2026-10-08
---

# Цель

Добавить воспроизводимый локальный engineering characterization для workload ровно из 100 Sims на один симулируемый год. Gate должен показывать детерминизм, checkpoint continuation и фактически измеряемые ресурсы, не выдавая локальное измерение за universal hardware SLA или production-scale доказательство.

# Зависимости

TASK-083 — интегрированный 10-Sim alpha-day orchestration и persistence restore boundary.

# Проверенное текущее состояние

- `crates/app/src/bin/performance.rs` содержит `local-characterization-v1` (16 active, 16 near-background, 64 background) и `generational-local-characterization-v1` (16 active, 16 near-background, 468 background, 100 лет). Это synthetic scheduler workload, не интегрированный gameplay workload.
- Performance runner прогоняет матрицу historical summary `[0, 1k, 10k, 100k, 1M]`, вызывает scheduler и сравнивает семантические отчёты для повторного запуска только в generational profile. `--assert` применяет 30-секундный host-wall-clock предел на один case только к текущему local profile; его нельзя автоматически считать TASK-084 threshold.
- Сам runner перечисляет `queue_insert_remove_peak`, `retries`, GOAP/A* expansions, residency evictions, save bytes, peak memory и production historical no-tick как unavailable. Текущие счётчики очереди/работы и elapsed доступны, но не являются измерением этих unavailable dimensions.
- `crates/app/src/integrated_alpha_day.rs` предоставляет 10-Sim orchestration на один день с checkpoint, persistence restore и сравнением continuation с uninterrupted run. Он не является 100-Sim/year runner.
- `TICKS_PER_DAY` определён в `crates/simulation/src/lib.rs`; годовой horizon в текущем performance runner вычисляется как `years * 365 * TICKS_PER_DAY`. Текущие тесты и код не дают подтверждённого календарного/leap-year контракта сверх этого convention.
- На момент начала spec `docs/PROJECT_MAP.md` и `docs/dev/roadmap.md` уже содержали более новые TASK-083 записи, чем дата создания TASK-084; TASK-084 находилась в pending/spec ready. Последующие stage transitions отражены в текущем workflow log и roadmap snapshot.

# Целевой контракт

- Добавить отдельный versioned, opt-in TASK-084 профиль/режим существующего headless engineering harness либо app-owned runner, который создаёт ровно 100 Sims, проходит `365 * TICKS_PER_DAY`, выполняет scheduler-owned workload и печатает manifest с версией сценария, source task, seed, числом Sims, horizon и режимом измерения.
- Сравнивать два equal-seed полных прогона по canonical semantic state/report, исключая wall-clock поля и прочие недетерминированные измерения. Также сохранить checkpoint в середине года, восстановить его существующим persistence boundary и сравнить resumed конечное состояние с uninterrupted прогоном. Ошибки создания/валидации/restore должны приводить к явному failed gate, а не к пропуску сравнения.
- Зафиксировать в manifest точный состав 100 Sims и включённые системы/события. Использовать существующие owners и зависимости: app owns orchestration; simulation owns scheduler/domain state; persistence owns snapshot encoding/restore. Не переносить orchestration в `simulation` и не добавлять production-default workload.
- `--assert` должен проверять корректный профиль/horizon, ноль зарегистрированных invariant violations, equal-seed semantic equality, checkpoint continuation equality и только те resource thresholds, которые заданы в versioned profile и доступны с определённой единицей/методом измерения. Порог должен печататься вместе с измерением; неизвестный/неподдержанный ресурс не может молча проходить как нулевой.
- Отчёт должен по каждой метрике различать: измерено локально; поддерживается кодом, но не измерено этим запуском; недоступно в среде; production-unverified. Wall-clock результаты — только host-local characterization. Не заявлять SLA, cloud/deployment, concurrency или 500/10k Sims.
- Performance growth policy должна быть проверяемой: сравнить active-work counters при тех же активных Sims на baseline и при изменении только synthetic historical-summary cardinality; отдельно характеризовать общий годовой 100-Sim workload. Это не доказывает production historical catalog/no-tick boundary.

# Scope

- TASK-084 versioned 100-Sim/365-day local workload и immutable manifest.
- Deterministic equal-seed repeat и mid-year persistence checkpoint/restore continuation.
- Небольшой набор существующих subsystem invariant checks, реально применимых к выбранным системам, с typed/reportable failures.
- Explicit tick-time/host-time policy и threshold metadata для `--assert`; очередь/сохранение/память включать только при наличии обоснованного измерителя и заданного порога.
- Определение supported, measured, unavailable и production-unverified dimensions в машиночитаемом или однозначно parseable report.
- Tests на manifest lock, равенство/неравенство семантического результата, checkpoint continuation, порог и unavailable-маркировку.

# Не входит

- Universal hardware SLA, production performance claim, cloud/deployment или concurrency proof.
- Расширение population claims за ровно 100 Sims; 500/10k/исторические synthetic rows не являются этим acceptance.
- Замена/миграция persistence schema, изменение production defaults или общий performance/telemetry framework.
- Утверждения о bounded peak memory, очереди insert/remove, retries, navigation expansion, residency eviction либо save bytes без доступного валидированного измерителя.
- GUI/устройство и визуальная проверка.

# Неизменяемые контракты и side effects

- Default app/runtime и обычный headless запуск остаются без изменений; сценарий запускается только явным opt-in флагом.
- Не менять serialized/save contract, simulation semantics, Cargo features/dependency policy или scheduler phase order ради harness.
- Не интерпретировать кодовый результат как production/runtime evidence.
- Сохранять текущую независимость `presentation` от `app` и направление зависимостей между app, simulation и persistence.

# Архитектурная рекомендация

Переиспользовать существующий app-owned harness и persistence snapshot/restore APIs с конкретными типами. Не расширять текущий synthetic performance scenario так, чтобы он выглядел интегрированным gameplay. Если текущий runner не позволяет надёжно строить/сравнивать полный semantic snapshot, разместить узкий runner в `crates/app` и оставить subsystem state owners в их crates. Не добавлять trait/общий framework только для этого единственного сценария.

# Решения и открытые вопросы

- Зафиксировано для этой спецификации: один год означает 365 игровых дней, то есть `365 * TICKS_PER_DAY`, по текущей convention.
- Зафиксировано: текущий 30-секундный порог для одного case в другом performance profile не наследуется TASK-084 без отдельной измерительной основы.
- До `impl` требуется выбрать и записать точный workload mix (какие из существующих subsystem систем запускаются у каждого из 100 Sims); это engineering choice исполнителя, ограниченный существующими app orchestration и system owners.
- TASK-084 v2 фиксирует elapsed как observation-only; `--assert` не содержит host-time cap, так как один локальный smoke не задаёт стабильного эксплуатационного бюджета. Active-work growth по историческому каталогу явно unavailable: существующий harness держит synthetic `HistoricalSummary` только в отчёте и не передаёт его simulation runtime.
- Queue peak, serialized save size и bounded memory остаются unsupported, если в текущей среде и owning APIs нет корректного способа измерить их без изменения production semantics. Отчёт должен перечислить причину.

# Acceptance criteria

1. Зафиксированные scenario version/manifest содержат ровно 100 Sims, 365 дней, seed, workload mix, checkpoint position, включённые системы и threshold policy.
2. Runner завершает horizon и checkpoint continuation; equal-seed repeat и uninterrupted-versus-restored final semantic state совпадают.
3. Applicable invariant checks дают ноль нарушений; ошибка harness или инварианта делает `--assert` ненулевым.
4. `--assert` проверяет только напечатанные и поддержанные thresholds, включая deterministic/resource criteria; изменение зафиксированного профиля без изменения scenario version отвергается.
5. Отчёт не маскирует unavailable dimensions и отделяет local characterization от production-unverified claims.
6. Тесты проверяют профиль/manifest, семантическое равенство, checkpoint continuation, `--assert` failure paths и статус недоступных измерений.

# Реализация

- Добавлен opt-in запуск `replatform-performance --task-084-local [--seed N] [--assert]`; обычный performance CLI сохраняет прежний путь.
- Versioned профиль v2 создаёт 100 Sims с mix 16 Active / 16 NearBackground / 68 Background и назначенными work schedules; за 365 дневных semantic fast-forward шагов включены autonomous-policy, autonomous-career, activity, work и population системы.
- Режим явно называется `semantic_daily_fast_forward`: каждый дневной шаг использует `Scheduler::advance_to`; это не 31.5M fixed-tick replay и не полноценная player/gameplay simulation. Fixed-tick workload остаётся unsupported для данного профиля.
- Runner выполняет uninterrupted, equal-seed repeat и mid-year save/decode/restore continuation; проверяет canonical final save и все детерминированные поля report/counters (elapsed и checkpoint-only bytes исключены из cross-run equality).
- `--assert` проверяет manifest count/horizon, work-state validation, отсутствие historical visits и semantic repeat/continuation equality. Active-work growth напечатан как `unsupported_no_runtime_historical_catalog` и не выдаёт синтетическую fixture-проверку за доказательство. Elapsed time — наблюдение без host-specific порога; save sizes измеряются, queue peak и peak memory отмечаются unavailable.
- После review `CHANGES REQUESTED` исправлены оба finding: ложный synthetic growth gate удалён и dimension стал явно unsupported; deterministic equality теперь включает report/counters помимо save. Scenario version поднят до 2. Persistence schema, default runtime и tests не менялись на этапе `impl`.
- Проверено на impl: scoped `rustfmt --edition 2021`, `cargo check -p replatform-app --bin replatform-performance` и scoped `git diff --check` прошли. Подробное test evidence зафиксировано ниже.

# Verification plan

- На `test`: focused tests для нового runner/report и полный установленный workspace test workflow согласно repository quality contract; выполнить opt-in сценарий с `--assert` и повторным запуском.
- Сохранять фактические команды, seed, manifest, измерения, elapsed policy и итоговые counters.
- На `review`: проверить candidate-bound код/manifest и все claims о детерминизме, checkpoint boundary, росте затрат и ресурсах.
- На `quality`: использовать repository-defined fmt/check/Clippy/workspace tests и opt-in smoke. Не запускать фиксаторы на грязном дереве до проверки rewrite scope.
- Runtime, GUI, production, другие машины и масштабы остаются unverified, если не получены отдельные соответствующие evidence.

# Test evidence

- В v1 было пять focused tests; в v2 прежняя synthetic historical-summary equality проверка удалена и заменена manifest unsupported-label assertion. Добавлен regression на report-only/counter-only divergence при одинаковом save, а также проверено исключение elapsed/checkpoint-only bytes из semantic equality.
- Первый workspace test attempt выявил, что Cargo трактовал прямые `.rs`-файлы в `src/bin` как standalone binaries. Modules перемещены под `src/bin/performance/` и подключены через path attribute; повторный focused и workspace runs прошли.
- v1 evidence above applies to the earlier scenario. Corrective v2 test: `cargo test -p replatform-app --bin replatform-performance` passed 14/14, 0 failed.
- `cargo test --workspace`: completed without failures; app library 128/128 (518.43s), performance binary 14/14, simulation 131/131, world 4/4; remaining workspace targets and doc-tests also completed without failures.
- `cargo run -p replatform-app --bin replatform-performance -- --task-084-local --assert`: exit 0. Manifest: version 2, seed 42, 100 Sims (16/16/68), 365 days / 630720000 ticks, checkpoint day 182, `active_work_growth=unsupported_no_runtime_historical_catalog`. Report: profile/repeat/continuation true, invariant violations 0, activity lookups 1168000, trace events 11848, 100 work schedules, 100 terminal schedules, 100 effects, checkpoint save 52551 bytes, final save 52552 bytes; elapsed 50–87 ms across branches on this host.
- Reported elapsed values are this host's observation only. Queue peak and peak memory remain unavailable; full fixed-tick year, GUI, deployment and production runtime are not exercised.

# Scope Ledger

| Контур | Включён | Evidence/граница |
|---|---:|---|
| 100-Sim, 365-day local scheduler workload | Да | Versioned opt-in fixture; characterization only |
| Equal-seed repeat | Да | Canonical semantic state/report; exclude elapsed |
| Mid-year checkpoint continuation | Да | Existing persistence boundary; compare final state |
| Active-work growth under historical catalog scale | Нет | Unsupported: no runtime historical-catalog owner boundary is wired in this harness |
| Host wall-clock | Да | Local observation only; no host-time threshold in v1 |
| Queue peak / retries / A* / evictions | Условно | Report unavailable absent owner-backed counters |
| Encoded save bytes | Да | Actual checkpoint/final JSON envelope byte lengths |
| Peak memory | Условно | Report unavailable absent validated measurement |
| Production / cloud / concurrency / universal SLA | Нет | Explicitly unclaimed |
| GUI/device visuals | Нет | Explicitly unclaimed |

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
|---|---|---|---|---|
| spec | - [x] | completed | 2026-10-08 | Проверены TASK-083, performance runner и владельцы scheduler/persistence; зафиксирован 100-Sim/year contract, unsupported metrics и пороговые решения. Код и тесты не менялись. |
| impl | - [x] | completed | 2026-10-08 | После review исправлены два finding: growth dimension обозначен unsupported вместо фиктивного сравнения; repeat/continuation сравнивают детерминированные report/counter fields и canonical save; scenario version 2. Scoped rustfmt и cargo check прошли; tests отложены до отдельного test stage. |
| test | - [x] | completed | 2026-10-08 | v2 focused binary suite 14/14, workspace tests/doc-tests exit 0, opt-in CLI `--assert` smoke exit 0. Regression проверяет report-only и counter-only divergence при одинаковом save; exact evidence ниже. Ожидается явный переход к review. |
| review | - [ ] | completed | 2026-10-08 | Два независимых blind review и reciprocal critique завершены; оба reviewers подтвердили оба важных finding. Итог `CHANGES REQUESTED` для candidate `5a370fe576d2971a9af59613f6a287b29976bd20`; требуется явный переход назад к impl. |
| quality | - [ ] | pending | | Требует отдельного подтверждения. |
| docs | - [ ] | pending | | Требует отдельного подтверждения. |
| done | - [ ] | pending | | Требует отдельного подтверждения. |

## Review findings

Candidate: `5a370fe576d2971a9af59613f6a287b29976bd20` (`TASK-084 add 100-Sim yearly engineering gate`). Два независимых reviewers провели blind review, затем прочитали выводы друг друга и обменялись критикой. Оба независимо подтвердили оба finding; verdict: `CHANGES REQUESTED`.

1. **Important — historical-summary growth gate не измеряет влияние historical summary.** В [`task_084_gate.rs`](../../crates/app/src/bin/performance/task_084_gate.rs) runner вызывает `scenario` с `historical=0` и `historical=1_000_000` (строки 236–257), но `performance.rs` лишь сохраняет это число в локальный `HistoricalSummary` (строки 264–266); оно не передаётся scheduler/system runtime. Поэтому равенство counters построено по fixture и не подтверждает acceptance claim о неизменности active-work costs при росте исторического каталога. Убрать claim либо подключить реальную owner boundary и измерить её.
2. **Important — deterministic gate сравнивает только encoded saves, не report/counters.** В [`task_084_gate.rs`](../../crates/app/src/bin/performance/task_084_gate.rs#L258) repeat и checkpoint continuation сводятся к `final_save` equality. Trace/counter/report fields из `Task084Result` отдельно не сравниваются и не gate-ятся, хотя acceptance требует равенства семантического результата. Сравнивать детерминированную часть report и добавить regression для расхождения только в report/counters.

Оба reviewers в reciprocal critique согласились с валидностью findings друг друга и оставили итог `CHANGES REQUESTED`. В corrective impl growth claim удалён, так как current runtime не предоставляет подключённый historical-catalog boundary; manifest/report маркируют dimension unsupported. Deterministic report equality добавлена в runner. Regression coverage и rerun завершены на v2; вывод подтверждает report/counter equality и unsupported маркировку. Следующий этап `review` ожидает отдельного подтверждения.
