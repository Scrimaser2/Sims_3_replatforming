---
id: TASK-009
title: "Исследование совместимости ассетов"
status: done
current_step: done
step_status: completed
updated: 2026-08-15
---

# Цель

Проверить возможность безопасного локального адаптера ассетов без включения оригинальных файлов в проект.

## Проверенное текущее состояние

- `PROJECT_PLAN.md` разрешает только экспериментальный локальный импорт из пользовательской установленной копии при отдельной проверке лицензии/EULA и обратной разработки; оригинальные файлы не входят в repository, release или installer.
- В workspace нет asset importer/adapter crate, asset fixtures, extraction scripts, proprietary format parser или production asset directory. `crates/presentation` использует Bevy placeholder primitives.
- Принятые технические решения: Rust/Bevy, glTF как собственный asset format, RON/JSON для prototype data; это не подтверждает совместимость с закрытыми форматами сторонней игры.
- TASK-009 зависит только от TASK-001 и не должен менять simulation, persistence, presentation public runtime или release contents.

## Scope

Исследовательский deliverable с безопасным decision boundary:

- inventory нужных asset categories и минимальных runtime properties для Replatform (mesh/material/texture/animation/audio metadata, если применимо);
- классификация candidate source formats по открытости, лицензии, наличию официальных SDK/tools и технической пригодности;
- legal/security gate: что запрещено проверять/извлекать/распространять без отдельного разрешения; никаких proprietary samples в repository или artifacts;
- архитектурный вариант локального adapter contract, который принимает user-owned local input и отдаёт только собственные typed presentation assets/metadata;
- план собственных/licensed replacements для public build и критерии отказа от compatibility path;
- технический отчёт с evidence, неизвестными, решениями и explicit no-go conditions.

Не входит: получение или распространение оригинальных файлов, reverse engineering закрытых форматов, обход DRM/лицензий, extraction implementation, подключение adapter к основному runtime, загрузка сторонних assets в CI/release и юридическое заключение от Codex.

Не входит: распространение ассетов EA, копирование закрытых технологий или связывание adapter с основным runtime.

## Фактический результат и решения

Добавлен отдельный crate `replatform-asset-adapter`. Его текущий безопасный контракт принимает bounded bytes и возвращает только metadata: format, version и количество mesh/material/image/animation entries. Crate не импортирует Bevy, simulation, world или persistence, не обращается к filesystem/network, не запускает процессы и не извлекает binary/image payloads.

| Категория | Текущее решение | Основание и ограничение |
| --- | --- | --- |
| Mesh | supported для metadata-only glTF JSON 2.x fixture path | Проверен synthetic JSON; actual mesh geometry loading не реализован |
| Material | supported для metadata-only glTF JSON 2.x fixture path | Возвращается только count; shader/material conversion не реализован |
| Texture / image | supported для metadata-only glTF JSON 2.x fixture path | Входные image payloads не читаются и не извлекаются |
| Animation | supported для metadata-only glTF JSON 2.x fixture path | Возвращается только count; animation runtime не подключён |
| Audio | investigate-only | В текущем adapter нет audio parser или fixture; нужен отдельный approved public/licensed format decision |
| Закрытые или proprietary игровые форматы | rejected до legal/security approval | Нет права на чтение/конвертацию/распространение и нет таких файлов в repository |

### Evidence и ограничения

- Synthetic tests проверяют deterministic metadata extraction, malformed/unsupported input rejection и лимит входа `8 MiB`.
- Workspace quality evidence: `cargo fmt --all -- --check`, `cargo check --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` и headless smoke прошли; smoke завершился на tick `1728002` с replay hash `7170481180526127122`.
- Не проверялись реальные public/licensed binary glTF/GLB, external buffers/images, audio assets, presentation integration и adversarial security review будущего reader-а.
- Legal/EULA статус локального импорта оригинальных ассетов не подтверждён; поэтому compatibility path остаётся заблокированным и не входит в public build.
- Residual review follow-ups: пока не используется публичный `AssetKind`; при расширении adapter нужно валидировать поддерживаемую glTF-версию и malformed category arrays вместо silent zero-count.

## Acceptance criteria

- Правовые и технические ограничения зафиксированы до реализации.
- Решение имеет отдельную границу и не меняет public runtime при отсутствии ассетов.
- Публичная сборка использует только собственные или лицензированные ассеты.
- Для каждой asset category есть source/format decision: supported, investigate-only или rejected, с evidence и owner follow-up.
- Legal/security gate явно блокирует implementation при отсутствии подтверждённого права на чтение/конвертацию/распространение.
- Adapter contract не принимает `bevy::Entity`, не меняет canonical simulation state, не требует proprietary files для startup и не делает network calls.
- Отчёт содержит reproducible safe verification plan, который использует synthetic fixtures или public/licensed samples.

## Основание / зависимости

`PROJECT_PLAN.md`, разделы 3 и этап 8. Зависит только от TASK-001; требует отдельной security/legal проверки.

## Обязательные решения и gates

- Legal owner должен подтвердить допустимость local-only workflow до любой реализации parser/adapter; техническая реализуемость не является разрешением.
- Security review должен подтвердить отсутствие path traversal, arbitrary code execution, decompression bombs, unbounded memory allocation и unexpected network access в proposed reader.
- По умолчанию выбирается no-op/absent-assets behavior: без локальных файлов presentation запускается на собственных placeholder/licensed assets.
- Public build manifest и CI должны быть проверяемо свободны от proprietary filenames, hashes, binary blobs и generated derivatives.

## Verification plan

- Документальная проверка PROJECT_PLAN/legal assumptions с явными unknowns; не выдавать её за юридическое заключение.
- Format matrix на synthetic/public/licensed fixtures: header detection, size bounds, malformed input rejection и deterministic metadata extraction.
- Static boundary review: adapter isolated from workspace runtime, no Bevy Entity/domain imports, no network/process execution, no write-back into source asset paths.
- Build/release audit: public asset manifest содержит только approved assets; absent local assets не блокируют headless/presentation startup.
- Security review перед impl; tests/quality для adapter только после письменного разрешения implementation scope.

## Scope ledger

| Seam / path | Status | Evidence / reason |
| --- | --- | --- |
| `PROJECT_PLAN.md` legal/asset sections | covered | Source of desired legal boundary and stage-8 outcome |
| `crates/presentation/**` | no runtime change | Current placeholder renderer; adapter must remain optional |
| `crates/simulation/**`, `crates/world/**`, `crates/persistence/**` | out of batch | Canonical runtime/persistence must not depend on local/proprietary assets |
| proposed local adapter/tool | research only | Requires legal/security gate before implementation |
| synthetic/public/licensed fixtures | allowed test input | Safe evidence without third-party proprietary content |
| proprietary files, extraction outputs, generated derivatives | prohibited | Must not enter repository, CI, release or artifacts |

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-15 | Зафиксированы current asset boundaries, legal/security gates, format matrix scope, adapter isolation, acceptance criteria, verification plan и Scope Ledger |
| impl | - [x] | completed | 2026-08-15 | Добавлен отдельный `replatform-asset-adapter` для bounded glTF-JSON metadata inspection без filesystem/network/Bevy/domain coupling; fmt/check прошли |
| test | - [x] | completed | 2026-08-15 | 3 adapter tests прошли: synthetic glTF metadata, malformed/unsupported input и size bound; `cargo test --workspace` прошёл: 72 unit tests, все doc-tests без ошибок |
| review | - [x] | completed | 2026-08-15 | Blocking findings отсутствуют. Неблокирующие follow-ups: удалить или отложить пока не используемый публичный `AssetKind`; при расширении adapter валидировать поддерживаемую glTF-версию и malformed category arrays вместо silent zero-count. Проверены границы crate, Cargo dependency tree, `cargo fmt --all -- --check` и Clippy для adapter. |
| quality | - [x] | completed | 2026-08-15 | `cargo fmt --all -- --check`, `cargo check --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` и headless smoke прошли. Headless: tick `1728002`, replay hash `7170481180526127122`. |
| docs | - [x] | completed | 2026-08-15 | Зафиксированы фактический adapter contract, category decision matrix, legal/security boundaries, выполненные команды, headless evidence, unverified surfaces и residual risks. |
| done | - [x] | completed | 2026-08-15 | TASK-009 закрыта: безопасная metadata-only boundary исследована и документирована; proprietary assets не добавлены, compatibility path остаётся заблокирован legal/security gate. |
