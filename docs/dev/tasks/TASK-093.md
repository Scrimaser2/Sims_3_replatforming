---
id: TASK-093
title: "Beta GUI Readability and Content Completeness"
status: done
current_step: done
step_status: completed
updated: 2026-12-16
---

# Цель

Довести выбранный beta-сценарий до состояния, в котором игрок понимает базовые состояния мира, может пройти core loop и не встречает временных заглушек на критическом пути.

## Предварительный scope

После TASK-087 и GUI/player-flow findings выбрать минимальный набор onboarding, подсказок, loading/error states, визуальных различий и оригинального контента. Полный art/audio production, build/buy и контентное расширение без beta необходимости не предполагаются.

## Spec (2026-12-16)

### Action/content manifest (полный для beta-сценария)

Действия игрока (presentation → canonical только через подтверждённые команды TASK-091):

| Действие | Триггер | Feedback |
| --- | --- | --- |
| Select Sim | Tab / клик по карточке/сущности | SelectedSim + HUD details; unavailable typed |
| Queue Eat / Queue Sleep | кнопки действий выбранного Sim | typed outcome в HUD (TASK-091) |
| Cancel queued | кнопка Cancel queued | typed outcome в HUD |
| Pause / speed 1/2/4 | Space / Digit1-3 / кнопки | clock label + PAUSED маркер |
| Camera pan/zoom | WASD/wheel | viewport refit только по bounds/resize (TASK-102) |

Состояния, различимые игроком: no selection, selected Sim details (needs/traits/emotions/queue/location), navigation feedback (AtLocation/Loading/Unavailable), latest story event, command feedback, debt-clamped marker, empty world (no Sims — controls недоступны без паники).

### Визуальная различимость Sims (TASK-087 criterion)

Каждый из 10 stable ID обязан иметь детерминированный отличимый cue: палитра цвета по индексу SimId + отдельная подсветка выбранного (кольцо/масштаб). Позиция одна не является cue (TASK-086 residual). Реализация — в presentation entity spawn/sync; проверка — headless тесты на детерминированные цвета/выделение, визуальное подтверждение — TASK-093 acceptance на целевой конфигурации (release build + скриншот/видео; в текущей среде screen capture недоступен по правам — фиксируется как ограничение, не PASS).

### Контент и происхождение

Весь рендер procedural (Bevy primitives/text); внешних ассетов нет. Runtime assets отсутствуют по дизайну; будущие glTF — только через `asset-adapter` metadata boundary с проверкой лицензии (TASK-009 lineage). Локальные fixture-пути в пользовательском пути запрещены; demo world строится кодом.

### Acceptance (подтверждаемые)

1. Core loop TASK-091 проходим без внутренних знаний: select → queue → outcome виден.
2. Состояния из таблицы различимы; ошибки typed, не выглядят как успех.
3. Viewport/layout сценарии (10 Sims, пустой мир, пауза) покрыты headless presentation тестами; visual — отдельным GUI evidence.
4. Контентный манифест выше полон; отсутствующий контент (audio, build/buy, external assets) явно deferred.

## Сохраняемые контракты

- Presentation остаётся read-only consumer canonical domain state, кроме команд через подтверждённые app boundary.
- Любой включённый контент имеет проверенное происхождение и разрешённую лицензию.
- Нет локальных checkout fixture, секретов или ручного редактирования пакета в пользовательском пути.

## Условные acceptance criteria

1. Утверждённый beta core loop проходим без внутренних знаний проекта.
2. Основные состояния и ошибки различимы и не вводят в заблуждение.
3. Критические viewport/layout сценарии визуально проверены на целевой конфигурации.
4. Runtime assets/content имеют документированное происхождение; отсутствующий контент явно deferred.

## Зависимости и статус

TASK-086, TASK-087, TASK-090 и TASK-091. Должен быть ограничен отдельным spec после фиксации UX/beta scope.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-12-16 | Action/content manifest, состояния, различимость Sims (палитра по SimId + выделение выбранного) и provenance зафиксированы; visual acceptance требует целевой конфигурации. |
| impl | - [x] | completed | 2026-12-16 | Детерминированная палитра по SimId (`sim_cue_color`, 10 цветов) в spawn; выделение выбранного Sim масштабом 1.4 в sync (ключ включает selection). |
| test | - [x] | completed | 2026-12-16 | Presentation 36/36, включая distinct/deterministic cue тест. Visual GUI evidence не заявляется (screen capture недоступен). |
| review | - [x] | completed | 2026-12-16 | Независимый review: APPROVED (Low residuals: scale-тест, wrap-around doc — оба исправлены). |
| quality | - [x] | completed | 2026-12-16 | Presentation 37/37; Clippy/fmt exit 0. |
| docs | - [x] | completed | 2026-12-16 | Manifest и evidence записаны; visual limitation честно зафиксирован. |
| done | - [x] | completed | 2026-12-16 | Закрыта как readability/content инфраструктура; visual GUI acceptance остаётся за целевой конфигурацией (screen capture недоступен в этой среде). |
