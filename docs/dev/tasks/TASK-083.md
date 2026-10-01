---
id: TASK-083
title: "Integrated 10-Sim Alpha Day"
status: pending
current_step: spec
step_status: ready
updated: 2026-10-01
---

# Цель

Доказать главный gameplay acceptance MVP: 10 Sims проживают один игровой день в небольшом районе с автономностью, travel, social events и сохранением.

# Зависимости

TASK-075..082.

# Scope

- один versioned alpha manifest;
- 10 Sims, 2–4 households, residential/public lots;
- needs/autonomy, work/economy, multi-lot travel, social event, aging/story event;
- save/load checkpoint, replay digest и final canonical comparison;
- bounded telemetry: decisions, actions, route outcomes, social outcomes, stuck/failure counts.

# Acceptance

- один uninterrupted и один restored run завершаются с одинаковым state/digest;
- все 10 Sims остаются valid и не stuck;
- mandatory gameplay events происходят owner-applied путём;
- invariant violations, stale reservations и leaked transient state равны нулю.

# Out of scope

100-Sim/year engineering gate, production SLA, multiplayer и полный content catalog.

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
