---
id: TASK-098
title: "Phase 2: Persistence Safety and Compatibility"
status: done
current_step: done
step_status: completed
updated: 2026-12-15
---

# Цель

Сделать сохранение/восстановление безопасным: несовместимые сохранения не уничтожаются, неуспешная запись не повреждает предыдущую генерацию, результат операции однозначен, legacy-совместимость доказана подлинным артефактом, а восстановление не создаёт ресурсы без владельца.

## Основание

- Родительская задача: [TASK-095](TASK-095.md).
- Реестр: [TASK-095-remediation-register.md](TASK-095-remediation-register.md).
- Зависит от: [TASK-096](TASK-096.md).

## Scope

Обязательные important findings: `I-1`, `I-2`, `I-12`.

Связанные записи: `M-P-01`..`M-P-07`, `M-P-09`..`M-P-12`, `M-S-06`.

Покрываемые направления: atomic publication, crash consistency, generation rotation, recovery depth, directory fsync, temporary-file cleanup, ambiguous save result after publication, input size limit, malformed saves, symlink/special files, schema version validation, migration validation, topology validation, action-queue validation, streaming validation, replay integrity, duplicate JSON keys, unknown fields policy.

## Инварианты

1. Несовместимое сохранение не уничтожается автоматически.
2. Неуспешная запись не повреждает предыдущую валидную генерацию.
3. Результат операции однозначно отражает состояние публикации.
4. Recovery не зависит от случайного состояния предыдущего процесса.
5. Runtime-only ресурсы не восстанавливаются без подтверждённого владельца.
6. Миграция не возвращает невалидное состояние.
7. Загрузка ограничена по потреблению ресурсов.
8. Существующие поддерживаемые сохранения остаются совместимыми.

## Специальные требования

- **I-2:** получить подлинный legacy fixture от исторического writer или доказательно воспроизвести его формат. Нельзя генерировать fixture текущим fallback-алгоритмом и выдавать это за историческую совместимость. Если формат невозможно восстановить достоверно, зафиксировать явное решение о поддерживаемых версиях и корректную typed-диагностику несовместимости.
- **I-12:** решение о lease ownership должно быть согласовано с TASK-101; документация и код обязаны совпадать.
- Distinguish `corrupt`, `unsupported`, `incompatible` в typed errors.
- Проверять regular file, размер, symlink/special-file поведение до чтения.
- Валидировать topology на границе владельца (согласовать с TASK-101).

## Критерии приёмки

1. Попытка save при нечитаемом/unsupported current либо отказывает, либо сохраняет его в `previous`; данные остаются восстановимыми.
2. Каждый инжектированный сбой записи оставляет инспектируемое состояние и определённый путь retry/repair.
3. Нет пути, где `Ok` возвращается при недостоверной публикации, и нет скрытого temp-файла.
4. Legacy-совместимость доказана независимым fixture либо явно ограничена с typed-ошибкой.
5. Restore не создаёт streaming lease без владельца; инварианты проверяются всегда.
6. Входные данные ограничены по размеру и типу; malformed/special input не приводит к hang/OOM.
7. Migration/version/unknown-field/duplicate-key/action-queue/replay контракты явны и покрыты тестами.
8. Все regression tests имеют negative controls и проходят после исправлений.

## Evidence

Отчёт фазы по формату TASK-095 § «Управление evidence»; обязательно приложить матрицу injected failures и результаты restore/inspect после каждого сценария.

## Зависимости

TASK-096. TASK-101 использует результат I-12; TASK-104 квалифицирует фазу.

## Remediation batches (independent analysis, 2026-12-14)

- **B0 (parallel, decisions/inventory):** I-2 artifact inventory; I-12 lease policy совместно с TASK-101; M-P-12 unknown-field policy; M-S-06 API shape.
- **B1 `storage.rs` (serialize):** I-1 → M-P-02 → M-P-01 → M-P-03 → M-P-04 (read path).
- **B2 `save.rs` (serialize):** M-P-05 → M-S-06 boundary → M-P-06 → M-P-10 → M-P-12 → M-P-09; M-P-11 docs в `lib.rs` параллельно.
- **B3 (parallel, disjoint files):** world-owned topology validator (M-P-07) + persistence call; I-12 restore normalization (`save.rs` после B2, docs в `world`); I-2 checksum decision (`save.rs`/`compacted.rs` после B2).
- **B4:** injected-failure matrix и evidence.

### Evidence

- **B1 completed (2026-12-14):** `I-1` → typed `CurrentGenerationRejected` с сохранённой причиной и без rename/remove current/previous; `M-P-02` → ротация не удаляет `previous` заранее, оба поколения остаются валидными при сбое; `M-P-01` → commit point = успешный `rename(temp,current)`, post-publish sync failure = typed `PublishedDurabilityUnconfirmed`, pre-commit ошибки убирают temp текущего вызова. Files: `crates/persistence/src/storage.rs`, `crates/persistence/src/test_modules/storage.rs`. Independent verification: `cargo test -p replatform-persistence` 81/81, exit 0; Clippy `-D warnings` exit 0; `cargo fmt --all -- --check` exit 0.
- **B2 completed (2026-12-15):** `M-P-05` → `migrate` валидирует результат и унифицирует typed errors; `M-S-06` → `try_from_snapshot` проверяет persisted version, `from_snapshot` остаётся unchecked и документирован; `M-P-06` → streaming требует district и всегда валидируется; `M-P-10` → `id < next_action_id`, уникальность, `effect_applied ⇒ Completed`, bound 1024; `M-P-12` → duplicate keys отвергаются, unknown envelope/payload поля version-scoped; `M-P-09` → семантическая валидация replay events с typed errors. Files: `lib.rs`, `save.rs`, `compacted.rs`, `tests.rs`, `test_modules/save_contracts.rs`, `test_modules/compaction.rs`, `test_modules/replay.rs`. Independent verification: persistence 91/91, exit 0; fmt check exit 0; Clippy exit 0.
- **B1 remainder completed (2026-12-15):** `M-P-03` → fsync root после создания slot directory и fsync slot после repair; новые failure points `SyncCreatedSlotDirectory`/`SyncRepairDirectory`; non-Unix no-op документирован. `M-P-04` (storage read path) → `MAX_SAVE_FILE_BYTES = 64 MiB`, `symlink_metadata` reject symlink/non-regular, size check до аллокации, повторная проверка на handle, bounded `take(limit+1)`; typed `CandidateFailure::InputRejected`. Files: `storage.rs`, `test_modules/storage.rs`. Independent verification: persistence 97/97, exit 0; fmt check exit 0. Остаток: гонка path-swap между inspection и open документирована; save.rs-часть M-P-04 ушла в B3.
- **B3 completed (2026-12-15):** `M-P-07` → world-owned `topology::validate_district_layout` и вызовы из save/compacted validation; `I-12` → policy A: restore сохраняет residency, но нормализует `lease_count` в 0, отвергает невалидные комбинации, `loaded_count <= budget`, streaming требует district; `I-2` → подлинных legacy-артефактов нет, fallback удалён, несовпадение без policy-полей даёт typed `LegacyChecksumUnverified`, поддерживаемые версии заявлены явно; `M-P-04` save.rs → переиспользование одного context для валидаторов. Files: `crates/world/src/topology.rs` (new), `crates/world/src/lib.rs`, `crates/persistence/src/{save,compacted}.rs`, persistence test modules. Independent verification: persistence 98/98, world 9/9, fmt check exit 0, Clippy exit 0.
- **B3 cross-phase correction:** I-12-нормализация выявила, что `integrated_alpha_day` унаследовал pre-checkpoint lease baseline. App expectation исправлен на runtime-only baseline (пустая карта) в `crates/app/src/integrated_alpha_day.rs`; integrated regression перезапущен. Это относится к TASK-101 ownership contract.
- **B4 completed (2026-12-15):** injected-failure matrix покрыта persistence tests (5 commit boundaries + slot/repair sync points + oversized/symlink/FIFO/malformed). Independent: `cargo test -p replatform-simulation -p replatform-persistence -p replatform-world` — simulation 131/131, persistence 98/98, world 9/9, exit 0. Integrated lease-normalization proof: app `integrated_alpha_day` 4/4 (557.82 s) после canonical lease normalization.

`save.rs` и `compacted.rs` общие для B2/B3, поэтому их правки не параллелятся между собой; B1 (`storage.rs`) и B3 (`world` validator) могут идти параллельно с B2.

### Ключевые решения

- **I-1:** `Missing` → publish; `Valid` → rotate → publish; `Invalid`/`Io` → typed `CurrentGenerationRejected`, без rename/remove current или previous, temp текущего вызова удаляется. Post-publish `SyncDirectory` → typed `PublishedDurabilityUnconfirmed`.
- **I-12 (рекомендация):** leases runtime-only; при restore нормализовать `lease_count` в 0, сохранить status, отвергать невалидные комбинации. Альтернатива — persisted owner tokens со schema bump.
- **I-2:** требуется подлинный historical artifact с provenance и внешне вычисленным checksum. Без fixture fallback удаляется, возвращается typed `LegacyChecksumUnverified`.
- **M-P-07:** validator принадлежит `world`, не `app`; persistence вызывает его.
- **M-P-12:** `deny_unknown_fields` только version-scoped, иначе ломается forward compatibility.
- **M-S-06:** предпочтителен `try_from_snapshot` вместо смены сигнатуры `from_snapshot` у ~20 вызывающих.
- **M-P-11:** сильный digest версионировать или явно документировать ограничение FNV.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-12-14 | Scope и инварианты Phase 2 зафиксированы TASK-095; независимый анализ подтвердил locations/root causes и предложил батчи B0–B4. |
| impl | - [x] | completed | 2026-12-15 | B1 (`storage.rs`: I-1, M-P-01, M-P-02) реализован и независимо проверен (persistence 81/81, Clippy/fmt clean). B2–B4 завершены (см. Evidence). |
| test | - [x] | completed | 2026-12-15 | B4: simulation 131/131, persistence 98/98, world 9/9; integrated lease proof app 4/4. |
| review | - [x] | completed | 2026-12-15 | Независимый re-audit TASK-105: persistence-находки CLOSED/PARTIAL по матрице; финальный вердикт APPROVED WITH RESIDUALS. |
| quality | - [x] | completed | 2026-12-15 | fmt check exit 0 (persistence/world); Clippy по затронутым крейтам exit 0 на момент батчей. |
| docs | - [x] | completed | 2026-12-15 | Evidence B1/B2/B3/B4 записано в task. |
| done | - [x] | completed | 2026-12-15 | Закрыта после TASK-105 delta-подтверждения. |
