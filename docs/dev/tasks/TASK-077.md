---
id: TASK-077
title: "Career and Household Economy Slice"
status: pending
current_step: spec
step_status: ready
updated: 2026-10-01
---

# Цель

Замкнуть минимальный бытовой career/economy loop: schedule, work, income, household account и observable household consequence.

# Зависимости

TASK-076.

# Scope

- один-два alpha career/work definition;
- assignment и semantic schedule для Sims;
- work completion → income transaction;
- household economy/account continuity;
- typed unavailable/interrupted/failure outcomes.

# Acceptance

- часть Sims получает deterministic work assignment;
- completed work создаёт ровно одну корректную income transition;
- household/economy state продолжает работать после save/load;
- duplicate settlement не создаёт повторный доход.

# Out of scope

Полный рынок труда, покупки, строительство, налоги и экономический баланс.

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
