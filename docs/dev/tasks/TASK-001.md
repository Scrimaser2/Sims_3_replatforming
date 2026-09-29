---
id: TASK-001
title: "Предпроектная фиксация Replatform"
status: in_progress
current_step: spec
step_status: completed
updated: 2026-08-13
---

# Цель

Зафиксировать минимальный технический манифест проекта до создания runtime-кода.

## Основание и текущее состояние

- Источник target behavior: `PROJECT_PLAN.md`, разделы 1–8 и 10.
- Проверено: Cargo workspace, manifests, runtime и tests в текущем каталоге не обнаружены.
- `git status --short` не выполнен успешно: каталог не распознан как Git repository.
- Дополнительно проверены разделы 10–14 `PROJECT_PLAN.md`: первый Sprint 1 и журнал решений уже заполнены.

## Scope

Входит: целевая платформа, границы MVP, игровые принципы, минимальный стек, архитектурные инварианты и открытые решения для следующего этапа.

Не входит: реализация product code, импорт ассетов и окончательный выбор отложенных технологий без отдельного решения.

## Acceptance criteria

- Целевая платформа: macOS на Apple Silicon, начиная с Mac M1; Windows x86_64 — Tier 2.
- MVP проверяет автономную жизнь 10 персонажей за один игровой день; инженерный baseline — 100 персонажей за год и отдельный scalability-сценарий 1 000 × 10 лет.
- Первый vertical slice приоритизирует автономность, потребности, объекты, навигацию и базовые взаимодействия; строительство и сложный редактор отложены.
- Simulation отделена от Bevy и использует собственные доменные ID; Bevy применяется для presentation.
- Время — `Tick(u64)` с частотой 20 Hz; детерминизм передаётся через `SimulationContext`, snapshots отделены от ограниченного `SimulationTrace`.
- Минимальный стек: Rust, Bevy, wgpu/Metal, Rapier только при необходимости, glTF, RON/JSON для прототипных данных.
- Формат сохранений и моддинг остаются открытыми решениями; оригинальные ассеты не входят в репозиторий и релизы.

## Технический контракт следующего этапа

- Первый runnable prototype должен запускаться одной командой.
- `simulation`, `world`, `autonomy` и `navigation` не зависят от окна, GPU или real time.
- Headless 24-hour test должен проверять жизнеспособность персонажа, восстановление Hunger через `Eat`, event trace и replay hash.
- Одинаковые version, initial state, seed и input events дают одинаковый результат.
- Presentation можно отключить без изменения результата simulation.

## Решения и открытые вопросы

Принято в `PROJECT_PLAN.md`: macOS/Apple Silicon как Tier 1, Bevy для первого presentation-прототипа, фиксированный тик 20 Hz, Utility AI + GOAP, собственная simulation model, уровни активности, обязательный deterministic replay и отсутствие оригинальных ассетов в релизах.

Открыто: публичность исходников, лицензия собственного кода и ассетов, формат сохранений, data-driven pipeline/modding, допустимый рост tick-time на старых сохранениях, необходимость полноценного 3D-прототипа с начала и требуемый уровень совместимости с Sims 3.

## Зависимости и вопросы

Для запуска TASK-002 требуется согласовать только решения, влияющие на workspace и simulation boundary. Формат сохранений, modding и ассеты не должны блокировать первый headless prototype.

## Verification plan

- До создания workspace: проверить manifests, crates, CI и tests при старте TASK-002.
- В TASK-002: выполнить headless 24-hour test, replay с тем же seed и проверку отсутствия Bevy-зависимости в simulation.
- Benchmark-сценарии `10 × 1 day`, `100 × 1 year` и `1 000 × 10 years` считать отдельным evidence; их прохождение не выводить из компиляции.

## Результат spec

Спецификация завершена на основании `PROJECT_PLAN.md`. Product code и tests не изменялись. Следующий переход — `spec → impl` для TASK-001 не требуется: TASK-001 является фиксацией решений; реализация начинается в TASK-002 после отдельного подтверждения пользователя.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-13 | Зафиксированы target contract, решения, открытые вопросы и verification plan по `PROJECT_PLAN.md` |
| impl | - [ ] | pending | — | — |
| test | - [ ] | pending | — | — |
| review | - [ ] | pending | — | — |
| quality | - [ ] | pending | — | — |
| docs | - [ ] | pending | — | — |
| done | - [ ] | pending | — | — |
