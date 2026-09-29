---
id: TASK-021
title: "Genealogy"
status: done
current_step: done
step_status: completed
updated: 2026-08-23
---

# Цель

Сохранить parent/child genealogy на stable `SimId` после archival/death, без dangling references и неконтролируемого save growth.

# Code-first baseline

- `crates/simulation/src/types.rs::Sim` содержит stable `SimId` и `HouseholdId`, но не хранит parent/child links. `WorldState.sims` — active-only collection.
- TASK-020 добавил `SimulationContext.lifecycle` с bounded records/events. После retirement lifecycle record сохраняет stable `SimId` и terminal tick/cause, поэтому registry является source of truth для уже архивированных IDs.
- `register_birth` сейчас принимает один `Sim`, household и birth `Tick`; parent references и genealogy ownership отсутствуют. Existing no-parent API должен сохраниться.
- `prune_social_state` удаляет references на неактивные Sim IDs, но genealogy должна сохранять ссылки на dead/historical IDs и не может использовать social pruning.
- `CompactedSnapshot` переносит additive lifecycle state, active `CompactedSim` и caller-supplied `HistoricalSummary`; `HistoricalSummary` не является authoritative catalog.
- Save/compaction используют additive `serde(default)` fields и strict `SIMULATION_VERSION`/schema validation. Existing size report измеряет raw/compacted bytes, но не выделяет genealogy contribution.
- В workspace нет genealogy owner, ancestry API, genetic simulator, lazy persistence adapter или arbitrary graph query engine.

Facts above проверены по текущему коду и TASK-020 evidence. Production-scale genealogy workload, GUI access и multi-process mutation остаются неизвестными.

# Target contract

1. Canonical genealogy принадлежит `simulation::genealogy`; runtime/save/compaction только переносят `GenealogyState`, без duplicate source of truth в persistence.
2. Canonical record — bounded deterministic set/map of `GenealogyEdge { parent: SimId, child: SimId }`, keyed by `(child, parent)` для stable ordering и duplicate suppression. Reverse index не хранится; queries выполняют bounded scan canonical edges.
3. Edge endpoints обязаны быть известны lifecycle registry: active Sim или lifecycle record, включая dead/historical Sim. Unknown ID, self-edge и cycle отклоняются typed validation error; retirement не удаляет валидные family edges.
4. Birth integration получает additive parent-aware operation, которая валидирует IDs/capacity и вставляет child lifecycle record и genealogy edges атомарно относительно одной in-memory operation. Existing no-parent `register_birth` сохраняется.
5. Edges immutable после принятия в текущем scope: adoption/guardianship kinds, correction/removal policy и genetic semantics не вводятся. Duplicate identical edge — idempotent outcome; invalid multi-edge set — rejection без partial mutation.
6. State bounded explicit capacity (records/edges), deterministic ordering and serialization. Initial implementation uses in-memory compact representation; lazy loading deferred because no scale evidence or storage boundary exists. Capacity exhaustion is visible, not silently evicted.
7. Save/load и compact/materialize переносят genealogy additive/defaulted; historical/dead IDs remain queryable and are not resurrected as active Sims. Legacy payload without `genealogy` decodes to empty state.
8. Genealogy contribution to encoded save/compacted size is measured in tests from the canonical serialized field; transient action/movement/due/interaction state is excluded.
9. Supported caller model remains serialized/caller-ordered. No internal lock, async task, cross-process coordination or distributed graph store is introduced.

# Scope

Canonical parent/child edges, bounded deterministic state, validation, typed idempotent edge insertion, historical references, additive save/load and compact/materialize integration, parent-aware birth integration preserving the existing no-parent path, and serialized-size evidence.

# Out of scope

Full genealogy UI, genetic simulation, ancestry scoring, arbitrary graph query engine, adoption/guardianship semantics, external import/export, distributed genealogy storage and population/story progression.

# Зависимости

TASK-013, TASK-015, TASK-020.

# Decisions and open questions

- **Owner:** `crates/simulation/src/genealogy.rs`, re-exported by the simulation facade; persistence owns transport/validation wiring only.
- **Representation:** one canonical sorted edge collection; no reverse index and no lazy loader in this task. This avoids duplicate truth and keeps compact output deterministic.
- **Historical identity:** lifecycle records, not `HistoricalSummary`, authorize endpoints. A lifecycle record cannot be deleted while an edge references its ID.
- **Compatibility:** add `genealogy` with `#[serde(default)]` to `SimulationContextSnapshot` and `CompactedSnapshot`; keep schema versions unchanged unless implementation evidence proves migration is required.
- **Parent cardinality:** no biological/genetic rule is assumed; multiple parent edges are allowed up to global bounded capacity. Future cardinality/kind policy is separate scope.
- **Lazy loading trigger:** no lazy representation unless focused size evidence demonstrates the bounded in-memory representation is insufficient; then return to `spec` with a storage-boundary decision.

Open product decisions remain explicit: adoption/guardianship edge kinds, genealogy UI/projection, retention policy beyond bounded capacity, and external genealogy import/export.

# Acceptance

- parent/child links survive archival/death and save/load;
- references validate against stable IDs and the current content/simulation version policy;
- deletion/compaction cannot silently create dangling family links;
- large genealogy access is bounded or explicitly lazy;
- genealogy contribution to save size is measurable and excludes transient runtime state;
- duplicate insertion is deterministic/idempotent, and failed multi-edge insertion leaves world/context unchanged;
- legacy artifacts without genealogy preserve prior behavior;
- materialization never recreates a historical-only Sim as active.

# Ownership and Scope Ledger

| Seam or file | Status | Evidence / reason |
| --- | --- | --- |
| `crates/simulation/src/genealogy.rs` | new / covered | Owns canonical edge state, typed insertion/query/validation and bounded invariants |
| `crates/simulation/src/lifecycle.rs` | covered | Birth/death stable-ID source; parent-aware birth integration and retention invariant live here |
| `crates/simulation/src/types.rs` | covered | `SimulationContextSnapshot`/`SimulationContext` carry additive genealogy state |
| `crates/persistence/src/save.rs` | covered | Save validation, legacy defaults and unknown-reference rejection |
| `crates/persistence/src/compacted.rs` | covered | Canonical compact/materialize transfer and historical-ID validation |
| `crates/simulation/src/test_modules/genealogy.rs` | covered | Graph rules, idempotency, cycles, capacity and archival references |
| `crates/persistence/src/test_modules/genealogy.rs` | covered | Save/load, compact/materialize, legacy defaults, malformed references and size evidence |
| `crates/app`, GUI, network, external storage | out of scope | No current genealogy runtime consumer or supported distributed storage boundary |
| UI, genetics, arbitrary graph engine, import/export | out of scope | Explicit future/product scope |

# Verification / risks

Branching family fixtures, corrupted reference/cycle/self-loop tests, duplicate/idempotency and capacity boundaries, death-before/after archival references, save/load and compact/materialize roundtrips, legacy-default fixtures, and serialized genealogy-size evidence. Lazy loading remains deferred unless scale evidence requires a new decision. Residual risk includes production-scale graph size, GUI access and concurrent callers.

# Implementation guidance

- Preserve `register_birth` and add a parent-aware operation rather than changing all existing callers in place; stage/validate edges before committing child/lifecycle/world mutations.
- Keep query APIs bounded and deterministic; do not introduce a general graph traversal engine.
- Validate genealogy after lifecycle state is loaded and before save/compaction materialization is accepted. Use active IDs plus lifecycle record IDs, not only `WorldState.sims` or caller-supplied historical summaries.
- Do not prune genealogy from `retire_sim`; only active runtime references are pruned there. A future lifecycle-record retention policy must reject or explicitly rewrite dependent edges first.

## Review findings

Результат: `CHANGES REQUESTED`.

- **P2:** test suite не покрывает `GENEALOGY_EDGE_CAPACITY` boundary. Runtime guard присутствует, но нет regression, которая заполняет canonical edge state, проверяет typed rejection и подтверждает отсутствие мутации.
- **P2:** нет regression для atomic failure parent-aware birth: unknown parent, duplicate parent/cycle или capacity rejection должны оставлять `WorldState`, lifecycle record и genealogy edges неизменными. Текущие тесты проверяют отдельные graph validation cases, но не весь birth operation.
- **P2:** serialized-size evidence проверяет только `genealogy` bytes `> 0`; это не доказывает, что transient activities/actions/movement/due state не влияют на genealogy contribution. Нужен сравнительный regression с одинаковой genealogy и изменённым transient runtime state.

Production code and tests не исправлялись на этапе `review`. Требуется corrective `test` (или corrective `impl`, если для capacity fixture нужен production seam), затем повторный `review`.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-23 | Code-first baseline проверил stable Sim/lifecycle IDs, active-only world Sims, social pruning, additive save/compaction и отсутствие genealogy owner. Зафиксированы canonical bounded edge model, parent-aware birth integration, historical retention, compatibility, ownership ledger, verification plan и deferred product decisions; product code/tests не изменялись |
| impl | - [x] | completed | 2026-08-23 | Добавлены `simulation::genealogy` с bounded canonical `GenealogyState`, typed edge validation/idempotency, deterministic parent/child queries и parent-aware birth API; runtime/save/compacted snapshots и validation получили additive `genealogy` с legacy defaults. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; tests не изменялись и не запускались |
| test | - [x] | completed | 2026-08-23 | Simulation genealogy focused 3/3 и persistence genealogy focused 2/2 прошли; `cargo test --workspace` прошёл: simulation 65, persistence 47, performance 4, остальные crates и doc-tests без failures. Покрыты archival parent edges, cycles/unknown IDs, self-reference/idempotency, save/compaction, legacy defaults и serialized-size evidence |
| review | - [ ] | in_progress | 2026-08-23 | Проверяется bounded capacity, failed parent-aware birth atomicity и доказательство исключения transient state из genealogy size evidence |
| test (corrective) | - [ ] | in_progress | 2026-08-23 | Добавляются regressions для review findings: capacity boundary, atomic failed birth и transient-state-independent genealogy size |
| test (corrective result) | - [x] | completed | 2026-08-23 | Добавлены и прошли 3 corrective regressions: capacity rejection без edge mutation, atomic failed parent-aware birth и genealogy-size equality при изменённом transient state. Focused: simulation 5/5, persistence 2/2; `cargo test --workspace`: simulation 67, persistence 47, performance 4, остальные crates/doc-tests без failures |
| review (corrective) | - [x] | completed | 2026-08-23 | `APPROVED`: capacity/no-mutation, atomic failed birth и transient-size regressions закрыли findings; новых blocking issues нет |
| quality | - [x] | completed | 2026-08-23 | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` и `cargo test --workspace` прошли; simulation 67, persistence 47, performance 4, остальные crates и doc-tests без failures |
| docs | - [x] | completed | 2026-08-23 | Зафиксированы final genealogy result, exact implementation/test/quality evidence, additive legacy compatibility и residual scale/lazy-storage/UI/concurrency boundaries |

## Final result and evidence

TASK-021 добавляет canonical bounded genealogy owner в `crates/simulation/src/genealogy.rs`. `GenealogyState` хранит deterministic `BTreeSet<GenealogyEdge>` без reverse-index source of truth; edge insertion typed/idempotent, queries deterministic, unknown/self/cycle references отклоняются, а capacity exhaustion не приводит к silent eviction.

Parent-aware birth API сохраняет существующий no-parent `register_birth`, валидирует parent IDs и capacity до mutation и переносит edges вместе с lifecycle state. Retirement не удаляет валидные family links: dead parent remains addressable through the lifecycle record, while historical-only Sim не materializes обратно в active world.

`SimulationContextSnapshot`, `CompactedSnapshot`, save validation и compact/materialize получили additive `genealogy` с `serde(default)`. Legacy artifacts without the field decode to empty genealogy; schema/version contracts не менялись. Genealogy size evidence измеряется по canonical serialized field и regression подтверждает, что activities/due transient state не меняет этот размер.

Verified evidence:

- corrective simulation genealogy focused tests: 5/5;
- corrective persistence genealogy focused tests: 2/2;
- `cargo fmt --all -- --check` — passed;
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed;
- `cargo test --workspace` — passed: simulation 67, persistence 47, performance 4, остальные crates и doc-tests без failures.

## Residual risks and explicit boundaries

- Production-scale genealogy volume, memory profile and long-running graph growth are not measured beyond the bounded edge capacity and serialized-size regression.
- No lazy/database/cloud genealogy loader exists; lazy loading remains deferred until scale evidence requires a new storage decision.
- GUI genealogy projection, genealogy UI, genetics, adoption/guardianship semantics, import/export and population/story progression remain out of scope.
- Caller ordering is preserved; internal locking, concurrent writers, multi-process coordination and distributed genealogy mutation are unsupported/unverified.
- Lifecycle-record retention beyond the current bounded registry is not implemented; any future pruning must first handle dependent genealogy edges explicitly.

## Corrective review

Результат: `APPROVED`.

- Capacity boundary теперь проверена на заполненном canonical edge state; typed rejection не мутирует edges.
- Failed parent-aware birth с unknown parent подтверждает отсутствие мутаций world/context.
- Size evidence сравнивает одинаковую genealogy при изменённом activities/due transient state.
- Existing archival/death retention, cycle/unknown/self validation, idempotency, save/load, compact/materialize и legacy defaults остаются покрыты.

Новых blocking findings нет. Следующий этап — `quality`.
| review | - [ ] | pending | — | Ожидает test |
| quality | - [ ] | pending | — | Ожидает review |
| docs | - [ ] | pending | — | Ожидает quality |
| done | - [x] | completed | 2026-08-23 | TASK-021 закрыта: bounded canonical genealogy, parent-aware birth, archival stable-ID retention, persistence compatibility, corrective regressions, review, quality и docs завершены; residual boundaries явно документированы |
