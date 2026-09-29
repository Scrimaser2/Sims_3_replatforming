---
id: TASK-002
title: "Технический каркас и Sprint 1"
status: done
current_step: done
step_status: completed
updated: 2026-08-14
---

# Цель

Создать workspace и минимальный headless/presentation runtime с детерминированным simulation spine.

## Основание и текущее состояние

- Источник target behavior: `PROJECT_PLAN.md`, разделы 6, 9 и 10.
- Проверено: существует только `crates/simulation/src/`; Cargo manifests и исходные модули отсутствуют.
- Runtime, persistence, CI и тестовая инфраструктура в текущем каталоге не обнаружены.
- `git status --short` завершается ошибкой `not a git repository`; pre-existing Git diff не удалось проверить.

## Scope

Workspace crates, domain IDs, `Tick`/`GameTime`, `WorldState`, `SimulationContext`, deterministic RNG, scheduler, headless runner, trace/replay hash, Bevy test scene, logging/profiling/debug overlay.

Не входит: полноценная автономность, навигация, социальная модель и production renderer.

## Архитектурное решение для Sprint 1

### Dependency direction

```text
simulation  ←  world
     ↑          ↑
 autonomy   navigation
       \      /
       app / headless
          ↓
    presentation → Bevy/wgpu
```

- `simulation` — владелец доменных ID, времени, `WorldState`, simulation invariants и системного порядка; не зависит от Bevy, GPU, окна и real time.
- `world`, `autonomy` и `navigation` могут зависеть от simulation, но не от presentation.
- `presentation` адаптирует доменные состояния к Bevy entities; `bevy::Entity` не пересекает доменную границу.
- `app`/headless binary собирает зависимости и владеет lifecycle запуска; не переносит domain ownership в Bevy.
- На Sprint 1 дополнительные crates могут содержать минимальные manifests и пустые public boundaries, но реализация ограничена simulation и presentation path.

### Ownership and lifecycle

- Запуск владеет одним `WorldState`, `SimulationContext` и bounded `SimulationTrace`.
- `WorldState` изменяется только через simulation systems в фиксированном scheduler order.
- Presentation получает read-only snapshot/view для отображения и не является источником истины.
- Shared ownership, `Arc<Mutex<_>>`, channels, `unsafe`, trait/generic abstraction и async runtime не нужны для Sprint 1 и не вводятся без отдельного решения.

### Determinism contract

- Вход воспроизводимого запуска: `simulation_version`, initial state, `seed`, input events.
- Время представляется `Tick(u64)`; 20 Hz означает шаг 50 ms simulation time.
- Порядок обработки систем и сущностей фиксирован доменным правилом, а не порядком `HashMap` или Bevy ECS.
- Trace — диагностический bounded ring buffer и источник replay hash; snapshots остаются источником истины, event sourcing не вводится.
- `rand::random()`, `Instant::now()` и `SystemTime::now()` внутри simulation запрещены.

### Proposed workspace boundary

На первом implementation-шаге требуется проверить и создать минимальные crates из плана: `simulation`, `world`, `autonomy`, `navigation`, `presentation`, `app`. Headless entry point должен быть отдельным runnable path; имя package/binary (`replatform-headless` или эквивалент) фиксируется при создании manifest и не должно менять simulation API.

## Acceptance criteria

- Одна симуляция запускается headless и через presentation.
- 24-часовой прогон воспроизводим по seed и input events.
- Bevy entity не используется как доменный ID.
- Simulation не зависит от окна, GPU или системного времени.

## Scope ledger

| Seam / path | Status | Evidence / reason |
| --- | --- | --- |
| `crates/simulation/**` | covered | Единственный существующий crate boundary; целевой владелец domain/runtime spine |
| `crates/world/**` | covered | Каталог отсутствует; создаётся как headless-compatible boundary из `PROJECT_PLAN.md` |
| `crates/autonomy/**` | deferred | Нужен для следующего слоя; Sprint 1 фиксирует только boundary |
| `crates/navigation/**` | deferred | Нужен для следующего слоя; полноценная реализация вне TASK-002 |
| `crates/presentation/**` | covered | Bevy test scene входит в Sprint 1, domain ownership остаётся в simulation |
| `crates/app/**` и headless entry point | covered | Нужны для runnable prototype и lifecycle wiring |
| persistence / saves | out of batch | Формат сохранений и миграции относятся к TASK-007 |
| social systems / production renderer | out of batch | Следующие этапы плана |

## Verification plan

- Проверить созданный workspace через repository-defined Cargo workflow после появления manifests.
- Проверить dependency direction компиляцией и обзором manifests: simulation не тянет Bevy.
- Запустить headless 24-hour scenario без окна/GPU.
- Повторить запуск с теми же version, initial state, seed и input events; сравнить replay hash и event trace.
- Запустить presentation path и убедиться, что отключение presentation не меняет simulation result.
- Зафиксировать unverified surfaces: tick-time, memory bounds и benchmark 100/1 000 Sims не доказываются TASK-002 без отдельного test/quality evidence.

## Open decisions

- Точное имя headless package/binary.
- Конкретный deterministic RNG crate и версия после создания workspace.
- Конкретная форма read-only presentation view/snapshot.
- Формат логирования и профилирования в рамках repository quality workflow.

## Результат spec

Спецификация завершена: определены dependency direction, ownership, determinism contract, scope ledger и verification plan. Product code и tests не изменялись. Реализация возможна только после отдельного подтверждения перехода `spec → impl`.

## Результат impl

Создан Cargo workspace с crates `simulation`, `world`, `autonomy`, `navigation`, `presentation` и `app`. В `simulation` добавлены доменные ID, `Tick`/`GameTime`, `WorldState`, `SimulationContext` с `ChaCha8Rng`, фиксированный scheduler и bounded `SimulationTrace` с replay hash. Добавлены headless и Bevy presentation entry points.

Проверено:

- `cargo fmt --all -- --check` — успешно;
- `cargo check --workspace` — успешно;
- `cargo run -p replatform-app --bin replatform-headless` — успешно, 1 728 000 тиков, replay hash `273790740841898789`.

Тесты не запускались согласно правилам этапа `impl`; 24-hour behavioral coverage и replay assertions предлагаются для следующего этапа `test`. Presentation runtime не запускался в GUI-среде.

## Результат test

Добавлены unit-тесты в `crates/simulation/src/lib.rs` для фиксированного 20 Hz прогона на 24 часа, детерминированного RNG, bounded trace и сохранения новых событий. Выполнены:

- `cargo fmt --all -- --check` — успешно;
- `cargo test -p replatform-simulation` — 4 passed, 0 failed;
- `cargo tree -p replatform-simulation --edges normal` — Bevy отсутствует в dependency tree.

Ранее выполненный `cargo run -p replatform-app --bin replatform-headless` подтвердил runnable headless path. GUI presentation и benchmark-сценарии 100/1 000 Sims остаются непроверенными.

## Результат review

Вердикт: CHANGES REQUESTED.

1. **[P1] Presentation path не запускает simulation.** `crates/presentation/src/lib.rs:3-12` создаёт только Bevy App и камеру; `crates/app/src/bin/presentation.rs:1-3` вызывает только этот путь. Поэтому acceptance criterion «одна симуляция запускается headless и через presentation» не выполнен, а проверка идентичности результата при отключении presentation невозможна.
2. **[P1] Нет boundary-теста для presentation/headless parity.** Unit-тесты покрывают только `simulation`; smoke-run headless не сравнивается с presentation wiring. После исправления пункта 1 нужен тест или проверяемый application-level seam, подтверждающий общий `WorldState`/tick path без использования `bevy::Entity` как domain ID.
3. **[P2] Replay test проверяет детерминизм через повторный вызов helper, но не сравнивает независимые запускаемые headless outputs.** `crates/simulation/src/lib.rs:226-236` сравнивает два вызова одного helper, а CLI не принимает version/seed/input events и не имеет replay comparison mode. Риск ограничен текущим spine, но acceptance replay пока доказан частично.
4. **[P2] Реализация logging/profiling/debug overlay из scope отсутствует.** В `presentation` нет debug overlay, а `tracing` подключён без фактических событий/подписчика. Это не ломает четыре перечисленных acceptance criteria, но означает неполное выполнение заявленного TASK-002 scope.

Проверенные положительные стороны: `replatform-simulation` не зависит от Bevy; `WorldState` и доменные ID находятся в simulation; bounded trace и fixed tick покрыты тестами; `cargo fmt`, `cargo check`, focused tests и headless smoke-run ранее прошли.

## Результат повторного test

После исправления review findings добавлен тест независимых demo-runner запусков с одинаковым seed. Выполнены:

- `cargo fmt --all -- --check` — успешно;
- `cargo test -p replatform-simulation` — 5 passed, 0 failed;
- `cargo check --workspace` — успешно;
- `cargo tree -p replatform-simulation --edges normal` — Bevy отсутствует в simulation dependency tree.

Parity headless/presentation теперь опирается на общий `simulation::run_demo` seam; запуск GUI presentation и benchmark 100/1 000 Sims остаются непроверенными.

## Результат повторного review

Вердикт: PASS с остаточными рисками.

- Presentation path теперь вызывает тот же `simulation::run_demo`, что и headless path, и отображает его tick/replay hash в debug overlay.
- Replay parity усилен независимым тестом состояния, trace и hash для одинакового seed.
- `tracing` subscriber подключён к обоим runnable binaries.
- `replatform-simulation` по-прежнему не зависит от Bevy.

Остаточные риски: GUI presentation в текущей среде не запускался; benchmark-сценарии 100 Sims × 1 year и 1 000 Sims × 10 years не выполнялись; bounded trace намеренно хеширует только сохранённое окно последних событий.

## Результат quality

Выполнен workspace quality workflow:

- `cargo fmt --all -- --check` — успешно;
- `cargo check --workspace` — успешно;
- `cargo test --workspace` — успешно, 5 simulation tests passed, остальные targets без тестов;
- `cargo clippy --workspace --all-targets -- -D warnings` — успешно.

Непроверенными остаются GUI presentation, benchmark-сценарии 100/1 000 Sims и runtime-поведение на целевой macOS GUI-среде.

## Результат docs

TASK-002 документирован по фактическому результату. Изменённые области:

- workspace manifests: `Cargo.toml`, `Cargo.lock`;
- domain/runtime spine: `crates/simulation`;
- headless-compatible boundaries: `crates/world`, `crates/autonomy`, `crates/navigation`;
- Bevy presentation и debug overlay: `crates/presentation`;
- runnable binaries и tracing subscriber: `crates/app`.

Сохранённые контракты: simulation не зависит от Bevy/GPU/window, доменные ID не используют `bevy::Entity`, время остаётся целочисленным `Tick`, trace bounded, snapshots/trace разделены концептуально. Persistence, save migrations, autonomy gameplay, navigation, social systems, CI и масштабные benchmarks в TASK-002 не реализованы.

Evidence: `cargo fmt --all -- --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` — успешно; headless smoke-run завершён на 1 728 000 тиках с replay hash `273790740841898789`.

Residual risk: GUI presentation не запускался в текущей среде; benchmark 100 Sims × 1 year и 1 000 Sims × 10 years не выполнялись; replay hash ограничен bounded trace window.

## Зависимости

TASK-001. Ключевые решения: dependency direction и формат trace/replay.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-13 | Зафиксированы crate boundaries, ownership, determinism contract, Scope Ledger и verification plan |
| impl | - [x] | completed | 2026-08-14 | Общий demo runner подключён к headless/presentation; добавлены tracing и debug overlay; workspace check и headless smoke-run успешны |
| test | - [x] | completed | 2026-08-14 | 5 focused tests passed; independent demo runs имеют одинаковые state/trace/replay hash |
| review | - [x] | completed | 2026-08-14 | PASS: P1 findings закрыты; parity seam, replay test, tracing и debug overlay проверены |
| quality | - [x] | completed | 2026-08-14 | fmt, check, workspace tests и clippy `-D warnings` успешно |
| docs | - [x] | completed | 2026-08-14 | Task result, changed boundaries, evidence и residual risks зафиксированы; PROJECT_MAP и PROJECT_PLAN актуализированы |
| done | - [x] | completed | 2026-08-14 | TASK-002 закрыт после прохождения spec → impl → test → review → quality → docs |
