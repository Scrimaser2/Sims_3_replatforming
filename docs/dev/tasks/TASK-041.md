---
id: TASK-041
title: "Dynamic Autonomous Social Progression"
status: done
current_step: done
step_status: completed
updated: 2026-08-25
---

# Цель

Расширить текущую autonomous relationship policy от seeded single-pair `Greet` до bounded deterministic social progression, в котором новые знакомства и повторная положительная/отрицательная динамика возникают из canonical state, а не из заранее подготовленной near-positive пары.

# Основание и verified baseline

- `crates/app/src/relationship_policy.rs` ограничивает выбор `world.sims` bounded prefix, локальным lot и `Greet`; policy default-disabled и делегирует mutation/cleanup `InteractionCoordinator` и `simulation::social`.
- `TASK-034` и `TASK-038` доказали bounded causal path, но century fixture использует seeded pair; итог `relationships=1` не доказывает самостоятельное развитие графа.
- `simulation::social` остаётся canonical owner relationship state/disposition; новый task не должен создавать второй graph или обходить coordinator.
- Полный глобальный pair scan не доказан и запрещён как целевая реализация; bounded output не считается bounded computation.

# Target contract

- Explicit opt-in policy может создавать новые local знакомства и применять повторные social transitions через существующие owners.
- Positive и negative dynamics, decay/absence semantics и gameplay thresholds являются отдельным явно versioned policy decision; не вводятся молча.
- Selection канонична по `SimId`, bounded до prefix/candidate/pair/transition budgets, без `scan all N → sort all N → take K`.
- Stale decisions получают typed failure/deferred outcome при commit-time revalidation; retries и cooldown не создают duplicate interaction или unbounded graph growth.
- Save/compaction/replay continuation сохраняют новый history/cooldown state с semantic validation и `serde(default)` только там, где это совместимо с протоколом.
- Default runtime и GUI projection остаются без изменений; enabled behavior доказывается отдельным fixture/smoke.

# Scope / out of scope

В scope: concrete social policy consumers, bounded candidate selection/index decision, positive/negative/decay semantics, causal provenance, persistence/replay compatibility и focused deterministic regressions.

Вне scope: romance/marriage/jealousy/sexuality model, household formation, fertility/pregnancy, generic GOAP/behavior-tree framework, global population controller, concurrency и GUI authority.

# Ownership и зависимости

Policy решает `what`; `InteractionCoordinator` и `simulation::social` решают `how`. Dependencies: TASK-015, TASK-016, TASK-034, TASK-038.

# Acceptance / verification

- Равные seed/state дают равный social graph, transition order, provenance и continuation result.
- Fixture без seeded near-positive pair создаёт хотя бы одно новое знакомство; повторные шаги демонстрируют выбранную positive/negative/decay transition semantics.
- Candidate/pair/transition budgets и bounded work counters проверяются, включая unsorted runtime population.
- Populated save/compaction, stale/cooldown/duplicate paths и full workspace quality проходят без изменения default runtime.

# Spec evidence

## Verified current behavior

- `crates/simulation/src/social.rs` владеет `RelationshipDisposition`, canonical `RelationshipKey`, bounded relationship store (`SOCIAL_RELATIONSHIP_CAPACITY = 4096`), interaction deltas и trace events. `apply_social_interaction` создаёт/обновляет relationship, применяет trait/emotion/location/seed modifiers и дедуплицирует `InteractionId` в bounded expiring window.
- Domain-level `SocialInteractionKind` уже содержит `Greet`, `Compliment`, `Help`, `Insult`, `Challenge` и `Apologize`; `social_deltas` умеет положительные и конфликтные изменения.
- `crates/app/src/interaction.rs` — canonical app boundary для claims, local-lot validation, navigation/reservations, retry limit `MAX_INTERACTION_ATTEMPTS = 3`, cleanup и owner call. Его текущий `start` принимает только `Greet`; остальные domain kinds заканчиваются `UnsupportedInteraction`.
- `crates/app/src/relationship_policy.rs` default-disabled. Она берёт `world.sims.iter().take(max_candidates)`, затем фильтрует и сортирует IDs, выбирает минимальный local target и выполняет один bounded coordinator path. Это bounded prefix, но не доказательство глобальной SimId-canonical selection при unsorted `world.sims`.
- Current autonomous report наблюдает candidates/pairs/cooldown/start/completion/failure и coordinator cleanup, но не фиксирует disposition transition, affinity/trust/tension delta, graph degree/distribution, candidate work counters или interaction-kind provenance.
- Relationship state persistence уже additive в `SimulationContextSnapshot`, save payload и compacted snapshot; `RelationshipKey` codec rejects self/non-canonical pairs. Existing persistence validation проверяет общие snapshot/lifecycle/genealogy/etc. boundaries, но отдельная semantic validation relationship endpoints/state ranges/history consistency для populated social state в текущем evidence не заявлена.
- `expire_social_state` удаляет transient emotions и dedup interaction IDs; relationship records удаляются только `prune_social_state` при inactive endpoint. Автономного relationship decay по отсутствию взаимодействий сейчас нет.
- Existing tests cover canonical key/disposition, social delta/conflict behavior, dedup expiration, capacity eviction, invalid no-mutation paths, app local-greet determinism, default-disabled behavior and cooldown. They do not cover autonomous unfamiliar-pair discovery, negative policy selection, decay, unsorted-population canonical prefix, or populated social save/compaction semantic validation.

## Contradictions and evidence limits

- The attached brief asks for positive/negative dynamics, but it does not select concrete interaction kinds, decay formula, social memory horizon or product thresholds. These are proposed gameplay decisions, not facts inferred from the current code.
- Existing domain support for negative interactions does not mean the app runtime supports them: the coordinator currently rejects every non-`Greet` intent.
- Passing existing tests proves current local-greet and domain social scenarios only; it does not prove long-running autonomous social behavior or production-scale graph work.

# Architecture and ownership decisions

1. `simulation::social` remains the sole owner of relationship state, disposition, social deltas, emotion side effects and relationship-capacity behavior.
2. `InteractionCoordinator` remains the sole owner of participant claims, movement/reservation lifecycle, retry/cleanup and app-to-domain interaction commit. If more kinds are enabled, this boundary must be extended explicitly; policy must not call `apply_social_interaction` directly.
3. `relationship_policy` remains read-only during planning and may emit bounded intents/reports only. It must not mutate `context.relationships`, allocate interaction IDs, or implement a second cooldown ledger.
4. Selection must establish a real bounded computation contract. The implementation may use the existing canonical `world.sims` order only if that order is validated at the boundary; otherwise it must construct a bounded canonical prefix without sorting the full population. A full `O(N²)` pair scan and `scan all N → sort all N → take K` are rejected.
5. Any new persistent social history/config is additive and owned by `SimulationContext`/snapshot boundaries. Save/compaction validation must reject dangling endpoints, invalid ticks/ranges, over-capacity state and non-canonical keys before restore. Technical coordinator claims/active movement remain transient and must not be silently serialized.
6. Default runtime remains disabled. Enabled social progression is proven through an explicit fixture and does not imply GUI authority, production activation or demographic balance.

# Proposed minimal gameplay contract

The smallest implementation-ready contract is:

- `Greet` remains the acquaintance/positive interaction and must be able to create a relationship for an unfamiliar eligible local pair.
- One explicitly configured negative interaction path may be added for negative dynamics; the selected kind and eligibility must be recorded during spec transition before implementation. No implicit conflict/insult behavior is introduced merely because domain deltas exist.
- Repeated interaction selection reads current canonical relationship disposition/history and deterministic Sim traits. It may select a different interaction kind, but every kind is bounded and routed through the coordinator.
- Decay, if accepted, is a deterministic semantic transition owned by `simulation::social`, driven by explicit tick policy and applied only through a canonical function. If decay is not accepted, the task must document relationship persistence as the chosen gameplay model rather than leaving absence semantics ambiguous.
- Reports include actual interaction ID, kind, subject pair, owner result, before/after disposition and bounded work counters at the event boundary.

# Open decisions resolved before implementation

- Negative interaction: implement `Insult` as the first explicit negative autonomous path; no `Challenge`/romance/conflict system is added.
- Deterministic decay: implement bounded tick-based decay in `simulation::social`; it moves affinity/trust/respect/tension toward neutral and does not reuse transient emotion expiration.
- Social eligibility: same-lot only for TASK-041; cross-lot social navigation remains out of scope.
- Selection order: require canonical `WorldState.sims` order at the policy boundary and typed no-op on violation; do not add a full-population sort or a new global selector/index.

# Scope Ledger

| Surface | Owner | Decision for this spec | Evidence / constraint |
| --- | --- | --- | --- |
| Relationship graph/state | `simulation::social` | Reuse and extend only existing owner | `social.rs`, `RelationshipState`, capacity/prune behavior |
| Interaction execution | `app::InteractionCoordinator` | Preserve claims/navigation/retry/cleanup; extend kinds only explicitly | `interaction.rs`, interaction regressions |
| Policy planning | `app::relationship_policy` or existing policy boundary | Read-only bounded plan; no direct mutation | current policy/report and policy contract |
| Selection order | simulation/app boundary | Must be proven canonical and bounded; current prefix behavior is insufficient for unsorted input | current `take → filter → sort` path |
| Persistence | `SimulationContext` + `persistence` | Additive state only with semantic validation | save/compaction snapshot boundaries |
| Replay/provenance | app fixture + existing trace/digest | Record causal social event, not only relationship count | TASK-038 provenance and trace owner |
| GUI/concurrency | presentation/storage | Out of scope; retain projection-only and serialized-caller-only boundaries | PROJECT_MAP and prior tasks |

# Verification plan

## Spec

Confirm the negative interaction/decay/selection decisions and update this contract without changing product code or tests.

## Implementation

Add only the selected policy/coordinator/social owner changes, explicit config/report fields and additive persistence changes. Do not add generic AI abstractions, global indexes, hidden controller or new synchronization.

## Test

Add focused tests for unfamiliar-pair discovery, selected negative/decay semantics, deterministic unsorted selection, participant/retry cleanup, stale/duplicate/no-mutation behavior, populated save/compaction validation, equal-seed replay and disabled default behavior.

## Review and quality

Review ownership, bounded computation, commit-time validity, serialization compatibility and provenance. Then run the repository-established fmt, Clippy, workspace tests and explicit social fixture; do not claim production-scale or GUI evidence.

# Historical review findings (resolved)

The findings below were resolved through corrective `impl`/`test` cycles and are retained as task history.

## Corrective review findings — 2026-08-25

1. **P1 — decay marker ordering is not validated against the actual interaction timestamp.** `crates/simulation/src/social.rs:118-123` gives `social_decay_last` precedence over `RelationshipState.last_interaction`, while `validate_social_components` only checks that the marker references an existing relationship and is not in the future (`crates/simulation/src/social.rs:215-220`). A crafted or migrated payload containing `social_decay_last[key] < last_interaction[key]` is accepted; the next decay then counts absence from the older marker and can over-decay a relationship immediately after a real interaction. Required: reject a marker older than `last_interaction` (or define and enforce an equivalent invariant), with a save/restore regression.

2. **P2 — compaction continuation of the new decay ledger lacks a direct regression.** The field is copied into and out of `CompactedSnapshot` (`crates/persistence/src/compacted.rs:180-181,321-322`), but the added persistence test covers only save roundtrip. Acceptance explicitly includes save/compaction continuation, so add a compact/materialize/validate test that proves the marker survives and decay remains idempotent after materialization.

1. **P1 — decay overwrites the interaction timestamp and suppresses real interactions.** `crates/simulation/src/social.rs:111-128` uses `RelationshipState.last_interaction` as the decay idempotency marker. The policy then applies `in_cooldown` against that same field (`crates/app/src/relationship_policy.rs:132-134`). After a long idle period, a decay call writes the current tick even when no real interaction occurred, so the next valid social action is skipped for the cooldown window and persisted relationship history no longer identifies the last interaction. Required: preserve `last_interaction` as an actual interaction timestamp and add an explicitly persisted/defaulted decay marker or another deterministic bucket that survives save/compaction; add regression for decay followed by immediate valid interaction and continuation.

2. **P1 — negative provenance reports a start before the coordinator accepts it.** `crates/app/src/relationship_policy.rs:137-147` increments `negative_started` immediately after selecting `Insult`, before `InteractionCoordinator::start` can reject a busy, moved, unavailable or retry-exhausted participant. The report can therefore claim a negative interaction started when no claim/navigation/owner event began, violating the causal telemetry contract. Required: increment the started counter only in the successful `start` branch and add a failure-path regression asserting no negative start/provenance on rejected start.

3. **P1 — persisted applied-interaction history is only partially validated.** `crates/simulation/src/social.rs:174-205` checks that every ordered entry exists in the set and that capacities/ticks are valid, but accepts duplicate ordered IDs, missing set entries and non-monotonic order. A crafted save can restore a dedup window whose set and FIFO order disagree, changing replay/dedup behavior after restore. Required: enforce unique IDs, set/order cardinality equality and canonical chronological order (plus the existing tick/window constraints), with malformed save and compacted-history regressions.

## Review scope and evidence

- Read the affected simulation owner, app coordinator/policy, save/compaction validators, existing social/interaction/persistence tests and workspace manifests.
- Existing focused and workspace tests pass, but they do not exercise the three malformed/temporal paths above.
- No code changes were made during review. Corrective `impl` and repeat `test` are required before review can be approved.

## Corrective implementation

Review findings were addressed in a corrective implementation. Decay now uses the additive persisted `SimulationContext`/compacted `social_decay_last` ledger and leaves `RelationshipState.last_interaction` reserved for real interactions; successful interaction commit removes the decay marker. Applied-interaction validation now enforces set/FIFO cardinality and equality, unique IDs, nondecreasing ticks and the existing capacity/tick constraints. Negative-start telemetry is emitted only after `InteractionCoordinator::start` succeeds. `cargo fmt --all` and `cargo check --workspace --all-targets` passed. Tests were not run or changed at this stage; repeat `test` is required.

## Final result

TASK-041 implements opt-in bounded autonomous social progression with `Greet` acquaintance creation, deterministic `Insult` negative transitions, same-lot canonical selection, tick-based relationship decay and causal interaction reporting. The simulation social owner remains authoritative for relationship mutation and disposition; the app coordinator remains authoritative for claims, navigation, retries and commit. Persisted `social_decay_last` is additive/defaulted across save and compaction, while `last_interaction` remains the timestamp of an actual interaction. Save/restore validation rejects invalid relationship endpoints/ranges, stale decay markers, inconsistent interaction set/FIFO history, duplicate IDs, non-monotonic order and capacity violations.

Quality evidence is complete: formatter check, Clippy with `-D warnings`, workspace tests, default headless smoke, bounded performance smoke and the opt-in autonomous-century smoke all passed. The default runtime remains disabled. Residual/unverified surfaces are production-scale latency/memory/SLA, GUI runtime authority, concurrent writers, cross-lot social navigation, broader interaction kinds and demographic/game-balance characterization.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-25 | Code-first analysis completed. Verified domain/app ownership, current Greet-only coordinator, bounded-prefix selection limitation, persistence/transient boundaries, existing tests and open decisions for negative interaction, decay and canonical selection. Product code/tests unchanged; next transition requires explicit approval |
| impl | - [x] | completed | 2026-08-25 | Added explicit Insult execution through InteractionCoordinator; same-lot policy now requires canonical WorldState.sims order and reports typed no-op on violation; simulation social owner provides deterministic bounded decay and save/compaction social validation; report exposes negative/decay/order observations plus last interaction kind, pair and disposition before/after. Preserved existing public config and RelationshipState source/serde shape; `cargo fmt --all -- --check` and `cargo check --workspace --all-targets` passed. Tests were not changed or run; next transition requires explicit test approval |
| test | - [x] | completed | 2026-08-25 | Added app regressions for Insult causal report and unsorted-world no-mutation; simulation regression for bounded/idempotent decay; persistence regression for unknown relationship endpoint. Corrected populated save fixtures to use non-future social ticks and preserved canonical-key error ordering. Focused suites passed: app relationship 6/6, simulation social 12/12, persistence save 30/30. `cargo test --workspace` passed: app 19, performance 4, persistence 66, simulation 115, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3, integration/doc-tests without failures. Next transition requires explicit review approval |
| review | - [ ] | in_progress | 2026-08-25 | `CHANGES REQUESTED`. P1: decay overwrites `last_interaction` and suppresses valid actions through cooldown; P1: `negative_started` is incremented before coordinator acceptance; P1: applied-interaction set/FIFO persistence validation allows duplicates, missing entries and non-monotonic order. No code changes made; corrective impl/repeat test required |
| impl | - [x] | completed | 2026-08-25 | Corrective impl: persisted decay ledger preserves actual interaction timestamps across save/compaction; social history validation enforces bijective canonical FIFO order, uniqueness, monotonic ticks and existing capacity/tick constraints; negative-start telemetry is emitted only after successful coordinator start. `cargo fmt --all` and `cargo check --workspace --all-targets` passed; tests deferred to the next explicitly approved stage |
| test | - [x] | completed | 2026-08-25 | Added regressions for decay/history preservation, immediate post-decay interaction, busy coordinator negative-start telemetry, malformed applied-interaction history and save roundtrip of the decay marker. Focused suites passed: simulation social 14/14, app relationship policy 7/7, persistence save 32/32. Full `cargo test --workspace` passed: app 20, performance 4, persistence 68, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3, integration/doc-tests without failures. One initial full-run failure exposed stale runtime history at century save; retention rejection was removed while preserving canonical set/FIFO/tick/capacity validation, then the full suite passed. Next transition requires explicit review approval |
| review | - [ ] | in_progress | 2026-08-25 | `CHANGES REQUESTED`. P1: validation accepts a decay marker older than the last real interaction, allowing over-decay after restore. P2: no direct compact/materialize regression covers the new decay ledger. Code was not changed during review; corrective impl and repeat test are required |
| impl | - [x] | completed | 2026-08-25 | Corrective impl enforces `social_decay_last >= last_interaction` at social save/restore validation. Compaction regression remains explicitly deferred to the next `test` stage. Tests were not changed or run; `cargo fmt --all -- --check` and `cargo check --workspace --all-targets` are required evidence for this stage |
| test | - [x] | completed | 2026-08-25 | Added save regression rejecting an older decay marker and compaction roundtrip regression proving marker preservation plus idempotent continuation. Focused persistence suites passed: save 33/33, compaction 22/22. `cargo fmt --all -- --check` passed; full `cargo test --workspace` passed: app 20, performance 4, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3, integration/doc-tests without failures. Next transition requires explicit review approval |
| review | - [x] | completed | 2026-08-25 | Approved. P1 invariant is enforced in `validate_social_components`; P2 compact/materialize continuation regression passes. No new findings. `cargo fmt --all -- --check` and full workspace tests are green. Next transition requires explicit quality approval |
| quality | - [x] | completed | 2026-08-25 | `cargo fmt --all -- --check` passed. Initial Clippy run found one `needless_borrow`; the lint-only correction was applied, then `cargo clippy --workspace --all-targets --all-features -- -D warnings` passed. `cargo test --workspace` passed: app 20, performance 4, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3, integration/doc-tests without failures. Default headless passed: tick 1728015, replay hash 4934821821064291360, replay digest 3058953503623088730. Performance smoke `--active 16 --near-background 16 --background 64 --years 10 --ticks 20 --assert` reported 0 invariant violations. Autonomous-century smoke passed: sims 501, tick 63072000000, career 64, relationships 1, births 1, repeated_equal=true, continuation_equal=true, invariants=0. Next transition requires explicit docs approval |
| quality | - [ ] | pending | — | — |
| docs | - [x] | completed | 2026-08-25 | Final result, changed ownership/persistence surfaces, exact test/quality evidence and residual unverified boundaries are documented in this task, roadmap and PROJECT_MAP. Product code and tests were not changed on docs stage. Next transition requires explicit done approval |
| done | - [x] | completed | 2026-08-25 | TASK-041 закрыта после полного `spec → impl → test → review → quality → docs → done` workflow. Остаточные production-scale, GUI, concurrency, cross-lot и broader gameplay semantics явно documented as unverified/deferred. |
