---
id: TASK-103
title: "Phase 7: Repository Hardening and Remaining Technical Debt"
status: done
current_step: done
step_status: completed
updated: 2026-12-15
---

# Цель

Закрыть repository-level находки и остаточный технический долг, не связанный с поведением конкретной подсистемы, сохранив локальную модель quality gates и не добавив новую инфраструктуру.

## Основание

- Родительская задача: [TASK-095](TASK-095.md).
- Реестр: [TASK-095-remediation-register.md](TASK-095-remediation-register.md).
- Зависит от: [TASK-096](TASK-096.md)..[TASK-102](TASK-102.md) (по мере готовности).

## Scope

Repository findings: `REPO-01`..`REPO-06`.

Связанные записи: `M-P-08`, `M-PR-06`, `M-AA-01`, `M-S-09`, `M-S-14`, `M-APP-11a`, `M-APP-13a`..`M-APP-13d`.

Дополнительно обнаружено при подготовке: `D-01` — `.git/info/exclude` не исключает локальный harness-слой (`AGENTS.md`, `.codex/`, `docs/dev/`).

## Обязательные направления

- Корректный `.gitignore`.
- Исключение генерируемых файлов и локальных IDE-артефактов из Git с сохранением пользовательских файлов на диске.
- README.
- Проверка заявленного licensing.
- Актуализация `PROJECT_MAP.md`.
- Актуализация roadmap.
- Декомпозиция oversized modules.
- Проверка необходимости Bevy default features.
- Удаление неиспользуемых зависимостей.
- Проверка public API contracts.
- Проверка CLI argument handling.
- Проверка panic paths.
- Проверка checked arithmetic.
- Проверка deserialization contracts.
- Проверка asset parsing.
- Проверка algorithmic complexity.
- Проверка детерминированных коллекций.
- Рассмотрение `#![forbid(unsafe_code)]` на уровне собственных крейтов.

## Ограничения

- Не добавлять CI/CD. Quality gates остаются локальными и документируются.
- Не добавлять зависимости без доказанной необходимости.
- Не выполнять косметический рефакторинг вне задачи.
- `.DS_Store`/`.idea` исключаются из индекса только с сохранением файлов на диске и с учётом pre-existing пользовательских изменений.
- Декомпозиция monster-файлов должна быть behavior-preserving и может быть вынесена в отдельный этап, если затрагивает много модулей.

## Критерии приёмки

1. `.gitignore` покрывает target, `.DS_Store`, IDE; `git status` не показывает генерируемые артефакты; файлы на диске сохранены.
2. README описывает сборку, тесты и локальные quality gates; LICENSE-файлы согласованы с `Cargo.toml`.
3. PROJECT_MAP и roadmap не содержат подтверждённо ложных утверждений.
4. Oversized modules декомпозированы либо имеют явное обоснованное исключение и план.
5. Bevy features и зависимости имеют доказанное обоснование; неиспользуемое удалено.
6. Public API, CLI, panic paths, checked arithmetic, deserialization и asset parsing проверены; исправления покрыты тестами.
7. `#![forbid(unsafe_code)]` добавлен, если это совместимо с собственными крейтами.
8. CI/CD не добавлен; внешняя инфраструктура не создана.

## Evidence

Отчёт фазы: список repository findings, решения, изменённые файлы, проверки `git status`, результаты build/test, обоснование feature set и residual debt.

## Зависимости

TASK-096..102. Не блокирует TASK-104, если остаточные пункты явно классифицированы.

## Evidence (2026-12-15)

- **REPO-01:** создан `.gitignore` (`/target/`, `.DS_Store`, `.idea/`, `.vscode/`, `*.iml`, `*.swp`, `*.swo`, `*~`). Индекс не менялся; владельцу оставлена команда `git rm --cached` для 5 уже отслеживаемых артефактов.
- **REPO-02:** `README.md`, `LICENSE-MIT`, `LICENSE-APACHE`; `cargo metadata` подтверждает `MIT OR Apache-2.0` для всех crates. CI не добавлялся.
- **REPO-06:** `#![forbid(unsafe_code)]` добавлен во все 8 crate roots и 4 binary roots; workspace build зелёный.
- **M-PR-06:** неиспользуемый `tracing` удалён из presentation.
- **M-APP-13a..d:** CLI whitelist, unknown/positional reject exit 2, `--save-load-alpha` value validation, `--help`, typed concurrency env errors; headless bin tests 6/6.
- **M-APP-11a:** checked birth-pair classification вместо `parents[0..2]`; regression 1/1.
- **M-AA-01:** streaming typed glTF parse, major version 2, typed wrong-type errors; 6/6.
- **M-P-08:** `#[non_exhaustive]` на четырёх публичных persistence-типах; workspace check зелёный.
- **Deferred:** REPO-03 (Bevy features) требует GUI-хоста; REPO-05 (monster files) имеет план декомпозиции; D-01 исключение harness оставлено владельцу.
- **Verification:** workspace check exit 0; focused suites (asset-adapter 6, headless 6, persistence 98, simulation 175, autonomy 24, navigation 45, presentation 32, world 9+19); Clippy `-D warnings` по затронутым крейтам exit 0; `git diff --check` exit 0.
- **Follow-up correction:** playable_save_load lease expectation нормализован (I-12) → 4/4; Clippy `nonminimal_bool` в `compacted.rs` устранён → persistence Clippy exit 0.
- **Continuation (2026-12-15):** REPO-01 закрыт оркестратором (`git rm --cached` для `.DS_Store` и 4 `.idea/` файлов; файлы на диске сохранены); D-01 закрыт (`/AGENTS.md`, `/.codex/`, `/docs/dev/` добавлены в `.git/info/exclude`). REPO-03: Bevy `default-features=false` с минимальным набором из 11 features; workspace check/tests/clippy зелёные, пакетов 503→416, GUI-процесс запускается без паник 12 с (visual всё ещё не верифицирован). REPO-05 шаги 1–2: CLI-блок headless (`bin/headless/cli.rs`, 198 строк) и default scenario (`bin/headless/default_scenario.rs`, 734 строки; корень 1245 строк, golden hash/digest байт-в-байт сохранены) вынесены behavior-preserving; demographic types/validate (`demographic_characterization/types.rs`, 417 строк; родитель 1510 строк, публичные пути сохранены); декомпозиция остальных scenario-блоков остаётся deferred планом.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-12-14 | Scope Phase 7 зафиксирован TASK-095. |
| impl | - [x] | completed | 2026-12-15 | REPO-01/02/06, M-PR-06, M-APP-11a/13, M-AA-01, M-P-08 реализованы; REPO-03/05 — анализ и deferred план. |
| test | - [x] | completed | 2026-12-15 | Focused suites зелёные (см. Evidence); CLI end-to-end exit коды проверены. |
| review | - [x] | completed | 2026-12-15 | Независимый re-audit TASK-105: REPO-02/06 CLOSED, REPO-01/03/04/05 OPEN/PARTIAL (tracked). |
| quality | - [x] | completed | 2026-12-15 | Workspace check/fmt/Clippy exit 0 после corrective правок. |
| docs | - [x] | completed | 2026-12-15 | Evidence записан выше; PROJECT_MAP/roadmap актуализирует оркестратор. |
| done | - [x] | completed | 2026-12-15 | Phase 7 закрыта с deferred REPO-03/05 и owner-run index cleanup. |
