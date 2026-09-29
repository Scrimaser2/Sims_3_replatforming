---
id: TASK-051
title: "Generational Cross-Lot Navigation Evidence"
status: done
current_step: done
step_status: completed
updated: 2026-08-26
---

# Цель

Проверить один bounded cross-lot generational social continuation через existing routes, leases, reservations and coordinator cleanup semantics.

Dependencies: TASK-043, TASK-047.

## Verified current behavior

- `crates/navigation/src/macro_routes.rs` owns deterministic `MacroRouteRequest`/`MacroRoutePlan`, loaded-region checks, bounded search and `MacroRouteLease`/`MacroMovement`; a movement lease retains interest in every required region and releases it on completion or drop.
- `crates/navigation/src/movement.rs` owns cell-level `RouteRequest`, reservations and replan/interrupt behavior. It is distinct from macro traversal and must not be treated as cross-lot evidence by itself.
- `crates/app/src/interaction.rs` owns the existing social coordinator. Participant validation requires actor and target to have the same `context.sim_lots` entry; the coordinator then performs local route/reservation work and applies the existing social effect only after arrival.
- `crates/app/src/generational.rs` currently keeps the bounded generational fixture in `LotId(2)` and does not invoke macro navigation. TASK-043 continuation and TASK-050 writer evidence therefore do not prove cross-lot behavior.
- `StreamingState` requires regions to be loaded before macro route search and uses interest/lease counts for residency protection. Existing tests cover deterministic two-lot routing, region-unavailable rejection, lease acquisition and movement release, but not a generational continuation or social completion across lots.

## Task-local contract

Implement one opt-in, bounded app-owned cross-lot generational characterization without changing the default runtime or making `InteractionCoordinator` accept a mismatched-lot social request.

Positive path:

1. Build a deterministic two-region/two-lot topology with an open macro link and load the required regions.
2. Start from a TASK-043-shaped generational checkpoint or an equivalent bounded child/parent fixture with explicit lifecycle/genealogy provenance; place the interaction actor and target on different lots.
3. Find and lease the macro route, move the actor across the lot boundary at bounded ticks, and prove intermediate/final `sim_lots`, required-region residency and lease cleanup.
4. Once both participants share the destination lot, invoke the existing `InteractionCoordinator` and existing local social effect path. Record the completed interaction, causal provenance and valid population/generational state.
5. Compare equal-seed runs and a save/restore or compact/materialize continuation at a declared checkpoint; compare semantic state, route outcome, interaction outcome and cleanup, excluding only intentionally branch-specific telemetry.

Negative and recovery paths:

- unloaded required region returns typed `RegionUnavailable` without changing the actor lot or leaking interest/leases;
- closed or absent macro link returns typed no-route evidence without movement or social mutation;
- malformed/stale macro plan releases acquired interest and returns typed `InvalidRoute` without changing canonical location;
- interruption/drop before arrival releases all macro leases and does not apply social effects;
- local interaction remains rejected while lots differ and remains bounded/clean after arrival failure, participant movement or reservation loss.

## Ownership and non-claims

- `navigation` remains the owner of macro topology, route search, region interest and macro movement; `simulation` remains the owner of canonical `sim_lots`, positions, lifecycle, genealogy and social effects; `app` owns only fixture orchestration/reporting.
- Do not add a cross-lot social effect shortcut, move topology ownership into app, persist transient leases/reservations, or claim a general streaming/route planner redesign.
- Do not claim arbitrary multi-region scale, dynamic topology freshness, concurrent navigation, GUI rendering, network/online travel, production latency/memory SLAs or broader gameplay balance.
- Existing local interaction semantics remain unchanged: cross-lot is a navigation-to-common-lot characterization, not permission for direct cross-lot interaction.

## Scope Ledger

| Surface | In scope | Evidence required | Explicitly out of scope |
| --- | --- | --- | --- |
| Cross-lot route | One deterministic two-region route | route plan, required regions, bounded movement and final lot | arbitrary graph scale and dynamic routing |
| Residency/leases | acquire, retain during movement, release on success/failure/drop | region loaded/lease counts and no leak | streaming cache SLA and eviction policy redesign |
| Generational continuation | one bounded child/parent-shaped checkpoint with provenance | equal-seed and checkpoint continuation comparison | population-scale genealogy or full lifecycle simulation |
| Social interaction | existing local coordinator after common-lot arrival | completed/failed interaction and no direct cross-lot apply | new interaction protocol or cross-lot social semantics |
| Negative behavior | unloaded/closed/malformed/interrupted paths | typed failure and no-mutation/cleanup assertions | fault injection for every platform/runtime |

## Implementation boundaries

- Product code changes, if required, belong in named app/navigation modules; keep `lib.rs` as facade and preserve public/serialized contracts.
- Tests belong beside the owning navigation/app modules; cross-module continuation belongs in app integration tests. Do not mix this task with TASK-050 writer evidence or broad TASK-043 refactoring.
- The report must be versioned and provenance-bearing, distinguish `Verified`, `TypedUnsupported`/`Deferred` and `Unavailable`, and expose enough route/lease/continuation state to prevent a local same-lot result from being mistaken for cross-lot evidence.

## Verification plan

- Focused navigation tests for positive route/lease/movement, unloaded-region/closed-link/malformed-plan failures and cleanup.
- Focused app tests for the bounded generational cross-lot report, equal-seed determinism, post-arrival local interaction and checkpoint continuation.
- Opt-in headless smoke with explicit route, region, lease, arrival, interaction and no-leak fields; default headless behavior must remain unchanged.
- Full repository quality workflow and explicit residual recording for platform, scale, dynamic topology, GUI and concurrency surfaces.

## Implementation — 2026-08-26

- Added `crates/app/src/cross_lot.rs` with a versioned `generational-cross-lot-v1` report and bounded app-owned fixture.
- The positive path reuses the TASK-043-shaped pre-Adult fixture, moves the child from `LotId(2)` to parent `SimId(1)` on `LotId(3)` through the existing two-region macro route/lease/movement APIs, then invokes the existing same-lot `InteractionCoordinator`.
- The report records route shape, generational provenance, arrival, local interaction completion, population validity and lease cleanup. It also characterizes unloaded-region, closed-link, malformed-plan, interruption/drop and direct cross-lot social rejection paths.
- Added opt-in headless `--cross-lot-navigation` output/assertion and app facade exports. Default runtime, navigation APIs, persistence schema and local interaction semantics remain unchanged.
- `cargo fmt --all -- --check` and `cargo check -p replatform-app --all-targets` pass. Tests remain deferred to the explicit test stage.

No product code or tests were changed during spec; implementation is complete and the next explicit transition is `test`.

## Test finding — 2026-08-26

- Navigation macro-route regression passes 1/1 and app library tests pass 41/41.
- `cargo run -p replatform-app --bin replatform-headless -- --cross-lot-navigation` reaches the cross-lot arrival, but exits non-zero because the local interaction returns `SocialNeedSatisfied`.
- Root cause is in fixture preparation: the population birth path initializes the new child with `social_need=1.0`, while `InteractionCoordinator` correctly rejects an actor at or above the social-intent threshold. Macro arrival evidence is therefore not enough to claim end-to-end generational social continuation.
- Corrective impl must establish an explicit post-arrival social-need precondition through an existing domain-owned API or narrow the contract; it must not bypass coordinator validation. Repeat test is required.

## Corrective implementation — 2026-08-26

- The opt-in fixture now sets the generated child to an explicit bounded social-need value below the existing `SOCIAL_NEED_INTENT_THRESHOLD` using the domain `Motive` constructor; no coordinator validation is bypassed.
- The direct cross-lot rejection probe now runs before macro movement, while the positive local interaction uses a separate coordinator after the actor reaches the target lot.
- `cargo fmt --all -- --check` and `cargo check -p replatform-app --all-targets` pass. Repeat tests remain deferred to the explicit `test` stage.

## Repeat test findings — 2026-08-26

- Navigation macro-route regression passes 1/1 and app library tests pass 41/41.
- Headless smoke reaches the expected cross-lot arrival and completes the local interaction; route, lease cleanup, unloaded-region, closed-link, interruption and direct cross-lot rejection fields are true.
- The report remains `TypedFailure` because `malformed_plan_rejected=false`: the fixture's supposed malformed plan has one lot and zero links, which satisfies the existing `links + 1 == lots` shape rule and is accepted.
- The report also shows `genealogy_edges=0`; the TASK-043-shaped pre-Adult report does not populate its summary's `genealogy_edges`, so the cross-lot report currently cannot claim explicit generational provenance from that field.
- Corrective impl must use a genuinely invalid macro plan and source/derive the provenance field from canonical context. Repeat test is required.

## Corrective implementation 2 — 2026-08-26

- The malformed-plan probe now uses two lots with zero links, which violates the existing macro-plan shape invariant and exercises typed `InvalidRoute` plus lease cleanup.
- Cross-lot report provenance now derives `genealogy_edges` from canonical `context.genealogy.edges`, rather than the pre-Adult summary field that is intentionally not populated at that boundary.
- `cargo fmt --all -- --check` and `cargo check -p replatform-app --all-targets` pass. Repeat test remains pending.

## Repeat test evidence — 2026-08-26

- Navigation macro-route regression passes 1/1; app library tests pass 41/41.
- `cargo run -p replatform-app --bin replatform-headless -- --cross-lot-navigation` exits 0 with `disposition=Verified`, `child=SimId(3)`, `genealogy_edges=2`, `route_found=true`, `route_lots=2`, `required_regions=2`, `actor_start=LotId(2)`, `actor_arrival=LotId(3)`, `target=LotId(3)`, `interaction_completed=true`, `population_valid=true`, `leases_released=true` and all five negative checks true.
- The report verifies macro traversal before existing same-lot social completion; it does not claim direct cross-lot interaction or broader topology/scale support. Review is the next explicit transition.

## Repeat test evidence 2 — 2026-08-26

- Navigation macro-route regression passes 1/1; app library tests pass 41/41.
- `cargo run -p replatform-app --bin replatform-headless -- --cross-lot-navigation` exits 0 with `disposition=Verified`, `genealogy_edges=2`, Lot2→Lot3 arrival, completed local interaction, valid population, released leases and all route/lease/negative flags true.
- Because `Verified` now requires equal-seed determinism and snapshot encode/decode/restore checkpoint equality, the successful disposition also verifies those comparisons and all negative no-mutation gates. No direct cross-lot social interaction is claimed.

## Repeat review findings 2 — 2026-08-26

1. **P1 — interruption probe leaves canonical actor location inconsistent with the report.** The probe sets the actor back to `Lot2` before starting/dropping a movement, but does not restore the post-arrival `Lot3` afterward. The report therefore records `actor_arrived_lot=Lot3` while the execution's final `context.sim_lots[child]` is `Lot2`.
2. **P2 — direct cross-lot rejection lacks explicit no-mutation evidence.** The typed `LotMismatch` result is recorded, but the report does not compare actor/target social state and canonical location before and after that rejected coordinator call.

Review disposition: **CHANGES REQUESTED**. Restore/isolate the interruption probe state and add direct-rejection no-mutation assertions, then repeat test and review. No code changes were made during review.

## Review findings — 2026-08-26

1. **P1 — checkpoint continuation and equal-seed determinism are absent.** The accepted task-local contract requires comparing equal-seed runs and a save/restore or compact/materialize checkpoint, but `cross_lot.rs` only runs one in-memory fixture and the report has no continuation/determinism fields. The headless `Verified` assertion can therefore pass without proving persistence-safe cross-lot generational continuation.
2. **P2 — negative no-mutation evidence is incomplete.** Unloaded-region and closed-link probes only match the typed route failure; malformed/interrupted probes only inspect lease counts. They do not assert canonical actor lot/position, social state/interaction absence, or unchanged topology/context after rejection. The report can claim all negative flags while omitting the no-mutation portions required by the contract.

Review disposition: **CHANGES REQUESTED**. Add bounded checkpoint/equal-seed evidence and explicit no-mutation assertions, then repeat test and review. No code changes were made during review.

## Corrective implementation 4 — 2026-08-26

- The interruption probe now establishes the actor at the route origin before capturing its no-mutation baseline; dropping the macro movement therefore tests cleanup without introducing an invalid origin transition.
- The persistence checkpoint, equal-seed comparison and negative no-mutation fields remain required for `Verified` disposition.
- `cargo fmt --all -- --check` and `cargo check -p replatform-app --all-targets` pass. Repeat test remains pending.

## Corrective implementation 3 — 2026-08-26

- Added a real pre-movement persistence checkpoint using `snapshot` → `encode` → `decode` → `restore`; the report now compares continuous, equal-seed and restored-checkpoint executions.
- Added explicit no-mutation checks for actor lot/position and social motive state, together with lease cleanup, across unloaded-region, closed-link, malformed-plan and interruption probes.
- The headless `Verified` disposition now requires equal-seed determinism and checkpoint continuation equality in addition to route, interaction, population and cleanup evidence.
- `cargo fmt --all` and `cargo check -p replatform-app --all-targets` pass. Repeat tests remain deferred.

## Corrective implementation 5 — 2026-08-26

- После interruption probe каноническая локация актёра восстанавливается в зафиксированный `actor_arrived_lot`, поэтому финальное состояние согласовано с отчётом.
- Direct cross-lot `LotMismatch` probe теперь сравнивает lot, position и social state до/после отклонённого вызова; отдельный `cross_lot_social_no_mutation` включён в `Verified` gate и headless evidence.
- `cargo fmt --all -- --check` и `cargo check -p replatform-app --all-targets` проходят; repeat test остаётся следующим явным этапом.

## Repeat test evidence 3 — 2026-08-26

- `cargo test -p replatform-navigation`: 18/18 passed.
- `cargo test -p replatform-app`: 41 library tests passed; app integration suites passed (6 daily-life, 1 durable-storage-crash, 11 sim-to-sim interactions), doc-tests passed.
- `cargo run -p replatform-app --bin replatform-headless -- --cross-lot-navigation` exits 0 with `disposition=Verified`, two genealogy edges, Lot2→Lot3 arrival, completed local interaction, valid population, released leases, all negative rejection/no-mutation fields true, `equal_seed_deterministic=true` and `checkpoint_continuation_matches=true`. Direct cross-lot rejection reports `cross_lot_social_no_mutation=true`.
- Следующий явный этап: `review`.

## Review findings 3 — 2026-08-26

1. **P1 — отсутствует focused app test для cross-lot report.** `cargo test -p replatform-app` не содержит теста, который напрямую вызывает `run_cross_lot_navigation_evidence` и проверяет его version/provenance, continuation и negative fields; текущая evidence опирается на один opt-in headless smoke.
2. **P2 — не покрыты cross-lot recovery-ветки local interaction.** Task contract отдельно требует bounded/clean behavior после arrival failure, participant movement и reservation loss. Реализация проверяет direct `LotMismatch` до travel и успешный local interaction после arrival, но не orchestrated cross-lot сценарии этих трёх failure paths; generic interaction tests не заменяют app-level evidence.

Review disposition: **CHANGES REQUESTED**. Add focused app report tests and bounded cross-lot local-interaction recovery probes, then repeat test and review.

## Corrective implementation 6 — 2026-08-26

- Cross-lot report now includes app-owned recovery evidence for local arrival failure, participant movement and reservation loss; each probe requires typed failure, inactive coordinator, released reservations/no movement and unchanged relationship state.
- The three probes run before the positive same-lot interaction and are included in the `Verified` disposition gate. Coordinator and navigation semantics remain unchanged; focused app tests remain deferred to the `test` stage.
- `cargo fmt --all -- --check` and `cargo check -p replatform-app --all-targets` pass. Repeat test is next.

## Repeat test evidence 4 — 2026-08-26

- `cargo test -p replatform-navigation`: 18/18 passed.
- `cargo test -p replatform-app`: 41 library tests, focused `cross_lot_navigation` integration test 1/1 and all existing app integration suites passed.
- `cargo run -p replatform-app --bin replatform-headless -- --cross-lot-navigation` exits 0 with `disposition=Verified`; route, arrival, interaction, checkpoint, lease, negative no-mutation and all three local recovery fields are true.
- Следующий явный этап: `review`.

## Review findings 4 — 2026-08-26

1. **P1 — local recovery probes do not prove full no-mutation state.** The three `local_*_recovered` booleans check typed cleanup (`coordinator`, reservations and movement) and unchanged relationships, but do not compare canonical social motives, applied interactions, lot or position before/after each failure. A hidden social or positional mutation could therefore still produce `Verified`.

Review disposition: **CHANGES REQUESTED**. Extend each local recovery probe with canonical social/interaction/location no-mutation comparisons, then repeat test and review.

## Corrective implementation 7 — 2026-08-26

- Каждый local recovery probe теперь сравнивает social motives, `applied_interactions`, canonical `sim_lots`, positions и relationships до/после typed failure.
- Cleanup assertions coordinator, reservations и movement сохранены; эти полные no-mutation checks остаются частью `Verified` gate.
- `cargo fmt --all -- --check` и `cargo check -p replatform-app --all-targets` pass. Repeat test is next.

## Test finding 5 — 2026-08-26

- `cargo test -p replatform-app` fails in `cross_lot_report_verifies_continuation_and_recovery_boundaries`: `local_participant_moved_recovered=false`.
- Причина локализована в probe baseline: итоговая позиция target сравнивается с исходной позицией до подготовки сценария, хотя для получения typed `ParticipantMoved` probe намеренно меняет target position. Corrective impl должен снимать baseline после подготовки каждого probe, до вызова coordinator.
- Navigation suite и headless smoke в этом chained запуске не выполнялись после остановки на failed app test. Повторный test обязателен.

## Corrective implementation 8 — 2026-08-26

- В `ParticipantMoved` probe baseline теперь снимается после успешного `coordinator.start` и непосредственно перед намеренным изменением позиции target; подготовительная позиционная мутация больше не считается нарушением no-mutation.
- `cargo fmt --all -- --check` и `cargo check -p replatform-app --all-targets` pass. Repeat test is next.

## Test finding 6 — 2026-08-26

- Повторный `cargo test -p replatform-app` снова остановился на `local_participant_moved_recovered=false`.
- Baseline был после `coordinator.start`, но всё ещё до intentional target move; проверяемый failure происходит в следующем `advance`. Corrective impl должен снимать baseline после move и непосредственно перед `advance`.
- Navigation/headless smoke не достигнуты из-за остановки chained запуска на failed focused test.

## Corrective implementation 9 — 2026-08-26

- Baseline participant-movement probe перенесён непосредственно после intentional target move и перед `coordinator.advance`, чтобы no-mutation сравнивалось относительно входного состояния именно failure-вызова.
- `cargo fmt --all -- --check` и `cargo check -p replatform-app --all-targets` pass. Repeat test is next.

## Repeat test evidence 5 — 2026-08-26

- `cargo test -p replatform-app`: 41 library tests, focused `cross_lot_navigation` integration test 1/1 and all existing app integration suites passed.
- `cargo run -p replatform-app --bin replatform-headless -- --cross-lot-navigation` exits 0 with `disposition=Verified`; route, arrival, interaction, checkpoint, lease cleanup, all negative no-mutation fields and local arrival-failure/participant-movement/reservation-loss recovery fields are true.
- Следующий явный этап: `review`.

## Repeat review — 2026-08-26

- **APPROVED.** Focused app integration evidence directly exercises the versioned report; local arrival-failure, participant-movement and reservation-loss probes now compare canonical social, interaction, lot, position and relationship state at the failure-call boundary and verify cleanup.
- The bounded two-region characterization remains correctly scoped. It does not claim direct cross-lot social semantics, arbitrary topology/scale, GUI, concurrency, production SLAs or broader gameplay balance.
- Следующий явный этап: `quality`.

## Quality evidence — 2026-08-26

- `cargo fmt --all -- --check` — pass.
- `cargo check --workspace --all-targets` — pass.
- `cargo clippy --workspace --all-targets -- -D warnings` — pass.
- `cargo test --workspace` — pass: app 41, performance 9, asset-adapter 3, autonomy 14, navigation 18, persistence 70, presentation 8, simulation 117, world 3; app integration suites 1 focused cross-lot, 6 daily-life, 1 durable-storage-crash and 11 sim-to-sim; doc-tests pass.
- Opt-in `cargo run -p replatform-app --bin replatform-headless -- --cross-lot-navigation` exits 0 with `generational-cross-lot-v1` / `TASK-051` / `Verified`; route, checkpoint, interaction, lease, negative no-mutation and three local recovery fields are true.
- Quality does not expand the bounded two-region characterization into production-scale, GUI, concurrency, dynamic-topology or broader gameplay guarantees. Следующий явный этап: `docs`.

## Documentation result — 2026-08-26

- Изменённые product/test artifacts: `crates/app/src/cross_lot.rs`, `crates/app/src/bin/headless.rs`, `crates/app/src/lib.rs`, `crates/app/tests/cross_lot_navigation.rs`.
- Добавлен versioned opt-in report `generational-cross-lot-v1` и headless flag `--cross-lot-navigation`; default runtime, coordinator semantics, navigation APIs и persistence schema не менялись.
- Зафиксировано evidence: bounded Lot2→Lot3 traversal across two loaded regions, genealogy provenance, same-lot social completion, snapshot encode/decode/restore continuation, equal-seed determinism, typed negative route failures, lease cleanup, direct cross-lot rejection and three local interaction recovery probes with full canonical no-mutation checks.
- Quality evidence: fmt/check, Clippy `-D warnings`, full workspace tests/doc-tests and opt-in smoke passed. Git metadata unavailable in this workspace (`git status --short` reports not a git repository).
- Residual risks remain explicit: arbitrary production scale and SLAs, GUI/runtime integration, concurrent navigation/writers, dynamic topology/streaming freshness, network/online travel, platform fault injection and broader gameplay balance/demographic semantics. Direct cross-lot social interaction is not implemented or claimed.
- `docs/PROJECT_MAP.md` and `docs/dev/roadmap.md` synchronized. Следующий явный этап: `done`.

## Done — 2026-08-26

- TASK-051 закрыта после полного workflow `spec → impl → test → review → quality → docs → done`.
- Bounded two-region generational cross-lot characterization approved and quality-verified; residual risks остаются явно переданными в дальнейшие workstreams.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-26 | Verified macro route/lease/movement ownership, same-lot social validation and generational fixture boundaries. Defined positive cross-lot arrival path, typed negative cleanup paths, Scope Ledger and explicit non-claims. Product code/tests unchanged; next explicit transition is impl |
| impl | - [x] | completed | 2026-08-26 | Added app-owned `generational-cross-lot-v1` report, bounded two-region actor traversal, local interaction after arrival, negative route/lease/lot checks and opt-in `--cross-lot-navigation`. Corrective cycles add valid social precondition, canonical genealogy provenance, actual malformed shape, persistence checkpoint/equal-seed comparisons, full recovery no-mutation assertions, interruption-state restoration, direct-rejection no-mutation evidence and probe-specific baselines. Fmt/check pass; repeat tests remain deferred |
| test | - [x] | completed | 2026-08-26 | App library 41/41, focused cross-lot integration 1/1 and existing app integration suites pass; headless smoke exits 0 with `disposition=Verified` and all recovery/no-mutation fields true. Next explicit transition is review |
| review | - [x] | completed | 2026-08-26 | APPROVED. Focused report test, failure-call baselines, recovery cleanup and full no-mutation evidence are verified. Next explicit transition is quality |
| quality | - [x] | completed | 2026-08-26 | Fmt/check, Clippy `-D warnings`, workspace tests/doc-tests and opt-in cross-lot smoke pass. Verified report retains all recovery/no-mutation fields and bounded non-claims. Next explicit transition is docs |
| docs | - [x] | completed | 2026-08-26 | Final scope, changed artifacts, quality evidence, verified bounded behavior and residual risks documented; roadmap and PROJECT_MAP synchronized. Next explicit transition is done |
| done | - [x] | completed | 2026-08-26 | Full workflow completed; bounded cross-lot evidence and quality results are documented, with residual risks explicitly unclaimed. Task closed |
