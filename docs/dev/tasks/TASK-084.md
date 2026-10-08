---
id: TASK-084
title: "100-Sim / 1-Year Engineering Gate"
status: in_progress
current_step: test
step_status: in_progress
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
- TASK-084 v1 фиксирует elapsed как observation-only; `--assert` не содержит host-time cap, так как один локальный smoke не задаёт стабильного эксплуатационного бюджета. Counter-growth policy проверяется отдельно: active-work counters не должны меняться при росте synthetic historical summary 0→1M.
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
- Versioned профиль создаёт 100 Sims с mix 16 Active / 16 NearBackground / 68 Background и назначенными work schedules; за 365 дневных semantic fast-forward шагов включены autonomous-policy, autonomous-career, activity, work и population системы.
- Режим явно называется `semantic_daily_fast_forward`: каждый дневной шаг использует `Scheduler::advance_to`; это не 31.5M fixed-tick replay и не полноценная player/gameplay simulation. Fixed-tick workload остаётся unsupported для данного профиля.
- Runner выполняет uninterrupted, equal-seed repeat и mid-year save/decode/restore continuation; сравнивает канонические encoded final saves, а также checkpoint roundtrip bytes.
- `--assert` проверяет manifest count/horizon, work-state validation, отсутствие historical visits, deterministic repeat/continuation и неизменность active-work counters при сравнении synthetic historical summary 0 против 1M. Elapsed time — наблюдение без host-specific порога; save sizes измеряются, queue peak и peak memory отмечаются unavailable.
- Изменения ограничены `crates/app/src/bin/performance.rs`, новым module `crates/app/src/bin/performance/task_084_gate.rs` и локальной документацией. Persistence schema, default runtime и tests не менялись на этапе `impl`.
- Проверено на impl: scoped `rustfmt --edition 2021`, `cargo check -p replatform-app --bin replatform-performance` и scoped `git diff --check` прошли. Подробное test evidence зафиксировано ниже.

# Verification plan

- На `test`: focused tests для нового runner/report и полный установленный workspace test workflow согласно repository quality contract; выполнить opt-in сценарий с `--assert` и повторным запуском.
- Сохранять фактические команды, seed, manifest, измерения, elapsed policy и итоговые counters.
- На `review`: проверить candidate-bound код/manifest и все claims о детерминизме, checkpoint boundary, росте затрат и ресурсах.
- На `quality`: использовать repository-defined fmt/check/Clippy/workspace tests и opt-in smoke. Не запускать фиксаторы на грязном дереве до проверки rewrite scope.
- Runtime, GUI, production, другие машины и масштабы остаются unverified, если не получены отдельные соответствующие evidence.

# Test evidence

- Добавлены пять focused regression tests в `crates/app/src/bin/performance/task_084_gate_tests.rs`: locked manifest/workload and unavailable dimensions; opt-in CLI parsing; negative `--assert` dimensions; full equal-seed/checkpoint continuation gate; historical-summary work-counter stability.
- Первый workspace test attempt выявил, что Cargo трактовал прямые `.rs`-файлы в `src/bin` как standalone binaries. Modules перемещены под `src/bin/performance/` и подключены через path attribute; повторный focused и workspace runs прошли.
- `cargo test -p replatform-app --bin replatform-performance`: 14 passed, 0 failed.
- `cargo test --workspace`: exit 0; app library 128 passed (526.92s), performance binary 14 passed; остальные workspace test targets и doc-tests завершились без failures.
- `cargo run -p replatform-app --bin replatform-performance -- --task-084-local --assert`: exit 0. Manifest: version 1, seed 42, 100 Sims (16/16/68), 365 days / 630720000 ticks, checkpoint day 182. Report: profile/repeat/continuation/growth all true, invariant violations 0, activity lookups 1168000, trace events 11848, 100/100 terminal work schedules, checkpoint save 52551 bytes, final save 52552 bytes; elapsed 51–104 ms across branches on this host.
- Reported elapsed values are this host's observation only. Queue peak and peak memory remain unavailable; full fixed-tick year, GUI, deployment and production runtime are not exercised.

# Scope Ledger

| Контур | Включён | Evidence/граница |
|---|---:|---|
| 100-Sim, 365-day local scheduler workload | Да | Versioned opt-in fixture; characterization only |
| Equal-seed repeat | Да | Canonical semantic state/report; exclude elapsed |
| Mid-year checkpoint continuation | Да | Existing persistence boundary; compare final state |
| Active-work growth under synthetic historical summary | Да | Existing counters; does not prove production catalog boundary |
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
| impl | - [x] | completed | 2026-10-08 | Добавлены opt-in 100-Sim/365-day semantic fast-forward profile, repeat/checkpoint comparison, growth check и явные measurement limits; scoped rustfmt, cargo check и diff check прошли. Тесты и runtime smoke не запускались. |
| test | - [x] | completed | 2026-10-08 | Focused binary tests 14/14, full workspace tests/doc-tests exit 0, opt-in CLI `--assert` smoke exit 0; exact results are recorded above. |
| review | - [ ] | pending | | Требует отдельного подтверждения. |
| quality | - [ ] | pending | | Требует отдельного подтверждения. |
| docs | - [ ] | pending | | Требует отдельного подтверждения. |
| done | - [ ] | pending | | Требует отдельного подтверждения. |
