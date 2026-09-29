---
id: TASK-029
title: "Storage Platform Durability и Writer Coordination Closure"
status: done
current_step: done
step_status: completed
updated: 2026-08-23
---

# Основание

TASK-028 закрыла explicit serialized-caller boundary: stale/in-flight `.save.tmp` больше не удаляется молча и возвращается typed `ConcurrentWriterUnsupported`, а retry выполняется через `repair`. Остались environment-dependent risks, которые требуют отдельной platform/infrastructure task: Windows filesystem semantics, network filesystem durability, real power-loss evidence, internal locking и multi-process coordination.

# Цель

Определить и, где доступна безопасная test environment, доказать supported durability и writer-coordination guarantees для `DurableSaveStore`, не распространяя Unix crash evidence на неподдержанные платформы и не вводя lock abstraction без конкретного lifecycle contract.

# Scope

- Windows local filesystem: rename/replace, file sync, directory durability и recovery behavior;
- network filesystem matrix для выбранных supported targets, включая atomicity/visibility/durability limitations;
- real power-loss or VM-level abrupt power-off evidence, отделённая от subprocess crash harness;
- internal in-process lock/serialization decision с deadlock, reentrancy, cancellation и stale-lock recovery contract;
- multi-process coordination decision: lock file/OS primitive/lease or explicit unsupported result;
- recovery and migration behavior for any lock metadata or generation markers;
- documented support matrix and operational runbook for unsupported environments.

# Out of scope

- database/cloud/distributed consensus service;
- economy, ownership и TASK-019;
- universal guarantee for arbitrary filesystems, network mounts or physical hardware;
- silent save/replay schema changes;
- broad multithreading changes outside persistence storage.

# Dependencies

TASK-014, TASK-026, TASK-028.

# Verified baseline

- Unix local filesystem current/previous rotation and subprocess crash/restart are verified.
- `DurableSaveStore` currently requires serialized callers and does not provide internal or process lock.
- Windows, network filesystem, physical power-loss, internal lock and multi-process coordination are explicitly unverified/unsupported.

# Spec findings и решения

1. **Platform evidence:** Unix local-filesystem results from TASK-026 remain valid only for that host/filesystem class. Windows rename/replace, directory durability and network mount semantics require separate execution evidence; compile-time `cfg` behavior is not runtime durability proof.
2. **Power-loss boundary:** subprocess abort/crash evidence is retained as a distinct category. Real power-loss or VM power-cut testing is optional and only allowed on disposable fixtures with explicit approval; absence of such environment produces `unverified`, not a guessed guarantee.
3. **In-process coordination:** do not add a mutex/lock by default. A supported lock must define ownership identity, reentrancy, cancellation, timeout, stale-owner recovery and interaction with `.save.tmp`, current/previous rotation and process abort. Without that contract, serialized caller remains the supported policy.
4. **Multi-process coordination:** no distributed lock or lease service is introduced in this task. A bounded OS/file lock may be evaluated only with evidence for crash cleanup and cross-platform semantics; otherwise overlapping processes remain typed unsupported.
5. **Compatibility:** lock metadata, lease files, generation markers or schema changes require an explicit compatibility/migration decision. Existing save/replay schemas and TASK-028 temp/error behavior remain the baseline.
6. **Safety:** no destructive power-loss command, broad filesystem mutation or production data access is authorized by spec. Any future harness must use disposable temp roots and an explicitly approved environment.
7. **API compatibility:** `DirectorySyncSupport::VerifiedUnixLocal` is retained as a hidden source-compatibility variant for existing callers until the next planned breaking release. It is not serialized, is never returned by `support_profile()`, and must not be interpreted as a runtime filesystem guarantee; new callers use `UnixImplementationPath` plus the external platform/filesystem evidence matrix.

# Platform / coordination matrix

| Boundary | Current result | Required closure evidence |
| --- | --- | --- |
| Unix local filesystem | verified by TASK-026 crash/restart and TASK-028 quality | preserve regression baseline |
| Windows local filesystem | unverified | supported-host rename/sync/recovery matrix |
| Network filesystem | unverified | named mount/target evidence; no local guarantee inheritance |
| subprocess crash | verified | keep separate from power-loss claim |
| physical power loss | unverified | disposable VM/hardware harness only if safely available |
| in-process overlapping writers | typed unsupported | approved lock lifecycle or retain unsupported contract |
| multi-process overlapping writers | unsupported | OS lock/lease evidence or explicit unsupported result |

# Acceptance

- support matrix distinguishes verified Windows/local, network target, Unix crash, real power-loss, in-process and multi-process results;
- any lock/coordination mechanism has bounded lifecycle, stale-owner recovery, failure and reentrancy tests, or the unsupported policy remains explicit;
- multi-process behavior has safe process identity/lease semantics or a deterministic unsupported contract; no false thread/process safety claim;
- real power-loss evidence is clearly separated from process abort evidence;
- Windows/network results do not alter Unix guarantees without regression evidence;
- schema, replay and generation compatibility decisions are documented before metadata changes;
- full persistence quality workflow passes for supported changes;
- PROJECT_MAP, roadmap and operational docs record verified guarantees and residual unsupported cases.

# Verification plan

- spec/architecture review of OS primitives, filesystem semantics and lock lifecycle;
- platform-specific storage test matrix;
- bounded multi-thread and multi-process stress harness with deterministic artifacts;
- VM or hardware abrupt-power-off harness only when safe and reproducible;
- crash/recovery, stale lock/temp, corrupt generation and concurrent commit matrix;
- full workspace quality and durable-storage evidence.

# Initial risks

- no Windows/network/power-loss environment may be available;
- filesystem and OS lock semantics may differ across vendors and mount options;
- lock recovery can introduce deadlock, starvation, stale ownership or corruption risks;
- physical power-loss testing can be destructive and must use disposable fixtures only.

## Spec acceptance additions

- Every claimed guarantee names its OS/filesystem/evidence class.
- Locking work cannot silently broaden support from serialized callers to thread/process safety.
- Unsupported/unavailable platform tests are recorded with the blocked operation and not counted as passes.
- Any destructive or power-cut experiment requires explicit approval before execution.

## Final result and operational boundary

TASK-029 завершена в пределах доступной безопасной среды без расширения storage guarantees. `DurableSaveStore` сообщает `UnixImplementationPath` только как implementation-path classification на Unix и `UnverifiedPlatform` на других платформах; это не означает, что конкретный mount является локальным или durable. Writer contract остаётся `SerializedCallerOnly`: internal lock и multi-process coordination не предоставляются.

Поддержанный baseline: Unix-host crash/restart evidence из TASK-026, bounded current/previous recovery, explicit `ConcurrentWriterUnsupported` для stale/racing `.save.tmp` и явный `repair` перед retry. Subprocess crash evidence не следует интерпретировать как real power-loss evidence.

Compatibility decision: `DirectorySyncSupport::VerifiedUnixLocal` сохранён как hidden source-compatibility variant до следующего breaking release. Он не сериализуется, не возвращается `support_profile()` и не является filesystem guarantee. Локальный `#[allow(clippy::manual_non_exhaustive)]` ограничен этим compatibility case.

Residual risks / follow-up: Windows local filesystem, network filesystems, physical power loss, in-process overlapping writers и multi-process overlapping writers остаются `unverified`/`unsupported`. Их закрытие требует отдельно названной platform/filesystem evidence, безопасного disposable power-cut harness либо принятых lock/lease semantics с ownership, reentrancy, timeout, stale-owner recovery и crash cleanup tests. Существующие save/replay schemas и generation markers изменяться не должны без отдельного compatibility/migration decision.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-23 | Проверены TASK-026/028 storage boundaries и текущий `DurableSaveStore`; зафиксированы platform/evidence matrix, crash-vs-power-loss separation, lock lifecycle requirements, compatibility rules и safety limits. Product code и tests не изменялись |
| impl | - [x] | completed | 2026-08-23 | Добавлено локальное documented `#[allow(clippy::manual_non_exhaustive)]` для намеренно сохранённого hidden legacy variant; runtime profile и writer policy не меняются. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; тесты не запускались по контракту impl |
| test | - [x] | completed | 2026-08-23 | `cargo fmt --all`; focused `cargo test -p replatform-persistence storage` — 8/8; `cargo test --workspace` — успешно, включая durable crash harness и doc-tests |
| review | - [x] | completed | 2026-08-23 | Review approved: hidden `VerifiedUnixLocal` explicitly retained only for source compatibility, `support_profile()` returns neutral `UnixImplementationPath`/`UnverifiedPlatform`, and no runtime filesystem guarantee is inferred from OS cfg |
| quality | - [x] | completed | 2026-08-23 | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` и `cargo test --workspace` прошли; persistence/storage и durable crash harness включены в evidence |
| docs | - [x] | completed | 2026-08-23 | Зафиксированы final support boundary, compatibility decision, quality evidence, operational caller policy и residual risks; PROJECT_MAP и roadmap актуализированы |
| done | - [x] | completed | 2026-08-23 | TASK-029 закрыта после review, quality и docs; residual platform/power-loss/locking/multi-process risks явно вынесены в follow-up scope |

### Corrective cycle

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| impl (corrective) | - [x] | completed | 2026-08-23 | Добавлено локальное documented `#[allow(clippy::manual_non_exhaustive)]` для hidden legacy compatibility variant; `support_profile()` сохраняет нейтральный runtime result |
| test (corrective) | - [x] | completed | 2026-08-23 | Повторены focused storage regressions и полный workspace test/doc-test suite; все проверки завершились успешно |
| review (corrective) | - [x] | completed | 2026-08-23 | Без новых code findings: compatibility exception локализован и документирован; runtime support profile не расширяет filesystem или writer guarantees. Остаточные platform/power-loss/coordination risks остаются явными |
