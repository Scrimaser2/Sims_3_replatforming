---
id: TASK-014
title: "Durable Save Storage"
status: done
current_step: done
step_status: completed
updated: 2026-08-22
---

# Цель

Добавить crash-safe filesystem boundary поверх существующего versioned `SavePayload`/`SaveEnvelope`: durable write, atomic replacement, bounded recovery generations и typed load/recovery errors без изменения canonical save schema.

# Проверенное текущее состояние

- `crates/persistence/src/save.rs` предоставляет in-memory `snapshot`, `encode`, `decode`, `restore`, `restore_into_full` и structural v0→v1 `migrate`.
- `SaveEnvelope` уже содержит `schema_version`, `simulation_version`, payload и checksum; `decode` выполняет migration, checksum verification и validation до возврата payload.
- `restore` строит новый `RestoredState`; `restore_into_full` применяет world/context/district/streaming только после успешной валидации. Filesystem/database adapter отсутствует.
- `crates/app/src/bin/headless.rs` работает с encoded replay fixtures в памяти; consumer-owned save directory/path пока не определён.
- Workspace использует Rust 2021/MSRV 1.94, synchronous crates и не содержит async runtime, database dependency или filesystem abstraction.
- TASK-013 закрепил `CompactedSnapshot` как отдельный archival/measurement artifact; TASK-014 хранит обычный continuation `SavePayload`, не меняя compaction semantics.
- `git status --short` недоступен: workspace не содержит Git metadata.

# Целевой contract

## Ownership и API boundary

`replatform-persistence` владеет filesystem adapter и storage errors; `simulation`/`world` остаются владельцами canonical runtime state; `app` выбирает root directory/slot и orchestrates caller lifecycle. Adapter не зависит от Bevy, renderer, database или cloud service.

Минимальный public surface:

- `DurableSaveStore::new(root: impl AsRef<Path>)` — проверяет/создаёт назначенный storage root согласно consumer policy;
- `store.save(slot, payload)` — принимает уже сформированный `SavePayload`, кодирует его существующим `encode` и коммитит новую generation;
- `store.load(slot)` — читает лучший валидный candidate, вызывает существующий `decode`/`restore` boundary и возвращает `RestoredState` плюс typed recovery metadata;
- `store.inspect(slot)` — read-only generation status без публикации domain state;
- `store.repair(slot)` — явная операция удаления stale temp artifacts или promotion backup после recovery; обычный `load` не должен молча менять canonical state.

Точные имена и error payload уточняются на `impl`, но public API не должен принимать live mutable references и не должен публиковать частично восстановленное состояние.

## On-disk layout и generation protocol

Для каждого logical `slot` использовать один directory, принадлежащий consumer:

```text
<root>/<slot>/
  current.save       # последняя подтверждённая generation
  previous.save      # одна fallback generation
  .save.tmp-*        # transient, не canonical state
```

Успешный save выполняется в порядке:

1. `snapshot`/serialization/checksum полностью выполняются в памяти;
2. новый temp-файл создаётся в том же directory с exclusive create;
3. bytes записываются полностью, затем вызывается file `sync_all`/эквивалентная durability boundary;
4. старый `current.save` перемещается в `previous.save` только после durable temp;
5. temp атомарно переименовывается в `current.save`;
6. parent directory синхронизируется, если платформа это поддерживает;
7. stale temp artifacts удаляются только после успешного commit или через явный bounded cleanup.

Если операция завершается между шагами, последняя валидная generation должна оставаться доступной через `current.save` или `previous.save`; temp-файл никогда не считается save.

## Load и recovery semantics

- `current.save` проверяется первым; при valid decode/validation он является результатом load.
- При missing/truncated/checksum-corrupt/unsupported/migration-failed current candidate adapter проверяет `previous.save`.
- Если previous valid, load возвращает его с explicit `RecoveredFromPrevious` metadata и не скрывает исходную current error.
- Если обе generations invalid/missing, возвращается typed `NoValidGeneration` с per-candidate causes; live caller state не изменяется.
- Stale `.save.tmp-*` не участвуют в recovery selection. Cleanup bounded и не удаляет `current.save`/`previous.save`.
- Migration остаётся существующей typed `SaveError` boundary; storage adapter не подменяет unsupported schema текущей версией и не выполняет silent data loss.

## Concurrency and durability assumptions

- MVP — synchronous single-process adapter; consumer сериализует writes для одного slot.
- Multi-process locking, cloud sync, database transactions, encryption и journaling filesystem не входят в scope.
- Concurrent same-slot writers и network filesystem guarantees документируются как unsupported/unverified, а не создаётся новая lock abstraction без consumer requirement.
- `sync_all` и directory sync имеют OS/filesystem-specific guarantees; implementation фиксирует best-effort platform behavior и не заявляет stronger-than-OS durability.

# Architectural options

| Вариант | Механизм | Решение |
| --- | --- | --- |
| A. `current` + `previous` + sibling temp | Простая bounded generation pair и atomic rename | **Выбран для MVP**: покрывает crash recovery без новой manifest schema |
| B. Append-only generation catalog | Каждая generation immutable, manifest выбирается отдельно | Deferred: больше cleanup/manifest failure surface без consumer requirement |
| C. SQLite/database backend | Transactional rows/blob | Out of scope: durable filesystem acceptance не требует database |
| D. Cloud/CAS sync | Remote object generations | Out of scope: ownership, credentials и conflict policy отсутствуют |

# Scope

- добавить synchronous filesystem adapter в `replatform-persistence`;
- сохранить существующий `SavePayload`/`SaveEnvelope` bytes, schema version, checksum, migration и restore semantics;
- реализовать temp write, file durability sync, atomic replacement, parent-directory sync where supported и `current`/`previous` recovery;
- добавить typed storage/recovery errors и read-only generation inspection;
- добавить temp artifact cleanup с bounded lifecycle;
- добавить fault-injection tests для serialization, write, file sync, current→previous move, temp→current replacement, directory sync и recovery selection;
- document OS/filesystem durability assumptions and unsupported concurrency modes.

# Out of scope

- изменение canonical snapshot schema или `CompactedSnapshot` format;
- database, cloud sync, encryption, compression policy и multi-process locking;
- GUI save UX, autosave scheduling, user profile selection и retention beyond one fallback generation;
- event-log persistence, full history catalog и production-scale workload benchmarking;
- unrelated validation/content/runtime behavior changes.

# Migration and safety invariants

- Failed save never reports success and never replaces the last durable valid generation.
- Failed load/recovery never mutates caller-owned world/context/district/streaming state.
- Existing `decode`/`restore` validation remains the single semantic gate; storage layer does not deserialize a second incompatible payload model.
- `current.save` and `previous.save` are the only canonical generations; temp/recovery files cannot enter `SavePayload` or replay digest.
- A successful save/load continuation preserves world, context and RNG continuation exactly as existing in-memory tests require.
- Unknown schema, corrupt checksum and migration failure remain distinguishable typed causes.

# Acceptance

- Atomic save protocol leaves the previous valid generation loadable after injected failure at every write/durability/replacement point.
- Successful save creates a valid `current.save`, rotates the former current to `previous.save`, and bounds artifacts to current/previous plus transient temp files.
- Load prefers current, falls back to previous with explicit recovery metadata, and returns typed failure when no valid generation exists.
- Truncated, corrupt, unsupported-version and migration-failed files are rejected before restore and do not mutate caller state.
- Save/load roundtrip preserves canonical world/context/district/streaming state and RNG continuation; continuation replay matches uninterrupted execution for the existing fixture.
- Repeated save/load does not grow storage by historical tick count; only the bounded generation policy is claimed.
- Fault-injection and temp-directory tests document platform-specific durability assumptions and unsupported concurrent-writer behavior.

# Verification plan

- Unit tests for layout naming, slot validation, generation inspection and typed error mapping.
- Temp-directory integration tests for successful first save, rotation, reload, stale-temp cleanup and recovery from current to previous.
- Fault-injection matrix for serialization, write, file sync, rename current→previous, rename temp→current and directory sync; assert old generation remains loadable.
- Corrupt/truncated/unsupported/migration-failed fixture tests; assert no mutation of pre-existing target state.
- Full-state save/load continuation test comparing uninterrupted and recovered scheduler/replay state, including RNG cursor and optional district/streaming.
- Repository quality workflow remains fmt, check, Clippy, workspace tests/doc-tests and headless smoke.

# Review findings

## Resolved findings

1. **[P1] Rotation can destroy the last valid fallback before a failed publish.** `save` removes `previous.save` and renames any existing `current.save` before publishing the durable temp. If `current.save` is already corrupt while `previous.save` is valid, a failure at `temp -> current` (or a subsequent directory-sync boundary) leaves the corrupt former current as `previous.save` and destroys the valid fallback. This violates the invariant that a failed save keeps the last durable valid generation loadable. The impl needs a failure-safe rotation policy and regression coverage for `current` corrupt + `previous` valid with injected publish/commit failure.

2. **[P1] Required fault-injection matrix is not implemented.** The acceptance and verification plan require failures at serialization, write, file sync, current→previous rename, temp→current rename and directory sync, with the prior generation remaining loadable. Current tests cover successful rotation, corruption fallback, missing/invalid files, stale temp cleanup and RNG continuation only; there is no injectable I/O seam or equivalent deterministic failure harness, so atomicity/durability claims remain unverified.

The findings were resolved by the validation-aware rotation and the internal failure-injection seam, then verified by the added regressions and workspace test run.

## Review result: APPROVED

Residual review risks are limited to real power-loss/filesystem-specific behavior, Windows directory-sync behavior (not exercised on this Unix host), and unsupported concurrent or multi-process writers. The failure seam is deterministic test support and does not claim to emulate every kernel/filesystem error mode.

# Scope Ledger

| Контур | Статус | Владелец / граница |
| --- | --- | --- |
| `replatform-persistence` storage adapter | implementation target | filesystem protocol, generations, recovery/errors |
| existing `SavePayload`/`SaveEnvelope` | covered contract | bytes/schema/checksum/migration/semantic validation unchanged |
| `simulation`/`world` canonical state | narrow integration | snapshot/restore continuation only; no new storage ownership |
| `app` consumer | narrow integration | root/slot selection and lifecycle orchestration if needed |
| `CompactedSnapshot` | out of scope | TASK-013 archival/measurement contract remains separate |
| database/cloud/encryption/locking | out of scope | deferred until a concrete consumer requires it |
| GUI/autosave/retention policy | out of scope | separate product/runtime task |

# Итог docs-этапа

## Изменённые контуры

- `crates/persistence/src/storage.rs` — durable filesystem adapter, bounded generation protocol, recovery metadata/errors, inspection/repair и internal failure-injection seam.
- `crates/persistence/src/lib.rs` — stable crate-root re-export storage API.
- `crates/persistence/src/test_modules/storage.rs` — temp-directory и injected-failure regressions; тестовые изменения внесены на `test`, а не на `impl`.
- `docs/PROJECT_MAP.md` и `docs/dev/roadmap.md` — актуализированы verified boundary, task result и workflow snapshot.

## Фактический результат

`DurableSaveStore` сохраняет существующий `SavePayload`/`SaveEnvelope` contract, пишет durable sibling temp, публикует current атомарной заменой, сохраняет одну fallback generation и возвращает typed recovery metadata при fallback. Повреждённый current не ротируется поверх валидного previous до успешной публикации. Stale temp удаляется через bounded save cleanup или explicit repair.

Quality evidence: `cargo fmt --all -- --check`, `cargo check --workspace`, Clippy `--workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` и `cargo run -p replatform-app --bin replatform-headless` прошли. Persistence suite: 26/26; headless tick `1728003`, replay hash `15389113175737531848`, replay digest `15874612351675628047`.

## Unverified surfaces и residual risks

- Реальные power-loss и конкретные filesystem failure modes не воспроизводились; failure seam детерминированно проверяет protocol boundaries, но не заменяет kernel/filesystem fault testing.
- Directory `sync_all` проверен на текущей Unix-платформе; Windows semantics, network filesystems и consumer-specific durability guarantees не проверены.
- Concurrent same-slot writers, multi-process locking, cloud/database backends, GUI save lifecycle, autosave scheduling и retention beyond one fallback остаются вне scope.
- Git diff audit невозможен: workspace не содержит Git metadata.

# Open decisions for impl

- Exact slot-name/path validation policy and whether missing root is created or rejected by `new`.
- Cross-platform directory sync behavior and typed representation of unsupported `sync_all`/directory sync operations.
- Whether `repair` promotes previous to current or only cleans artifacts; default load must remain read-only.
- Exact recovery metadata shape and whether per-candidate errors are public or diagnostic-only.
- Fault-injection seam shape; prefer test-only/internal seam unless production consumer needs injectable I/O.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-22 | Проверены текущие `SavePayload`/`SaveEnvelope`/`decode`/`restore` boundaries, отсутствие filesystem adapter, workspace dependency policy и headless consumers; зафиксированы synchronous `current`/`previous`/temp protocol, recovery semantics, durability/concurrency assumptions, acceptance, verification plan и Scope Ledger; product code/tests не изменялись |
| impl | - [x] | completed | 2026-08-22 | Review correction: rotation теперь перемещает `current.save` в `previous.save` только если current сам проходит decode/restore validation; при corrupt/missing current новый publish сохраняет существующий fallback. Добавлена internal failure-injection seam для write, temp sync, rotation, publish и directory sync boundaries. `cargo fmt --all -- --check` и `cargo check --workspace` прошли; тесты не изменялись |
| test | - [x] | completed | 2026-08-22 | Добавлены 7 storage regressions: roundtrip/rotation, fallback на previous после corruption current, typed missing/invalid errors, slot validation и stale-temp repair, RNG continuation, corrupt-current + valid-previous при failed publish и matrix из 5 injected commit failures. `cargo fmt --all -- --check`, `cargo test -p replatform-persistence` (26/26), `cargo test --workspace` и `cargo run -p replatform-app --bin replatform-headless` прошли; headless tick `1728003`, replay hash `15389113175737531848`, replay digest `15874612351675628047` |
| review | - [x] | completed | 2026-08-22 | Повторный review: `APPROVED`. Validation-aware rotation сохраняет valid fallback при corrupt current и failed publish; injected matrix покрывает write/temp-sync/rotation/publish/directory-sync boundaries и проходит. Residual risks: реальные power-loss/filesystem guarantees, Windows directory sync и unsupported concurrent writers; ожидается quality |
| quality | - [x] | completed | 2026-08-22 | `git status --short` недоступен: Git metadata отсутствует. После исправления test-only `bool_assert_comparison` прошли `cargo fmt --all -- --check`, `cargo check --workspace`, Clippy `--workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` и headless smoke. Tick `1728003`, replay hash `15389113175737531848`, replay digest `15874612351675628047` |
| docs | - [x] | completed | 2026-08-22 | Зафиксированы итоговый storage contract, changed contours, quality evidence, verified/unverified surfaces и residual risks; обновлены `docs/PROJECT_MAP.md` и `docs/dev/roadmap.md`. Ожидается явный переход к done |
| done | - [x] | completed | 2026-08-22 | TASK-014 закрыта после spec, impl, test, review, quality и docs; durable filesystem boundary и recovery contract реализованы и проверены доступным repository evidence. Residual risks сохранены как unverified/out-of-scope |
