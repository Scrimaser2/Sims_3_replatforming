---
id: TASK-081
title: "Playable Save, Load and Replay Boundary"
status: pending
current_step: spec
step_status: ready
updated: 2026-10-01
---

# Цель

Подключить существующие save/load и replay contracts к playable alpha flow без изменения canonical schema.

# Зависимости

TASK-078..080.

# Scope

- user-triggered checkpoint/save/load boundary;
- restore of world, context, movement-relevant state and RNG continuation;
- uninterrupted vs restored continuation comparison;
- replay digest/transcript report for alpha scenario;
- typed invalid/corrupt save behavior.

# Acceptance

- alpha scenario сохраняется и загружается без потери canonical state;
- продолжение после load совпадает с uninterrupted branch;
- replay digest и final state совпадают на equal seed;
- corrupt/unsupported save fails explicitly and does not partially mutate state.

# Out of scope

Cloud saves, multi-writer saves, cross-version forward compatibility beyond existing contract и replay viewer.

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
