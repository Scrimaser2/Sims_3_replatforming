---
id: TASK-076
title: "Needs, Traits, Emotions and Autonomy Integration"
status: pending
current_step: spec
step_status: ready
updated: 2026-10-01
---

# Цель

Собрать существующие motives, traits, emotions и autonomy в один наблюдаемый alpha gameplay loop, чтобы Sim принимал решения, похожие на Sims 3.

# Зависимости

TASK-075.

# Scope

- минимальный набор needs/traits/emotions для alpha;
- priority rules между needs, traits, emotions и текущим action;
- action chain не менее трёх шагов;
- bounded queue, interruption и recovery semantics;
- explainable decision diagnostics для выбранного Sim.

# Acceptance

- 10 Sims выполняют deterministic autonomous decisions без stuck state;
- одинаковый seed даёт одинаковые decisions/effects;
- изменение need/trait/emotion меняет decision через существующие owner boundaries;
- каждая decision имеет typed diagnostic reason.

# Out of scope

Полный trait catalog, сложная moodlet-система, generic AI framework и unrestricted GOAP search.

## Workflow

| Этап | Состояние |
|---|---|
| spec | ready |
| impl | pending |
| test | pending |
| review | pending |
| quality | pending |
| docs | pending |
| done | pending |
