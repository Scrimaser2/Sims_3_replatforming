---
id: TASK-084
title: "100-Sim / 1-Year Engineering Gate"
status: pending
current_step: spec
step_status: ready
updated: 2026-10-01
---

# Цель

Проверить инженерный MVP baseline: 100 Sims проживают один симулируемый год детерминированно и bounded по ресурсам.

# Зависимости

TASK-083.

# Scope

- versioned 100-Sim/year workload;
- repeatability and replay equality;
- tick-time growth policy;
- queue, save-size and bounded-memory observations available in the environment;
- explicit unavailable/unsupported dimensions вместо скрытых claims.

# Acceptance

- workload завершается без invariant violations;
- equal-seed повтор и checkpoint continuation совпадают;
- declared thresholds оцениваются командой `--assert`;
- report различает local characterization, supported behavior и production-unverified dimensions.

# Out of scope

Universal hardware SLA, cloud deployment, concurrent writers и unrestricted 500/10k population claims.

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
