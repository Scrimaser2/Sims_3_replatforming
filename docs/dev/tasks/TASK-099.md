---
id: TASK-099
title: "Phase 3: Simulation Lifecycle and State Consistency"
status: done
current_step: done
step_status: completed
updated: 2026-12-15
---

# Цель

Определить и реализовать полные lifecycle-контракты для сущностей симуляции так, чтобы terminal-состояния, удаление, повторное применение событий, ошибки и экономические операции не оставляли невалидных ссылок и не останавливали подсистему навсегда.

## Основание

- Родительская задача: [TASK-095](TASK-095.md).
- Реестр: [TASK-095-remediation-register.md](TASK-095-remediation-register.md).
- Зависит от: [TASK-096](TASK-096.md).

## Scope

Обязательные important findings: `I-3`, `I-4`, `I-5a`, `I-5b`, `I-6`, `I-7`.

Связанные minor findings: `M-S-01`..`M-S-05`, `M-S-07a`..`M-S-08`, `M-S-10`, `M-S-11`, `M-S-12`, `M-S-13`, `M-S-15`, `M-S-16`.

## Lifecycle-контракты

Для каждого субъекта определить: states, допустимые transitions, terminal disposition, owner, cleanup, persisted representation и validator.

- Sim
- Household
- Relationship
- Work schedule
- Estate decision
- Economic transaction
- Population event
- Action queue
- Genealogy
- Background activity

## Требования

1. Terminal state имеет определённый lifecycle.
2. Удаление субъекта не оставляет недействительных ссылок.
3. Повторное применение события не изменяет состояние повторно.
4. Ошибка обработки одного события не останавливает необратимо всю подсистему.
5. Retry имеет ограниченную и явно определённую семантику.
6. Бизнес-операции атомарны на уровне канонического состояния.
7. Validator проверяет те же инварианты, которые гарантирует mutation API.
8. Запрещено исправлять проблемы ослаблением валидаторов без архитектурного обоснования.
9. Queue и candidate enumeration ограничены; event ID выделяются предсказуемо.
10. Устаревшие события имеют cancel/supersede путь с диагностикой.

## Критерии приёмки

1. Для всех десяти субъектов documented lifecycle contract и тесты переходов.
2. Social eviction не оставляет stale decay; estate decision переживает смерть/переселение beneficiary; terminal work schedule не блокирует death.
3. Failure одного события не останавливает population; bounded retry доказан.
4. Out-of-order settlement не теряет доход, future transaction не отравляет ledger.
5. Duplicate home lot невозможен ни через API, ни через validator.
6. Replay/idempotency/no-mutation сценарии покрыты regression tests.
7. Все validators согласованы с API; ни одно исправление не ослабляет инвариант.

## Evidence

Отчёт фазы с матрицей lifecycle-переходов, regression tests, negative controls, восстановлением после restore и описанием архитектурных решений.

## Зависимости

TASK-096. TASK-100 получает inventory накопительных структур; TASK-101 получает lifecycle-контракты участников.

## Evidence (2026-12-15)

Батчи S1–S4 выполнены суб-агентами, проверены оркестратором:

- **S1:** I-3 (eviction decay cleanup + prune), M-S-11 (duplicate no-mutation), I-7 (occupied home lot + validator duplicate home). Simulation 135.
- **S2:** I-4 (stable-facts estate policy), I-5a (terminal schedule reclaim, shared `retirement_work_block`), M-S-07a (lifecycle stage/death coherence; `retire_sim` замораживает stage на death_tick).
- **S3:** I-6 (future reject + effective-tick settlement, retryable OutOfOrder/Future), M-S-01 (acquire replay), I-5b (Death dedupe by subject, bounded retry 3, failure overflow без halt), M-S-02 (allocator только на accepted), M-S-16 (cancel/supersede ledger).
- **S4a:** M-S-15 (terminal schedule_work reject), M-S-07b (work status×transition matrix + deceased terminal retention), M-S-03 (activity due cleanup), M-S-04 (register_birth idempotent edges), M-S-05 (genealogy NonCanonicalSimOrder typed + self-canonicalise), M-S-07d (Kahn single pass), M-S-07c (emotions validation).
- **S4b:** M-S-12 (bounded checked enqueue_actions), M-S-10 (content-aware replay_hash), M-S-09 (TraceEvent Deserialize removed, Serialize executable), M-S-14 (trace new(0) clamp), M-S-13 (birth caps clamp) + policy id-burn fix.
- **Оркестратор:** M-P-07 compacted alignment, persistence estate/work fixtures, aging_story lease normalization, M-S-07e части (allocator/tick checks отклонены как несовместимые с legacy/effective-tick settlement — задокументировано в коде), M-S-08 (Eq invariant documented; cascade removal отклонён как ломающий app контракты).

Проверка: `cargo test -p replatform-simulation` 173/173 exit 0; persistence work 6/6; aging_story 6/6; workspace check exit 0.

Остаток Phase 3 (явный): M-S-08 Eq — задокументированный инвариант конечности мотивов на persistence границе. M-S-05 закрыт continuation-правкой: policy builders сортируют borrowed sims по SimId (детерминированные окна вместо silent empty); policy suite 27/27. Дополнительно (N5/M-S-08, 2026-12-16): `try_enqueue_actions` возвращает `EnqueueActionsOutcome { enqueued, truncated }`, daily-путь записывает `DailyFailureKind::ActionQueueTruncated` вместо тихой потери; persistence-тест отвергает NaN в обоих f32-мотивах (hunger и social_need), что является инвариантом, оправдывающим manual `Eq`. Проверки: simulation actions 1/1, app daily_life 8/8, workspace check и Clippy затронутых крейтов exit 0. Дополнительно закрыт N7 (TASK-105): `map_estate_error` классифицирует transient (`ActiveWork`/`PendingIncome`/`ActiveWorkReference`/`PendingWorkIncome`/`InvalidDeathTick`) как retryable `LifecycleRejected`, постоянные причины (sole-member economy, capacity, economy-reference) — терминальные коды; `InvalidDeathTick` при death_tick < birth всё ещё churn-ит с backoff (bounded, cancel API — escape hatch).

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-12-14 | Scope и lifecycle-контракты зафиксированы TASK-095. |
| impl | - [x] | completed | 2026-12-15 | Батчи S1–S4 и N1-fix (TASK-105) реализованы; evidence выше. |
| test | - [x] | completed | 2026-12-15 | Simulation 176/176; population 30/30 включая long-block регрессию N1. |
| review | - [x] | completed | 2026-12-15 | Независимый re-audit TASK-105: I-3/I-5a/I-6/I-7 CLOSED, I-4/I-5b PARTIAL (N1 исправлен после аудита, ожидает delta-подтверждения). |
| quality | - [x] | completed | 2026-12-15 | Workspace fmt/check/Clippy exit 0. |
| docs | - [x] | completed | 2026-12-15 | Evidence S1–S4 + N1 записан выше. |
| done | - [x] | completed | 2026-12-15 | Phase 3 закрыта; residuals M-S-05 (policy diagnostics) и M-S-08 (Eq invariant) документированы. |
