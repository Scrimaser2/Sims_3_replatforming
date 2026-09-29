---
id: TASK-028
title: "Concurrent Writers и Cross-Platform Storage Risk Closure"
status: done
current_step: done
step_status: completed
updated: 2026-08-23
---

# Основание

TASK-014 и TASK-026 подтвердили synchronous durable storage, current/previous rotation, failure-safe recovery и Unix-host crash/restart behavior. TASK-027 явно оставила same-slot concurrent/multi-process writers, Windows/network filesystem и real power-loss behavior unverified или unsupported. Эти риски требуют отдельной persistence task и не должны смешиваться с TASK-019 economy scope.

# Цель

Определить и доказать поддерживаемую writer/concurrency policy и cross-platform storage boundary для `DurableSaveStore`, сохранив deterministic recovery semantics и не объявляя guarantees, которые не подтверждены execution environment.

# Scope

- same-slot concurrent in-process writer behavior и explicit serialization/locking decision;
- multi-process writer behavior или explicit unsupported contract с deterministic failure/diagnostic boundary;
- Windows filesystem behavior, включая rename/replace, file and directory sync semantics и recovery path;
- network filesystem behavior, если доступна supported test environment; иначе фиксируется unverified boundary;
- real power-loss evidence только при наличии безопасного supported harness; subprocess crash simulation остаётся отдельным evidence class;
- persistence API/docs/tests для selected policy, включая stale temp, current/previous generations, corrupt generation и failed commit interactions;
- handoff constraints для future storage adapters без premature database/cloud/distributed abstraction.

# Out of scope

- economy, ownership и TASK-019 consumers;
- database/cloud storage, distributed consensus и universal lock service;
- изменение save schema без отдельного compatibility decision;
- claims о universal power-loss safety на неподдержанных filesystem/platforms;
- произвольная многопоточность в simulation/runtime.

# Verified baseline

- `DurableSaveStore` — synchronous filesystem boundary с bounded `current`/`previous` generations, temp cleanup, validation-aware rotation и typed recovery/repair APIs.
- TASK-026 проверила subprocess crash/restart на пяти commit boundaries на текущем Unix host.
- Same-slot concurrent/multi-process writers, Windows/network filesystem и real power-loss остаются unverified/unsupported.

# Spec findings и решения

1. **Writer policy:** сохраняется serialized caller precondition. `DurableSaveStore` не добавляет implicit process/thread lock: общий `.save.tmp`, `remove_temp` в начале save и current/previous rotation не безопасны при overlapping writers. Concurrent callers должны получить documented unsupported/error boundary, а sequential behavior не меняется.
2. **Failure interaction:** stale-temp repair и writer coordination — разные операции. Нельзя считать наличие/удаление `.save.tmp` доказательством ownership; lock/lease protocol требует отдельного architecture decision и lifecycle/recovery design.
3. **Platform matrix:** Unix directory `sync_all` является verified implementation path. На non-Unix `sync_directory` сейчас no-op, поэтому Windows durability/rename semantics требуют supported-host evidence или explicit unverified result. Local-filesystem evidence нельзя переносить на network filesystem.
4. **Power loss:** TASK-026 subprocess abort harness моделирует process crash, но не реальный power loss. Без supported hardware/VM harness universal power-loss guarantee не заявляется.
5. **Compatibility:** save schema, replay fixture schema и serialized payload contracts не меняются как побочный эффект writer/platform work. Any lock metadata, generation marker или migration требует отдельного compatibility decision.
6. **Scope split:** storage policy/evidence принадлежит TASK-028; economy/motive consumers остаются TASK-019; database/cloud/distributed lock services остаются out of scope.

# Scope Ledger

| Контур | Решение | Evidence owner |
| --- | --- | --- |
| serialized same-slot caller | supported contract, no implicit lock | persistence |
| overlapping in-process writers | unsupported unless separate lock decision | persistence/architect |
| overlapping multi-process writers | unsupported; no process-safety claim | persistence/architect |
| Unix local filesystem | current/previous recovery and crash harness verified | persistence |
| Windows local filesystem | verify on supported host or mark unverified | persistence/platform |
| network filesystem | verify on supported target or mark unverified | persistence/platform |
| real power loss | separate evidence class; no universal claim | infrastructure |

# Acceptance

- выбранная same-slot writer policy явно документирована как serialized caller, in-process lock, reject, или другая approved boundary; policy имеет regression evidence;
- multi-process behavior не заявляется без evidence и имеет deterministic unsupported/error contract либо verified coordination mechanism;
- Windows behavior проверен на supported host либо явно помечен unverified с конкретными blocked operations;
- network filesystem behavior проверен на supported target либо явно помечен unverified; local-filesystem guarantees не переносятся на network storage;
- failure/recovery matrix сохраняет valid generation, не повреждает previous generation и очищает stale temp согласно выбранной policy;
- schema/replay contracts и existing Unix behavior не меняются молча; compatibility decisions и migration requirements зафиксированы;
- quality workflow проходит для изменённого persistence contour;
- residual risks и unsupported guarantees переданы в PROJECT_MAP и roadmap.

# Verification plan

- architecture/spec review текущего writer contract и platform assumptions;
- focused storage tests под выбранной policy;
- subprocess/process stress harness только в безопасном bounded environment;
- platform-specific test matrix с явным разделением verified/unverified;
- full workspace quality и durable-storage smoke/recovery evidence.

# Initial risks

- test environment может не предоставлять Windows, network filesystem или real power-loss harness;
- filesystem atomicity и directory durability semantics отличаются по платформам;
- lock/serialization mechanism может создать deadlock, starvation или false safety claim;
- process crash во время lock/rename требует отдельного recovery contract.

## Фактический результат

- Same-slot/multi-process policy реализована как explicit serialized-caller precondition без implicit lock. Pre-existing или racing `.save.tmp` не удаляется автоматически; `save` возвращает typed `ConcurrentWriterUnsupported`, а cleanup выполняется через явный `repair`.
- Sequential current/previous generation rotation и существующие save/recovery contracts сохранены. Storage focused tests 7/7 подтверждают rejection, repair-before-retry и сохранение current generation.
- Полный quality workflow прошёл: fmt check, Clippy `--workspace --all-targets --all-features -- -D warnings`, workspace tests/doc-tests и durable crash/recovery harness. Totals: persistence 39, simulation 49, performance 4.

## Остаточные риски

- Внутренний lock, thread-safety и multi-process coordination не предоставляются; concurrent callers должны сериализоваться владельцем slot.
- Windows rename/directory durability, network filesystems и real power-loss не проверены на supported environment и не считаются гарантированными.
- Unix subprocess crash harness не является доказательством physical power-loss safety.
- Database/cloud/distributed lock adapters и universal storage guarantees остаются вне scope.

## Spec acceptance additions

- Existing serialized-caller behavior is documented at the public `save` boundary and regression evidence distinguishes stale-temp repair from concurrent ownership.
- Any supported lock/coordination mechanism is introduced only after explicit architecture approval; otherwise unsupported concurrent/multi-process behavior is reported without safety claims.
- Platform results are recorded per filesystem/OS, including skipped/unavailable environments; a passing Unix test is not a Windows/network result.
- Crash/restart, real power-loss and cross-platform durability are reported as separate evidence categories.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-23 | Проверены `DurableSaveStore::save/load/inspect/repair`, shared temp/rotation/failure points, Unix-only directory sync и существующие storage tests. Зафиксированы serialized-caller policy, unsupported overlapping writers, platform-specific evidence matrix, crash-vs-power-loss distinction и compatibility/scope decisions; product code и tests не изменялись |
| impl | - [x] | completed | 2026-08-23 | `DurableSaveStore::save` больше не удаляет pre-existing `.save.tmp`; stale/in-flight temporary generation возвращает typed `ConcurrentWriterUnsupported`, включая `create_new` race, а cleanup остаётся явным через `repair`. Sequential generation rotation и schema contracts не менялись. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; тесты не изменялись и не запускались по контракту impl |
| test | - [x] | completed | 2026-08-23 | Storage focused tests 7/7 прошли: pre-existing temp даёт `ConcurrentWriterUnsupported`, explicit `repair` разрешает retry, current generation сохраняется. Полный `cargo test --workspace` прошёл (persistence 39, simulation 49, performance 4, остальные crates/doc-tests), `cargo fmt --all -- --check` прошёл; Unix durable crash harness также успешен |
| review | - [x] | completed | 2026-08-23 | Review без code findings: `save` не удаляет pre-existing temp, typed `ConcurrentWriterUnsupported` покрывает stale/in-flight temp и `create_new` race, explicit `repair` сохраняет sequential retry semantics. Cross-platform, real power-loss и actual overlapping process stress остаются unverified by policy/environment, а не заявлены как supported |
| quality | - [x] | completed | 2026-08-23 | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` и durable crash/recovery harness прошли. Persistence 39, simulation 49, performance 4; cross-platform and real power-loss remain explicitly unverified |
| docs | - [x] | completed | 2026-08-23 | Зафиксированы writer policy, typed rejection, quality evidence и cross-platform/power-loss residuals в TASK-028, PROJECT_MAP и roadmap |
| done | - [x] | completed | 2026-08-23 | TASK-028 закрыта после spec, impl, test, review, quality и docs. Verified: serialized writer boundary, typed temp rejection, explicit repair/retry, full workspace quality и Unix crash/recovery. Cross-platform, network filesystem и real power-loss остаются unverified; internal locking и multi-process coordination не заявляются |
