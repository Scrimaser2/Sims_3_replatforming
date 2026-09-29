---
id: TASK-006
title: "Социальная симуляция"
status: done
current_step: done
step_status: completed
updated: 2026-08-14
---

# Цель

Сформировать отличающиеся социальные истории персонажей.

## Scope

Relationships, traits, emotions, context, social interactions, conflicts and consequences.

## Acceptance criteria

- Отношения меняются вследствие действий и контекста.
- Черты влияют на выбор или последствия взаимодействий.
- Конфликты оставляют наблюдаемые последствия.
- Сценарии воспроизводимы в headless replay.

## Основание / зависимости

`PROJECT_PLAN.md`, этап 5. Зависит от TASK-005; сохраняет детерминизм TASK-002.

## Проверенное текущее состояние

- `replatform-simulation` владеет `Sim`, `Household`, `WorldState`, fixed `Tick`, `SimulationContext`, action lifecycle и bounded `SimulationTrace`; в `Sim` нет traits, emotions, relationship state или social memory.
- `WorldState` хранит Sims, objects, house topology, cell positions, movements и не содержит canonical Sim-pair relationship store либо social context.
- `SimulationContext` содержит deterministic RNG, activity/due/background state и Sim→Lot locations; отдельного social event queue нет.
- `replatform-autonomy::Planner` выбирает только `SatisfyHunger`/`Rest`, читает hunger и наличие Fridge/Bed, не принимает social context и не возвращает social interaction decisions.
- `replatform-world` владеет typed world/object/district data, но не Sim identity или social state; `navigation` владеет route/reservation behavior.
- Persistence, serialization, database, async runtime и external integrations отсутствуют; runtime evidence доступен только через headless binary и unit tests.

## Целевой контракт

### Ownership и dependency direction

```text
world (locations/objects)
          ↓
simulation (traits, relationships, emotions, social context, interaction effects)
          ↑
autonomy (social goal/interaction selection, read-only)
          ↓
app (headless scenario and scheduler wiring)
```

- `simulation` — единственный владелец mutable social state и применения interaction outcomes.
- `autonomy` читает typed snapshot/context и предлагает `SocialInteractionRequest` или social goal; он не меняет relationships/emotions напрямую.
- Canonical relationship key — ordered pair of distinct `SimId`; lookup и writes не зависят от порядка caller inputs.
- Social operation является synchronous deterministic domain transition: validation, relationship delta, emotion update, conflict consequence и trace emission происходят одной операцией либо не происходят вовсе.
- `world` остаётся источником location/object facts; social system не сканирует renderer entities и не вводит зависимость от Bevy.

### Traits

Traits — bounded typed profile, не произвольная `HashMap`. Рекомендуемый MVP: 3–5 closed `TraitKind` values с нормализованной signed intensity, например `Empathy`, `Assertiveness`, `Sociability`, `Honesty`, `Temper`.

- Trait values являются частью Sim state и не меняются автоматически от одной interaction без явного task-local rule.
- Trait modifiers влияют на outcome score/delta, но не заменяют relationship state.
- Stable ordering `TraitKind` и deterministic arithmetic обязательны; clamp policy фиксируется в impl.

### Relationships и emotions

- `RelationshipState` хранит bounded aggregate между двумя Sims: affinity, trust, respect, tension, interaction count и last interaction tick.
- Недавняя история не является unbounded event log: для TASK-006 достаточно aggregate state плюс bounded trace; append-only history/snapshots относятся к TASK-007.
- `EmotionState` хранит typed emotion kind, bounded intensity и deterministic expiry/updated tick. Emotion changes are derived effects of interaction/context and are readable by autonomy.
- `SocialContext` передаётся явно: participants, location/lot if known, interaction kind, current `Tick`, activity/availability facts and optional target. Wall clock and global mutable state запрещены.

### Interactions, conflicts and consequences

MVP interaction kinds: `Greet`, `Compliment`, `Help`, `Insult`, `Challenge`, `Apologize`. `Challenge`/`Insult` may produce a typed `ConflictOutcome`; exact product tuning remains an open decision until impl.

- Request contains actor, target, interaction kind, deterministic sequence/id and explicit context.
- Invalid actor/target, self-interaction where forbidden, unavailable participant or malformed context returns typed failure with no state mutation.
- Successful interaction computes deterministic outcome from traits, current relationship, emotion/context and seed-derived randomness only through `SimulationContext`.
- Conflict leaves observable consequences: tension/affinity/trust changes, emotion effects and bounded trace events with stable actor/target IDs.
- Replaying the same initial social state, seed and ordered interaction inputs yields equal final social state and trace hash.
- Duplicate input semantics must be explicit: recommended MVP is stable `InteractionId` deduplication within the active input window; persistence-grade replay/idempotency belongs to TASK-007.

### Runtime and performance invariants

- Social transition cost is proportional to participants and one relationship aggregate, not total history.
- Relationship storage is bounded by active/known Sim pairs selected by the task scope; no per-tick scan of all historical events.
- Scheduler invokes social updates only on explicit interaction events or bounded due effects; no regular tick for every relationship.
- Trace remains bounded diagnostics, not source of truth.
- No async, locks, channels, database, serialization migration or renderer state in this task.

## Архитектурное решение и варианты

| Вариант | Механизм | Решение |
| --- | --- | --- |
| A. Social state in `simulation`, autonomy as read-only selector | Canonical pair store, typed traits/emotions/context, one simulation transition | **Recommended**: fits ownership and deterministic headless runtime |
| B. Separate `social` crate with bidirectional dependencies | Social crate owns models and imports simulation/world | Rejected: no current second consumer; risks dependency cycle and duplicate state |
| C. Event-log-first social model | Every interaction appends full event history; aggregates are replayed | Rejected for TASK-006: persistence/history belongs to TASK-007 and violates bounded active memory |
| D. Renderer/ECS-owned relationships | Bevy components own social truth | Rejected: breaks headless authority and replay invariants |

Recommendation: extend `simulation` with typed social state and an explicit interaction transition; extend `autonomy` only with read-only social scoring after the simulation contract exists. Keep all social tuning data in concrete Rust types for this task; defer content tooling.

## Open decisions

- Exact trait set, numeric scale and whether trait values are immutable in TASK-006.
- Exact relationship dimensions and clamp/decay policy.
- Emotion set, intensity units, expiry and whether multiple emotions may coexist.
- Interaction catalogue, conflict threshold, outcome distribution and seed usage.
- Whether `InteractionId` deduplication is required now or only in TASK-007.
- Maximum active relationship pairs and policy when a new pair exceeds the bound.
- Whether autonomy selects a concrete interaction in TASK-006 or only exposes social scores for app scenario.

## Acceptance criteria

- Two Sims with different traits produce different deterministic outcomes for the same interaction/context, with no wall-clock dependency.
- Relationship aggregate changes after successful interaction and remains canonical regardless of actor/target input order.
- Conflict interaction leaves observable affinity/trust/tension and emotion consequences plus bounded trace events.
- Invalid/self/unavailable interaction returns typed failure and leaves social state unchanged.
- Same initial state, seed and ordered social inputs produce equal final social state and replay hash across two headless runs.
- Social transition does not scan unbounded history or add regular work proportional to save age/trace length.
- Headless scenario demonstrates at least greeting/help and an insult/challenge conflict between two Sims, including decision/outcome diagnostics.

## Verification plan

- Unit tests for canonical relationship key, trait modifiers, emotion clamp/expiry and deterministic outcome selection.
- Unit tests for successful interaction, invalid/self/unavailable request and unchanged state after rejection.
- Conflict regression test asserting aggregate relationship deltas, emotion effects and trace events.
- Replay test with identical initial traits/relationships, seed and ordered inputs.
- Headless integration scenario with two Sims and at least one conflict; compare final social snapshot and replay hash.
- Bounded-memory/performance-shaped test keeps active pair count fixed while growing trace/history fixture; no wall-clock benchmark is a correctness gate.
- No persistence, migration, GUI, asset or external service test is required; those remain out of scope.

## Scope ledger

| Seam / path | Status | Evidence / reason |
| --- | --- | --- |
| `crates/simulation/src/**` | covered | Own traits, relationship aggregates, emotions, context, transition and trace |
| `crates/autonomy/src/**` | narrow integration | Read-only social scoring/goal selection only if required by accepted impl scope |
| `crates/world/src/**` | narrow integration | Provides location/object facts; no social ownership |
| `crates/app/src/bin/headless.rs` | covered | Deterministic social interaction/conflict scenario and replay evidence |
| `crates/navigation/**` | out of batch | Existing location/route provider is consumed, not redesigned |
| persistence/save schema | out of batch | TASK-007 |
| renderer/presentation/GUI | out of batch | TASK-008 |
| async/multi-process/external integrations | out of batch | No current consumer or runtime boundary |

## Архитектурная рекомендация

TASK-006 should keep social truth in `simulation`, use canonical typed pair keys and bounded aggregate state, and treat interactions as deterministic atomic domain transitions. Autonomy may read the resulting context and propose goals, while app owns only scenario orchestration. This preserves TASK-005 ownership, avoids a dependency cycle, and leaves event history/persistence reversible for TASK-007.

## Результат spec

Spec завершена: verified current boundaries, social ownership, typed traits/relationships/emotions/context contract, deterministic conflict semantics, option matrix, open decisions, acceptance criteria, verification plan and Scope Ledger зафиксированы. Product code и tests не изменялись.

## Результат review

Review завершён с findings; переход к `quality` не рекомендован до устранения следующих проблем:

1. **[P1] Дедупликация взаимодействий не bounded.** `SimulationContext::applied_interactions` хранит все `InteractionId` в `BTreeSet` и пополняется на каждом успешном вызове (`crates/simulation/src/lib.rs:421-432`, `crates/simulation/src/lib.rs:496-524`), но не очищается по tick/window и не ограничивается размером. Для долгоживущего headless/runtime процесса уникальные входы дают неограниченный рост памяти, что противоречит активному input window и bounded-memory инварианту TASK-006. Нужны явные window/TTL-семантика и bounded cleanup либо другой bounded dedup-механизм.

2. **[P1] Social context не валидирует location и availability.** `apply_social_interaction` проверяет только существование actor/target и совпадение `context.tick` с `world.time.tick`; `SocialContext::lot_id` не сравнивается с `context.sim_lots`, а состояние доступности участников вообще не участвует в validation (`crates/simulation/src/lib.rs:157-182`, `crates/simulation/src/lib.rs:478-495`). Поэтому запрос с произвольным lot или участником, который уже не находится в допустимом контексте, может изменить relationship/emotions. Это не выполняет acceptance criterion для invalid/unavailable interaction и нарушает ownership world/context facts. Нужен typed failure и no-mutation path для malformed location и unavailable participants.

3. **[P2] Expired emotions очищаются только побочным эффектом следующего interaction.** `add_emotion` удаляет записи с истёкшим `expires_at`, но отдельного tick/read cleanup или filtered snapshot нет (`crates/simulation/src/lib.rs:593-617`). Между взаимодействиями просроченное состояние остаётся в `SimulationContext::emotions` и доступно прямому чтению, поэтому expiry не является наблюдаемым lifecycle-контрактом. Нужна явная политика чтения/очистки и regression-тест на переход через expiry.

Положительно подтверждено: прежние findings по TTL/capacity cleanup, location validation и emotion expiry устранены и покрыты regression-тестами; canonical `RelationshipKey`, conflict trace/emotions, no-mutation для self-interaction и повторяемость текущего сценария также подтверждены.

Новые findings текущего review:

1. **[P1] Relationship store остаётся неограниченным.** `SimulationContext::relationships` — это `BTreeMap<RelationshipKey, RelationshipState>`, в который добавляется новая пара без active-pair limit, eviction или cleanup при удалении/деактивации Sims (`crates/simulation/src/lib.rs:424-435`, `crates/simulation/src/lib.rs:526-535`). При появлении новых Sims/пар состояние растёт без bound, что не соответствует runtime invariant о bounded relationship storage. Нужны явный лимит и политика вытеснения/удаления либо доказуемый owner-managed active-pair lifecycle.

2. **[P1] Outcome не использует заявленные relationship/emotion/context/seed inputs.** `apply_social_interaction` передаёт в `social_deltas` только kind и traits (`crates/simulation/src/lib.rs:516-528`); накопленные relationship, текущие emotions, `lot_id` и `SimulationContext::seed` не влияют на outcome. Это противоречит target contract, по которому deterministic outcome вычисляется из traits, current relationship, emotion/context и seed-derived randomness. Сейчас две одинаковые операции дают одинаковый delta независимо от истории и эмоционального состояния.

3. **[P2] Capacity eviction нарушает dedup в пределах TTL-window.** При более чем 4 096 уникальных взаимодействиях за 60 секунд `remember_interaction` вытесняет старые IDs (`crates/simulation/src/lib.rs:623-632`), после чего повторно присланный вытесненный ID будет принят, хотя его TTL ещё не истёк. Нужно либо считать capacity частью явно зафиксированного active input window, либо сохранять семантику dedup отдельным bounded protocol/sequence rule и покрыть её тестом.

4. **[P2] Traits не нормализуются.** `Traits::new` принимает произвольные значения `i8` (`crates/simulation/src/lib.rs:51-75`), хотя spec требует normalized signed intensity. Нужен единый clamp/constructor policy, чтобы значения trait modifiers оставались в согласованном диапазоне.

Findings требуют возврата на `impl`; после исправлений нужны `test` и новый `review`.

## Результат повторного review

Повторный review пройден без новых findings. Подтверждено:

- relationship store ограничен `SOCIAL_RELATIONSHIP_CAPACITY` с deterministic eviction;
- outcome использует traits, relationship history, emotions, lot context и context RNG;
- dedup semantics явно ограничены TTL+capacity active input window;
- trait values нормализуются в диапазон `[-100, 100]`;
- regression-тесты и headless replay проходят.

## Результат docs

TASK-006 документирован по фактическому состоянию реализации:

- `simulation` владеет typed traits, canonical relationship aggregates, expiring emotions, explicit social context и atomic deterministic interaction transition;
- relationship state bounded capacity — `4_096` пар с deterministic eviction;
- duplicate input dedup ограничен TTL `60 секунд` и capacity `4_096` в active input window;
- invalid actor/target, self-interaction, stale tick и unavailable lot возвращают typed failure без domain mutation;
- headless scenario демонстрирует greet/help/insult и сохраняет replay evidence.

Evidence:

- `cargo fmt --all -- --check` — passed;
- `cargo clippy --workspace --all-targets -- -D warnings` — passed;
- `cargo test --workspace` — 51 unit-тест и doc-tests passed;
- `cargo run -p replatform-app --bin replatform-headless` — passed;
- replay hash: `7170481180526127122`.

Непроверенные и отложенные поверхности:

- persistence, migrations, serialization и TASK-007 replay/idempotency contract не входят в scope;
- autonomy пока не выбирает social interaction автоматически, app/headless остаётся сценарием-оркестратором;
- GUI/presentation runtime и production asset residency не проверялись;
- `SocialContext::lot_id` валидируется относительно `SimulationContext::sim_lots`; проверка полного district topology остаётся responsibility следующего world/navigation integration scope.

Residual risk: capacity eviction intentionally bounds active social memory, поэтому старый `InteractionId` после вытеснения может быть повторно принят; persistence-grade dedup требует отдельного TASK-007 protocol.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-14 | Зафиксированы current social state, ownership, typed interaction contract, deterministic conflicts, bounded aggregates, options, acceptance criteria, verification plan и Scope Ledger |
| impl | - [x] | completed | 2026-08-14 | Добавлены bounded relationship eviction, history/emotion/context/seed modifiers, явная TTL+capacity dedup window и trait normalization; `cargo fmt --all -- --check` и `cargo check --workspace` прошли |
| test | - [x] | completed | 2026-08-15 | Добавлены 3 regression-теста; `cargo fmt --all -- --check`, `cargo test --workspace` прошли: 51 unit-тест и doc-tests; headless runtime успешен, replay hash `7170481180526127122` |
| review | - [x] | completed | 2026-08-15 | Повторный review пройден без новых findings; bounded state, complete deterministic outcome inputs, dedup window и trait normalization подтверждены тестами |
| quality | - [x] | completed | 2026-08-15 | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` и headless smoke-run прошли; 51 unit-тест, doc-tests и replay hash `7170481180526127122` подтверждены |
| docs | - [x] | completed | 2026-08-15 | Зафиксированы scope, implementation contract, evidence, unverified surfaces и residual risk; repository map и roadmap синхронизированы |
| done | - [x] | completed | 2026-08-15 | TASK-006 закрыт после spec, impl, test, review, quality и docs; residual risks переданы в TASK-007/world-navigation integration |
