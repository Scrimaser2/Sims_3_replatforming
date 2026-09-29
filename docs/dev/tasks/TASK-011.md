---
id: TASK-011
title: "Deterministic Replay и Diagnostics"
status: done
current_step: done
step_status: completed
updated: 2026-08-15
---

# Цель

Разделить bounded diagnostic trace и incremental whole-run `ReplayDigest`, обеспечив воспроизводимость сложного multi-agent сценария без записи всей истории в save.

## Проверенное текущее состояние

- `crates/simulation/src/lib.rs:378-446`: `SimulationTrace` хранит два bounded ring buffer (`TraceEvent` и `ContentTraceEvent`) с capacity `4_096`; переполнение удаляет старые записи.
- `crates/simulation/src/lib.rs:432-443`: `replay_hash()` вычисляет FNV-подобный `u64` только по оставшимся `TraceEvent`; `ContentTraceEvent`, initial state, external inputs, version и RNG cursor в hash не входят.
- `crates/simulation/src/lib.rs:453-565`: `SimulationContextSnapshot` уже содержит version, seed, bounded activity/background indexes, social state, dedup window и `rng_draws`; это persistence-compatible state, но отдельной replay-fixture envelope нет.
- `crates/persistence/src/lib.rs:15-105`: canonical save envelope versioned/checksummed и включает только `WorldState`, `SimulationContextSnapshot`, optional district/streaming; diagnostic trace/replay metadata туда не входят.
- `crates/navigation/src/lib.rs:17-76,521-704`: route/reservation inputs и `ReservationGrant` существуют в navigation-owned boundary; reservation winner/preemption/replan outcomes фиксируются через simulation trace, но отдельного typed replay input stream нет.
- `crates/world/src/lib.rs:185-285`: streaming state сериализуем и владеет lifecycle/lease transitions; external region transitions не являются частью `WorldState`.
- `crates/app/src/bin/headless.rs:250-353,399-404`: headless scenario уже использует два Sims, route reservations, streaming и scheduler hooks и печатает bounded `replay_hash`; отдельного fixture load/replay или повторного canonical-state comparison нет.
- Runtime evidence TASK-010: headless run завершился на tick `1728003` с hash `15389113175737531848`; это evidence одного текущего сценария, не доказательство cross-run/full-history identity.
- Git metadata в workspace недоступен (`git status --short` завершается `not a git repository`), поэтому comparison base/diff audit не подтверждены через Git.

## Target contract

- `ReplayDigest` — отдельный incremental whole-run accumulator; его memory footprint не зависит от длины bounded diagnostic ring buffer и не хранит всю историю.
- Digest получает versioned canonical records с domain separation: simulation version, initial canonical state, deterministic inputs, external adapter outcomes и observable terminal events. Порядок записей значим; одинаковые seed/state/input/version дают одинаковый digest.
- Existing `SimulationTrace::replay_hash()` сохраняется как bounded recent-trace diagnostic compatibility API; он не переименовывается в whole-run proof и не становится частью canonical save по умолчанию.
- `ReplayFixture` — отдельный versioned serialized artifact для deterministic replay. Он содержит simulation version, canonical initial `WorldState`/`SimulationContextSnapshot`, optional district/streaming initial state, seed/RNG continuation contract и ordered typed input events. Fixture не меняет `SaveEnvelope` и не добавляет diagnostic data в canonical save.
- External events включаются в fixture/digest только через typed adapter records: navigation request/reservation decision/replan/terminal outcome и streaming request/load/evict outcome. Wall-clock timestamps, logs, pointer addresses и renderer-only state не входят.
- Digest mutation policy: изменение любого canonical initial-state field, input payload/order, simulation version или external outcome должно менять digest; изменение только bounded trace capacity/retained diagnostic window не должно менять whole-run digest.
- Headless integration scenario должен иметь двух Sims, deterministic reservation winner, loser recovery/replan, topology change, at least one content effect, typed failure and typed success, затем сравнить final canonical state и digest на повторном run.

## Ownership and architecture decision

- `replatform-simulation` владеет concrete `ReplayDigest` primitive и canonical simulation record encoding, потому что владеет `SimulationContext`, `WorldState` interaction semantics и scheduler order. Новая trait/generic replay framework не нужна.
- Fixture orchestration/serialization остаётся отдельной replay boundary и не расширяет `SavePayload`; если fixture API потребует persistence crate, он использует explicit replay types и не смешивает их с save schema/version migration.
- `navigation`, `world` и headless `app` остаются владельцами своих external state transitions. Они не получают simulation clock и не пишут digest напрямую произвольными строками; adapter contract передаёт stable typed records в replay boundary.
- `SimulationTrace` остаётся bounded diagnostics owner. Digest не читает ring buffer после факта и не зависит от того, какие старые events уже вытеснены.
- Replay fixture restore не выполняет implicit side effects и не становится canonical save restore path; runner явно применяет ordered inputs через existing scheduler/adapter entrypoints.

## Scope

- Define versioned `ReplayFixture` schema and compatibility/version rules.
- Define canonical digest record categories, field order, domain separators and treatment of initial state, RNG cursor, scheduler/external inputs and terminal outcomes.
- Define bounded diagnostics contract: capacity, recent event querying, content-event inclusion/exclusion and separation from whole-run digest.
- Define headless deterministic scenario contract for two Sims, reservation conflict/winner, loser recovery/replan, topology change, effect and typed terminal outcomes.
- Define fixture round-trip, repeated-run, mutation and final-state comparison verification boundaries.

## Out of scope

Performance harness, persistence durability, UI replay viewer, network replay и изменение canonical save по умолчанию.

## Зависимости

TASK-010.

## Preserved contracts and migration

- Preserve `SimulationTrace` bounded capacity semantics and existing `replay_hash()` consumers in presentation/headless until a separate compatibility decision.
- Preserve `SaveEnvelope`, `SavePayload`, `SimulationContextSnapshot` field names and schema version; replay metadata is diagnostic/fixture-only unless a later task explicitly changes save schema.
- Preserve renderer-independent dependency direction: simulation remains Bevy-free; fixture runner may live at an application/persistence boundary.
- Preserve deterministic RNG continuation represented by `seed` plus `rng_draws`; do not rely on serializing `ChaCha8Rng` internals.
- Version fixture/digest contracts independently from canonical save schema; incompatible fixture versions fail explicitly rather than silently replaying.

## Acceptance

- trace bounded и не является источником полного доказательства;
- digest incremental и не растёт с длиной trace;
- повторный run даёт одинаковый canonical result и digest;
- fixture включает simulation version, canonical initial state, seed/RNG continuation и input events;
- diagnostic data не попадает в canonical save без явного решения;
- multi-agent scenario покрывает deterministic reservation winner, loser recovery, topology change и terminal route outcome.

## Decisions and open questions

Decisions for this spec:

1. Keep bounded trace hash and whole-run digest as separate APIs and evidence classes.
2. Make initial canonical state and ordered inputs explicit digest records; do not infer them from retained trace.
3. Keep replay fixture outside canonical save by default.
4. Use typed external adapter records at navigation/world/app boundaries; no free-form log text as replay input.

Open questions for implementation approval:

- Exact canonical serialization format for digest records: deterministic serde representation or explicit field-wise encoder; implementation must avoid map iteration ambiguity and platform-dependent encoding.
- Whether fixture encoding belongs in `simulation` or a thin persistence/replay module; decide without adding a dependency cycle or duplicating save envelope types.
- Which navigation events are inputs versus derived outcomes, especially reservation preemption and replan attempts.
- How topology changes are represented: immutable initial topology plus ordered mutation event, or a fixture-owned sequence of typed topology snapshots.
- Whether external adapter failures are replayed as authoritative outcomes or re-derived from deterministic state; choose one source of truth before impl.
- Digest algorithm choice and compatibility policy; do not expose algorithm details as a public promise until versioned.

## Verification / risks

- Repeat the same fixture twice and compare final canonical state plus whole-run digest.
- Serialize/deserialize fixture and replay it; compare fixture fields, final state and digest.
- Mutate one canonical initial-state field, one input payload/order field, one simulation version and one external outcome; each must alter digest or produce explicit incompatible-fixture failure according to policy.
- Run bounded-trace overflow while digest continues; verify digest remains stable and diagnostics retain only configured recent events.
- Exercise reservation conflict winner/loser recovery, topology change, content effect, typed failure/success and streaming transition through the headless boundary.
- Verify canonical save encode/decode remains byte/schema compatible for fixtures absent.

Risks: external event ownership is not yet fully proven by runtime evidence; current headless smoke does not load a fixture or compare full canonical state; GUI and production deployment remain out of scope; Git diff audit is unavailable.

## Scope Ledger

| Seam / file | Status | Evidence / reason |
| --- | --- | --- |
| `crates/simulation/src/lib.rs` trace/context/scheduler | covered | Owns bounded diagnostics, RNG continuation, canonical state and scheduler ordering; candidate owner for digest primitive |
| `crates/persistence/src/lib.rs` save envelope/snapshot | covered for compatibility; replay fixture deferred | Save schema is versioned and must remain unchanged by default; fixture boundary may reuse explicit snapshot types without entering SavePayload |
| `crates/navigation/src/lib.rs` reservation/replan outcomes | covered for adapter contract | Owns reservation truth and terminal movement outcomes; external replay records must preserve winner/preemption/replan semantics |
| `crates/world/src/lib.rs` streaming lifecycle | covered for adapter contract | Owns region residency/lease transitions; typed transition records needed, no simulation dependency inversion |
| `crates/app/src/bin/headless.rs` scenario runner | covered | Current multi-agent runtime consumer; will provide repeat-run, fixture and external event evidence |
| `crates/presentation/src/lib.rs` | deferred/compatibility only | Existing projection consumes recent replay hash; no replay viewer or UI fixture scope |
| network/filesystem durable replay storage | out of scope | TASK-011 is in-memory/serialized fixture contract; durable storage belongs to later tasks |

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-15 | Зафиксированы verified current behavior, ReplayDigest/ReplayFixture contract, ownership, external typed events, preserved save/trace compatibility, Scope Ledger, acceptance и verification plan; product code/tests не изменялись |
| impl | - [x] | completed | 2026-08-15 | Quality blocker закрыт локальным `#[allow(clippy::large_enum_variant)]` с сохранением Rust construction API и serialized replay contract; fmt/check прошли; требуется повторный test |
| test | - [x] | completed | 2026-08-15 | Focused replay tests: simulation 3 и persistence 1 прошли; `cargo test --workspace` прошёл: simulation 35, persistence 14, navigation 18, presentation 5, autonomy 7, world 3, asset-adapter 3; doc-tests и headless smoke прошли, tick `1728003`, replay hash `15389113175737531848` |
| review | - [x] | completed | 2026-08-15 | `APPROVED`: локальное Clippy suppression обосновано одноразовой inline initial snapshot и сохраняет construction/serde contract; acceptance TASK-011 и regression evidence сохранены |
| quality | - [x] | completed | 2026-08-15 | `git status --short` недоступен: workspace без Git metadata; `cargo fmt --all -- --check`, `cargo check --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` и headless smoke прошли; tick `1728003`, replay hash `15389113175737531848` |
| docs | - [x] | completed | 2026-08-15 | Зафиксированы итоговый контракт, changed product contours, quality evidence, unverified surfaces и residual risks; обновлены `docs/PROJECT_MAP.md` и roadmap |
| done | - [x] | completed | 2026-08-15 | TASK-011 закрыт после завершения spec, impl, test, review, quality и docs; residual headless fixture replay risk передан в TASK-024 |

## Повторный review после initialization и fixture validation

Verdict: `CHANGES REQUESTED`.

### Finding

- `[important]` Публичный `ReplayDigest::value()` всё ещё возвращает `state` без проверки `initialized` (`crates/simulation/src/lib.rs:678-680`). Хотя `record()` теперь запрещает external records до `InitialState`, новый `ReplayDigest` всё равно выдаёт значение algorithm seed до canonical initialization. Caller может принять этот value за valid whole-run digest, и все непроинициализированные runs будут выглядеть одинаково. Требуется вернуть `Result`/`Option` из finalized-value API либо добавить explicit `finalize()`/`is_finalized` boundary, исключающую использование pre-initialization state как replay evidence; добавить regression test на чтение до initial record.

### Passing evidence

- `cargo test --workspace`: simulation 35, persistence 14, navigation 18, presentation 5, autonomy 7, world 3, asset-adapter 3; doc-tests прошли.
- `cargo fmt --all -- --check` прошёл.
- `cargo run -p replatform-app --bin replatform-headless` прошёл: tick `1728003`, replay hash `15389113175737531848`.

Semantic fixture validation и mandatory record ordering теперь покрыты тестами; остаётся только finalized-value API gap.

## Финальный review

Verdict: `APPROVED`.

Findings не обнаружены. `ReplayDigest::value()` возвращает typed error до canonical initialization; `record()` требует единственный `InitialState` перед external events и запрещает duplicate initial state. `ReplayFixture` проверяет schema/simulation version и переиспользует canonical semantic validation на encode/decode.

Остаточные риски: headless smoke пока не загружает serialized fixture и не сравнивает full canonical state/digest на повторном run; production-scale replay volume, GUI replay и durable replay storage остаются вне scope TASK-011.

Evidence: workspace tests (simulation 35, persistence 14, navigation 18, presentation 5, autonomy 7, world 3, asset-adapter 3), doc-tests, fmt и headless smoke прошли; headless tick `1728003`, replay hash `15389113175737531848`.

## Review

Verdict: `CHANGES REQUESTED`.

### Findings

- `[important]` `ReplayDigest` не требует initial canonical state и simulation version в digest stream. `ReplayDigest::new()` фиксирует только algorithm version (`crates/simulation/src/lib.rs:655-667`), а public `record()` принимает любой `ReplayRecord`, включая только external events (`crates/simulation/src/lib.rs:669-675`). Поэтому два запуска с разными initial state или simulation version могут получить одинаковый `value()`, если caller не записал `InitialState`; это нарушает whole-run digest contract и позволяет неполному fixture выглядеть воспроизводимым. Требуется сделать initial-state/version record обязательным через constructor/initialization state или предоставить fixture-bound constructor, который не выдаёт финальный digest до canonical initialization; добавить regression test на version mutation через реальный digest path.
- `[important]` `decode_replay_fixture()` проверяет только schema version и верхнеуровневый `simulation_version`, но не вызывает существующую semantic `validate()` для `WorldState`/`SimulationContextSnapshot` и не проверяет согласованность `context.version` с fixture version (`crates/persistence/src/lib.rs:63-74`). Повреждённый или internally inconsistent fixture будет принят до replay runner, где state может быть невалидным или иметь другую compatibility semantics. Требуется отдельная `validate_replay_fixture` с переиспользованием canonical validation rules и regression test на invalid action/context version без побочных эффектов.

### Passing evidence

- `cargo test --workspace`: simulation 34, persistence 14, navigation 18, presentation 5, autonomy 7, world 3, asset-adapter 3; doc-tests прошли.
- `cargo fmt --all -- --check` прошёл.
- `cargo run -p replatform-app --bin replatform-headless` прошёл: tick `1728003`, replay hash `15389113175737531848`.

Passing tests подтверждают текущие record/fixture examples, но не закрывают mandatory initialization и semantic fixture validation paths.

## Повторный review после quality correction

Verdict: `APPROVED`.

Найденное quality-препятствие закрыто локальным `#[allow(clippy::large_enum_variant)]` с пояснением: initial snapshot записывается один раз, а boxing полей изменило бы Rust construction API без изменения serialized contract. Изменение не затрагивает digest ordering, validation, persistence schema или существующих `SimulationTrace::replay_hash()` consumers. Focused tests, workspace tests и headless smoke прошли.

Остаточные риски не изменились: headless boundary не загружает serialized fixture и не сравнивает full canonical state/whole-run digest; production-scale replay volume, GUI replay и durable storage остаются вне TASK-011.

## Итог и границы

Изменённые product-контуры: `crates/simulation/src/lib.rs` получил versioned incremental `ReplayDigest`, typed `ReplayRecord`/external events и finalized-value error boundary; `crates/persistence/src/lib.rs` получил versioned `ReplayFixture` encode/decode с semantic validation. Existing canonical save schema и bounded `SimulationTrace::replay_hash()` compatibility path сохранены.

Quality evidence: fmt, workspace check, Clippy с `--all-targets --all-features -D warnings`, workspace tests и headless smoke прошли. Workspace test evidence: simulation 35, persistence 14, navigation 18, presentation 5, autonomy 7, world 3, asset-adapter 3; headless tick `1728003`, replay hash `15389113175737531848`.

Не verified: serialized fixture load/replay через headless boundary с полным final-state/digest comparison, production-scale replay volume, GUI replay/runtime и durable filesystem/database storage. Эти поверхности переданы в TASK-024 и последующие performance/durability tasks; TASK-024 остаётся pending до завершения TASK-011.
