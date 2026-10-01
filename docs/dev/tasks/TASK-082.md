---
id: TASK-082
title: "Playable GUI Controls and Sim Inspection"
status: pending
current_step: spec
step_status: ready
updated: 2026-10-01
---

# Цель

Превратить текущий presentation placeholder в минимально playable alpha GUI, сохранив simulation/world authoritative ownership.

# Зависимости

TASK-075..081.

# Scope

- pause и минимум три скорости времени;
- camera pan/zoom и выбор Sim;
- Sim panel с needs, traits/emotions, current action и household;
- world/lot navigation feedback;
- action queue и basic interaction affordance;
- HUD без clipping и с устойчивым layout.

# Acceptance

- GUI запускает alpha fixture и показывает несколько Sims;
- pause/speed меняют только simulation clock по defined contract;
- selected Sim и panel state соответствуют canonical projection;
- Update/render не мутирует domain state;
- GUI failure/deferred capabilities typed и видимы.

# Out of scope

Полный UX, build/buy mode, animation system, final art, mobile UI и renderer authority.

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
