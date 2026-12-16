---
id: TASK-102
title: "Phase 6: Presentation and Fixed-tick Authority"
status: done
current_step: done
step_status: completed
updated: 2026-12-15
---

# Цель

Восстановить архитектурный авторитет fixed-tick симуляции в presentation, ограничить работу за кадр и привести presentation-состояние в соответствие с каноническим состоянием симуляции.

## Основание

- Родительская задача: [TASK-095](TASK-095.md).
- Реестр: [TASK-095-remediation-register.md](TASK-095-remediation-register.md).
- Зависит от: [TASK-096](TASK-096.md).

## Scope

Обязательный important finding: `I-13`.

Связанные minor findings: `M-PR-01`, `M-PR-02`, `M-PR-03`, `M-PR-04`, `M-PR-05`.

## Требования

1. Simulation time отделено от render time.
2. Fixed-tick authority соответствует архитектурной документации.
3. Pause и speed multiplier имеют определённую семантику.
4. Catch-up ограничен по объёму работы за кадр.
5. Длительная остановка процесса не приводит к зависанию интерфейса.
6. Политика накопленного simulation debt явно определена.
7. Нельзя молча пропускать канонические simulation ticks.
8. Presentation не является альтернативным источником канонического состояния.
9. Изменения симуляции корректно отражаются в presentation.
10. Пустой мир, выбор Sim и camera refit обрабатываются корректно.
11. HUD и проекция не обновляются неограниченно на паузе.

## Критерии приёмки

1. Advance/projection выполняются в определённом schedule с `Time<Fixed>` (предпочтительно `FixedUpdate`, 20 Hz), а pause/speed — через `Time<Virtual>`.
2. Catch-up за кадр ограничен; большой real delta не приводит к тысячам шагов.
3. Pause/speed semantics покрыты regression tests.
4. Накопленный debt не пропускает ticks молча; политика документирована.
5. Headless schedule regression с большим delta проходит и имеет negative control.
6. Entity reconciliation отражает добавление/удаление сущностей.
7. Пустой мир не паникует; Tab и camera refit согласованы; константы не дублируются.
8. GUI acceptance выполнен фактическим запуском приложения либо явно оставлен незакрытым с указанием блокирующего ограничения среды. Без запуска GUI нельзя писать «GUI acceptance выполнен».

## Evidence

Отчёт фазы: schedule configuration, headless timings/steps, GUI evidence (screenshot или явное `not verified`), изменения HUD/projection, ограничения среды.

## Зависимости

TASK-096. GUI-часть может быть заблокирована отсутствием GPU; это фиксируется, а не подменяется PASS.

## Evidence (2026-12-15)

Суб-агент реализовал Phase 6 только в `crates/presentation/**`:

- **I-13:** advance+projection перенесены из `Update` в `FixedUpdate`; `Time<Fixed>` = 20 Hz; pause/speed через `Time<Virtual>` (`max_delta=250ms`); catch-up cap 4 шага/кадр (`MAX_FIXED_STEPS_PER_FRAME`), отброшенный debt считается в `ClampedSimulationDebt` и показывается в HUD — canonical ticks молча не пропускаются, при перегрузке sim идёт slow-motion.
- **M-PR-01:** empty world без паники (`first_mut`). **M-PR-02:** version/dirty gating проекции и HUD (без клонирования на паузе при неизменных входах), HashMap lookup вместо O(n·m). **M-PR-03:** entity reconciliation spawn/despawn по stable ID. **M-PR-04:** Tab None→первый Sim. **M-PR-05:** camera key включает bounds; константы панелей централизованы.
- Проверка: presentation 32/32 (16 новых тестов, включая negative control 4800 ticks без clamp), Clippy clean, fmt clean.
- **GUI limitation:** приложение запускалось процессом на 12 s без паники; окно/рендер не наблюдались и скриншоты не снимались, поэтому визуальный GUI acceptance остаётся **NOT VERIFIED** (критерий 8 не закрыт фактическим рендером; это tracked residual, не PASS).

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-12-14 | Scope и fixed-tick требования зафиксированы TASK-095. |
| impl | - [x] | completed | 2026-12-15 | FixedUpdate/Virtual/cap и M-PR-01..05 реализованы; evidence выше. |
| test | - [x] | completed | 2026-12-15 | Presentation 32/32, включая headless schedule regressions. |
| review | - [x] | completed | 2026-12-15 | Независимый re-audit TASK-105: I-13 PARTIAL (GUI visual unverified), M-PR CLOSED. |
| quality | - [x] | completed | 2026-12-15 | Workspace fmt/check/Clippy exit 0. |
| docs | - [x] | completed | 2026-12-15 | Evidence и GUI limitation записаны выше. |
| done | - [x] | completed | 2026-12-15 | Phase 6 закрыта; GUI acceptance — открытый residual среды. |
