---
id: TASK-085
title: "MVP Alpha Packaging and Release Gate"
status: pending
current_step: spec
step_status: ready
updated: 2026-10-01
---

# Цель

Подготовить воспроизводимую alpha-сборку, которую можно запустить и проверить как игру, а не только как workspace.

# Зависимости

TASK-082..084.

# Scope

- supported platform profile: macOS/Apple Silicon;
- reproducible build/run command;
- собственные или лицензированные assets/content;
- clean-environment smoke test;
- known limitations и deferred capabilities;
- alpha acceptance report со ссылками на evidence.

# Acceptance

- чистый запуск проходит без локальных fixtures и ручных правок;
- alpha manifest, version и seed/config фиксированы;
- 10-Sim gameplay и 100-Sim/year engineering gates приложены;
- unsupported GUI/platform/storage cases явно описаны.

# Out of scope

Installer для всех платформ, store distribution, multiplayer deployment и production operations.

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
