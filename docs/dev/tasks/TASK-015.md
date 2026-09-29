---
id: TASK-015
title: "Social Graph"
status: done
current_step: done
step_status: completed
updated: 2026-08-22
---

# Цель

Закрепить и довести до отдельного canonical boundary bounded social graph для mutable отношений Sims, не смешивая его с genealogy/family ownership и не создавая полный `Sim × Sim` matrix.

# Проверенное текущее состояние

- `replatform-simulation` уже владеет `SimulationContext.relationships: BTreeMap<RelationshipKey, RelationshipState>`.
- `RelationshipKey::new` канонизирует пару SimId в симметричный unordered key и отвергает self-edge. Текущая модель не хранит направленные actor→target значения.
- `RelationshipState` хранит bounded mutable aggregates: `affinity`, `trust`, `respect`, `tension`, `interaction_count`, `last_interaction`.
- `apply_social_interaction` проверяет actor/target/context/location, детерминированно обновляет relationship и emotions, использует seeded RNG из `SimulationContext` и пишет typed trace events.
- Новые relationships ограничены `SOCIAL_RELATIONSHIP_CAPACITY = 4_096`; eviction выбирает минимальные `(last_interaction tick, canonical key)`, поэтому результат не зависит от map iteration order.
- Applied interaction dedup ограничен TTL и capacity `4_096`; emotions имеют bounded per-Sim storage и expiry.
- `SavePayload`/`SimulationContextSnapshot` сериализуют relationships без отдельного family schema; `save::validate` отвергает non-canonical keys, unknown Sims и social ranges.
- `CompactedSnapshot` переносит только relationships между active Sims и валидирует ссылки; historical summaries не получают mutable relationship edges.
- Birth/death, genealogy, family links и population lifecycle APIs в текущем workspace не обнаружены. Household membership не является доказательством family relationship.
- Тесты уже покрывают canonical key, positive/conflict outcomes, invalid no-mutation, deterministic replay, dedup expiry, location guard, bounded eviction, save validation и compaction references.
- Git metadata отсутствует: `git status --short` не может быть выполнен.

# Решения spec

## Ownership и representation

`replatform-simulation` остаётся владельцем mutable social graph и transition rules. `SimulationContext` — единственный canonical owner для live continuation state; app/autonomy/navigation могут читать через public API и подавать validated interaction requests, но не владеют копией graph.

MVP сохраняет symmetric aggregate representation: actor/target ordering влияет только на interaction input, а relationship state принадлежит unordered pair. Directed reputation, per-observer opinions, social roles и edge types deferred до конкретного consumer requirement.

Family/genealogy edges не выводятся из `RelationshipKey`, household или co-location. Их будущий owner — отдельный genealogy/family contour (TASK-020/021); TASK-015 не меняет `SavePayload` schema для family metadata.

## Derived MVP states

Для read-only queries вводится bounded deterministic classification существующего mutable state:

| State | Условие |
| --- | --- |
| `Unknown` | canonical pair отсутствует |
| `Neutral` | pair существует, но нет positive/negative threshold |
| `Positive` | affinity/trust/respect дают positive threshold при отсутствии hostile tension |
| `Strained` | tension пересекает warning threshold, но не hostile threshold |
| `Hostile` | hostile threshold пересечен по tension или strongly negative affinity/trust |

Пороговые значения должны быть named constants в owning social module, а не magic numbers в consumers. `Family` не является mutable graph state и остаётся отдельным будущим relation kind.

## Lifecycle и bounds

- Relationship edges могут ссылаться только на currently known active SimId в continuation state.
- Нужна explicit deterministic prune/validation boundary для удаления sim-keyed edges и emotions при lifecycle removal; interaction dedup хранит только `InteractionId` без actor/target и остаётся отдельным bounded TTL/capacity state, чтобы не менять save schema ради обратного поиска владельца.
- Compaction сохраняет active mutable edges только если обе стороны active; historical summaries не становятся участниками mutable graph.
- Capacity/eviction сохраняются bounded и deterministic; no full matrix allocation, background graph traversal or unbounded event history.

## Persistence/replay invariants

- Existing `SavePayload`/`SaveEnvelope` schema and `CURRENT_SCHEMA_VERSION` не меняются без отдельного migration decision.
- Save/load roundtrip сохраняет relationship aggregates, thresholds-derived state, emotion effects и RNG continuation.
- Invalid social request не мутирует graph, emotions, dedup state, RNG cursor или replay trace.
- Equal seed + equal ordered requests + equal world/context дают equal relationship state and replay digest.
- Compaction/restore не создают relationship references на unknown active Sims и не восстанавливают family semantics из household data.

# Target public surface

Минимальный API scope уточняется на impl, но должен включать:

- read-only lookup/classification для canonical pair;
- deterministic lifecycle prune/validation operation;
- существующий validated interaction transition без второго graph owner;
- typed failures для invalid actor/target/self/context/location/duplicate paths.

Не добавлять generic graph abstraction, synchronization, database backend или направленную модель без consumer requirement.

# Scope

- оформить social graph ownership и public read-only query boundary;
- добавить deterministic five-state classification поверх existing bounded state;
- сохранить canonical symmetric key, bounded eviction, TTL/capacity dedup и seeded RNG semantics;
- добавить explicit lifecycle prune/validation boundary без genealogy implementation;
- сохранить SavePayload/CompactedSnapshot compatibility и active-edge validation;
- добавить focused tests на classification, lifecycle cleanup, persistence/compaction и replay determinism на test stage.

# Out of scope

- genealogy, birth/death, family tree and immutable family relation storage;
- directed per-observer reputation or social roles;
- network analysis, recommendation, UI social graph and population progression;
- full matrix, unbounded history, database/cloud storage and multi-process synchronization;
- changes to canonical save schema or migration version;
- autonomous social scheduling beyond validated interaction API.

# Acceptance

- Один canonical owner и stable SimId references подтверждены кодом и API tests.
- `Unknown`, `Neutral`, `Positive`, `Strained`, `Hostile` classification deterministic, bounded and covered by threshold boundary tests.
- Self-edge, reversed key, unknown Sim, invalid context/location and duplicate interaction behavior remain typed and no-mutation.
- Lifecycle prune removes all mutable sim-keyed social/emotion references for removed Sims without touching unrelated Sims; no dangling relationship edges remain, while interaction dedup remains governed by its existing TTL/capacity policy.
- Save/load and compaction preserve valid active relationship state and reject invalid references without family inference.
- Equal deterministic request sequences produce equal relationship state, emotions, RNG continuation and replay digest.
- Existing capacity/TTL bounds remain enforced; no full pair matrix is introduced.

# Verification plan

- Focused simulation social tests in an ownership module, not a monolithic test file.
- Property-style boundary cases for key ordering, classification thresholds, clamping and eviction ties.
- Invalid-request no-mutation and deterministic replay assertions.
- Persistence save/load and compacted snapshot fixtures with valid, unknown and removed Sim references.
- Workspace tests, doc-tests, fmt, Clippy and headless smoke on later workflow stages.
- Review explicitly checks that family/genealogy semantics remain out of TASK-015 and no second graph owner appears.

# Review findings

## APPROVED

The former P1 is closed by the populated save/load and compaction/materialization regressions. The canonical string codec is bounded, rejects malformed/non-canonical/self keys during deserialization, and does not add a schema version or a second graph owner. Review found no family/genealogy inference, directed-owner duplication, unbounded matrix/history, or change to validated interaction semantics.

Residual risk: no legacy external artifact containing populated relationships was available, so compatibility with a previously deployed non-empty representation remains unverified. Current repository evidence shows such payloads could not previously be encoded through the JSON boundary. Clippy and the full quality workflow remain intentionally deferred to `quality`.

# Итог и остаточные риски

TASK-015 завершена по implementation scope: `SimulationContext` остаётся canonical owner bounded symmetric social graph; добавлены read-only `relationship_state`/`relationship_disposition`, deterministic `prune_social_state` и named disposition thresholds. `RelationshipKey` получил canonical string serde codec (`first:second`) с reject malformed/non-canonical/self input, что позволяет populated relationships проходить JSON save/load и compacted roundtrip без изменения schema/version ownership. Family/genealogy, directed reputation и second graph owner не добавлялись.

Изменённые контуры: `simulation` social API/types, `persistence` save/compaction regression fixtures, task harness documentation. Acceptance подтверждён tests и quality evidence: classification boundaries, lifecycle cleanup, bounded existing interaction behavior, populated persistence/compaction, workspace/doc-tests, fmt, check, Clippy и headless smoke.

Непроверенные поверхности и residual risks:

- legacy external artifacts с populated relationships отсутствуют, поэтому совместимость с ранее развёрнутым non-empty representation не доказана;
- Git diff/status audit невозможен в текущей директории из-за отсутствия Git metadata;
- GUI runtime, production-scale workload, multi-process/concurrent writers, network filesystems и real power-loss остаются за scope предыдущих/последующих задач;
- lifecycle caller должен передавать authoritative active SimId set; отдельная birth/death/genealogy интеграция остаётся TASK-020/021.

# Test-stage finding (resolved in impl correction)

1. **[P1] Populated relationships cannot cross the current JSON persistence boundary.** The first save and compaction fixtures failed with `InvalidEncoding("key must be a string")` when encoding a valid `BTreeMap<RelationshipKey, RelationshipState>`. The impl correction added the schema-compatible canonical string codec (`first:second`) with parse-time canonical/self validation; the repeat test below confirms the boundary now works without changing schema/version ownership.

# Scope Ledger

| Контур | Статус | Владелец / граница |
| --- | --- | --- |
| `simulation` social types/transitions | implementation target | canonical mutable graph, classification, lifecycle prune |
| `SimulationContext` persistence snapshot | covered contract | schema-compatible continuation state |
| `persistence` save/compaction validation | narrow integration | reference validation and roundtrip evidence; no graph ownership |
| `app`/headless | narrow integration | deterministic consumer smoke only |
| `autonomy` | read-only consumer | may request/read social state; no ownership change |
| genealogy/family/birth/death | out of scope | TASK-020/021 future owner |
| UI/network analysis/database/cloud | out of scope | separate tasks |

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-22 | Проверены current `RelationshipKey`/`RelationshipState`, social transitions, bounds, replay, save/compaction validation и отсутствие lifecycle/genealogy APIs. Зафиксированы symmetric mutable ownership, five derived states, lifecycle prune contract, persistence/replay invariants, Scope Ledger и out-of-scope family semantics; product code и tests не изменялись |
| impl | - [x] | completed | 2026-08-22 | Review/test correction: `RelationshipKey` получил canonical string serde codec (`first:second`) для JSON object keys, с parse-time canonical/self validation; existing map/schema/version ownership сохранены. `RelationshipDisposition`, symmetric lookup и lifecycle prune сохранены. `cargo fmt --all -- --check` и `cargo check --workspace` прошли; tests не изменялись |
| test | - [x] | completed | 2026-08-22 | Повторный test после serde codec correction: persistence 28/28, social 11/11, simulation 39/39, полный `cargo test --workspace` и doc-tests прошли; populated relationship save/load и compact/materialize regressions сохраняют state и `Positive` disposition. Headless smoke: tick `1728003`, replay hash `15389113175737531848`, replay digest `15874612351675628047` |
| review | - [x] | completed | 2026-08-22 | `APPROVED`: populated relationship persistence/compaction evidence закрывает прежний P1; codec валидирует canonical/non-self keys, ownership и family scope соблюдены. Residual: legacy populated artifact compatibility не проверена; quality workflow ожидает отдельного перехода |
| quality | - [x] | completed | 2026-08-22 | `git status --short` недоступен: директория без Git metadata; `cargo fmt --all -- --check`, `cargo check --workspace`, Clippy `--workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` (включая doc-tests) и headless smoke прошли. Tick `1728003`, replay hash `15389113175737531848`, replay digest `15874612351675628047` |
| docs | - [x] | completed | 2026-08-22 | Итог, изменённые контуры, quality evidence, unverified surfaces и residual risks зафиксированы в TASK-015; обновлены `docs/PROJECT_MAP.md` и roadmap |
| done | - [x] | completed | 2026-08-22 | TASK-015 закрыта после завершения всех workflow stages; acceptance и quality evidence зафиксированы. Legacy populated-artifact compatibility и authoritative lifecycle integration остаются residual scope |
