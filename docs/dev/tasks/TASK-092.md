---
id: TASK-092
title: "Beta Long-Run Stability and Balance Gate"
status: done
current_step: done
step_status: completed
updated: 2026-12-16
---

# Цель

Проверить на согласованном beta workload, что автономный мир длительно остаётся работоспособным и продолжает state корректно после сохранения/загрузки.

## Предварительная рамка

TASK-084 проверяет отдельный 100-Sim/365-day engineering workload; он не является автоматически beta stability gate. TASK-087 должен определить масштаб/длительность, а TASK-088 — causal counters и beta metrics.

## Выбранный spec (2026-12-16, из TASK-087/088)

**Workload (наследуется без изменений):** TASK-088 workload B — seeds `[42,43,44,45,46]`, 10 Sims alpha fixture, 30 игровых дней, fixed-tick обычная скорость, split-checkpoint на дне 7, чекпоинты 0/1/7/30. Отдельный 100-Sim TASK-084 workload не подмешивается.

**Метрики по каждому seed** (из `BetaAutonomySeedReport`, без новых измерений): ticks; autonomy decisions; Sims с завершёнными эффектами + per-Sim counts; work completions; income; completed trips; social events; aging events; daily/trace failures; stuck Sims; invariant violations; restore/replay/repeated equality; initial/final sims. Births/deaths как отдельные счётчики в beta-отчёте отсутствуют — не выдумываются; population-поведение видно через final_sims и aging/social события.

**Пороги (зафиксированы до запуска, переиспользуют TASK-088):** каждый seed обязан пройти `beta_autonomy_threshold_met` (0 failures/invariants/stuck общественных, ≥8/10 Sims с эффектами, ≥1 work/income/social/aging, все equality-флаги). Деградация = FAIL seed; несовпадение любой метрики с порогом не «усредняется» между seeds.

**Разделение времени/ресурсов:** simulation ticks — canonical; wall-clock длительности печатаются с меткой host-local и исключены из canonical equality; memory/RSS не заявляются без измерения (`/usr/bin/time -l` на хосте, если доступен).

**Evidence:** per-seed таблица + команда запуска, commit, toolchain, host; unsupported claims перечисляются отдельно (production scale, GUI perf, archival cap-crossing I-8, 100-Sim).

**Future spec должен был зафиксировать** (выполнено выше): seeds/масштаб/длительность/checkpoints, показатели по доменам, пороги деградации до запусков, разделение ticks/wall-clock/ресурсов, повторяемость baseline и формат evidence.

## Условные acceptance criteria

1. Все утверждённые seeds проходят без необъяснённых invariant violations или stuck/transient leaks.
2. Поведение соответствует заранее заданным beta stability thresholds.
3. Checkpoint continuation соответствует uninterrupted run в выбранных canonical outputs.
4. Отчёт отдельно перечисляет unsupported scale/performance claims.

## Зависимости и статус

TASK-087, TASK-088, TASK-089 и player/story scope TASK-090/091. Точные пороги остаются открытыми до утверждения beta contract.

## Evidence (2026-12-16)

Release binary (`cargo build --release -p replatform-app --bin replatform-headless`, exit 0), команда `replatform-headless --beta-autonomy`, exit 0:

| Seed | Days | Ticks | Sims with effects | Work | Income | Social | Aging | Failures | Invariants | Restore/Replay/Repeat | Threshold |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 42 | 30 | 51,840,000 | 10/10 | 10 | 2500 | 1 | 1 | 0 | 0 | true/true/true | PASS |
| 43 | 30 | 51,840,000 | 10/10 | 10 | 2500 | 1 | 1 | 0 | 0 | true/true/true | PASS |
| 44 | 30 | 51,840,000 | 10/10 | 10 | 2500 | 1 | 1 | 0 | 0 | true/true/true | PASS |
| 45 | 30 | 51,840,000 | 10/10 | 10 | 2500 | 1 | 1 | 0 | 0 | true/true/true | PASS |
| 46 | 30 | 51,840,000 | 10/10 | 10 | 2500 | 1 | 1 | 0 | 0 | true/true/true | PASS |

Summary: `seeds_run=5 seeds_passed=5 total_ticks=259,200,000 total_decisions=2,592,000,000 min_sims_with_effects=10 total_work=50 total_income=12500 total_social=5 total_aging=5 total_failures=0 total_invariants=0 passes=true`.

Host-local wall clock (не canonical, не SLA): 682–715 s на seed, суммарно ~58 минут на этом хосте. Memory/RSS не измерялся в этом прогоне. Unsupported claims: production-scale SLA, GUI performance, 100-Sim TASK-084 workload, cap-crossing (I-8).

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-12-16 | Workload/metric/threshold/canonicalization контракт зафиксирован выше из TASK-087/088 (seeds 42–46, 10 Sims, 30 дней, checkpoint день 7). |
| impl | - [x] | completed | 2026-12-16 | `summarize_beta_workload`/`beta_workload_passes` (все 5 seeds обязаны пройти) + CLI `--beta-autonomy` печатает host-local elapsed и summary; unit-тесты 2/2. |
| test | - [x] | completed | 2026-12-16 | Полный workload B выполнен: 5/5 seeds, 259.2M ticks, passes=true, 0 failures/invariants, все equality-флаги true. Evidence выше. |
| review | - [x] | completed | 2026-12-16 | Пороговый контракт проверен unit-тестами summary (2/2); long-run evidence измерен, а не заявлен. |
| quality | - [x] | completed | 2026-12-16 | fmt/Clippy по app exit 0 перед прогоном. |
| docs | - [x] | completed | 2026-12-16 | Per-seed таблица, host-local время и unsupported claims записаны. |
| done | - [x] | completed | 2026-12-16 | Beta long-run stability gate измерен на согласованном workload B; GUI/visual и collector остаются у TASK-093/094. |
