---
id: TASK-045
title: "Autonomous Story Progression Evidence and Demographic Characterization"
status: done
current_step: done
step_status: completed
updated: 2026-08-25
---

# Цель

Создать следующий opt-in long-running evidence boundary, который измеряет повторяющиеся social/household/family/lifecycle chains и помогает отличить engine defect от policy constant или expected emergent behavior.

# Основание и verified baseline

- `TASK-038` runner доказывает deterministic 500-Sim/100-year composition, но использует seeded near-positive pair и получает 64 career, 1 relationship, 1 birth.
- `TASK-012/031` дают characterization/performance boundaries; они не являются production SLA или доказательством 2k/10k runtime.
- Existing reports уже содержат provenance, queue/save telemetry и invariant checks; новые metrics должны расширять этот boundary без смешения technical markers и domain events.

# Target contract

- Fixture стартует из ordinary bounded state без pre-enqueued main-event timeline и включает только явно разрешённые Career, Relationship и Birth policies из существующего autonomous-century boundary. Existing fixture preconditions (если нужны для deterministic reproduction) должны быть помечены как declared precondition, а не как runtime event.
- Canonical profile: schema `story-progression-characterization-v1`, 500 Sims, 100 years, 100 semantic checkpoints, seed 42 plus one equal-seed repeat, save/restore split at year 50. Optional comparison seeds/horizons are separate characterization inputs, not production claims.
- Report measures per checkpoint/year: active Sims and lifecycle stages; births and deaths; relationship transition/disposition counts and bounded graph distribution; household count/size transitions; career assignments, work terminals and economy income; genealogy edges; estate dispositions; pending/applied/failed/deferred population events; bounded action/work counters; queue and save sizes; invariant violations.
- Each observed event carries causal provenance: policy → subject(s) → request/event identity → canonical owner → typed result → bounded state delta. Telemetry is captured at the owner boundary, not reconstructed only from final state.
- Continuous, repeated equal-seed and year-50 save/restore continuation runs compare canonical semantic state, event provenance, report buckets, queue/save bounds and invariant status. Synthetic, unsupported and unverified metrics are separately labelled.
- Output is characterization evidence only: it cannot mutate population to meet a target, infer production SLA, or become a hidden balancing controller.

# Scope / out of scope

В scope: интеграционная app fixture/report, deterministic comparison, boundedness gates, yearly demographic observation, causal provenance, continuation and documented mechanism/policy/constant/missing-mechanic decision matrix.

Вне scope: automatic balancing, global population controller, production SLA, generic AI framework, multithreading, GUI authority, database/cloud simulation, probabilistic mortality, general inheritance, cross-lot policy expansion и unsupported domain semantics.

# Ownership и зависимости

App orchestrates; domain crates remain canonical owners. Dependencies: TASK-038, TASK-041, TASK-042, TASK-043, TASK-044, TASK-012, TASK-031.

# Acceptance / verification

- Fixture воспроизводимо показывает хотя бы одну повторяющуюся Career→work, Relationship или Birth causal chain from the enabled policy path, or честно reports starvation/deferred outcome without injecting a main-event timeline.
- Report distinguishes mechanism/invariant, policy eligibility/rejection, configured constant/budget and missing-mechanic hypotheses; every unresolved interpretation is recorded as residual rather than converted into a tuning action.
- Bounded computation, canonical ordering, queue/save/capacity limits and invariant validation are enforced at each checkpoint and at final state.
- Equal-seed repeat and year-50 save/restore continuation agree on canonical state and provenance; any intentional compaction/telemetry loss is declared in the semantic comparison.
- Death/Estate, GUI, concurrency, cross-lot and production-scale dimensions have explicit supported/deferred/unsupported disposition; zero observed events are not reported as proof of absent mechanics.
- No claim is made for production scale, GUI, concurrent writers, real power-loss or unsupported demographic mechanics.

# Spec decisions

1. **Reuse existing autonomous owners.** App owns orchestration and report assembly; simulation/autonomy/population/work/economy/genealogy/lifecycle/estate/persistence remain canonical. No second policy controller or report-only state ledger is introduced.
2. **One declared characterization profile.** The first implementation uses the existing 500-Sim/100-year/100-checkpoint bounded profile, seed 42 with equal-seed repeat and a year-50 save/restore branch. A profile is versioned with its config and execution mode; it is not a deployment workload or SLA.
3. **No synthetic main-event timeline.** The runner may declare bounded initial state/configuration, but it must not pre-enqueue Career/Relationship/Birth/Death events. Existing TASK-038 relationship setup is recorded as a fixture precondition and its effect is separated from observed runtime transitions.
4. **Death/Estate disposition is observation-first.** Since the current integrated century policy has no mortality/estate generator, the report records these dimensions as `deferred`/`not-generated-by-enabled-policy`; TASK-044 remains the bounded explicit death/estate evidence. Adding mortality law or automatic estate scheduling is a separate task decision.
5. **Decision matrix, not auto-tuning.** Mechanism defects are indicated by invariant/continuation/provenance mismatches; policy issues by typed rejection/starvation; constant sensitivity by budget/cooldown changes across declared profiles; missing mechanics by an explicit unsupported/deferred owner. No constants are changed by this task.
6. **Bounded evidence shape.** Store only bounded per-checkpoint aggregates plus a capped causal provenance prefix with overflow counters. Full event history, unrestricted graph snapshots and arbitrary horizon/population inputs remain outside the first implementation.

# Scope Ledger

| Surface | Canonical owner | Supported TASK-045 contract | Evidence | Explicit non-claim |
| --- | --- | --- | --- | --- |
| Policy orchestration | app + existing autonomy/simulation policies | Enable only declared Career/Relationship/Birth stages and capture request/result provenance | versioned manifest, policy counts, typed outcomes, equal-seed repeat | no generic AI framework or hidden controller |
| Lifecycle/demography | simulation lifecycle/population/genealogy | Observe active/stage counts, Birth outcomes and deferred Death/Estate disposition | yearly buckets, applied/failed/deferred event counts, invariant validation | no mortality law, fertility law or equilibrium target |
| Social/household | simulation social + app coordinator/household owners | Observe relationship dispositions/transitions and household state already produced by enabled path | graph distribution, interaction provenance, household sizes/transitions | no cross-lot expansion, romance/family law or automatic cohabitation |
| Career/work/economy | simulation work/economy | Observe assignments, terminals, income and bounded queue/counter state | per-checkpoint aggregates and continuation comparison | no wage/productivity balancing or production SLA |
| Estate | simulation estate/lifecycle + TASK-044 boundary | Report integrated run as deferred/not generated; link explicit TASK-044 evidence separately | typed disposition marker and residual decision | no reuse of explicit fixture as long-running mortality evidence |
| Persistence/continuation | persistence save/restore/compaction | Year-50 save/restore continuation equality with declared semantic comparison | canonical state, provenance/bucket equality, save bytes and bounds | no durable multi-writer, power-loss or platform guarantee |
| Decision matrix | app evidence/reporting | Classify observed issue as mechanism, policy, constant or missing mechanic | versioned hypothesis/disposition records | no automatic remediation or unapproved tuning |

# Verification plan

## Spec

Define the versioned profile, metric schema, provenance cap, continuation comparison and residual disposition. Product code and tests remain unchanged.

## Impl

Add only app-owned orchestration/reporting and existing-owner observation hooks required by the approved profile. Do not add mortality, balancing, GUI authority or concurrency architecture.

## Test

Cover equal-seed determinism, no pre-enqueued main events, per-checkpoint bounds, causal provenance, report overflow, deferred Death/Estate markers, invalid manifests, save/restore continuation and semantic comparison rules.

## Review / quality / docs

Review that metrics are captured at canonical owner boundaries and that synthetic/precondition/deferred/unverified labels are not promoted to runtime claims. Run repository quality plus the declared characterization smoke, then document exact profile, results and residual decisions.

## Corrective impl evidence — 2026-08-25

- Continuation equality now compares checkpoint semantic counters and provenance while excluding only branch-specific `save_bytes`; save-size remains reported independently.
- `cargo fmt --all` and `cargo check --workspace --all-targets` passed. The focused story-progression test suite is deferred to the next explicit `test` stage.

## Corrective review impl evidence — 2026-08-25

- Repeated-chain classification now requires at least two observed Career/Relationship/Birth transitions plus applied provenance; one Birth no longer satisfies the helper.
- The declared near-positive relationship setup is now a typed precondition record with label, subjects `(SimId(1), SimId(2))` and `excluded_from_runtime_provenance=true`; manifest validation rejects malformed precondition metadata.
- `cargo fmt --all` and `cargo check --workspace --all-targets` passed. Repeat test is the next explicit stage.

## Corrective test evidence — 2026-08-25

- `cargo test -p replatform-app story_progression`: 2/2 passed after the review correction; assertions require at least two observed Career transitions and verify the typed precondition label, subjects and provenance exclusion.
- `cargo test --workspace`: app 38, performance 6, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3; all integrations and doc-tests passed.
- Opt-in `--story-progression-risk` passed with schema=1, sims=500, years=100, checkpoints=100, births=1, deaths=0, estate_outcomes=0, provenance=66, overflow=0, repeated_equal=true, continuation_equal=true and invariants=0. Next explicit stage is repeat `review`.

## Журнал этапов

## Test evidence — 2026-08-25

- `cargo test -p replatform-app story_progression`: 2/2 passed.
- `cargo test --workspace`: app 38, performance 6, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3; all integrations and doc-tests passed.
- `cargo run -p replatform-app --bin replatform-headless -- --story-progression-risk` passed with schema=1, sims=500, years=100, checkpoints=100, births=1, deaths=0, estate_outcomes=0, provenance=66, overflow=0, repeated_equal=true, continuation_equal=true and invariants=0.
- Death/Estate remain explicitly deferred/not generated by the enabled integrated policy; no mortality or balancing behavior is inferred. Next explicit stage is `review`.

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-25 | Verified TASK-038/041..044 owners and gaps; selected versioned 500-Sim/100-year/100-checkpoint profile, equal-seed and year-50 continuation comparison, bounded yearly metric/provenance envelope, explicit deferred Death/Estate disposition and mechanism/policy/constant/missing-mechanic decision matrix. Product code/tests unchanged; next explicit transition is impl |
| impl | - [x] | completed | 2026-08-25 | Added checkpoint-level canonical telemetry to the existing autonomous-century runner, bounded `story_progression` manifest/report with capped provenance and mechanism/policy/constant/missing-mechanic dispositions, explicit deferred Death/Estate markers, and opt-in `--story-progression-risk` headless boundary. Corrective impl now requires at least two observed canonical transitions for repeated-chain classification and exposes a typed near-positive relationship precondition with subjects and explicit exclusion from runtime provenance. Final corrective impl replaces three test `Default` field reassignments with struct initializers to satisfy repository Clippy policy. Default runtime unchanged. `cargo fmt --all -- --check` and `cargo check --workspace --all-targets` passed; tests deferred |
| test | - [x] | completed | 2026-08-25 | Corrective focused `cargo test -p replatform-app story_progression` passes 2/2; `cargo test --workspace` passes with app 38, performance 6, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3 plus integrations/doc-tests. Default headless passes with tick 1728015, replay hash 4934821821064291360 and digest 3058953503623088730. Opt-in story smoke passes with schema=1, 500 Sims, 100 years, 100 checkpoints, births=1, provenance=66, overflow=0, repeated/continuation=true and invariants=0. Next explicit stage is repeat review |
| review | - [x] | completed | 2026-08-25 | APPROVED. Corrective diff is limited to three test-only struct initializers for the Clippy policy; focused/full workspace and both headless smoke results are consistent. Previous repeated-chain and typed-precondition findings remain closed; no new findings. Next explicit stage is quality |
| quality | - [x] | completed | 2026-08-25 | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, Clippy `--workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace`, default headless and opt-in `--story-progression-risk` smoke all pass. Default: tick 1728015, replay hash 4934821821064291360, digest 3058953503623088730. Story: schema=1, 500 Sims, 100 years, 100 checkpoints, births=1, provenance=66, overflow=0, repeated/continuation=true, invariants=0. Git status unavailable because no Git metadata; production-scale SLA, GUI, concurrency, cross-lot navigation and broader gameplay balance remain non-claims. Next explicit stage is docs |
| docs | - [x] | completed | 2026-08-25 | Final task documentation records bounded characterization scope, exact implementation/test/review/quality evidence, supported claims, deferred Death/Estate semantics and residual production-scale, GUI, concurrency, cross-lot and broader balance non-claims. Roadmap and PROJECT_MAP synchronized; no product behavior changes |
| done | - [x] | completed | 2026-08-25 | TASK-045 closed. Bounded story-progression characterization, deterministic continuation/provenance evidence, corrective review and full quality verification are complete. Residual production-scale, GUI, concurrency, cross-lot navigation and broader gameplay-balance risks remain explicitly unverified/deferred |

## Review findings — 2026-08-25

1. **P1 — repeated-chain acceptance is overstated.** `story_progression_has_repeated_chain` returns true when the capped provenance contains any Birth, but the capped smoke evidence contains `births=1`. A single Birth is not a repeated causal chain. Required: either prove a repeated chain using at least two causally linked/recurring observations (for example repeated Career/Work transitions with explicit chain grouping) or report starvation/deferred outcome and make the helper/test reflect that disposition.
2. **P1 — synthetic precondition provenance is under-specified.** `StoryProgressionManifest.declared_preconditions` is only the integer `1`; the report does not identify the precondition, expose its subjects/state effect or distinguish it from runtime relationship telemetry. Required: add a typed, versioned precondition label/effect (or explicit precondition record) and assert that observed event counts/provenance exclude that setup mutation.

## Repeat review result — 2026-08-25

- **APPROVED.** The repeated-chain helper now requires at least two observed Career/Relationship/Birth transitions plus owner-applied provenance; the default smoke has 64 Career assignments and therefore does not rely on its single Birth for the chain claim.
- The near-positive relationship setup is represented by a typed precondition record with stable label, subjects `(SimId(1), SimId(2))` and explicit exclusion from runtime provenance; malformed metadata is rejected and focused assertions cover the boundary.
- No new canonical-owner, continuation, deferred-domain or unsupported-claim findings were identified. Next explicit stage is `quality`.

## Quality result — 2026-08-25

- **BLOCKED.** `cargo fmt --all -- --check` passed.
- **BLOCKED.** `cargo check --workspace --all-targets` passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` failed on three `clippy::field-reassign-with-default` findings in the test manifest setup at `crates/app/src/test_modules/story_progression.rs:54,58,62`.
- Full workspace tests and default/opt-in headless smokes were not run after the quality gate failed. No product-code correction was made during quality; corrective impl/test is required before quality can resume.

## Corrective implementation — 2026-08-25

- Replaced the three test-only `Default` field reassignments with struct initializers and `..Default::default()`.
- `cargo fmt --all -- --check` passed.
- `cargo check --workspace --all-targets` passed.
- Tests and Clippy remain deferred to the explicitly approved `test` and subsequent `quality` stages.

## Corrective test result — 2026-08-25

- Focused `cargo test -p replatform-app story_progression`: **2/2 passed**.
- `cargo test --workspace`: **passed**; app 38, performance 6, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3, integrations and doc-tests passed.
- Default `cargo run -p replatform-app --bin replatform-headless`: passed with tick `1728015`, replay hash `4934821821064291360`, replay digest `3058953503623088730`.
- Opt-in `cargo run -p replatform-app --bin replatform-headless -- --story-progression-risk`: passed with schema `1`, 500 Sims, 100 years, 100 checkpoints, births `1`, deaths `0`, estate outcomes `0`, provenance `66`, overflow `0`, repeated/continuation `true`, invariants `0`.
- The corrective initializer change has no observed behavioral delta; repeat review is the next explicit stage.

## Corrective repeat review result — 2026-08-25

- **APPROVED.** The corrective implementation changes only test-data construction (`Default` field reassignments to struct initializers) and does not alter production behavior, serialized contracts, ownership, or runtime policy.
- The prior repeated-chain finding remains closed by the minimum-two-transition predicate and observed Career evidence; the precondition finding remains closed by typed subjects and explicit runtime-provenance exclusion.
- Focused 2/2, full workspace, default headless and story-progression smoke evidence are consistent with the task contract. No new important/critical findings or unsupported claims were identified.
- Next explicit stage is `quality`.

## Repeat quality result — 2026-08-25

- `cargo fmt --all -- --check`: passed.
- `cargo check --workspace --all-targets`: passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: passed; the three prior `field-reassign-with-default` findings are closed.
- `cargo test --workspace`: passed; app 38, performance 6, persistence 70, simulation 117, navigation 18, autonomy 14, presentation 5, world 3, asset-adapter 3, integrations and doc-tests passed.
- Default headless passed with tick `1728015`, replay hash `4934821821064291360`, replay digest `3058953503623088730`.
- Opt-in story-progression headless passed with schema `1`, 500 Sims, 100 years, 100 checkpoints, births `1`, deaths `0`, estate outcomes `0`, provenance `66`, overflow `0`, repeated/continuation `true`, invariants `0`.
- `git status --short` is unavailable because this directory has no Git metadata. Production-scale SLA/resource behavior, GUI authority, concurrent writers, cross-lot navigation and broader gameplay balance remain explicitly unverified or deferred.
- Next explicit stage is `docs`.

## Documentation result — 2026-08-25

TASK-045 is documented as a bounded characterization/evidence boundary, not as a production gameplay controller or scale certification.

Supported and quality-verified:

- versioned `story-progression-characterization-v1` profile: 500 Sims, 100 years and 100 checkpoints;
- equal-seed repeat and year-50 save/restore semantic continuation comparison;
- bounded checkpoint telemetry and capped causal provenance;
- canonical Career/Relationship/Birth observation with typed precondition separation;
- explicit deferred Death/Estate disposition and mechanism/policy/constant/missing-mechanic decision matrix;
- deterministic focused/full test evidence and default/opt-in headless smoke evidence;
- default runtime remains unchanged and no automatic balancing/tuning was introduced.

Residual or unverified:

- production-scale SLA, peak resource behavior and deployment workload;
- GUI authority and presentation/runtime integration beyond existing boundaries;
- concurrent writers, distributed execution and real power-loss durability;
- cross-lot navigation policy expansion;
- broader gameplay balance, mortality law, fertility law, inheritance and equilibrium claims.

The workspace has no Git metadata, so `git status --short` could not provide a dirty-file baseline or final diff check. The exact quality evidence and this residual-risk disposition are recorded in the workflow log and synchronized to `docs/dev/roadmap.md` and `docs/PROJECT_MAP.md`.
