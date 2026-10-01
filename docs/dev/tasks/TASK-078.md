---
id: TASK-078
title: "Household and Multi-Lot Routine"
status: pending
current_step: spec
step_status: ready
updated: 2026-10-01
---

# Цель

Показать бытовой цикл Sims между домом и общественным участком с реальным route, streaming, reservation, movement и возвратом домой.

# Зависимости

TASK-075..077.

# Scope

- validated home/public-lot route;
- region load/lease and movement advancement;
- reservation claim/release;
- route failure, stale topology, interruption и retry;
- daily routine с выходом из дома и возвращением.

# Acceptance

- Sim реально меняет lot и position через navigation owner;
- unloaded/stale/no-route cases не мутируют canonical location ошибочно;
- после завершения routine не остаются reservations или active movements;
- repeated run даёт одинаковое движение и terminal outcomes.

# Out of scope

Полный транспорт, открытый бесшовный мир, unrestricted routing и multiplayer movement.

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
