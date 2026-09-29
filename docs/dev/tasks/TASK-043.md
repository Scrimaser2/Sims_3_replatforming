---
id: TASK-043
title: "Generational Autonomous Continuation"
status: done
current_step: done
step_status: completed
updated: 2026-09-28
---

# Цель

Доказать, что newborn, созданный autonomous birth path, естественно проходит lifecycle stages и становится обычным consumer career/social/household policies без special-case identity.

# Основание и verified baseline

- `TASK-020/021/036` владеют lifecycle, genealogy, fresh `SimId` и BirthRequest → population → lifecycle/genealogy mutation.
- `advance_lifecycle` вычисляет stage из canonical birth tick/policy; current century fixture создаёт одного newborn, но не доказывает его дальнейшее участие.
- Career, relationship, household и birth policies имеют отдельные owners/configs и default-disabled boundaries.

# Target contract

- Новое поколение сохраняет stable identity, genealogy, household membership и lifecycle invariants после save/restore/compaction.
- При достижении explicit eligible stage newborn может проходить существующие policy consumers через обычные bounded paths; отдельной newborn ветки mutation не появляется.
- Birth/career/relationship/household transitions остаются explicit policy values, deterministic и commit-time validated.
- Long-running fixture измеряет population by stage, genealogy depth/edges, policy transitions и deferred/failed outcomes, но не задаёт искусственное число births.

# Spec decisions

1. **One causal newborn path.** The opt-in fixture must obtain a positive parent relationship through existing social progression, queue one existing autonomous `BirthRequest`, commit it through population/genealogy/lifecycle owners and carry parent-interaction, birth-event, child and downstream provenance in one report. A child or positive relationship must not be pre-seeded as the claimed causal precondition.
2. **Canonical age handoff.** The newborn is registered with its real birth tick, remains in the source household and starts at the lifecycle policy's canonical stage. The fixture advances game time and calls `advance_lifecycle`; downstream participation is counted only after the record is canonically `LifeStage::Adult`.
3. **Ordinary consumers, bounded slice.** After the adult handoff, the same child is observed through existing Career, Relationship and Household policy owners where deterministic preconditions are available: no newborn-specific mutation branch, manual candidate-list insertion or duplicate lifecycle/genealogy owner. The fixture may prepare bounded existing owner state (for example work definitions, lot/position and policy budgets), but may not directly mutate the child's relationship, career, household transition or genealogy as a substitute for the policy path.
4. **Lifecycle semantics are not silently broadened.** Birth's existing Adult eligibility remains authoritative. Career/Relationship/Household currently do not share one universal lifecycle gate, so this task claims participation after the Adult handoff only; pre-adult suppression across all consumers is an explicit open/residual decision, not an inferred guarantee.
5. **Continuation boundary.** Compare equal-seed continuous execution with save/restore and compact/materialize continuation at a pre-adult checkpoint and at the downstream checkpoint. Compare child identity, lifecycle record/stage, parent edges, household/home, policy requests/outcomes, provenance and invariant state; no new schema version is required unless an implementation change makes it necessary.
6. **Opt-in only.** Add an explicit bounded headless/test fixture activation. Default scheduler/headless behavior and disabled autonomous stages remain unchanged.

# Scope / out of scope

В scope: lifecycle-enabled opt-in fixture, newborn continuation, age-stage handoff, canonical provenance и persistence/replay evidence.

Вне scope: pregnancy, fertility randomness, genetics, adoption, full family law, death policy implementation и demographic controller.

# Architecture / ownership decision

- `simulation::policy`/population owns autonomous BirthRequest planning, event identity, queueing, apply-time validation and typed failure.
- `simulation::genealogy` owns parent-child edge validation and atomic parent-aware birth delegation to lifecycle.
- `simulation::lifecycle` owns birth records, stage calculation, stage advancement, historical death identity and lifecycle validation.
- Existing career, relationship and household modules remain their own policy/transition owners; app owns only fixture orchestration, bounded configuration and provenance aggregation.
- Persistence owns save/compaction validation and continuation; the task must reuse additive/default-compatible boundaries and must not create a parallel child registry.

No new shared trait, synchronization primitive, dependency or cross-crate controller is justified by this slice. An ADR is not required; the durable decision is local to this task and follows existing owners.

# Verified current behavior and gaps

- `build_autonomous_birth_requests` already requires canonical Sim order, live `LifeStage::Adult` parents, positive same-household relationship, bounded pair/birth budgets and cooldown state; `process_due_events` delegates birth to population/genealogy/lifecycle owners.
- `register_birth_with_parents` validates parent endpoints, duplicate/self/cycle/capacity conditions before `register_birth`; lifecycle rejects future birth ticks, duplicate identities, unknown households and capacity overflow, then derives the initial stage from the canonical birth tick.
- `advance_lifecycle` derives stage from `LifeStagePolicy` and current `world.time`; save/compaction validation already checks lifecycle/genealogy references and stage/tick-related state.
- Existing `run_autonomous_birth_risk_scenario` is an explicit birth smoke but seeds adult lifecycle records and a positive relationship; it does not prove causal social progression or newborn downstream continuation and is not sufficient evidence for TASK-043.
- Career excludes dead Sims but does not currently enforce `LifeStage::Adult`; relationship and household policies similarly have no shared lifecycle-stage gate. This is recorded as an explicit boundary rather than silently changed in spec.

# Scope Ledger

| Surface | Canonical owner | Supported TASK-043 contract | Evidence | Explicit non-claim |
| --- | --- | --- | --- | --- |
| Parent relationship | app relationship policy + simulation social state | causal positive same-household interaction before BirthRequest | interaction ID, disposition transition, deterministic equal-seed report | no fertility/genetics or partnership law |
| Birth request/commit | simulation policy + population/genealogy/lifecycle | one bounded BirthRequest, fresh collision-safe child ID, atomic apply and typed rejection | request/event IDs, parent edges, child lifecycle record, no partial failure | no arbitrary population controller or repeated fertility |
| Age handoff | simulation lifecycle | canonical newborn → Adult transition at configured tick | stage before/after, tick, lifecycle validation | no death policy or universal pre-adult gate |
| Downstream consumers | existing career/relationship/household owners | adult child can enter ordinary bounded policy paths without special-case identity | career/interaction/household provenance and state deltas | no new semantics for unsupported pre-adult actions |
| Persistence/continuation | persistence save/compaction + replay | pre/post-handoff save/restore and compact/materialize equality | child ID, genealogy, lifecycle, household/home, policy ledger equality | no schema migration unless required by implementation |
| Runtime boundary | app/headless fixture | explicit bounded `--generational-risk`; default remains disabled | deterministic smoke and invariant report | no production-scale/SLA claim |

# Ownership и зависимости

Lifecycle/genealogy/population остаются в `simulation`; app только orchestrates explicit policies. Dependencies: TASK-020, TASK-021, TASK-036, TASK-041, TASK-042.

# Acceptance / verification

- Equal-seed repeated run и continuous/save-load continuation дают равный newborn lifecycle/genealogy и downstream participation.
- Child/newborn не требует ручного добавления в policy candidate lists; bounded ordering/queue/capacity checks проходят.
- Dangling references, invalid stage/tick, duplicate identity и stale requests typed-reject без partial mutation.
- Default runtime remains disabled and full quality/smoke evidence is recorded.
- The claimed newborn is created by the autonomous BirthRequest path from the causal parent relationship, not inserted directly into `WorldState` as a finished child.
- The child appears in canonical Sim ordering and policy candidate scans naturally; no policy-specific child registration/list is added.
- Adult handoff is observable before downstream participation; all applied/failed/deferred outcomes retain typed provenance and no partial mutation.
- Equal-seed, save/restore and compact/materialize continuation preserve child identity, genealogy, lifecycle, household/home and downstream policy outcomes.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-25 | Verified birth → genealogy/lifecycle ownership, canonical Adult handoff, downstream policy gaps, persistence continuation and default-disabled boundaries. Selected one causal opt-in newborn path with bounded adult-stage Career/Relationship/Household participation, typed no-mutation failures, provenance and save/compaction continuation; pre-adult universal gating, fertility/genetics, death and demographic balancing remain explicit non-claims. Product code/tests unchanged; next explicit transition is impl |
| impl | - [x] | completed | 2026-08-25 | Added public `continue_autonomous_generational_to_downstream_checkpoint` before Household commit; full runner now composes downstream checkpoint continuation with canonical Household processing. Exported the boundary from app API. `cargo fmt --all` and `cargo check --workspace --all-targets` passed; tests remain deferred |
| test | - [x] | completed | 2026-08-25 | Focused `cargo test -p replatform-app generational` passes 5/5, including pre-Adult save/restore, pre-Adult compact/materialize and downstream compact/materialize continuation before Household commit. Headless `--generational-risk` passes; `cargo test --workspace` passes all workspace tests/doc-tests: app 32, performance 6, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3 and integration without failures. Compaction intentionally drops historical social interaction entries; assertions compare meaningful continuation state and final canonical Household outcomes |
| review | - [x] | completed | 2026-08-25 | APPROVED. Pre-Adult save/restore and compact/materialize continuation now pass; downstream checkpoint is materialized after Adult/Career/social progress and both continuous/restored branches complete canonical Household commit with equal semantic state and report. Previous P1 findings are resolved. Next explicit stage is quality |

## Review findings — 2026-08-25

1. **P1 — pre-adult continuation is not exercised.** `crates/app/src/test_modules/generational.rs:27-39` snapshots only the final post-household state and restores it without advancing continuous and restored branches through the Adult/downstream path. The task contract requires save/restore and compact/materialize continuation at a pre-adult checkpoint with equal child lifecycle, genealogy, policy and downstream outcomes. Required: expose or structure the fixture so the test checkpoints after BirthRequest commit while the child is still `Newborn`, restore/compact that state, then advance both branches through Adult and downstream consumers and compare final state/provenance.

2. **P1 — household participation is reported before canonical apply.** `crates/app/src/generational.rs:287-292` records `household_report.queued_event` and ignores the `process_due_events` result; `population_valid` can remain true even when the event is terminally failed. The headless assertion at `crates/app/src/bin/headless.rs:820-825` likewise proves only that an event was queued. Required: assert the processing report applied exactly one event, no failure was recorded, and the continued child is present in destination household/home after commit; report applied provenance rather than queue provenance alone.

3. **P1 — compaction and downstream checkpoint continuation are still untested.** `crates/app/src/test_modules/generational.rs:35-55` now compares continuous and restored branches from a pre-Adult checkpoint, but only through `encode`/`restore`; it does not call `compact`/`materialize_compacted`, and it does not checkpoint after Adult/downstream progress as required by the target contract. Required: materialize a compacted pre-Adult (and downstream) checkpoint, continue both branches, and compare child lifecycle/genealogy, household/home, policy ledger, provenance and invariant state.

4. **P1 — downstream checkpoint continuation remains untested.** The new compact/materialize regression covers only the pre-Adult checkpoint. The continuation API is still exercised as one uninterrupted call through Adult, Career, social and Household; no test materializes or restores a checkpoint after downstream progress and then compares the remaining canonical transition/provenance. The target contract explicitly requires both pre-handoff and downstream checkpoint boundaries. Required: expose/use a downstream checkpoint boundary before the final Household commit, then compare compacted/restored and continuous completion.
| quality | - [x] | completed | 2026-08-25 | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets` and `cargo clippy --workspace --all-targets -- -D warnings` pass. `cargo test --workspace` passes all suites/doc-tests (app 32, performance 6, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3, integrations). Default headless smoke passes with Tick 1728015 and Replay digest 3058953503623088730; `--generational-risk` passes with child SimId(3), Adult handoff, downstream InteractionId(706), applied household events 1 and 2 genealogy edges. Residual production-scale, GUI, concurrency, cross-lot and broader gameplay balance remain non-claims |
| docs | - [x] | completed | 2026-08-25 | Recorded causal newborn → Adult → ordinary downstream consumer result, pre-Adult and downstream save/restore plus compact/materialize evidence, canonical applied Household outcome, quality commands/results and residual non-claims. Production-scale, GUI, concurrency, cross-lot navigation and broader gameplay balance remain unverified/deferred |
| done | - [x] | completed | 2026-08-25 | TASK-043 закрыта. Полный workflow `spec → impl → test → review → quality → docs → done` завершён. Causal generational continuation, canonical Adult handoff, downstream policy participation, applied Household provenance и save/compaction continuation quality-verified; production-scale, GUI, concurrency, cross-lot navigation и broader gameplay balance остаются residual/unverified boundaries |
