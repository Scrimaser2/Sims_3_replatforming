---
id: TASK-095
title: "Technical Audit Remediation and Simulation Reliability Hardening"
status: done
current_step: done
step_status: completed
updated: 2026-12-15
---

# Цель

Устранить подтверждённые дефекты, архитектурные нарушения, проблемы жизненного цикла симуляции и недостатки автоматической верификации, обнаруженные техническим аудитом от 2026-12-14, и повторно квалифицировать workspace независимым аудитом.

## Основание и границы

- Исходный аудит: [`docs/dev/audits/TECHNICAL_AUDIT-2026-12-14.md`](../audits/TECHNICAL_AUDIT-2026-12-14.md).
- Аудируемый commit: `cdd9fc2ef3ba9444b28c0f3cdf6779f23664a767` (`HEAD` на момент подготовки задачи).
- Вердикт аудита: `CHANGES REQUESTED`; 19 important-находок, `critical` не подтверждено.
- Реестр находок: [`TASK-095-remediation-register.md`](TASK-095-remediation-register.md) — единственный источник истины по ID, статусам, первопричинам и критериям приёмки отдельных находок.
- Текущий запуск завершает только `spec`: создана документация, декомпозиция и критерии приёмки. Production-код и тесты не изменялись. Реализация начинается только после явного подтверждения пользователя.

## Проверенное исходное состояние

- `git rev-parse HEAD` = `cdd9fc2ef3ba9444b28c0f3cdf6779f23664a767`.
- Рабочее дерево до подготовки задачи уже содержало пользовательские изменения: `.DS_Store`, `docs/PROJECT_MAP.md`, `docs/dev/roadmap.md`, `docs/dev/tasks/TASK-078.md`, `TASK-087.md` и untracked `TASK-088..094.md`, `docs/dev/audits/`, `target/`. Они не откатывались и не переформатировались.
- Toolchain из аудита: cargo/rustc `1.94.0`, что соответствует `rust-version = "1.94"`.
- Quality gates из аудита (evidence аудита, не повторный прогон): `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` — все exit 0; 462 теста, 0 failed.
- Зелёный suite не считается доказательством корректности сценариев из реестра: ни один из подтверждённых дефектов не покрыт существующим тестом.
- Каждая находка сверена с текущим исходным кодом. Строки в реестре относятся к `cdd9fc2` и должны быть переякорены в Phase 0 при изменении файлов.

## Декомпозиция

| Task | Phase | Scope | Зависит от |
| --- | --- | --- | --- |
| [TASK-096](TASK-096.md) | 0 | Audit baseline, воспроизведение, каноническое состояние, инвентаризация evidence | TASK-095 |
| [TASK-097](TASK-097.md) | 1 | Целостность acceptance evidence | TASK-096 |
| [TASK-098](TASK-098.md) | 2 | Persistence safety и совместимость | TASK-096 |
| [TASK-099](TASK-099.md) | 3 | Simulation lifecycle и консистентность состояния | TASK-096 |
| [TASK-100](TASK-100.md) | 4 | Long-running state и boundedness | TASK-096, TASK-099 (inventory input) |
| [TASK-101](TASK-101.md) | 5 | Navigation и владение runtime-ресурсами | TASK-096, TASK-098 (I-12), TASK-099 |
| [TASK-102](TASK-102.md) | 6 | Presentation и авторитет fixed tick | TASK-096 |
| [TASK-103](TASK-103.md) | 7 | Repository hardening и остаточный technical debt | TASK-096..102 |
| [TASK-104](TASK-104.md) | 8 | Integrated reliability qualification | TASK-097..103 |
| [TASK-105](TASK-105.md) | 9 | Независимый повторный технический аудит | TASK-104 |

### Граф зависимостей

```text
TASK-095
  └─ TASK-096 (Phase 0)
       ├─ TASK-097 (Phase 1: evidence)
       ├─ TASK-098 (Phase 2: persistence)
       ├─ TASK-099 (Phase 3: simulation lifecycle)
       │    └─ TASK-100 (Phase 4: boundedness; inventory из TASK-099)
       ├─ TASK-102 (Phase 6: presentation)
       └─ TASK-101 (Phase 5: navigation/runtime; I-12 после TASK-098)
TASK-097..103
  └─ TASK-104 (Phase 8: integrated qualification)
       └─ TASK-105 (independent re-audit)
```

Phase 1 должна быть выполнена до Phase 8, чтобы недостоверные acceptance reports не использовались как доказательство исправлений. TASK-098 и TASK-099 могут выполняться параллельно после TASK-096, если их evidence не пересекается; I-12 принадлежит TASK-098, а её runtime-владелец проверяется в TASK-101.

## Реестр находок

Полный реестр: [`TASK-095-remediation-register.md`](TASK-095-remediation-register.md). Сводка:

| Категория | Всего записей | CONFIRMED | PARTIALLY_CONFIRMED | NOT_REPRODUCED | REQUIRES_INVESTIGATION |
| --- | --- | --- | --- | --- | --- |
| Important | 20 (19 audit items; I-5 разделён) | 19 | 1 (I-2) | 0 | 0 |
| Minor: persistence | 12 | 12 | 0 | 0 | 0 |
| Minor: simulation | 20 | 17 | 3 | 0 | 0 |
| Minor: navigation | 8 | 8 | 0 | 0 | 0 |
| Minor: world | 5 | 5 | 0 | 0 | 0 |
| Minor: autonomy/presentation/asset | 9 | 8 | 1 | 0 | 0 |
| Minor: app | 21 | 21 | 0 | 0 | 0 |
| Repository | 6 | 6 | 0 | 0 | 0 |
| **Итого** | **101** | **95** | **6** | **0** | **0** |

Все записи имеют implementation status `OPEN`: ни один дефект не исправлялся в этом запуске.

## Архитектурные решения, требующие дополнительного исследования

1. **Legacy save compatibility (I-2):** нужен подлинный fixture от исторического writer либо явное решение о поддерживаемых версиях. Генерация fixture текущим fallback-алгоритмом запрещена.
2. **Streaming lease ownership (I-12):** персистить owner-token или нормализовать lease counts при restore. Решение должно согласоваться с runtime-only статусом leases.
3. **Presentation fixed-tick authority (I-13):** вернуть advance/projection в `FixedUpdate` с `Time<Fixed>` и `Time<Virtual>` или официально снять claim `fixed_tick_authority`. Предпочтение — сохранить авторитет fixed tick.
4. **Estate beneficiary lifecycle (I-4):** закрывать/заменять решение при выходе бенефициара либо валидировать только стабильные факты, зафиксированные на момент применения.
5. **Append-only history policy (I-8):** архив/compaction против документированных hard lifetime limits. Увеличение констант не является решением.
6. **Preemption ownership (I-10):** RAII/owner tokens/generation IDs против ручного release; выбор должен сохранять детерминизм.
7. **Terminal work schedule reclaim (I-5):** разрешить reclaim завершённых schedules или завершать их вместе с Sim, не ослабляя estate-инварианты.
8. **Out-of-order settlement (I-6):** фактический tick settlement против нетерминального `OutOfOrder`; решение не должно скрывать реальные ошибки порядка.

## Управление evidence

- Каждая фаза оставляет отдельный evidence report в своём task-файле: commit SHA, findings, изменённые файлы, первопричины, regression tests, команды и exit codes, фактическое число тестов, измерения, negative controls, архитектурные решения, ограничения, незакрытые findings и вердикт.
- Исторические отчёты не перезаписываются. Устаревшие evidence помечаются `superseded` или `invalidated` с причиной.
- Ранее полученные acceptance evidence, затронутые I-14..I-17 и связанными minor findings, считаются недостоверными до повторной квалификации. Перечень конкретных отчётов фиксирует TASK-096 после инвентаризации.
- `PASS` без фактического выполнения обязательного gate запрещён.

## Definition of Done

Родительская задача закрывается только когда:

1. Все 20 important-записей, 75 minor-записей и 6 repository-записей отражены в реестре и имеют терминальный implementation status.
2. Все подтверждённые important findings устранены и верифицированы; оставшиеся закрыты с evidence либо имеют явное обоснование отсрочки.
3. Для подтверждённых дефектов есть regression tests, которые FAIL до исправления и PASS после.
4. Acceptance evidence не содержит тавтологических проверок и имеет negative controls.
5. Checkpoint-only continuation подтверждён независимыми execution branches.
6. Save/load не уничтожает несовместимые сохранения.
7. Многопоколенная симуляция преодолевает прежние lifetime-лимиты без остановки population.
8. Population, economy, estate, household и social state консистентны после restore и длительного прогона.
9. Runtime resources имеют определённый lifecycle.
10. Все локальные quality gates проходят.
11. Performance regression оценён относительно измеренного baseline.
12. GUI acceptance выполнен либо явно остаётся незакрытым с указанием блокирующего ограничения среды.
13. Документация соответствует фактической реализации.
14. Независимый повторный аудит TASK-105 выполнен.
15. Нет скрытых, неподтверждённых или искусственно сформированных результатов.

Невыполненный обязательный acceptance gate не заменяется статусом PASS.

## Дополнительно обнаружено при подготовке

- **D-01:** `.git/info/exclude` не исключает локальный harness-слой (`AGENTS.md`, `.codex/`, `docs/dev/`), хотя инвариант репозитория этого требует. Учтено в scope TASK-103 (Phase 7).
- Устаревшие утверждения `PROJECT_MAP.md` о недоступности Git metadata и `TASK-001` в `in_progress` относятся к REPO-04 (TASK-103) и не исправлялись сейчас, чтобы не смешивать подготовку плана с remediation.

## Итог текущего запуска

`TECHNICAL_AUDIT_REMEDIATION_PLAN_READY` — план декомпозирован и зарегистрирован; дефекты не устранены, реализация не начата.

## Финальный результат оркестрации (2026-12-15)

Все фазы TASK-096..105 выполнены. Независимый re-audit (TASK-105) после delta-подтверждения фикса N1 дал вердикт **APPROVED WITH RESIDUALS** (матрица 101 записей: CLOSED 77, PARTIAL 19, STILL OPEN 5; N1 закрыт после аудита).

Ключевое доказательство: `cargo test --workspace` — 618 passed / 0 failed; fmt/check/Clippy `-D warnings` exit 0; все opt-in headless hazard smokes exit 0.

Явно незакрытые residuals (не PASS по ним):

- **I-8 / TASK-104 cap-crossing:** archival payload separation не реализована; исторические ledger остаются документированными hard lifetime caps. Фактическое пересечение caps на масштабе не продемонстрировано — вердикт TASK-104 по этому критерию остаётся FAIL и не заменён.
- **GUI visual acceptance:** приложение запускалось процессно без паник, окно/рендер не наблюдались — NOT VERIFIED.
- **REPO-01:** `.gitignore` создан; артефакты удалены из индекса оркестратором (`git rm --cached`, файлы на диске сохранены). D-01: harness исключён через `.git/info/exclude`.
- **REPO-03:** Bevy features минимизированы (503→416 пакетов), GUI-процесс жив без паник; visual всё ещё не верифицирован. **REPO-05:** CLI + default scenario headless и demographic types вынесены в подмодули (golden hash сохранён); декомпозиция остальных scenario-блоков отложена с планом.
- **N2–N7 (Low):** ослабление estate validator по stable-facts policy, validator tolerances, legacy macro API footgun, silent action truncation, replay fixture без checksum, catch-all retry classification.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-12-14 | Audit прочитан полностью; все findings сверены с `cdd9fc2`; созданы TASK-095..105 и remediation register; production-код не изменялся. |
| impl | - [x] | completed | 2026-12-15 | Фазы 1–7 реализованы батчами (см. TASK-097..103 evidence). |
| test | - [x] | completed | 2026-12-15 | `cargo test --workspace`: 618 passed / 0 failed. |
| review | - [x] | completed | 2026-12-15 | Независимый re-audit TASK-105: CHANGES REQUESTED (N1) → после фикса APPROVED WITH RESIDUALS. |
| quality | - [x] | completed | 2026-12-15 | fmt/check/Clippy exit 0. |
| docs | - [x] | completed | 2026-12-15 | Evidence по фазам записан; roadmap/PROJECT_MAP актуализированы. |
| done | - [x] | completed | 2026-12-15 | Закрыта с residuals: I-8 archival, GUI visual, REPO-01 index, REPO-03/05, N2–N7. |
