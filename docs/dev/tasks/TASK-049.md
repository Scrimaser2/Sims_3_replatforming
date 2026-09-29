---
id: TASK-049
title: "Generational GUI Runtime Boundary"
status: done
current_step: done
step_status: completed
updated: 2026-08-26
---

# Цель

Проверить read-only projection/fixed-tick GUI boundary для generational state либо зафиксировать typed deferred/unsupported result.

Dependencies: TASK-043, TASK-046, TASK-047.

# Verified current behavior

- `crates/presentation/src/lib.rs` owns a renderer-independent `project` function that derives `PresentationSnapshot` from `WorldState`, `SimulationTrace`, `DistrictLayout` and `StreamingState`. The function reads canonical state and has no mutation API.
- The Bevy entry point creates its own demo `WorldState`, `SimulationContext`, `SimulationTrace`, `Scheduler`, district and streaming state. `FixedUpdate` advances the scheduler and refreshes the projection; `Update` only refreshes HUD text and entity transforms.
- The current snapshot contains tick, replay hash, Sims, objects and district counts. It does not expose generational lifecycle stage, generation, genealogy, household, career, social provenance or save/restore continuation state.
- Projection entities are spawned once at startup. Existing position sync does not reconcile generational child creation, retirement or changed entity membership. The current fixture contains one demo Sim and one object rather than the TASK-043 generational fixture.
- `crates/app/src/bin/presentation.rs` only calls `replatform_presentation::run()`. GUI launch requires the Bevy/GPU environment; no full generational GUI launch or GUI replay evidence is currently recorded.
- Existing presentation tests cover projection mapping, non-mutation, fixed timestep, spatial mapping and disjoint ECS queries. They do not prove generational projection, lifecycle reconciliation, fixed-tick GUI authority or real window launch.

# Target contract

TASK-049 will define a versioned generational GUI boundary owned by `crates/presentation` while `simulation`, `world` and app generational modules remain authoritative. The evidence must produce one of two explicit outcomes:

1. **Supported projection boundary:** a bounded generational snapshot is derived read-only from canonical state; simulation advances only on the fixed-tick schedule; render/update systems consume the latest snapshot and cannot mutate simulation state. The snapshot must carry enough stable identity to distinguish generation/lifecycle membership and must reconcile additions/removals without stale GUI entities.
2. **Typed deferred/unsupported boundary:** if the existing presentation model cannot represent or safely reconcile a required generational surface, the opt-in evidence path returns a versioned typed disposition naming the missing capability. It must not silently display stale, partial or renderer-authoritative state.

The result is characterization evidence, not a claim of production GUI readiness, real-time frame performance, GPU portability or complete gameplay visualization.

# Scope / out of scope

In scope:

- an opt-in, versioned `generational-gui-boundary-v1` fixture/report or equivalent task-local evidence;
- read-only projection checks over the TASK-043 generational state or an explicit typed deferred/unsupported result;
- fixed-tick ordering and no-renderer-authority checks;
- stable-ID/lifecycle membership handling for the bounded fixture, including negative/no-mutation behavior;
- headless ECS schedule evidence where a window/GPU is unavailable, with real GUI launch reported separately and conservatively.

Out of scope:

- making Bevy presentation authoritative for simulation, lifecycle, persistence or navigation;
- a full production UI, UX/content pass, asset pipeline, camera/navigation controls or cross-lot gameplay implementation;
- GUI save/load authority, multiplayer/multi-writer behavior, frame-time/memory SLA or GPU/platform support claims;
- silently adding generational fields to serialized domain contracts without an approved owner and compatibility decision;
- changing the default presentation demo or default headless runtime merely to make this characterization pass.

# Ownership and decisions

- `crates/presentation` owns the projection types, ECS adapter and renderer-facing lifecycle reconciliation.
- `crates/simulation`/`crates/world` own canonical state, IDs, time, locations and lifecycle data; `crates/app` owns fixture construction and evidence reporting.
- Projection is a one-way boundary: canonical state → snapshot → ECS/UI. No UI callback may mutate canonical state in this task.
- Fixed-tick authority is explicit: one simulation step and one projection refresh belong to `FixedUpdate`; `Update` may consume the snapshot but may not advance simulation time.
- A missing generational field, lifecycle mapping or safe reconciliation path is a typed deferred/unsupported result, not a best-effort partial claim.
- GUI launch is environment evidence only. A headless ECS schedule test may prove adapter ordering and immutability, but cannot be reported as a GPU/window launch.

# Scope Ledger

| Surface | Owner | Required evidence | Explicit non-claim |
| --- | --- | --- | --- |
| Read-only generational projection | `crates/presentation` + canonical simulation/world owners | snapshot equality, stable IDs, unchanged canonical state | no renderer authority or domain mutation |
| Fixed-tick synchronization | presentation ECS adapter | tick advances only in fixed schedule; render/update does not advance it | no real-time frame-rate or wall-clock SLA |
| Lifecycle membership | presentation/app fixture | child/add/remove or typed deferred/unsupported result; no stale entities | no complete production UI lifecycle UX |
| GUI/runtime launch | app presentation binary + environment | explicit launch result or unavailable-GPU disposition | no platform/GPU portability claim |
| Generational semantics | TASK-043 app fixture and canonical domain | displayed fields have source/provenance and bounded fixture identity | no claim that current HUD visualizes full story semantics |

# Acceptance and verification plan

- Define schema/source/fixture metadata for the GUI boundary result and preserve the distinction between supported, deferred and unsupported.
- Add focused positive projection and negative/no-mutation coverage, or focused typed-deferred coverage where a required surface is not representable.
- Prove that fixed-tick scheduling advances canonical time once per fixed step and that `Update`/render consumption cannot advance it.
- Prove stable generational identity and lifecycle membership handling; stale entity state must be removed or the report must be typed deferred/unsupported.
- Run the presentation/app focused tests and an opt-in evidence path. Attempt GUI launch only if the environment supports it; otherwise record the exact unavailable boundary.
- Preserve the existing default presentation demo, public domain ownership and serialized contracts.

## Review findings — 2026-08-26

1. **P2 — fixed-tick and renderer-authority fields are declarative rather than executable evidence.** `crates/presentation/src/lib.rs:71-86` returns `fixed_tick_authority=true` and `renderer_authority=false`, while the new tests at `crates/presentation/src/lib.rs:516-524` only assert those returned booleans. There is no schedule regression proving that a presentation `Update`/render consumption cannot advance canonical tick or mutate canonical state, and no test binds the report to the actual `FixedUpdate` wiring at lines 215-219. The runtime wiring appears one-way, and the user-provided GUI screenshots confirm a window rendered and values changed, but neither establishes the forbidden-side-effect invariant. Required: add a focused ECS schedule/no-mutation regression, or narrow the report fields to descriptive metadata and explicitly defer fixed-tick enforcement evidence.

Review disposition: **CHANGES REQUESTED**. Return to impl for the smallest accepted correction, then repeat test and review. No code changes were made during review.

## Corrective implementation — 2026-08-26

- Extracted the production fixed/update system wiring into the shared `configure_presentation_schedule` helper, which is now used by `run()` and is available to the owning presentation test module for direct schedule characterization.
- The helper preserves the existing order: chained simulation advance and projection refresh in `FixedUpdate`, HUD/entity consumption in `Update`. No canonical ownership or serialized contract changed.
- `cargo fmt --all -- --check` and `cargo check -p replatform-app --all-targets` pass. Tests remain deferred to the explicit repeat-test stage.

## Repeat review result — 2026-08-26

- **APPROVED.** The P2 is closed: `configure_presentation_schedule` is the production schedule used by `run()`, and the repeat regression executes that shared wiring directly.
- The regression proves that `Update` leaves canonical world and tick unchanged, while one `FixedUpdate` advances canonical tick and refreshed projection together. Report authority fields now have executable schedule evidence rather than only declarative assertions.
- The opt-in CLI remains explicitly `Deferred` for generational lifecycle/provenance/reconciliation capabilities. User screenshots provide GUI window/render and changing-value evidence; the clipped HUD layout and full generational GUI semantics remain residual UI scope, not silently closed claims.
- No new ownership, mutation, serialized-contract or production-readiness findings were identified. Next explicit stage is `quality`.

## Documentation result — 2026-08-26

TASK-049 establishes the generational GUI boundary as an explicit, versioned deferred capability rather than a full-support claim:

- schema `generational-gui-boundary-v1`, source `TASK-049`, fixture `replatform-presentation-generational-gui-boundary-v1`;
- `Deferred` disposition names the missing generational lifecycle projection, stable generation/provenance fields and lifecycle entity reconciliation;
- presentation remains one-way: canonical simulation/world state is projected into presentation state, with `renderer_authority=false`;
- production schedule wiring is centralized in `configure_presentation_schedule`: simulation advance and projection refresh are chained in `FixedUpdate`, while HUD/entity consumption is confined to `Update`;
- opt-in `--generational-gui` reports the typed boundary without mutating simulation state;
- user-provided GUI screenshots verify window/render launch and changing displayed values. The clipped left HUD edge is a residual layout issue, not generational semantic support.

Quality evidence is complete: fmt, workspace check, Clippy `-D warnings`, workspace tests, focused presentation 8/8 and app 38/38, plus the opt-in GUI-boundary smoke all passed. Git metadata remains unavailable.

Residual non-claims remain: full generational lifecycle/household/career/social/provenance visualization, lifecycle entity reconciliation beyond the deferred result, GUI save/load authority, production UI/UX quality, frame-time or memory SLA, GPU/platform portability and renderer-owned domain mutation. No product code or tests were changed during docs.

Next explicit transition is `done`.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-26 | Verified `crates/presentation` read-only projection/fixed-tick adapter, GPU-dependent GUI entry point and missing generational lifecycle projection/reconciliation. Defined versioned supported-or-typed-deferred boundary, ownership, Scope Ledger, negative/no-mutation acceptance and explicit non-claims. Product code/tests unchanged; next explicit transition is impl |
| impl | - [x] | completed | 2026-08-26 | Added presentation-owned `generational-gui-boundary-v1` typed report with `Deferred` disposition, missing-capability reasons, fixed-tick authority and `renderer_authority=false`; re-exported it through app and added opt-in headless `--generational-gui` reporting/assertion path. `cargo fmt --all -- --check` and `cargo check -p replatform-app --all-targets` pass. Tests were not run or changed; next explicit transition is test |
| test | - [x] | completed | 2026-08-26 | Repeat presentation tests pass 8/8, including shared-schedule regression proving `Update` leaves canonical world/tick unchanged and one `FixedUpdate` advances canonical tick plus projection together. App library tests pass 38/38. Opt-in `--generational-gui` smoke exits 0 with schema `generational-gui-boundary-v1`, source TASK-049, typed `Deferred`, fixed_tick_authority=true and renderer_authority=false. `cargo fmt --all -- --check` passes. GUI window launch remains evidenced by user screenshots but generational GUI semantics remain deferred; next explicit transition is repeat review |
| review | - [x] | completed | 2026-08-26 | APPROVED. Shared production schedule and 8/8 executable regression close the P2: Update is read-only for canonical state and FixedUpdate advances tick/projection together. GUI screenshots are launch/render evidence only; generational lifecycle/provenance/reconciliation remains typed Deferred. Next explicit transition is quality |
| quality | - [x] | completed | 2026-08-26 | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, Clippy `--workspace --all-targets --all-features -- -D warnings` and `cargo test --workspace --quiet` pass. Workspace evidence includes app 38, performance 9, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 8, world 3, asset-adapter 3 plus zero-test targets/doc-tests. Opt-in `--generational-gui` exits 0 and reports schema `generational-gui-boundary-v1`, source TASK-049, typed `Deferred`, fixed_tick_authority=true and renderer_authority=false. GUI launch/render is evidenced by user screenshots; generational lifecycle/provenance/reconciliation remains deferred. Git metadata unavailable. Next explicit transition is docs |
| docs | - [x] | completed | 2026-08-26 | Documented versioned deferred GUI boundary, exact quality/runtime evidence, user screenshot evidence, clipped-HUD residual and generational GUI non-claims. No product code/tests changed; next explicit transition is done |
| done | - [x] | completed | 2026-08-26 | TASK-049 закрыта после полного `spec → impl → test → review → quality → docs → done` workflow. GUI launch/render и fixed-tick/read-only boundary quality-verified; generational lifecycle/provenance/reconciliation остаются typed `Deferred`, clipped HUD — residual UI issue |
