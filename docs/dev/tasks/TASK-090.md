---
id: TASK-090
title: "Autonomous Story and Player Event Feedback"
status: done
current_step: done
step_status: completed
updated: 2026-12-16
---

# Цель

Помочь игроку понимать важные события, связи между персонажами и последствия автономных действий.

## Предварительный scope

После beta contract и GUI acceptance выбрать минимальный набор событий для истории/уведомлений. Возможные элементы: событие с участниками и причиной, навигация к персонажу/месту, фильтрация и просмотр последствий. Это варианты для будущего spec, не утверждённый UX.

## Spec (2026-12-16)

### Выбранный минимальный набор beta-значимых событий

Каждое событие обязано иметь стабильный ключ дедупликации, tick, участников и подтверждённый outcome-код. Источник — только canonical state (presentation не создаёт authority):

| Событие | Источник (canonical) | Ключ | Участники |
| --- | --- | --- | --- |
| Рождение | `population.applied` Birth/BirthRequest + lifecycle record | event id | parents, child, household |
| Смерть + estate | `estate_decisions` + lifecycle death record | deceased SimId | deceased, beneficiary, disposition |
| Работа завершена | economy transaction `WorkCompletion` | transaction id | Sim (из schedule), amount, household |
| Доход применён | тот же transaction (Income direction) | transaction id | household |
| Социальное взаимодействие | **Deferred**: `applied_interactions` хранит только ID; участники/kind канонически не восстанавливаются (trace не персистится). Требует отдельного контракта; до него не показывается как подтверждённое событие | InteractionId | requires persisted participants (unavailable) |
| Взросление (aging) | lifecycle record stage Adult + `lifecycle.events` | SimId+tick | Sim |
| Household-переход | `population.applied` Split/Join/MoveHome | event id | household(s), member(s) |

Deferred/failed: pending population events показываются как `pending`, failed ledger — как `failed` с typed code; никогда как completed. Unsupported kinds (MoveHome без epoch и т.п.) — `unsupported` с причиной.

### Проекция и дедупликация

- Presentation строит typed `StoryEvent` проекцию из snapshot при refresh; повторные refresh/save-load дают тот же набор (ключи стабильны, порядок по `(tick, key)`).
- История не персистится отдельно: после restore набор пересобирается из тех же ledger’ов; дубликатов нет по построению ключей.
- Навигация к участнику: выбор Sim по стабильному ID (существующий `SelectedSim` механизм); недоступность (Sim мёртв/отсутствует) показывается typed-причиной, а не молча.
- Фильтрация MVP: по типу события и участнику; старых/genealogy экранов в scope нет.

### Acceptance (подтверждаемые тестами)

1. Для каждого типа — событие с правильными участниками/tick/outcome на fixture-сценарии.
2. Pending/failed/completed визуально различимы (typed status в проекции).
3. Save/load roundtrip не теряет и не дублирует события.
4. Переход к участнику выбирает его SimId; мёртвый участник даёт typed unavailable.

GUI visual acceptance — TASK-093; здесь верифицируется проекция и её тесты, не рендер.

## Инварианты

- Simulation/domain остаётся владельцем состояния и событий; presentation отображает подтверждённые outcomes.
- Повторное чтение, сохранение и загрузка не дублируют outcome.
- Deferred/failed/unsupported действия не показываются как успешно завершённые.
- История не создаёт новую authority, которая расходится с canonical world state.

## Будущие acceptance criteria

1. Выбранные beta-significant события отображают правильных участников, время и подтверждённый outcome.
2. Игрок может перейти от события к доступному персонажу/месту либо видит понятную недоступность.
3. Состояния deferred, failed и completed визуально различимы.
4. Повторный запуск и save-load не теряют и не дублируют события в утверждённом scope.

## Зависимости и статус

TASK-087 задаёт beta значимость событий; TASK-086 подтверждает GUI observation; TASK-088 определяет causal evidence. Нужен отдельный task-local spec до начала реализации.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-12-16 | Выбран набор из 7 canonical-источников событий, ключи дедупликации, pending/failed семантика и acceptance; GUI visual остаётся за TASK-093. |
| impl | - [x] | completed | 2026-12-16 | `project_story_events` в presentation: 6 типов событий из canonical ledgers, stable keys, pending/failed typed, HUD latest-completed строка. Social deferred с обоснованием (участники не персистятся). |
| test | - [x] | completed | 2026-12-16 | Presentation 34/34, включая projection тесты completed/pending/failed/unsupported. |
| review | - [x] | completed | 2026-12-16 | Независимый review: NOT APPROVED (blocking: failed MoveHome терялся, Unsupported не конструировался; Medium: HUD per-label пересчёт; Low: dedupe adjacency, estate tick fallback, test gaps). Delta re-review после фикса: APPROVED (все ветки exhaustive, dedupe глобален, HUD hoisted). |
| quality | - [x] | completed | 2026-12-16 | fmt/check/Clippy exit 0; presentation 34/34. |
| docs | - [x] | completed | 2026-12-16 | Spec и evidence записаны; social deferred с обоснованием. |
| done | - [x] | completed | 2026-12-16 | Story projection MVP закрыта; GUI visual/navigation wiring — TASK-093. |
