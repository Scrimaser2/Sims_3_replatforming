---
id: TASK-026
title: "Durable Storage Risk Closure"
status: done
current_step: done
step_status: completed
updated: 2026-08-22
---

# Цель

Закрыть проверяемые residual risks TASK-014 вокруг durable storage, не объявляя неподтверждённые power-loss, filesystem или concurrency guarantees закрытыми по умолчанию.

# Основание

TASK-014 реализовала synchronous `DurableSaveStore`, bounded `current`/`previous` recovery и deterministic failure-injection matrix. Остаются реальные crash/restart semantics, platform-specific directory durability и отсутствие явно проверенного same-slot concurrency contract.

# Target contract

- Crash/restart harness должен подтверждать, что после остановки процесса на каждой commit boundary остаётся хотя бы одна валидная generation.
- Platform checks должны явно разделять Unix directory-sync evidence и unsupported/unverified Windows/network-filesystem surfaces.
- Same-slot writer behavior должен быть оформлен как одно из решений: explicit serialized-writer precondition с deterministic rejection/documentation либо отдельный lock mechanism после подтверждения consumer requirement.
- TASK-014 public save schema, migration, recovery metadata и bounded retention не меняются без отдельного решения.

# Scope

- добавить subprocess/temp-directory crash harness для write, file sync, rotation, publish и directory-sync boundaries;
- проверить restart/load/recovery после принудительной остановки и оставить evidence по каждой boundary;
- подготовить platform matrix и минимальные CI/runtime checks для поддерживаемых ОС;
- исследовать concurrent same-slot behavior и зафиксировать выбранную policy без молчаливого обещания thread/process safety;
- обновить `TASK-014`, `PROJECT_MAP` и roadmap только фактическими результатами.

# Out of scope

- утверждение абсолютной power-loss durability независимо от ОС/filesystem;
- network filesystem guarantees без конкретного supported deployment target;
- database/cloud/encryption backend;
- GUI save UX, autosave scheduling и retention beyond one fallback;
- изменение canonical `SavePayload`/`SaveEnvelope` schema.

# Acceptance

- Каждая commit boundary имеет restart/recovery evidence или явно помечена platform-unverified с причиной.
- Ни один injected/crash scenario не теряет последнюю валидную generation в поддерживаемом окружении.
- Same-slot concurrency policy имеет typed/observable contract и regression coverage либо явно остаётся unsupported с documented caller precondition.
- Quality workflow и residual risk inventory обновлены без claims, не подтверждённых выполненными checks.

# Verification plan

- focused persistence tests;
- subprocess kill/restart tests в isolated temp roots;
- workspace tests, Clippy, fmt и headless smoke;
- platform-specific runs там, где доступна соответствующая ОС;
- review отдельно проверяет, что crash harness не подменён обычным return-error injection.

# Review findings

## Resolved findings

1. **[P1] Crash feature is enabled for every app binary.** `replatform-app` enables `durable-storage-crash-harness` on its normal `replatform-persistence` dependency, so `REPLATFORM_STORAGE_CRASH_POINT` is honored by all current and future app binaries that use `DurableSaveStore`, not only by `replatform-durable-storage-crash`. An inherited environment variable can therefore abort a regular runtime process. Isolate the feature/harness dependency to the dedicated crash harness target or otherwise make accidental activation impossible.

The finding was resolved by executable-identity gating of the crash hook; the subprocess recovery assertions remain valid on the current Unix host. Platform-specific Windows/network filesystem behavior remains unverified as specified.

## Review result: APPROVED

Residual risks are limited to platform-specific durability, real power-loss behavior and unsupported concurrent writers. The harness is deterministic process-abort evidence, not a universal kernel/filesystem fault model.

# Итог docs-этапа

## Изменённые контуры

- `crates/persistence/Cargo.toml` и `crates/persistence/src/storage.rs` — feature-gated crash points, ограниченные executable identity dedicated harness и documented serialized same-slot writer precondition.
- `crates/app/src/bin/durable_storage_crash.rs` и `crates/app/Cargo.toml` — dedicated subprocess crash harness.
- `crates/app/tests/durable_storage_crash.rs` — restart/recovery integration regression на пяти commit boundaries.
- `docs/PROJECT_MAP.md` и `docs/dev/roadmap.md` — обновлены verified boundary и workflow snapshot.

## Evidence

Crash harness реально завершался через process abort на `write-temporary`, `sync-temporary`, `rotate-current`, `publish-current` и `sync-directory`; после каждого restart `DurableSaveStore::load` находил валидную generation, а stale temp удалялся через repair. Crash integration: 1/1; persistence: 26/26.

Quality: `cargo fmt --all -- --check`, `cargo check --workspace --all-features`, Clippy `--workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` и `cargo run -p replatform-app --bin replatform-headless` прошли. Headless tick `1728003`, replay hash `15389113175737531848`, replay digest `15874612351675628047`.

## Оставшиеся ограничения

- Evidence получена на текущей Unix-платформе; Windows directory-sync и network filesystem behavior не проверялись.
- Process-abort harness проверяет deterministic crash boundaries, но не является универсальной моделью kernel/filesystem power-loss.
- Same-slot concurrent и multi-process writes остаются unsupported; caller должен сериализовать writes.
- GUI/app save lifecycle, autosave, database/cloud backends и retention beyond one fallback остаются вне scope.
- Git diff audit невозможен: workspace не содержит Git metadata.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-22 | Зафиксированы проверяемые residual risks TASK-014, crash/restart и platform verification boundary, same-slot concurrency decision, Scope/Out of scope, acceptance и verification plan. Product code и tests не изменялись |
| impl | - [x] | completed | 2026-08-22 | Review correction: crash hook дополнительно проверяет executable stem `replatform-durable-storage-crash`, поэтому inherited `REPLATFORM_STORAGE_CRASH_POINT` не активирует abort в обычных app binaries. Feature-gated harness и serialized same-slot writer precondition сохранены. `cargo fmt --all -- --check` и `cargo check --workspace --all-features` прошли; tests не изменялись |
| test | - [x] | completed | 2026-08-22 | Повторный test после isolation correction: integration test `crash_harness_preserves_a_valid_generation_after_restart` снова подтверждает реальные abort/restart на пяти commit boundaries; обычный test process не активирует crash hook. Targeted test 1/1, workspace tests/doc-tests, fmt и headless smoke прошли; persistence suite 26/26, headless tick `1728003`, replay hash `15389113175737531848`, replay digest `15874612351675628047` |
| review | - [x] | completed | 2026-08-22 | Повторный review: `APPROVED`. Executable-identity gating prevents inherited crash env from aborting regular app binaries; five-boundary subprocess recovery evidence passes. Platform-specific Windows/network filesystem behavior, real power-loss and concurrent-writer guarantees remain residual risks; ожидается quality |
| quality | - [x] | completed | 2026-08-22 | `git status --short` недоступен: Git metadata отсутствует. Прошли `cargo fmt --all -- --check`, `cargo check --workspace --all-features`, Clippy `--workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` и headless smoke. Crash integration 1/1, persistence 26/26; tick `1728003`, replay hash `15389113175737531848`, replay digest `15874612351675628047` |
| docs | - [x] | completed | 2026-08-22 | Зафиксированы crash/restart evidence, changed contours, quality results, executable isolation и residual platform/power-loss/concurrency risks; обновлены `docs/PROJECT_MAP.md` и `docs/dev/roadmap.md`. Ожидается явный переход к done |
| done | - [x] | completed | 2026-08-22 | TASK-026 закрыта: subprocess crash/restart harness, executable isolation, recovery evidence, quality checks и residual-risk documentation завершены. Windows/network filesystem, real power-loss и concurrent-writer guarantees остаются явно unverified/unsupported |
