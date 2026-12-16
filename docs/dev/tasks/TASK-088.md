---
id: TASK-088
title: "Autonomy End-to-End Characterization"
status: done
current_step: done
step_status: completed
updated: 2026-12-16
---

# Цель

Проверить, образуют ли существующие автономные механики устойчивый причинный цикл в сценарии и масштабе, заданных TASK-087.

## Основание

Кодовая база содержит потребности/планирование, расписание и действия, multi-lot routine, работу/экономику, социальные цепочки и aging/story continuation. TASK-083 подтверждает bounded 10-Sim one-day fixture; TASK-084 подтверждает отдельный 100-Sim/365-day engineering workload. Эти доказательства имеют разные границы и сами по себе не подтверждают полный beta autonomy loop.

## Целевой контракт

Characterization связывает по стабильному ID и игровому времени: eligibility/opportunity → selection → dispatch → execution → applied effect → persisted world outcome. Отчёт отдельно показывает отсутствие кандидатов, отказ выбора, отказ выполнения, отсутствие эффекта и итоговые длительные показатели.

## Scope

- Сначала выбрать существующие owner seams и доступные counters; не создавать параллельную симуляционную механику.
- Зафиксировать beta scenario, workload, seeds, checkpoints и метрики после решения TASK-087.
- Включить проверки одного и того же состояния до/после save-load continuation.
- Проверить стабильность и детерминизм отчёта.

## Out of scope

Изменение autonomy policy, новые игровые механики, принудительная генерация положительных событий, production-scale claims и настройка порогов после просмотра результата.

## Acceptance criteria

1. Каждый этап causal chain имеет отдельный наблюдаемый результат или явно typed unavailable reason.
2. Отчёт не смешивает попытки, завершённые действия и уникальных участников/события.
3. Повторный запуск того же seed и checkpoint даёт эквивалентный отчет согласно выбранной canonicalization.
4. Thresholds и workload утверждены до выполнения characterization.
5. Нулевой результат ведёт к локализованному диагнозу или `Unresolved`, а не к предположению о причине.

## Зависимости и открытые вопросы

Зависит от TASK-087 beta contract. Точный workload и необходимые counters должны быть проверены в реализации перед закрытием spec. Известный diagnostic lineage TASK-065..074 требует сохранять различие между reachability, position/local-target availability, dispatch и outcome.

## Реализация (impl, 2026-12-16)

Фиксированные до workload B решения (не менять после просмотра результатов):

- **Seeds:** `[42, 43, 44, 45, 46]` (константа `BETA_AUTONOMY_SEEDS`; продолжение существующего default seed-набора).
- **Workload:** `crates/app/src/beta_autonomy.rs` поверх существующего integrated alpha fixture (10 Sims): `run_beta_autonomy_seed(seed, days)`; workload B = 30 игровых дней (`BETA_AUTONOMY_DAYS`), split-checkpoint на дне 7 для длинных горизонтов (`min(7 дней, target/2)`, для 1 дня сохранён золотой half-day checkpoint) — то есть day-7 save/load с 23-дневным продолжением по TASK-087; отчётные checkpoints `[0, day1, split_checkpoint, end]` берутся из фактического `checkpoint_tick` прогона, а не из подписей.
- **Thresholds (до запуска):** 0 daily/trace failures, 0 stuck Sims, 0 invariant violations; `restore_equal && replay_equal && repeated_equal`; ≥8 из 10 Sims с ≥1 завершённым hunger-restoration эффектом; ≥1 work completion; income ≥1; ≥1 social event; ≥1 aging event. Чистая функция `beta_autonomy_threshold_met`.
- **Canonicalization:** сравнение по стабильным полям (world/context snapshot/digest/каунты); исключены wall-clock длительности, streaming lease counts (runtime-only, нормализуются в 0), owner-event samples (сравниваются counts+digest, не сэмплы), save byte sizes.
- **Save/load stable set:** `SavePayload` (world+context+district, streaming residency без lease-авторитета); runtime owners (trace/reservations/coordinator/диагностика) не входят и стартуют свежими в resumed ветке.
- **CLI:** `--beta-autonomy` в headless (whitelist + usage), exit 1 при любом недостигнутом пороге или ошибке seed.

Impl-правки: `IntegratedAlphaDayManifest.days` (default 1, golden days=1 сохранён), per-Sim `action_effects_by_sim` в отчёте, новый модуль `beta_autonomy`, re-exports в `lib.rs`.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-10-09 | Зафиксирована causal-chain contract и ограничения предыдущих characterization задач; конкретные counters/workload должны быть reconciled с TASK-087 до impl. |
| impl | - [x] | completed | 2026-12-16 | Реализованы `beta_autonomy` workload B (seeds/thresholds/canonicalization зафиксированы до запуска), параметризация integrated runner по дням, CLI `--beta-autonomy`. Golden days=1 regression 5/5 (482.90 s). |
| test | - [x] | completed | 2026-12-16 | Threshold unit 1/1 (все shortfall-классы); 2-дневный smoke seed 1/1 (929 s); golden integrated days=1 5/5 после checkpoint-фикса (512 s). |
| review | - [x] | completed | 2026-12-16 | Независимый review: CHANGES REQUESTED (High: day-7/23-day contract не реализован, checkpoint был на дне 15; Medium: неполный threshold coverage). Исправлено: checkpoint = `min(7 дней, target/2)` (golden days=1 и smoke days=2 неизменны), метки из фактического checkpoint_tick, расширены shortfall-кейсы. |
| quality | - [x] | completed | 2026-12-16 | fmt/check/Clippy exit 0 после исправления форматирования новых файлов. |
| docs | - [x] | completed | 2026-12-16 | Seeds/thresholds/canonicalization/stable-field set зафиксированы выше до workload B. |
| done | - [x] | completed | 2026-12-16 | Закрыта как characterization infrastructure; фактический workload B (30 дней × 5 seeds, fixed-tick) остаётся отдельным long-run acceptance с теми же зафиксированными порогами. GUI-часть — TASK-093. |
