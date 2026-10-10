---
id: TASK-086
title: "Packaged Alpha GUI Acceptance on Target Mac"
status: done
current_step: done
step_status: completed
updated: 2026-10-10
---

# Цель

Подтвердить, что текущий native macOS/Apple Silicon alpha package можно запустить как GUI-игру на заявленной целевой машине и пройти минимальный сценарий игрока.

## Основание и текущая граница

- TASK-085 проверила native arm64 package build, manifest и SHA-256 binding на кандидате `b093e394`; запуск packaged binary на текущем хосте остановился с Bevy `Unable to find a GPU`.
- TASK-082 зафиксировала controls и Sim inspection, но визуальное наблюдение на целевом runtime не состоялось.
- Эти receipts подтверждают сборку и отдельные локальные проверки, не playable GUI acceptance.

## Целевой контракт

На явно заявленной чистой macOS/Apple Silicon среде пользователь запускает пакет вне checkout, видит deterministic 10-Sim neighborhood, управляет временем и камерой, осматривает Sim, затем сохраняет и загружает состояние через доступный игровой путь. Каждый шаг фиксируется с версией пакета и конфигурацией среды.

## Scope

- Определить доступную целевую Mac/macOS конфигурацию и чистую среду.
- Запустить артефакт TASK-085 по опубликованной инструкции.
- Пройти GUI smoke: старт, пауза/скорость, панорамирование/zoom, выбор Sim/inspection, save/load если этот путь доступен в GUI.
- Записать визуальные результаты, сбои и точные ограничения.

## Out of scope

Новые gameplay mechanics, ремонт renderer/GPU backend без отдельной диагностики, дополнительные платформы, производительность production масштаба и release distribution.

## Acceptance criteria

1. Отчёт называет artifact digest/source revision, устройство, ОС и фактический способ запуска.
2. Пакет запускается вне checkout без ручного изменения его файлов.
3. Основные GUI действия из smoke-сценария проверены визуально; save/load отмечены как verified или недоступные с причиной.
4. Ошибки и unverified шаги перечислены отдельно; headless evidence не выдаётся за GUI evidence.

## Проверки и риски

Проверки выполняются на целевом Mac вручную с приложенными скриншотами/видео либо структурированным observation receipt, плюс сверка package manifest и digest. Текущий host без GPU непригоден для playable acceptance. Если целевая машина недоступна, задача остаётся blocked на этом acceptance, а не считается пройденной.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-10-09 | Зафиксированы граница TASK-082/085, чистый GUI smoke-контракт и GPU/device dependency; runtime не запускался. Ожидается отдельное подтверждение `impl` либо уточнение acceptance, если GUI-путь save/load отсутствует. |
| impl | - [x] | completed | 2026-10-09 | Запусковой блокер локализован: shell execution context не видит Metal device (`MTLCreateSystemDefaultDevice() == nil`), а macOS GUI-session видит Apple M1 Pro (registry ID `4294969667`). Пакетный runner через временный GUI app wrapper запускает тот же SHA-bound package. Product code/tests не менялись. |
| test | - [x] | completed | 2026-10-09 | GUI acceptance smoke и structured observation receipt выполнены на Apple M1 Pro / macOS 26.3.1 arm64; подробности ниже. Полный visual distinct-Sim presentation не подтверждён: GUI перечисляет 10 Sims, но в world view наблюдаются 3 различимые marker positions. Save/load UI не найдено; это отмечено как unavailable. Shell-context GPU panic объяснён отдельно и не подменяет GUI result. |
| review | - [x] | completed | 2026-10-09 | Два независимых blind review на commit `da9432bf633a35b5ab45679b9aa0fbb5ed789b52`, затем два reciprocal-critique раунда. Первые отчёты: оба APPROVED; в споре один reviewer счёл 3 marker positions acceptance gap, critic счёл их явно раскрытым residual. После challenge reviewer оставил CHANGES REQUESTED, critic завершил APPROVED. Adjudication: APPROVED для точности/полноты test receipt — acceptance criteria требуют GUI smoke и отдельного статуса save/load, но не требуют отдельного маркера для каждого Sim. Это не доказывает индивидуальную визуальную различимость 10 Sims и не является утверждением release readiness; residual оставлен в receipt. Код/тесты не менялись. |
| quality | - [x] | completed | 2026-10-10 | `git diff --check` и проверки согласованности TASK-086/roadmap прошли; receipt SHA/source/target сопоставлены с committed TASK-085 quality receipt. Временный package `/private/tmp/task085-quality.pajrdt/package` уже удалён, поэтому текущая повторная проверка manifest JSON, `file` и actual binary SHA невозможна; эти результаты остаются историческим evidence из TASK-085, не повторной проверкой TASK-086. Rust tests/build не запускались: код и тесты не менялись. Следующий этап — только после явного `docs`. |
| docs | - [x] | completed | 2026-10-10 | Итоговый документ фиксирует bounded GUI smoke, commit-bound review, quality checks, недоступность временного package для свежего digest replay и все оставшиеся непроверенные поверхности. Gameplay acceptance остаётся ограниченной: GUI save/load отсутствует, 10 Sims перечислены при 3 видимых marker positions, а отдельный screenshot/video artifact не сохранён. |
| done | - [x] | completed | 2026-10-10 | Пользователь подтвердил `done` после завершения `docs`. TASK-086 закрыта с ограниченным GUI receipt; закрытие не означает отдельную визуальную различимость 10 Sims, GUI save/load, чистый first-run/separate-user launch или release readiness. |

## GUI observation receipt (2026-10-09)

- **Artifact:** `/private/tmp/task085-quality.pajrdt/package`; manifest schema `replatform-alpha-package-v1`; app version `0.1.0`; source revision `b093e394917d02a62b7cb09a952ff6c4fe0be5e4`; target `aarch64-apple-darwin`, release; actual binary `file` result: Mach-O 64-bit executable arm64. Manifest SHA-256 and `shasum -a 256` both equal `59f4516f8eafa4f3d2dab1ca0768c98ab9865da595a97935986a6c4a311a152a`.
- **Device/environment:** Apple M1 Pro, 14 GPU cores, Metal Supported; macOS `26.3.1`, build `25D771280a`, `arm64` (`system_profiler SPDisplaysDataType`, `sw_vers`, `uname -m`).
- **Launch:** package kept outside checkout and unmodified. Its `run-alpha-macos.sh` was executed from the GUI session through a temporary app wrapper because the shell execution context has no Metal device. The package window appeared and rendered; exact binary digest remained unchanged. Direct shell-context launch alone panics `Unable to find a GPU`, while a GUI-launched native Metal probe sees Apple M1 Pro. This is an execution-context distinction, not evidence that the Mac lacks a GPU.
- **Observed actions:** startup showed the alpha HUD, clock and 10 Sim rows across 3 households. `Space` paused at tick 496; a later screenshot remained at tick 496. Keyboard speed controls visibly changed the HUD to `2x` and `4x`; returning to `1x` and resuming advanced the tick. `Tab` selection reached Sim 5 and updated inspection to Household 2 / Lot 2. Holding `D` visibly panned the world view. Mouse-wheel zoom visibly changed scene scale on the same packaged binary in the GUI-launched app; one zoom-in observation moved markers largely out of view, so stable composition after zoom is not established.
- **Acceptance limits/findings:** the control panel visibly has pause/speed, Sim rows and Queue Eat/Sleep, but no Save or Load control/menu; GUI save/load is unavailable in this build's exposed path. All 10 Sims are listed, but only 3 distinct orange marker positions are visible in the world view; individual visual separation of all 10 Sims is not confirmed and should be reviewed against the intended neighborhood presentation. GUI screenshot observations were captured in the current Codex UI session; no separate PNG/video file was exported. Clean separate-user launch, first-run permission behavior, and save/load continuation remain unverified. No headless evidence was used for GUI claims.
- **Commands:** `shasum -a 256 <package>/replatform`; `file <package>/replatform`; `sw_vers -productVersion`; `sw_vers -buildVersion`; `uname -m`; `system_profiler SPDisplaysDataType`. These confirmed artifact and host details; UI actions were observed visually with CUA.
