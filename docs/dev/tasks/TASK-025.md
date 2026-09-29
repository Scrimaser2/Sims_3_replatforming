---
id: TASK-025
title: "Module Decomposition и Test Boundary Hygiene"
status: done
current_step: done
step_status: completed
updated: 2026-08-22
---

# Цель

Разделить крупные Rust `lib.rs` и монолитные test-блоки по ownership и ответственности, сохранив observable behavior, public API, serde contracts, dependency direction и качество workspace.

# Почему отдельная задача

Текущий baseline содержит крупные файлы:

- `crates/simulation/src/lib.rs` — 2,941 строка;
- `crates/persistence/src/lib.rs` — 1,741 строка;
- `crates/navigation/src/lib.rs` — 1,707 строк.

Это ухудшает reviewability, повышает риск случайных cross-domain зависимостей и затрудняет локальное тестирование. Декомпозиция не должна смешиваться с product behavior changes или durable storage implementation.

# Проверенное текущее состояние

- `simulation` зависит от `world`, `rand`, `rand_chacha`, `serde`, `serde_json`, `tracing`; `navigation` и `persistence` зависят от `simulation` и `world`; обратных зависимостей между этими crate нет.
- `simulation` production facade теперь находится в `lib.rs` (39 строк); domain types/state/context — в `types.rs`, demo fixtures — в `fixtures.rs`, остальные slices — в owning modules.
- `persistence` и `navigation` также используют facade `lib.rs` с named implementation modules; crate-root re-exports сохранены.
- Unit-тесты разделены на 16 ownership-модулей под `src/test_modules/`; inventory сохранён: simulation 37, persistence 19, navigation 18.
- `presentation`, `autonomy`, `app` и соседние crates импортируют типы и функции через crate-root paths (`replatform_simulation::...`, `replatform_persistence::...`); эти paths считаются compatibility surface.
- Existing serde contracts включают `SavePayload`/`SaveEnvelope`, `ReplayFixture`, simulation state/replay types и navigation-facing domain structs; mechanical module move не должен менять derive, field order/representation или public visibility.
- Тесты используют explicit facade modules и `src/test_modules/`; `git status --short` недоступен: workspace без Git metadata.

# Архитектурное решение

Использовать facade-first decomposition: сначала создать private/narrow named modules и перенести implementation вместе с owning tests, затем оставить в `lib.rs` только crate docs, cross-module constants/types, `mod` declarations и deliberate `pub use`. Не вводить новые traits, generic layers, dependencies или crate boundaries.

Перенос выполнять logical slices, чтобы каждый slice имел один owner и минимальный dependency direction:

1. `simulation`: `types/state`, `actions`, `movement`, `social`, `activity`, `scheduler`, `replay`, `fixtures`;
2. `persistence`: `save`, `migration`, `validation`, `compacted`, `content`, `inspection`;
3. `navigation`: `topology/macro_routes`, `reservations`, `movement`, `tracing`.

Тесты для каждого slice выносить в соседний `test_modules/*.rs` через explicit test module path; public contract/integration scenarios, которые проверяют crate-root API или cross-crate behavior, размещать в `crates/<crate>/tests/`. Shared fixtures выносить только при наличии реального owner и без скрытой mutable global state.

Thresholds из `AGENTS.md` — review gates, не цель любой ценой: существующий файл может остаться крупнее только с documented owner/exception или follow-up task.

# Scope

- зафиксировать target module map для `simulation`, `persistence` и `navigation`;
- превратить `lib.rs` в facade/re-export boundary;
- вынести implementation по ownership: state/types, actions, social/activity, scheduler, replay, movement; save/migration/validation/compaction/content/inspection; topology/routes/reservations/movement;
- вынести крупные unit-test блоки в owning `test_modules/*.rs`, а cross-module contract tests — в crate `tests/`;
- сохранить public paths через deliberate `pub use`, serde field/enum representation и runtime semantics;
- добавить migration checklist и focused verification после каждого logical move;
- зафиксировать exception, если отдельный файл временно остаётся выше repository thresholds.

# Out of scope

- изменение business behavior, scheduling semantics, persistence schema или replay digest;
- новые traits/generics/dependencies только ради разбиения;
- изменение crate dependency direction;
- durable storage, GUI, production workload и broad API redesign.

# Предварительная target map

```text
simulation/src/
  lib.rs, types.rs, actions.rs, social.rs, activity.rs,
  scheduler.rs, movement.rs, replay.rs, fixtures.rs

persistence/src/
  lib.rs, save.rs, migration.rs, validation.rs, compacted.rs,
  content.rs, inspection.rs

navigation/src/
  lib.rs, topology.rs, macro_routes.rs, reservations.rs,
  movement.rs, tracing.rs
```

Названия уточняются на `spec` после проверки фактических dependency seams; target map не является разрешением на механическое перемещение кода.

# Правила границ

- `lib.rs` — facade, re-export и минимальное wiring;
- module boundaries следуют ownership/invariants, а не только размеру файла;
- новые production-файлы не должны превышать 800 строк без documented exception;
- файл более 1,200 строк и test-блок более 400 строк требуют отдельного решения в task;
- тесты располагаются рядом с owning module в `test_modules/*.rs` либо в crate `tests/` для public contract scenarios;
- каждый logical move сохраняет compile-time/public/serde behavior и получает focused test evidence.

# Acceptance

- target module map и Scope Ledger утверждены на `spec`;
- крупные implementation и test boundaries разделены без observable behavior changes;
- существующие public imports, serde JSON, replay/save contracts и dependency direction сохранены;
- workspace tests, fmt, check, Clippy и headless smoke проходят после декомпозиции;
- каждый оставшийся крупный файл имеет documented owner, threshold exception или follow-up task;
- `AGENTS.md` остаётся единственным источником глобального rule, а task хранит rationale и evidence конкретной декомпозиции.

# Scope Ledger

| Контур | Статус | Владелец / граница |
| --- | --- | --- |
| `simulation` implementation | covered | types/state, actions, movement, social, activity, scheduler, replay, fixtures |
| `simulation` tests | covered | owning `*_tests.rs` plus crate-level contract tests where needed |
| `persistence` implementation | covered | save/migration/validation/compacted/content/inspection |
| `persistence` tests | covered | save/compaction/content/inspection test files; serialization contracts explicit |
| `navigation` implementation | covered | topology/routes, reservations, movement, tracing |
| `navigation` tests | covered | route/reservation/movement test files and public contract tests |
| `world`, `autonomy`, `presentation`, `app` | characterization only | update imports only if re-export path requires it; no unrelated decomposition |
| Cargo dependencies/crate split | out of scope | no new dependency or crate |
| behavior/schema/replay changes | out of scope | behavior-preserving move only |

# Migration invariants

- Before/after public symbol inventory for each affected crate must match, except explicitly documented visibility corrections.
- `pub use` paths remain stable for existing consumers; internal module paths are not promised as public API.
- Serde derives, serialized names, enum representation, schema/version constants and checksum inputs remain unchanged.
- Tests move with implementation ownership; no test deletion or weakening to make the split compile.
- Every logical move keeps the source and target behavior equivalent before proceeding to the next slice.

# Verification / risks

- До/после фиксируются line counts, public symbol inventory и test inventory.
- Для каждого logical move выполняются focused tests; в конце — полный repository quality workflow.
- Git diff audit может быть недоступен, поскольку workspace не содержит Git metadata.
- Residual risk: слишком раннее разбиение может создать циклические зависимости или чрезмерные re-export layers; это решается на `spec`, а не молча во время `impl`.
- Final evidence: simulation 37, persistence 19, navigation 18 unit tests; 16 test modules, maximum test file 242 lines; full workspace quality gate passed.
- Final production line counts: simulation facade 39 lines, persistence facade 55 lines, navigation facade 28 lines; named production slices remain below the 800-line review threshold.
- Final quality evidence: fmt/check/Clippy `-D warnings`, workspace tests/doc-tests and headless smoke passed; tick `1728003`, replay hash `15389113175737531848`, replay digest `15874612351675628047`.
- Residual risks: Git diff audit is unavailable because the workspace has no Git metadata; production-scale workload, durable storage and GUI runtime remain outside this decomposition scope.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-22 | Проверены crate dependencies, public crate-root consumers, serde/replay/save contracts, implementation ownership и inline test inventory; зафиксированы facade-first target map, test-file policy, Scope Ledger и migration invariants; product code/tests не изменялись |
| impl | - [x] | completed | 2026-08-22 | Review correction: simulation domain/state/context вынесены в `types.rs`, demo boundary — в `fixtures.rs`, `SimulationPhase`/cleanup — в `scheduler.rs`; `lib.rs` сокращён до facade. Navigation movement lifecycle test перенесён из `macro_routes.rs` в `movement.rs`. Crate-root re-exports сохранены. `cargo fmt --all -- --check` и `cargo check --workspace` прошли |
| test | - [x] | completed | 2026-08-22 | Повторный test после impl correction: regression запускается как `tests::movement::movement_interruption_does_not_change_unrelated_running_action`; focused suites (37/19/18), полный `cargo test --workspace` и doc-tests прошли |
| review | - [x] | completed | 2026-08-22 | APPROVED: production facade/phase boundaries и test thresholds соблюдены; movement lifecycle regression находится в `navigation/test_modules/movement.rs`, test inventory 74 (37/19/18), максимальный test file 242 строки; `cargo fmt --all -- --check` и повторные focused/workspace tests успешны |
| quality | - [x] | completed | 2026-08-22 | `cargo fmt --all -- --check`, `cargo check --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` и doc-tests прошли. Headless smoke успешен: tick `1728003`, replay hash `15389113175737531848`, replay digest `15874612351675628047`. Residual risk: Git metadata/diff недоступны в workspace |
| docs | - [x] | completed | 2026-08-22 | Зафиксированы финальные production/test boundaries, quality evidence, line/test counts и residual risks; синхронизированы `docs/PROJECT_MAP.md` и roadmap |
| done | - [x] | completed | 2026-08-22 | TASK-025 закрыта: production facades и ownership-модули разделены, test boundaries нормализованы, review approved, quality и docs завершены; residual risks зафиксированы |
