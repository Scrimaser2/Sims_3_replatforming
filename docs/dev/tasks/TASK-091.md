---
id: TASK-091
title: "Player Goals and Autonomy Intervention Loop"
status: done
current_step: done
step_status: completed
updated: 2026-12-16
---

# Цель

Сделать понятным, что игрок может делать в симуляции, и как его вмешательство сочетается с автономным поведением жителей.

## Открытое продуктовое решение

Нужно выбрать между наблюдением, заданием приоритетов, постановкой целей персонажам или ограниченным прямым управлением. Текущие источники не дают оснований выбрать модель без владельца продукта. Не реализовывать все варианты одновременно.

## Выбранный spec (2026-12-16, из TASK-087)

**Player model (TASK-087:36):** игрок управляет одним или несколькими выбранными Sims; остальные Sims автономны. Прямого управления камерой-кукловодом всех Sims нет.

**Core loop:** выбрать Sim (Tab/клик) → увидеть потребности в HUD → Queue Eat/Sleep → действие выполняется до/после автономных действий выбранного Sim → результат виден в HUD/feedback. Остальные Sims продолжают автономный цикл без изменений.

**Разрешённые player commands и typed outcomes:**

| Команда | Условие | Outcome |
| --- | --- | --- |
| Select(SimId) | Sim существует в проекции | Selected / unavailable (typed в HUD navigation) |
| Queue(Eat) | Sim выбран; в мире есть Fridge; очередь не полна | `QueuedFront(id)` или `QueuedBehindRunning(id)` |
| Queue(Sleep) | Sim выбран; в мире есть Bed; очередь не полна | аналогично |
| CancelFrontQueued | у выбранного Sim есть Queued (не Running) действие | `Cancelled(id)` / `NoQueuedAction` |
| TogglePause / SetSpeed | — | применяется со следующего кадра (TASK-102) |

**Приоритет vs autonomy:** player-действие ставится в начало очереди выбранного Sim, но никогда не вытесняет уже Running действие (тогда — в конец, outcome `QueuedBehindRunning`). Автономные Sims не затрагиваются. После выполнения player-действия autonomy выбранного Sim продолжается обычным planner’ом.

**Revalidation:** перед enqueue проверяется существование объекта (Fridge для Eat, Bed для Sleep) на момент команды; отказ — typed `MissingFoodObject`/`MissingBedObject` без мутации. Очередь ограничена canonical cap (1024); `next_action_id` не переполняется.

**Cancel/repeat/save-load:** Queued действия персистятся в `Sim.actions` snapshot’а и переживают save/load; Running отменить нельзя (typed отказ). Повторная команда после restore создаёт новое действие с новым монотонным ID — эффекты не дублируются реплеем, потому что команды не являются canonical событиями.

**Feedback:** каждая команда даёт typed outcome строку в HUD (`CommandFeedback`): queued/cancelled/rejected с причиной. GUI/domain граница: domain владеет очередью и выполнением; presentation только отправляет команды и показывает outcomes.

## Будущий spec должен зафиксировать

- один короткий core loop от старта до результата;
- список разрешённых player commands и typed outcome/error cases;
- приоритет игрока относительно autonomy planner и поведение при конфликте;
- отмену, повтор и восстановление после save/load;
- видимую обратную связь и границы ответственности GUI/domain.

## Условные acceptance criteria

1. Новый игрок завершает базовый сценарий по задокументированному пути.
2. Каждая поддержанная команда приводит к подтверждённому canonical outcome или объяснимому отказу.
3. Персонажи продолжают автономный цикл вне области явного вмешательства.
4. Save/load и повторные команды не теряют и не удваивают эффекты.

## Зависимости и статус

TASK-087 должен утвердить player model; TASK-086 должен дать GUI evidence. Далее TASK-088/089 подтверждают взаимодействие с autonomy. Этот документ не утверждает конкретную модель управления.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-12-16 | Player model из TASK-087:36 (управление выбранными Sims, остальные автономны); core loop, команды, приоритет, cancel/save-load и feedback зафиксированы выше. |
| impl | - [x] | completed | 2026-12-16 | `apply_player_queue`/`apply_player_cancel_front_queued` с revalidation, front-приоритетом без вытеснения Running, typed outcomes и HUD feedback; кнопка Cancel queued. |
| test | - [x] | completed | 2026-12-16 | Presentation 35/35, включая player queue/cancel/priority/revalidation и обновлённый typed UI тест (Fridge fixture). |
| review | - [x] | completed | 2026-12-16 | Независимый review: APPROVED (Low catch-all для не-Eat/Sleep kinds исправлен `UnsupportedKind`; Bed/QueueFull/next_action_id тесты добавлены). |
| quality | - [x] | completed | 2026-12-16 | Presentation suite и Clippy/fmt exit 0. |
| docs | - [x] | completed | 2026-12-16 | Spec и evidence записаны выше. |
| done | - [x] | completed | 2026-12-16 | Player intervention loop закрыт; GUI visual wiring — TASK-093. |
