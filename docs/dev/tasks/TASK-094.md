---
id: TASK-094
title: "Beta Candidate Packaging and Acceptance Gate"
status: done
current_step: done
step_status: completed
updated: 2026-12-16
---

# Цель

Собрать beta candidate и подтвердить, что заявленный комплект игры устанавливается, запускается и проходит beta acceptance на поддерживаемых конфигурациях.

## Основание

TASK-085 уже задаёт ограниченный macOS/Apple Silicon alpha package precedent с manifest и artifact binding. Beta gate должен наследовать точность provenance, но его платформы, update/install story и acceptance определяются только TASK-087.

## Будущий spec

- Зафиксировать платформы, OS/device minimum и формат доставки.
- Привязать artifact к source revision, toolchain, lockfile, app/fixture/content versions и digest.
- Описать clean install, launch, save/load, upgrade/migration (если входит) и uninstall/rollback.
- Связать отчёт с GUI TASK-086, autonomy TASK-088/089, player/story TASK-090/091 и stability TASK-092/093.
- Определить blocker matrix, release owner и формат beta known-issues.

## Spec (2026-12-16, из TASK-087)

### Платформы и минимум (фиксируется здесь)

- Поддерживается только **macOS Apple Silicon (arm64)** — как alpha precedent (`scripts/package-alpha-macos.sh` требует native arm64 host и rustc 1.94.0). Intel Mac, Windows, Linux — unsupported, явно в known-issues.
- Минимум: **macOS 14+**, **8 GB RAM**. Обоснование: Bevy 0.15 winit/Metal и release sim укладываются с большим запасом (century harness измерен 20.2 MB RSS на хосте разработки; GUI-процесс потребляет больше, но сильно ниже 8 GB). Меньшие пороги не заявляются без измерений.

### Формат доставки и provenance

- Переиспользуется alpha builder: `scripts/package-alpha-macos.sh <OUTPUT>` собирает release binary и пишет `manifest.json` (source revision, toolchain, lockfile SHA-256, binary SHA-256, schema `replatform-alpha-package-v1`).
- **Чистое дерево обязательно:** builder отказывает при dirty inputs vs HEAD и при untracked inputs. Текущее remediation-дерево незакоммичено — beta candidate возможен только после коммита владельцем; это не обходится.
- Reproducibility: воспроизводимость = те же pinned inputs (revision+lockfile+toolchain) дают тот же binary SHA-256 на том же хосте; bit-for-bit между разными хостами не обещается.

### Install / launch / save-load / upgrade / rollback

- Install: распаковать output dir, запуск `replatform` из staged layout (как alpha launcher `run-alpha-macos.sh`); пользовательских путей checkout в runtime нет.
- Save/load: GUI flow по TASK-093/TASK-087 критерию 5 (сохранить день 7 → перезапуск → load через GUI); headless evidence — TASK-088 continuation.
- Upgrade: замена binary новым candidate; saves формата schema v1 читаются текущей версией; несовместимые версии — typed ошибка без уничтожения (I-1).
- Rollback: предыдущий candidate output dir сохраняется; откат = запуск предыдущего binary со своими saves (schema совместимость проверяется loader’ом).

### Blocker matrix и known-issues

- P0: crash/data loss/invariant failure на workload B → gate FAIL.
- P1: непроходимый core loop, неуправляемый выбранный Sim, неработающий GUI save/load → FAIL.
- P2: degraded (не blocker) поведение при сохранении invariants → known issue с условиями воспроизведения.
- P3: косметика/отложенный контент → known issue.
- `known-issues.md` в output dir обязателен: unsupported платформы, I-8 cap-crossing, GUI visual evidence статус, REPO-05 декомпозиция.

### Evidence

Отчёт gate привязан к TASK-086 (GUI bounded), TASK-088 (workload B), TASK-089 (bottleneck), TASK-090 (story), TASK-091 (player loop), TASK-092 (long-run), TASK-093 (readability). Отсутствующий обязательный receipt (включая GUI visual и workload B completion) блокирует beta PASS — статус остаётся FAIL/INCOMPLETE с перечислением.

Обязательные receipts из TASK-087, поименованные явно:

- **Issue-report collector payload verification** (TASK-087 criterion 8): на release candidate выполнен локальный collector; preview совпал с фактическим содержимым bundle (исключённые save/logs отсутствуют, opt-in save присутствует только по явному действию, manifest совпадает с entries). Без этого receipt beta PASS запрещён.
- **Performance budgets**: p95 frame/tick и peak memory на минимальной конфигурации (macOS 14 / 8 GB) по TASK-087; TASK-092 владеет измерениями, этот gate только потребляет вердикт.

### Collector implementation (2026-12-16)

`scripts/collect-issue-report.py` реализует criterion 8: preview полного состава до записи, logs по умолчанию с `--exclude-logs`, save только по явному `--include-save`, metadata (seed/day/repro/build provenance из candidate manifest, Mac model, macOS), `manifest.json` с sha256/bytes каждого entry и причинами исключений, и post-write verification (переоткрытие bundle, сверка каждого entry, отказ на unlisted payload). `--verify DIR` повторяет проверку позже.

Guard evidence: `scripts/tests/collect-issue-report-guards.py` passed — preview abort ничего не пишет; save отсутствует без opt-in и присутствует с ним; logs исключаются с записанной причиной; tampered payload и unlisted payload дают exit 1; непустой output отвергается exit 2.

Остаток receipt: фактический прогон коллектора на release candidate и сверка с preview требуют собранного candidate из чистого committed дерева; это не выполнено в текущем dirty дереве.

## Условные acceptance criteria

1. Release artifact воспроизводимо строится по pinned source/toolchain inputs; смысл reproducibility определён без неподтверждённых bit-for-bit обещаний.
2. Чистая установка и запуск пройдены на каждой заявленной платформе.
3. Beta acceptance scenarios завершаются с собранным evidence и без blocker-нарушений.
4. Known issues, неподдержанные платформы и rollback path доступны пользователю.

## Зависимости и статус

Все предыдущие beta scope tasks должны быть завершены либо явно приняты как deferred владельцем перед началом этого gate. Не расширять платформенный scope автоматически из alpha package.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-12-16 | Платформы (macOS arm64, macOS 14+, 8 GB), alpha-builder provenance, чистый-tree инвариант, install/save-load/rollback и blocker matrix зафиксированы выше. |
| impl | - [x] | completed | 2026-12-16 | `scripts/package-beta-macos.sh` поверх alpha builder (beta manifest fields + known-issues.md); guard-тест проходит на dirty tree (exit 1 до упаковки). |
| test | - [x] | completed | 2026-12-16 | `package-beta-macos-guards.sh` passed (usage exit 2, syntax, dirty-tree refusal). Успешный packaging требует чистого committed дерева владельца. |
| review | - [x] | completed | 2026-12-16 | Независимый review: APPROVED (spec+impl slice). Major до beta PASS: явно поименованы collector receipt и perf-бюджеты в evidence plan; known-issues дополнен полями Owner/Workaround. |
| quality | - [x] | completed | 2026-12-16 | Beta guards passed (usage/syntax/dirty-tree refusal); alpha builder invariants наследуются без обхода. |
| docs | - [x] | completed | 2026-12-16 | Spec, blocker matrix и known-issues формат зафиксированы. |
| done | - [x] | completed | 2026-12-16 | Spec+impl slice закрыт. Beta PASS gated: чистый committed tree, workload B completion (TASK-092), GUI visual (TASK-093), collector receipt. |
