---
id: TASK-080
title: "Aging and Everyday Story Continuation"
status: pending
current_step: spec
step_status: ready
updated: 2026-10-01
---

# Цель

Добавить в alpha сценарий ограниченную story continuation: aging, lifecycle transition и bounded household consequence.

# Зависимости

TASK-079.

# Scope

- declared alpha age/lifecycle horizon;
- deterministic aging transition;
- один observable life event и typed provenance;
- household/genealogy update без stale references;
- save/load continuation через lifecycle boundary.

# Acceptance

- lifecycle transition происходит на заданном tick и повторяется детерминированно;
- household, genealogy и active/historical collections остаются валидными;
- continuation после checkpoint совпадает с uninterrupted run;
- unsupported/deferred lifecycle paths явно маркированы.

# Out of scope

Полная демография, population balancing, advanced genetics и production mortality law.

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
