---
id: TASK-081
title: "Playable Save, Load and Replay Boundary"
status: done
current_step: done
step_status: completed
updated: 2026-10-07
---

# Цель

Подключить существующие save/load и replay contracts к alpha flow без изменения canonical schema. Исходный запрос: `task-081 spec`.

# Зависимости

TASK-078..080.

# Проверенное текущее состояние

- Persistence ownership находится в `crates/persistence`: `save.rs::snapshot/encode/decode/restore/restore_into_full`; `SavePayload` хранит `WorldState`, `SimulationContextSnapshot`, optional `DistrictLayout` и `StreamingState`. Envelope schema сейчас v1, decode проверяет версию, checksum и payload validation; v0 структурно мигрируется.
- `WorldState` (`crates/simulation/src/types.rs`) включает Sim action queues, positions и `MovementState { route, next_step }`. `SimulationContextSnapshot` сохраняет seed и `rng_draws`; `SimulationContext::from_snapshot` восстанавливает ChaCha8 position из этих полей. Это реализованная serialization семантика, не отдельное доказательство прохождения playable-flow.
- `restore_into_full` сначала строит/валидирует restored state, затем присваивает все четыре части live state; `restore_into` намеренно отклоняет payload с district/streaming. Это подходящий typed failure/no-partial-mutation baseline.
- Replay ownership находится в `crates/simulation/src/replay.rs` (`ReplayRecord`, `ReplayDigest`); persistence предоставляет versioned `ReplayFixture` encode/decode с version/context/save validation. Alpha neighborhood уже умеет формировать начальный digest (`crates/app/src/alpha_neighborhood.rs::alpha_neighborhood_replay_digest`), но digest там только от initial state.
- Существуют bounded headless save/restore comparison patterns, например `crates/app/src/aging_story.rs` и `career_economy_alpha.rs`. Они являются сценарными helpers, а не user-triggered controls.
- `crates/presentation/src/lib.rs` содержит projection snapshot и не предоставляет save/load controls. Generational GUI capability report прямо возвращает `Deferred`; значит формулировка «playable/user-triggered» неоднозначна относительно текущей поверхности.
- Фактический runtime GUI/player behavior этим source inspection не подтверждён.

# Предлагаемый task-local контракт

- На выбранной alpha поверхности пользовательский checkpoint сохраняет canonical `WorldState`, полный `SimulationContextSnapshot`, district/topology и нужное состояние streaming через существующий envelope; canonical save schema не меняется.
- Save/load допускается в определённой точке alpha loop. Loaded branch продолжает через тот же runtime adapter, что uninterrupted branch; сравнение охватывает canonical final world/context, movement-relevant fields и RNG continuation. Trace/report-only counters не объявляются canonical state.
- Replay report включает initial state, упорядоченный transcript внешних событий alpha-сценария и final-state/digest comparison. Сравнение равных seed выполняется на одном и том же сценарном contract.
- Invalid encoding, checksum mismatch, unsupported save/simulation version и semantic-invalid payload дают явный typed failure до замены live state. Recovery из `previous` поколения, если вызывается durable store, должно оставаться его отдельным явно отражённым результатом.
- Save schema, replay fixture schema/version policy и default runtime behavior остаются без изменений; новые controls opt-in/локальны выбранной поверхности.

# Scope

- User-triggered checkpoint/save/load boundary в alpha flow после выбора интерфейса.
- Restore world, context, district/topology, movement-relevant canonical state и RNG continuation.
- Uninterrupted vs restored continuation comparison.
- Replay digest/transcript report для этого alpha-сценария.
- Typed invalid/corrupt/unsupported save behavior и гарантия no partial live-state mutation.
- Проверить, где owner app runner вызывает persistence, не переносить persistence ownership в presentation или simulation.

# Вне scope

Cloud/multi-writer saves, schema change, cross-version forward compatibility сверх существующих миграций, replay viewer, общий GUI redesign, production/deployment guarantees.

# Архитектурное решение для реализации

Рекомендация — orchestration оставить в `crates/app` (сценарий владеет live world/context и решает момент checkpoint); serialization/validation — в существующем `crates/persistence`; digest/transcript primitives — существующий simulation/persistence replay API. Не добавлять trait или новый слой хранения для одного потребителя. `restore` в отдельное значение предпочтителен до успешной валидации, а commit в live state должен быть атомарным на уровне app-owned aggregate. Никакие новые serialized fields не нужны по текущему контракту.

# Решение интерфейса

Пользователь подтвердил headless alpha controls и переход к `impl` (2026-10-06). GUI controls остаются отдельной задачей; текущая presentation projection boundary не меняется.

# Acceptance criteria

1. Через выбранный пользователем interface checkpoint сохраняет полный существующий canonical save payload без изменения schema.
2. Alpha scenario загружает checkpoint и продолжает; canonical final world/context и зафиксированные movement/RNG outcomes равны uninterrupted branch.
3. Equal-seed run даёт равный replay digest, event transcript и canonical final state.
4. Corrupt, unsupported и semantic-invalid save возвращают различимый typed error; live state до и после отказа идентичен.
5. Durable previous-generation recovery, если включён в путь, явно репортируется и не маскируется как current save.

# План проверки

- `test`: focused save/load app integration для checkpoint/continuation, равенства digest/transcript/final state, RNG и активного movement; negative matrix corruption/version/semantic validation/no mutation; равный seed повтор.
- `review`: проверить границы owner crates, точку commit/partial mutation, transcript completeness/order, runtime-vs-canonical fields и отсутствие schema/default-flow drift.
- `quality`: только repository-defined quality workflow после явных gate transitions; headless/GUI evidence ограничивать фактически выбранной и выполненной поверхностью.
- GUI, production runtime и deployment утверждать только при наличии соответствующего наблюдаемого evidence.

# Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
|---|---|---|---|---|
| spec | - [x] | completed | 2026-10-06 | Проверены save/restore/replay ownership и versioning, RNG/movement serialization, alpha helpers и presentation boundary. Зафиксированы scope, acceptance и verification plan; product code/tests не менялись. Пользователь выбрал headless alpha controls. |
| impl | - [x] | completed | 2026-10-07 | Corrective impl after review RETURN. Previous round had added app-owned durable checkpoint/restore continuation, active movement/RNG comparison, replay digest/equal-seed checks and headless CLI; scoped rustfmt/check passed. This correction excludes runtime streaming leases from canonical replay input while retaining them in SavePayload, captures replay initial state before `NavigationRequest` and movement application, exposes the ordered typed transcript, and checks restored checkpoint world/context/district/streaming plus final continuation. `rustfmt --edition 2021 crates/app/src/playable_save_load.rs crates/app/src/bin/headless.rs`, `cargo check -p replatform-app --all-targets`, `git diff --check` passed. Tests were not edited or run during impl. Prior test/review receipts are stale for this source; repeat test and review each require a separate explicit transition. |
| test | - [x] | completed | 2026-10-07 | Добавлена регрессия, сверяющая typed transcript и digest с canonical initial replay state до NavigationRequest и `streaming: None`, при подтверждённой активной lease в alpha fixture; CLI также проверяет порядок NavigationRequest → NavigationOutcome. Повторены save/load continuation и negative matrix corruption/unsupported version/semantic-invalid no-mutation: `cargo test -p replatform-app --test playable_save_load -- --test-threads=1` — 4 passed. Canonical alpha digest regression: `cargo test -p replatform-app --lib neighborhood_digest_tracks_seed_but_ignores_streaming_lease_metadata -- --test-threads=1` — 1 passed. Persistence: `cargo test -p replatform-persistence` — 76 passed, doc-tests 0. `rustfmt --edition 2021 crates/app/tests/playable_save_load.rs` и `git diff --check` прошли. GUI, production runtime и deployment не проверялись. Review evidence предыдущего candidate остаётся stale; требуется явный переход к повторному `review`. |
| review | - [x] | completed | 2026-10-07 | Два независимых `gpt-6-luna high` blind review exact candidate `badb6e7ba4f612f05aa1d0680d45bf68bc797b6d`, parent `aa799d520c052f622437ca47077bddd503da6d46`, scoped diff SHA-256 `a4145fa1a6215a35f153060163687e21b542220c50884e52d470b783134d7f58`. Первичные verdicts разошлись; после reciprocal critique оба согласились на CHANGES REQUESTED: simulation-version mismatch и semantic-invalid payload возвращают один `SaveError::InvalidPayload`, поэтому distinguishable typed error acceptance не выполнен. Рекомендован отдельный variant и regression через decode/store load без schema change. Replay chronology и исключение streaming lease metadata подтверждены. Reviewer не запускали tests. |
| impl (corrective) | - [x] | completed | 2026-10-07 | По explicit return из review добавлен `SaveError::IncompatibleSimulationVersion`; `decode` теперь возвращает его для save-envelope simulation version mismatch, а replay-fixture validation mapping сохраняет соответствующий replay typed error. Serialized envelope/schema не менялись. `rustfmt --edition 2021 crates/persistence/src/save.rs`, `cargo check -p replatform-persistence`, `cargo check -p replatform-app --all-targets` и `git diff --check` прошли. Tests не менялись и не запускались. Ранее завершённые test/review receipts устарели для этого error contour; требуется явный переход к `test`. |
| review (previous) | - [x] | completed | 2026-10-06 | Два независимых blind review (`gpt-6-luna high`) exact candidate `aa799d520c052f622437ca47077bddd503da6d46`, parent `832ba06184c01470b82ec2a4508052adb846eea6`, diff SHA-256 `148f815e7c863cbece3df6f3842132a9e6963112a24c8dd318153bfff3f5bce1`; оба дали `CHANGES REQUESTED`. После reciprocal critique согласованными остаются два important findings: digest включает streaming lease metadata вопреки TASK-075 canonical replay contract; transcript помещает NavigationRequest после `begin_movement`, то есть initial state уже содержит эффект request. Reviewer дополнительно указал overwrite fixed `alpha-primary`/`alpha-repeat` generations; critic оспорил severity/валидность, потому что это явные scenario-owned save slots и замена соответствует обычной save семантике. Это оставлено как assumption/residual, не как блокирующий finding; уточнить/document semantics при corrective impl. Код не менялся. Предыдущий review относится только к указанному candidate и stale после corrective diff; требуется новый review transition. |
| review (corrective) | - [x] | completed | 2026-10-07 | Два независимых `gpt-6-luna high` blind review exact candidate `1c923923fd5a7db6982b67e2d7e5ce153b6b4f80`, parent `badb6e7ba4f612f05aa1d0680d45bf68bc797b6d`, scoped diff SHA-256 `b8e738d7b1815ed8027ed9d74d0f26151670e3d488c6c80aaf3a1272e67f0514`: оба APPROVED, findings нет. Reciprocal critique подтвердил вердикты. Новый typed save error различает incompatible envelope simulation version и semantic-invalid payload, durable-store путь сохраняет различие; serialized schema не меняется. Residual: v0 migration path использует отдельный `MigrationFailed` variant (отличим от InvalidPayload, но менее специфичен); GUI, production runtime и deployment не проверялись. Reviewer tests не запускали; approval bound к этому commit. Ожидается явный переход к `quality`. |
| test (corrective) | - [x] | completed | 2026-10-07 | Добавлены regression tests на direct decode и `DurableSaveStore::load`: несовместимая envelope simulation version даёт `SaveError::IncompatibleSimulationVersion`, semantic-invalid context — `SaveError::InvalidPayload`, включая вложенную `CandidateFailure::Save`; checksum invalid payload пересчитан, чтобы достичь semantic validation. Первый focused compile выявил только test assertion issue (`SavePayload` не `PartialEq`); заменено на structural `matches!`. `cargo test -p replatform-persistence incompatible_simulation_version -- --test-threads=1` — 2 passed; `cargo test -p replatform-persistence` — 78 passed, doc-tests 0; `cargo test -p replatform-app --test playable_save_load -- --test-threads=1` — 4 passed. Scoped rustfmt и `git diff --check` прошли. GUI, production runtime и deployment не проверялись. Review старого candidate/error contour stale; требуется явный переход к повторному независимому `review`. |
| quality | - [x] | completed | 2026-10-07 | На candidate `1c923923fd5a7db6982b67e2d7e5ce153b6b4f80` прошли `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --quiet -- --test-threads=1` (exit 0; app 124/124 за 588.55s, performance 9/9, persistence 78/78, simulation 131/131 и остальные crates/doc-tests без failures), `cargo run -p replatform-app --bin replatform-headless --` (tick 1728015, replay hash 2770317950806873674, digest 628143981352285991), `cargo run -p replatform-app --bin replatform-headless -- --save-load-alpha <temporary-root>` (seed 42; uninterrupted/replay/equal-seed equality true; recovered_from_previous=false; 2 ordered transcript events), `git diff --check`. Code candidate не менялся; ранее dirty `docs/PROJECT_MAP.md`, TASK-078 и generated/untracked files сохранены вне commit. GUI, production runtime/deployment и legacy v0 error-specificity остаются residual/unverified. Ожидается явный переход к `docs`. |
| docs | - [x] | completed | 2026-10-07 | Добавлен итог реализации с app/persistence ownership, изменёнными product/test файлами, commit chain, public error enum impact без serialized schema change, legacy v0 distinction, точными test/review/quality receipts и residual boundaries. `docs/dev/roadmap.md` и `docs/PROJECT_MAP.md` синхронизированы. `git diff --check` прошёл. Ожидалось отдельное подтверждение `done`. |
| done | - [x] | completed | 2026-10-07 | Пользователь подтвердил закрытие после completed docs. Полный workflow `spec → impl → test → review → quality → docs → done` завершён для candidate `1c923923fd5a7db6982b67e2d7e5ce153b6b4f80`; итог и evidence зафиксированы, residual limits сохранены. |
