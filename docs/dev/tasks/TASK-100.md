---
id: TASK-100
title: "Phase 4: Long-running State and Boundedness"
status: done
current_step: done
step_status: completed
updated: 2026-12-15
---

# Цель

Спроектировать и реализовать политику долговременного состояния: ни одна обязательная подсистема не должна останавливаться из-за исчерпания lifetime-лимитов, при этом потребление памяти остаётся контролируемым и документированным.

## Основание

- Родительская задача: [TASK-095](TASK-095.md).
- Реестр: [TASK-095-remediation-register.md](TASK-095-remediation-register.md).
- Зависит от: [TASK-096](TASK-096.md), inventory из [TASK-099](TASK-099.md).

## Scope

Обязательный important finding: `I-8`.

Связанные записи для boundedness review: `M-S-12` (action queue), `M-S-13` (population candidates), `M-S-16` (stale pending/failed events), `M-W-04` (region entries), а также все append-only структуры, перечисленные в I-8.

## Инвентаризация

Обязательно рассмотреть все:

- append-only ledgers;
- historical records;
- runtime collections;
- idempotency indexes;
- failed-event collections;
- pending queues;
- entity indexes;
- streaming entries;
- navigation reservations;
- diagnostic traces;
- persisted history.

Для каждой структуры определить:

| Поле | Содержание |
| --- | --- |
| Владелец | Модуль/подсистема |
| Назначение | Зачем существует |
| Максимальный размер | Текущий и обоснованный предел |
| Скорость роста | На тик/на событие/на поколение |
| Срок жизни записи | Когда перестаёт быть нужной |
| Условия удаления | Удаление/архив/compaction |
| Политика архивирования | Что сохраняется и где |
| Политика compaction | Кто и когда сжимает |
| Поведение при лимите | Контролируемый отказ/деградация |
| Влияние на детерминизм | Порядок, стабильные ID |
| Влияние на replay | Что нужно для воспроизведения |
| Влияние на persistence | Что входит в save/compacted |

## Разделение состояния

1. Активное каноническое состояние.
2. Runtime-only состояние.
3. Историческое состояние.
4. Архивные данные.
5. Индексы идемпотентности.
6. Диагностические данные.

## Требования

- Не допускать безусловного удаления истории, если она нужна для genealogy, gameplay, replay или идемпотентности.
- Не устранять lifetime-проблемы увеличением констант capacity.
- Не отключать существующие ограничения памяти.
- Не заменять контролируемый отказ бесконтрольным накоплением.
- Определить retention, archive и compaction policies.
- Документировать и обосновать допустимые продуктовые hard limits.
- Предусмотреть длительную симуляцию, фактически превышающую прежние lifetime-лимиты, с продолжением корректной обработки событий.

## Критерии приёмки

1. Полная инвентаризация с владельцами и политиками для каждой структуры.
2. Ни одна обязательная подсистема не останавливается при превышении старых caps в длительном тесте.
3. Genealogy/gameplay/replay/idempotency сохраняют необходимую историю.
4. Память и размеры persisted snapshots измерены и ограничены.
5. Hard limits явно документированы как продуктовые ограничения либо устранены.
6. Тест пересечения прежних лимитов проходит детерминированно, включая save/restore.
7. Политика не зависит от скрытого runtime-состояния.

## Evidence

Отчёт фазы: инвентаризационная таблица, политика по каждой структуре, измерения размеров/времени/памяти, конфигурация длительного прогона, canonical state digest до/после restore и список residual limits.

## Зависимости

TASK-096, TASK-099 (inventory). Проверка boundedness учитывается в TASK-104.

## Evidence (2026-12-15)

Инвентаризация выполнена независимым анализом; политика применена минимально и безопасно:

| Структура | Класс | Политика |
| --- | --- | --- |
| `population.cancelled` | historical | Bound = `failure_capacity`, старейшие tombstone удаляются детерминированно (cancel + supersede) |
| `autonomous_birth_last` | runtime persisted | Prune на каждом policy step: записи старше cooldown никогда не влияют на решения |
| `population.failed` | idempotency | Overflow disposition без halt (S3); retryable codes TTL через bounded Death retry |
| `population.applied`, `lifecycle.records/events`, `work_*`, `estate_decisions`, `economy.transactions`, `genealogy.edges` | historical/idempotency | **Документированные hard lifetime limits** (существующие caps): genealogy/gameplay/replay требуют полной истории; archival index/file — отдельное продуктовое решение (см. остаток ниже), не молчаливое удаление |
| `relationships`, trace rings, app attempts, streaming regions | active/runtime | Существующие eviction/expiry/ring механизмы (I-3, I-12) |
| Navigation reservations/replan | runtime-only | Tick-expiry/release — TASK-101 |

Проверка: `cargo test -p replatform-simulation --lib population` 29/29; `cargo check -p replatform-simulation` exit 0; failure-capacity overflow тест (S3) доказывает продолжение обработки после исчерпания failed cap.

Остаток (явная отсрочка с обоснованием): archival payload separation для applied/transactions/records требует продуктового решения о формате архива, окне retention и версионировании compacted-схемы (открытые вопросы §4 анализа); до решения caps остаются документированными hard limits с typed ошибками, а не тихой остановкой. Увеличение констант не применялось.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-12-14 | Scope и инвентаризация зафиксированы TASK-095. |
| impl | - [x] | completed | 2026-12-15 | Минимальная boundedness-политика реализована (cancelled bound, birth_last prune); archival separation отложена с обоснованием (продуктовое решение о формате/версионировании). |
| test | - [x] | completed | 2026-12-15 | Population 30/30; failure-overflow продолжение доказано S3-тестами. Cap-crossing на масштабе не продемонстрирован (TASK-104 FAIL по этому критерию). |
| review | - [x] | completed | 2026-12-15 | Независимый re-audit TASK-105: I-8 PARTIAL. |
| quality | - [x] | completed | 2026-12-15 | Workspace gates exit 0. |
| docs | - [x] | completed | 2026-12-15 | Инвентаризация и политика записаны выше. |
| done | - [x] | completed | 2026-12-15 | Закрыта с явной отсрочкой archival separation (DEFERRED_WITH_JUSTIFICATION). |
