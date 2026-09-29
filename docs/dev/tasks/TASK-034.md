---
id: TASK-034
title: "Autonomous Relationship Progression"
status: done
current_step: done
step_status: completed
updated: 2026-08-24
---

# Цель

Добавить ограниченную deterministic policy для знакомства и изменения существующих social relationships через canonical social owner.

# Проверенный baseline и ownership

- `SimulationContext.relationships` в `crates/simulation/src/social.rs` — единственный mutable bounded symmetric graph owner; `RelationshipKey` канонизирует unordered non-self pair.
- `RelationshipState` хранит `affinity`, `trust`, `respect`, `tension`, `interaction_count` и `last_interaction`; disposition уже вычисляется deterministic named thresholds.
- `apply_social_interaction` — единственная canonical mutation boundary: валидирует actor/target/context/lot, использует seeded RNG, обновляет relationship/emotions и deduplicates bounded `InteractionId`.
- `autonomy::Planner` возвращает read-only `SocialInteractionIntent` в stable SimId order; он не мутирует social state.
- `app::InteractionCoordinator` владеет только transient participant claims/retries/navigation и делегирует эффекты в simulation. Текущий autonomous path поддерживает локальный `Greet`; остальные interaction kinds остаются direct-domain API.
- `PopulationEventKind::Deferred { domain: Social }` сейчас завершается typed `UnsupportedTransition`; generic policy adapter не генерирует social decisions и default policy stages disabled.
- Save/compaction сохраняют canonical relationships/emotions и RNG continuation, но transient coordinator claims, reservations и active movement не являются persisted social policy state.

Эти факты не доказывают autonomous relationship progression, production fairness, full-pair scalability или GUI authority.

# Target contract

- Stable canonical pair ordering, bounded candidate/pair search and explicit named policy budgets.
- Первый supported autonomous slice — local `Greet`: `Unknown` pair может стать acquaintance (`Neutral`), а существующая non-hostile pair получает bounded positive progression через существующие Greet deltas. Cross-lot travel и autonomous conflict/weakening остаются typed unsupported, поскольку текущий coordinator не владеет этими путями.
- Нет automatic marriage, divorce, jealousy, adoption, family inference, directed reputation или новой relationship system.
- Social mutation происходит только через `InteractionCoordinator` → `apply_social_interaction`; policy не пишет `relationships`, `emotions`, `social_need`, reservations или positions напрямую.
- Canonical pair eligible не чаще одного раза за configured cooldown window; повторная policy evaluation/retry не создаёт duplicate edge или duplicate successful effect.
- Active/NearBackground eligibility, historical exclusion, candidate ordering, per-step candidate/pair budgets и no-target/unsupported outcomes deterministic и explicit.
- Equal initial canonical state + seed + policy configuration дают equal ordered decisions, social state and bounded trace; GUI остаётся projection-only.

# Scope Ledger

| Seam | Owner | Decision | Evidence |
| --- | --- | --- | --- |
| pair policy | app/autonomy policy seam | один concrete bounded deterministic policy; generic registry не добавлять | candidate/pair/cooldown contract |
| relationship graph | `simulation::social` | сохранить sole mutable owner | `apply_social_interaction` transition boundary |
| movement/interaction | existing navigation/coordinator | reuse local Greet; typed unsupported для cross-lot/non-Greet autonomous paths | no duplicate claims/route owner |
| persistence | persistence/replay | no new policy state/schema in first slice; preserve canonical graph/emotion/RNG state | populated graph continuation boundary |
| presentation | `presentation` | projection only | no GUI scheduler/mutation |
| scale/concurrency | existing runtime/storage contracts | bounded fixture only; no fairness/SLA/lock claims | explicit residual disposition |

# Out of scope

Romance simulation, marriage/divorce, jealousy, adoption, autonomous hostile/weakening actions, non-local social travel, full social-needs redesign, historical full scans, fairness guarantees, multiplayer/concurrent policy execution and GUI gameplay authority.

# Dependencies

TASK-032, TASK-015, TASK-016, TASK-023.

# Acceptance

- Explicit enabled bounded fixture produces at least one deterministic local acquaintance/progression through `Planner`/policy → `InteractionCoordinator` → `apply_social_interaction`.
- Equal initial state, seed and policy configuration produce equal pair decisions, relationship/emotion/social-need state and bounded trace; repeated equal-seed execution is equal.
- Candidate scan, pair decisions and retries are bounded; historical/background-ineligible Sims are excluded and no full historical pair matrix is built.
- A pair inside cooldown, duplicate/replayed interaction or retry does not create a second relationship edge/effect; no stale coordinator claims or reservations remain after success/failure.
- Save/load preserves canonical relationship, emotion, social-need and RNG state; transient claims/reservations remain explicitly non-persisted. No new schema/version is added without a separate compatibility decision.
- Unsupported cross-lot, non-Greet autonomous and hostile/weakening paths return typed/no-op outcomes and do not mutate canonical social state.

# Verification plan

- `spec`: inspect social owner, planner/coordinator, scheduler, persistence and presentation boundaries; decide supported interaction kind and explicit bounds.
- `impl`: add only the concrete bounded policy and app/runtime fixture wiring; preserve local Greet coordinator and canonical social owner.
- `test`: focused tests for stable pair/candidate order, active/historical filtering, cooldown/idempotency, typed unsupported/no-target outcomes, no-mutation failures, coordinator cleanup, equal-seed execution and save/load canonical continuation.
- App/headless smoke: explicit opt-in enabled social fixture; default runtime remains unchanged; compare canonical social snapshot and trace across repeated runs.
- `quality`: fmt, Clippy, workspace tests/doc-tests, default headless and enabled social smoke. Do not claim production SLA, GUI authority, fairness, concurrency or platform guarantees.
- `review`: verify one graph owner, no direct policy mutation, bounded scans, no unsupported transition inference and no second navigation/coordinator owner.

# Open decisions before impl

- Whether first autonomous positive progression uses only repeated `Greet` (recommended, preserving TASK-016 scope) or adds `Compliment`/`Help` to the coordinator; default is to keep non-Greet autonomous paths typed unsupported.
- Exact candidate budget, pair budget and cooldown constant; they must be named task-local bounds and fit existing interaction dedup window.
- Whether decisions are generated in explicit Autonomy phase or an app-owned opt-in fixture over the existing coordinator; production default remains disabled until separately approved.
- Whether replay needs a new social-policy event vocabulary; default is to use existing bounded trace/canonical social snapshot and avoid schema/version changes.

# Spec decisions

- Use one concrete app/autonomy policy seam, not a generic social-policy registry or a second graph owner.
- Start with local Greet acquaintance/positive progression. Autonomous conflict, weakening, cross-lot travel and non-Greet actions remain typed unsupported until a separate interaction-policy decision.
- Reuse planner read APIs, coordinator claims/retry/cleanup, navigation and `apply_social_interaction`; no direct relationship/emotion mutation from policy.
- Keep policy stateless and configuration-only in the first slice. Cooldown derives from canonical `last_interaction`; no new persisted queue or provenance field is added.
- Keep default runtime disabled and expose enabled behavior only through an explicit bounded fixture/opt-in smoke until product activation is approved.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-24 | Verified canonical social owner, planner/coordinator seams, local Greet limitation, deferred social population events and persistence boundaries. Accepted bounded local acquaintance/positive progression with deterministic pair/candidate/cooldown limits and explicit unsupported hostile/non-Greet/cross-lot paths; rejected a second graph owner, direct policy mutation, family inference, GUI authority and schema expansion. Product code/tests unchanged; impl awaits explicit transition |
| impl | - [x] | completed | 2026-08-24 | Corrective implementation: replaced per-target full-population lookup with one bounded prefix/busy-set construction; target selection is now bounded by configured candidate budget. `cargo fmt --all -- --check` and `cargo check --workspace --all-targets` passed; repeat tests required |
| test | - [x] | completed | 2026-08-24 | Focused `cargo test -p replatform-app relationship_policy` прошёл 4/4; relationship smoke `--relationship-risk` прошёл: candidates=2, pairs=1, started=1, completed=1, relationships=1. `cargo test --workspace` прошёл: app 10, performance 4, persistence 56, simulation 100, остальные crates/integration/doc-tests без failures |
| review | - [x] | completed | 2026-08-24 | Repeat review approved: bounded prefix and precomputed busy-set remove full population lookup from target selection; SimId ordering, eligibility-before-budget, canonical pair deduplication and cleanup evidence are covered by implementation/tests. No new findings |
| quality | - [x] | completed | 2026-08-24 | `cargo fmt --all -- --check` и `cargo clippy --workspace --all-targets --all-features -- -D warnings` прошли. `cargo test --workspace` прошёл: app 10, performance 4, persistence 56, simulation 100, остальные crates/integration/doc-tests без failures. Default headless smoke прошёл: tick `1728015`, replay hash `4934821821064291360`, digest `14215940978179961719`; enabled `--relationship-risk` smoke: candidates=2, pairs=1, started=1, completed=1, relationships=1; performance smoke `16/16/64`, 10 years, 20 ticks, 0 invariant violations |
| docs | - [x] | completed | 2026-08-24 | Final result, exact quality/smoke evidence, changed files, supported host and residual risk disposition зафиксированы ниже; roadmap и PROJECT_MAP синхронизированы |
| done | - [x] | completed | 2026-08-24 | TASK-034 закрыта после полного workflow `spec → impl → test → review → quality → docs → done`. Bounded local relationship progression, canonical owner delegation, cooldown/deduplication, eligibility/order bounds, cleanup evidence, quality workflow и residual disposition завершены |

## Review history

`CHANGES REQUESTED`.

1. **P1 — bounded target scan still performs an unbounded population lookup.** The candidate prefix is bounded to `max_candidates`, but `select_local_target` performs `world.sims.iter().find(...)` for every candidate to inspect action status (`crates/app/src/relationship_policy.rs:163-185`). With a large `WorldState.sims`, one policy step therefore scans up to `max_candidates × world.sims.len()` entries and can traverse historical/irrelevant population despite the bounded policy contract. Required: carry the bounded candidate records/indices into target selection, or introduce an owner-side bounded lookup that does not scan the full population per candidate; add a regression/measurement proving work is capped by the configured candidate budget.

Eligibility-before-budget, canonical pair deduplication, bounded-prefix SimId ordering and coordinator/reservation/movement cleanup evidence are covered by the corrective tests. No code changes were made during review.

## Review findings

`CHANGES REQUESTED`.

1. **P1 — policy bypasses the declared Planner/eligibility boundary.** `advance_autonomous_relationship_policy` implements a second target-selection algorithm in `select_local_target` and never calls `Planner` or checks actor social need before consuming `pairs_considered` (`crates/app/src/relationship_policy.rs:63-107,154-177`). For an active Sim with satisfied social need, the policy still selects a pair, increments the pair budget and only then receives `InteractionFailure::SocialNeedSatisfied` from the coordinator. A bounded step can therefore spend its entire pair budget on ineligible actors and starve eligible actors; policy and planner can also diverge. Required: reuse a bounded Planner/read-only eligibility boundary or replicate all eligibility invariants before pair-budget accounting, with a regression proving satisfied actors do not consume budget.

2. **P1 — stable ordering is not guaranteed by the policy.** Candidate actors and the bounded target prefix use `world.sims.iter().take(...)` (`crates/app/src/relationship_policy.rs:63-70,161-176`) rather than an explicit SimId-ordered bounded list. If canonical `WorldState.sims` order is not already an invariant, equal Sims represented in a different vector order can select different actors/targets and consume different pair budgets. Required: establish and enforce stable SimId ordering within the bounded scan, or document and validate the vector-order invariant at the owning boundary.

3. **P2 — coordinator cleanup is not evidenced through the policy path.** The fixture drops `InteractionCoordinator` and `ReservationTable` before returning (`crates/app/src/relationship_policy.rs:134-151`), and the smoke/tests assert only final relationship counts. They do not assert `coordinator.is_active() == false`, empty reservations or no movement after policy success/failure. Existing coordinator tests do not prove this policy caller handles the cleanup boundary. Required: retain/observe cleanup state in the fixture or add a policy-level regression for success and bounded failure cleanup.

No code changes were made during review. Corrective `impl` was required, followed by this repeat `test` and another `review`.

## Repeat review result

`APPROVED`. The bounded target selection now consumes only the configured prefix and precomputed busy-set; no nested full `world.sims` lookup remains. Corrective test evidence and enabled smoke pass. Residuals remain the explicitly scoped local-Greet-only behavior, default-disabled activation, production-scale SLA/fairness, GUI authority and concurrency/platform guarantees.

## Final result

TASK-034 implements the approved bounded autonomous relationship slice:

- A stateless app-owned policy selects active, social-need-eligible Sims from a bounded, `SimId`-ordered prefix and deduplicates canonical pairs per step.
- Local same-lot `Greet` decisions delegate through the existing `InteractionCoordinator` to canonical `simulation::social::apply_social_interaction`; policy does not own or directly mutate the graph.
- Cooldown, candidate/pair budgets, disabled-default behavior and coordinator/reservation/movement cleanup are observable and tested.
- An explicit `replatform-headless --relationship-risk` smoke exercises the enabled path; ordinary headless remains unchanged.

## Final evidence

Executed on `Darwin 25.3.0 arm64`:

- `cargo fmt --all -- --check` — passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed.
- Focused `cargo test -p replatform-app relationship_policy` — 4/4 passed.
- `cargo test --workspace` — passed; app 10, performance 4, persistence 56, simulation 100, all other crate/integration/doc-tests passed.
- `cargo run -p replatform-app --bin replatform-headless -- --relationship-risk` — passed: candidates=2, pairs=1, started=1, completed=1, relationships=1.
- Default headless smoke — passed: tick `1728015`, replay hash `4934821821064291360`, replay digest `14215940978179961719`.
- Bounded performance smoke `--active 16 --near-background 16 --background 64 --years 10 --ticks 20 --assert` — passed with zero invariant violations.

## Changed files

- `crates/app/src/relationship_policy.rs` — bounded policy, cooldown, canonical pair deduplication, fixture and cleanup report.
- `crates/app/src/lib.rs` — module and public exports.
- `crates/app/src/bin/headless.rs` — explicit `--relationship-risk` opt-in smoke.
- `crates/app/src/test_modules/relationship_policy.rs` — deterministic, disabled, cooldown, eligibility and cleanup regressions.
- `docs/dev/tasks/TASK-034.md`, `docs/dev/roadmap.md`, `docs/PROJECT_MAP.md` — workflow, evidence and residual disposition.

## Residual risk disposition

- Autonomous behavior is intentionally limited to local same-lot `Greet`; non-Greet actions, hostile/weakening transitions and cross-lot travel remain typed/out of scope.
- Default production activation remains disabled pending a separate product/runtime decision.
- The fixture and performance smoke do not establish production SLA, fairness/starvation guarantees or memory/wall-clock limits for large populations.
- GUI gameplay authority, concurrent policy execution, distributed coordination and platform/deployment guarantees remain out of scope.
- Repository Git metadata is unavailable in this workspace; no Git diff/status evidence is claimed.
