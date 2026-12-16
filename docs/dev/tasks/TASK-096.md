---
id: TASK-096
title: "Phase 0: Audit Baseline and Reproduction"
status: done
current_step: done
step_status: completed
updated: 2026-12-14
---

# Цель

Сформировать достоверную исходную точку для remediation: зафиксировать baseline, повторно проверить все findings и определить канонические/runtime-only/persistence-контракты до исправлений.

## Основание

- Родительская задача: [TASK-095](TASK-095.md).
- Аудит: `docs/dev/audits/TECHNICAL_AUDIT-2026-12-14.md`.
- Реестр: [TASK-095-remediation-register.md](TASK-095-remediation-register.md).
- Baseline commit: `cdd9fc2ef3ba9444b28c0f3cdf6779f23664a767`.

## Scope

Все 101 записей реестра проходят повторную проверку. Новых исправлений эта задача не содержит.

Обязательные результаты:

1. Зафиксированы commit SHA, версии `rustc`/`cargo`, target triple, features и профиль сборки.
2. Все findings повторно проверены на baseline; статусы, строки и условия воспроизведения обновлены или подтверждены.
3. Для каждого `CONFIRMED`/`PARTIALLY_CONFIRMED` есть воспроизводимый сценарий, команда или явное статическое доказательство с точной ссылкой.
4. Зафиксированы исходные quality gates: `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace`; для каждого — exit code и фактическое число тестов.
5. Зафиксированы известные ограничения среды (GPU, OS, filesystem, время прогона).
6. Инвентаризированы существующие acceptance reports и evidence-файлы с классификацией `valid`, `superseded`, `invalidated`.
7. Определено каноническое состояние симуляции: какие поля входят в `WorldState`/`SimulationContext`, какие являются derived/runtime-only.
8. Определено runtime-only состояние (reservations, leases, coordinator, presentation, caches, attempts и т.д.) и его отношение к persistence.
9. Определены контракты persistence и checkpoint continuation: что именно сохраняется, что восстанавливается, что запрещено переносить между процессами.
10. Зафиксирован перечень evidence, которое становится недостоверным из-за I-14..I-17 и связанных findings.

## Требования

- Не исправлять production-код и не ослаблять тесты.
- Не считать существующий зелёный suite доказательством корректности findings.
- Не генерировать legacy fixture текущим fallback-алгоритмом.
- Сохранять pre-existing dirty files рабочего дерева.
- Все команды и результаты документировать в task-файле.

## Критерии приёмки

1. Каждая запись реестра имеет подтверждённый статус и актуальную привязку к коду или явное `REQUIRES_INVESTIGATION` с причиной.
2. Baseline quality gates зафиксированы фактическими командами и exit codes.
3. Каноническое, runtime-only и persisted состояние разграничены с конкретными типами/полями.
4. Checkpoint continuation contract описывает разрешённые внешние зависимости и запрет hidden state.
5. Acceptance evidence инвентаризировано и классифицировано.
6. Нет изменений production-кода; рабочее дерево не потеряло пользовательских изменений.

## Evidence

Task-файл TASK-096 должен содержать baseline report: commit/toolchain, таблицу findings со статусами и якорями, команды и exit codes, классификацию evidence, state inventory, checkpoint contract и остаточные неизвестные.

## Зависимости

TASK-095 (spec input). TASK-097..105 зависят от TASK-096.

## Baseline report (2026-12-14)

### Окружение

- Commit: `cdd9fc2ef3ba9444b28c0f3cdf6779f23664a767`.
- Baseline gates сняты до начала Phase 1; последующие правки TASK-097 (I-14/I-15/I-17) не входят в этот baseline и проходят отдельные focused gates.
- `rustc 1.94.0 (4a4ef493e 2026-03-02)`, `cargo 1.94.0 (85eff7c80 2026-01-15)`.
- Host: `uname -m` = `arm64`; rustc host triple = `x86_64-apple-darwin` (toolchain под Rosetta). Workspace `rust-version = "1.94"`.
- Workspace: 8 crates (`simulation`, `world`, `autonomy`, `navigation`, `persistence`, `asset-adapter`, `presentation`, `app`).
- Рабочее дерево содержит pre-existing пользовательские изменения; production-файлы не изменялись.

### Quality gates (фактически выполнены)

| Команда | Exit | Результат |
| --- | --- | --- |
| `cargo fmt --all -- --check` | 0 | Без замечаний |
| `cargo check --workspace --all-targets` | 0 | Успешно |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | 0 | Без замечаний |
| `cargo test --workspace --quiet` | 0 | **462 passed, 0 failed**, 28 test binaries/suites |

Крупнейшие suites: simulation 131, app lib 128 (763.41 s в этом прогоне; аудит зафиксировал 523.15 s), persistence 78, navigation 26, autonomy 20, presentation 17, performance 15, app integration 40. Результат совпадает с аудитом; зелёный suite не считается доказательством корректности findings.

### Повторная проверка findings

- Источник: [TASK-095-remediation-register.md](TASK-095-remediation-register.md).
- 101 запись: 20 important (из 19 audit items), 75 minor, 6 repository.
- `CONFIRMED` 95, `PARTIALLY_CONFIRMED` 6 (`I-2`, `M-S-07b`, `M-S-07e`, `M-S-08`, `M-A-01`, `M-APP-09`), `NOT_REPRODUCED`/`ALREADY_FIXED`/`REQUIRES_INVESTIGATION` 0.
- Runtime-воспроизведение каждого дефекта выполняется в его фазе; статическая привязка к коду зафиксирована в реестре и относится к этому commit.
- `I-2` остаётся частично подтверждённым: fallback-несовместимость и тавтологичность тестов доказаны, историческая совместимость без подлинного fixture недоказуема.

### Каноническое состояние симуляции

`SavePayload` (persisted): `WorldState` + `SimulationContextSnapshot` + optional `DistrictLayout` + optional `StreamingState`.

- `WorldState`: время, Sims, households, objects, layout, `sim_positions`, `movements` (movement является runtime-механикой, но сохраняется).
- `SimulationContext`: activities/due/background, Sim→lot, household homes, traits, relationships/decay, emotions, applied interactions/order, seed/rng draws, work definitions/assignments/schedules/due/transitions/effects, economy, lifecycle, genealogy, population, estate decisions, autonomous policy/config state и последние birth-маркеры.
- Derived: канонические порядки, балансы, индексы и отчёты, которые обязаны выводиться из состояния.

### Runtime-only состояние

Не входит в `SavePayload`: `ReservationTable`, `MacroLinkReservations`, `InteractionCoordinator`, `MacroRouteProgress`, `SimulationTrace`, presentation scene/selection/clock/accumulator, diagnostic `action_progress`/`stalled_actions`, owner-event evidence. `DayState` дополнительно держит `expected_streaming_lease_counts`, `public_lot`, `trip_done`, `owner_event_count/counts/digest`. Streaming residency формально сохраняется, но lease ownership является runtime-понятием (`I-12`).

### Persistence и checkpoint continuation contract

- Restore восстанавливает только `SavePayload` и не восстанавливает runtime-владельцев резерваций, координатора, macro progress и diagnostic evidence.
- Известные пробелы контракта (входят в TASK-098): `autonomous_decision_tick` есть в контексте, но отсутствует в snapshot и сбрасывается при restore; RNG продолжается через `set_word_pos(rng_draws * 2)`; persisted `version` игнорируется (`M-S-06`); streaming принимается без district (`M-P-06`).
- Checkpoint continuation допустим только если runtime-состояние на checkpoint quiescent (нет активных reservations/route/interaction) либо явно восстанавливается; иначе continuation обязан начинаться с чистого baseline, а не наследовать скрытое состояние процесса.
- Continuous-ветка не проходит restore; restored-ветка не использует pre-checkpoint runtime.
- Region leases считаются runtime-only; persisted lease counts не должны становиться авторитетом без owner-token (`I-12`).

### Инвентаризация acceptance evidence

Классификация до повторной квалификации:

| Evidence | Источник | Статус |
| --- | --- | --- |
| `playable_save_load` replay equality | TASK-081 / app | **invalidated** (`I-14`) |
| `cross_lot` checkpoint continuation | TASK-051 / app | **invalidated** (`I-15`) |
| `integrated_alpha_day` restore/replay equality | TASK-083 / app | **invalidated** (`I-16`) |
| `birth_residual_risk` report | TASK-040 / app | **invalidated** (`I-17`) |
| demographic continuation equality | TASK-045/071 | **invalidated** (`M-APP-06a/b`, `M-APP-11b`) |
| headless repeat equality | headless baseline | **invalidated** (`M-APP-15`) |
| generational concurrency evidence | TASK-050 | **invalidated** (требует повторной квалификации, `M-APP-12`) |

Исторические отчёты не перезаписываются; их статус фиксируется здесь и в реестре.

### Ограничения среды

- Host `x86_64-apple-darwin`; GUI не запускался в этом окружении (нет подтверждённого GUI/GPU acceptance). Presentation-находки остаются статическими до фактического запуска.
- Нет evidence для реального power-loss, Windows/network filesystems и multi-process writers.
- Production-scale performance и кросс-платформенный детерминизм не проверялись.
- Полный app characterization в этом прогоне занял 763.41 s (аудит: 523.15 s); scale-прогоны Phase 8 должны учитывать этот baseline.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-12-14 | Baseline-план и register подготовлены TASK-095; пользователь подтвердил исполнение всего списка. |
| impl | - [x] | completed | 2026-12-14 | Окружение, state inventory, runtime-only границы, persistence/checkpoint contract и классификация evidence зафиксированы в baseline report. |
| test | - [x] | completed | 2026-12-14 | `cargo test --workspace --quiet`: exit 0, 462 passed, 0 failed (28 suites). |
| review | - [x] | completed | 2026-12-14 | Независимый суб-агент: findings по baseline scope, счётчикам, checkpoint-контракту и окружению исправлены; повторная проверка подтвердила 95/6 и контракты. Остаточной неточностью была устаревшая оценка длительности, исправлена на 763.41 s. |
| quality | - [x] | completed | 2026-12-14 | fmt/check/Clippy exit 0; полный workspace suite exit 0. |
| docs | - [x] | completed | 2026-12-14 | Baseline report добавлен в TASK-096. |
| done | - [x] | completed | 2026-12-14 | Phase 0 закрыта в рамках orchestration mandate; TASK-097..105 разблокированы. |
