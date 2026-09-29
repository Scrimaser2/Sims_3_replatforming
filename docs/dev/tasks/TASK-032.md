---
id: TASK-032
title: "Autonomous Gameplay Policy Contract и Orchestrator"
status: done
current_step: done
step_status: completed
updated: 2026-08-24
---

# Цель

Зафиксировать минимальный общий контракт autonomous gameplay policies и подключить decision loop к существующему population/scheduler boundary без превращения policy layer в owner состояния.

# Code-first baseline

- `crates/simulation/src/population.rs` владеет bounded `PopulationEvent` ledger и применяет birth/death/home/deferred transitions; social/work/economy story outcomes остаются typed deferred.
- `crates/simulation/src/scheduler.rs` и activity phases уже разделяют Active/Background semantic work.
- `crates/app/src/bin/headless.rs` и `performance.rs` являются текущими orchestration/fixture boundaries; `presentation` не является authoritative simulation runtime.
- Persistence/replay/compaction уже имеют additive serde/default и stable-ID contracts, но policy decision state не определён.

## Проверенное текущее поведение

- `PopulationState` содержит `pending`, `applied`, `failed`, `next_event_id`, bounded `PopulationPolicy` и monotonic `last_topology_epoch`.
- `enqueue_event` детерминированно различает повторное добавление, конфликтующий ID и capacity failure; `process_due_events` сортирует due events по `(due_tick, event_id, subject_id)` и ограничивает обработку `max_transitions_per_step`.
- `PopulationEventKind::Birth`, `Death`, `MoveHomeAtEpoch` делегируют mutation lifecycle/genealogy/household owners. `Deferred { Social, Career, Economy, Story, HouseholdTransfer }` сейчас завершается `UnsupportedTransition`; autonomous policy не создаёт такие события.
- `advance_population_system` подключается caller-ом в `SimulationPhase::Background`; scheduler не знает о gameplay policy и не регистрирует её автоматически.
- `SimulationContextSnapshot`, `CompactedSnapshot` и replay digest уже включают canonical context/population state. Новое policy state или event payload потребует additive serde/default и отдельного digest/schema решения.
- `headless` и `performance` содержат ручную orchestration/fixture wiring; `presentation` остаётся projection/demo boundary. Это подтверждает integration seam, но не production runtime behavior.

Эти факты установлены чтением `crates/simulation/src/population.rs`, `scheduler.rs`, `types.rs`, `crates/app/src/bin/headless.rs`, `performance.rs`, `crates/persistence/src/save.rs`, `compacted.rs` и `crates/simulation/src/replay.rs`. Компиляция или существующие тесты не рассматриваются как доказательство autonomous behavior.

# Target contract

1. Policy получает read-only canonical snapshot и explicit policy configuration, выбирает bounded deterministic decisions и выдаёт semantic request/event.
2. Только canonical domain owner мутирует lifecycle, genealogy, social, work, household, economy, topology и persistence state.
3. У каждой policy есть stable ordering, candidate/transition budget, typed unavailable/ineligible/capacity result и idempotency key.
4. Decision loop совместим с Active/Background scheduling, не сканирует historical population на active tick и не создаёт unbounded retry queue.
5. Equal state + seed + policy дают equal canonical result в рамках explicit version/replay contract.

## Решения для минимальной реализации

- Начальный orchestrator будет concrete deterministic pipeline с явно перечисленными policy stages, а не generic registry/trait/plugin system. Новая abstraction допустима только если первый policy докажет необходимость общего runtime seam.
- Policy получает read-only view canonical state и immutable explicit configuration; результатом является bounded ordered list semantic population requests либо typed no-op/failure. Policy не получает mutable owner collections.
- Event IDs выделяются существующим `allocate_event_id`, а requests проходят через существующие `enqueue_event`/`process_due_events`; policy не вызывает `register_birth`, `retire_sim`, social/work/economy mutation напрямую.
- В пределах одного decision step порядок policy stages и candidate ordering фиксированы. Один policy не может повторно выбрать уже queued/applied transition с тем же semantic idempotency key.
- Active/Background compatibility означает одинаковые semantic decisions для одинакового canonical state и policy input; различаться может только момент due processing, заданный scheduler phase.
- Новое persistent state не добавляется в TASK-032 без отдельного compatibility decision. Предпочтительный первый slice — stateless policy configuration + existing population ledger; если provenance нужна для milestone, она оформляется additive typed trace/event metadata.

# Scope Ledger

| Seam | Owner | Decision | Evidence |
| --- | --- | --- | --- |
| Policy input/output | simulation population/story boundary | concrete ordered pipeline; no generic registry initially | contract and deterministic adapter tests |
| Domain mutation | existing lifecycle/social/work/household/economy owners | preserve | owner-level transition regressions |
| Scheduling | scheduler/app integration | Background adapter remains caller-ordered; Autonomy/Background placement is explicit | repeated active/background fixture |
| Serialization/digest | persistence/replay | no schema change unless policy state/provenance is accepted | roundtrip and digest compatibility |

# Out of scope

Generic GOAP/behavior tree/story graph, ECS migration, async/multithreaded authority, demographic tuning, database/cloud persistence and GUI authority.

# Dependencies

TASK-022, TASK-023, TASK-030, TASK-031.

# Open decisions before impl

- Which first concrete policy is admitted to the orchestrator: career is the recommended narrow pilot because work owner and typed transitions already exist; social/household/lifecycle policies remain separate tasks.
- Whether policy requests need persisted provenance for replay, or existing applied population events and digest are sufficient.
- Exact semantic-step cadence: Background-only initially, or an explicit Autonomy decision phase followed by Background event application. The choice must preserve fast-forward behavior.
- Maximum number of policy requests per stage and aggregate event budget; these must be explicit and smaller/equal to population queue bounds.

# Acceptance

- policy contract, ordering, bounds, typed outcomes and owner handoff documented in code-facing terms;
- one orchestrator path can run registered policies through population semantic events without direct domain mutation;
- repeated equal-seed run and save/load continuation have an explicit verification plan;
- unsupported/deferred domains remain observable and do not silently mutate state;
- persistence/replay schema impact is explicitly classified before implementation.

# Verification plan

During `impl`, implement only the accepted concrete pipeline and one pilot policy seam. During `test`, add focused regressions for stable ordering, no direct mutation, duplicate suppression, typed deferred outcomes, request/event bounds, Active/Background semantic equivalence, equal-seed replay and save/load continuation. During later `review`/`quality`, inspect owner boundaries and run the repository-defined workspace workflow. Do not claim GUI, production SLA, concurrency or multi-process guarantees.

# Spec result

TASK-032 spec establishes the shared policy boundary without changing product code or tests. The current population ledger is suitable as the semantic handoff; the missing behavior is decision generation and orchestration, not another event executor. The first implementation should be a narrow concrete pipeline with career as the pilot candidate, while relationship, household, birth and estate semantics remain in TASK-034..037.

# Impl result

Добавлен `crates/simulation/src/policy.rs` и crate-root re-export. `AutonomousPolicyConfig` задаёт explicit enabled stages и candidate/request budgets; `build_autonomous_policy_plan` строит read-only stable-ID plan только по active canonical Sims и исключает terminal lifecycle records; `enqueue_autonomous_policy_requests` проверяет stage/plan/due-tick boundary и делегирует idempotency/capacity существующему population ledger. Прямой mutation lifecycle/social/work/household/economy отсутствует, persistent context/schema не расширялись. Policy stage executor остаётся concrete и ordered; generic registry/trait/plugin layer не добавлялся.

Implementation verification: `rustfmt crates/simulation/src/policy.rs`, `cargo fmt --all -- --check` и `cargo check -p replatform-simulation --all-targets` прошли. Behavioral regressions, workspace tests, Clippy и long-running continuation остаются для следующих этапов.

# Test result

Добавлен `crates/simulation/src/test_modules/policy.rs` с четырьмя focused regressions: stable ordering и terminal lifecycle exclusion, enabled-stage/plan gating, duplicate suppression без прямого work mutation и request budget truncation. `cargo test -p replatform-simulation policy` прошёл: 5 tests, 0 failures (включая matching population test). `cargo test --workspace` прошёл: simulation 90, persistence 47, performance/app и остальные crates без failures; doc-tests также прошли. `cargo fmt --all -- --check` после test changes прошёл.

Test evidence подтверждает contract-level behavior и отсутствие mutation через work assignments в tested executor path; не подтверждает production SLA, GUI runtime, concurrency, full autonomous career semantics или long-running policy feedback loop.

# Review result

CHANGES REQUESTED. Код и тесты на review этапе не изменялись.

1. **P1 — decision loop не подключён к runtime orchestration.** `rg` показывает только определения `build_autonomous_policy_plan` и `enqueue_autonomous_policy_requests` и их unit tests; ни `Scheduler`, ни `headless`, ни `performance` не вызывают policy plan/executor. Поэтому acceptance про orchestrator path и Active/Background integration не закрыта: текущая реализация является callable library seam, но autonomous policy decisions не возникают в runtime.
2. **P1 — event identity и semantic idempotency не реализованы.** `enqueue_autonomous_policy_requests` принимает caller-provided `PopulationEvent.id` и сразу вызывает `enqueue_event`; `allocate_event_id` не используется, а одинаковые semantic requests с разными IDs будут queued дважды. Это противоречит зафиксированному контракту event-ID allocation и idempotency key и может привести к duplicate deferred/terminal processing.
3. **P2 — typed request outcomes теряются.** `AutonomousPolicyRequestError` объявлен, но не используется; executor возвращает только aggregate `rejected`, а `PopulationEnqueueError` отбрасывается на строке 159. Caller не может различить disabled/ineligible, invalid event, capacity или conflicting identity, хотя target contract требует typed unavailable/ineligible/capacity outcome.
4. **P2 — stage mapping не поддерживает полный declared event set.** `Birth` требует, чтобы newborn `sim.id` уже был кандидатом active plan, поэтому valid birth request от будущего Sim отклоняется; `Story` и `Death` оба мапятся в `Estate`, а `Birth` имеет отдельную stage без policy-domain provenance. До corrective impl нужно явно ограничить TASK-032 supported event kinds или сделать mapping/subject validation согласованными с TASK-036/037.

Required corrective impl: подключить concrete policy seam к принятой scheduler/app phase boundary либо сузить и явно переименовать scope как non-runtime adapter; ввести owner-side ID/semantic-key allocation and duplicate policy; вернуть typed request outcomes; зафиксировать supported event/stage mapping. Existing focused/workspace test evidence становится stale для затронутых paths после corrective changes и потребует повторного test.

# Corrective impl result

`policy.rs` теперь использует `AutonomousPolicyRequest { stage, due_tick, kind }`, выделяет `PopulationEventId` через `allocate_event_id`, проверяет semantic duplicate по due tick и event kind до allocation и возвращает per-request `AutonomousPolicyRequestOutcome` с typed errors. Stage/event compatibility стала explicit; Birth проверяет parent/subject candidate, Estate принимает только Death, Economy/Story deferred не проходят implicit mapping. Добавлен `advance_autonomous_policy_system` scheduler-compatible entry point и `advance_autonomous_policy_system_with_requests` для app external seam; default adapter подключён в headless и performance Autonomy phase без enabled policy behavior и без trace churn.

Corrective implementation checks: `cargo check --workspace --lib` и `cargo check -p replatform-app --bins` прошли. `cargo fmt --all -- --check` прошёл до API change; `cargo check --workspace --all-targets` был запущен и ожидаемо остановился на старых tests, которые используют заменённый `PopulationEvent` request API. Test updates and repeat behavioral evidence are required in the next `test` stage.

# Corrective test result

Policy tests migrated to `AutonomousPolicyRequest` and expanded to cover allocator-owned IDs, semantic duplicate suppression, typed candidate/stage/time rejections, invalid domain mapping and scheduler adapter trace/non-mutation. Focused `cargo test -p replatform-simulation policy` passed: 7 matching tests, 0 failures. Repeat `cargo test --workspace` passed: simulation 92, persistence 47, app 3, performance 4, remaining crates and doc-tests without failures. Final `cargo fmt --all -- --check` passed.

Corrective test evidence covers the new request seam and runtime adapter call path; it does not establish enabled production gameplay policies, career settlement semantics, GUI authority, production SLA or long-running autonomous feedback.

# Corrective review result

CHANGES REQUESTED. Код и тесты на review этапе не изменялись.

1. **P1 — wired runtime path is inert.** `advance_autonomous_policy_system` registered in `headless` and `performance` always creates `AutonomousPolicyConfig::default()` (no enabled stages) and an empty request array. The enabled `advance_autonomous_policy_system_with_requests` path is only called by a unit test; no app/runtime caller supplies policy configuration or generated requests. The observable runtime therefore still makes no autonomous decision.
2. **P1 — candidate work is not bounded by the policy budget.** `build_autonomous_policy_plan` collects every `world.sims` ID and sorts the full vector before applying `take(max_candidates_per_stage)`. Large active populations still incur whole-population scan/allocation/sort work, violating the bounded candidate-scan contract.
3. **P2 — over-budget requests are silently dropped.** `requests.iter().take(request_budget)` stops processing without emitting `RequestBudgetExceeded` outcomes or a dropped count, violating typed capacity/no-silent-drop diagnostics.
4. **P2 — birth candidate validation only checks the first parent.** `parents.first()` is used instead of validating the deterministic selected parent set; a valid second parent cannot satisfy the plan when the first parent is outside the candidate set.

Required next corrective impl: pass explicit enabled configuration and request generation through the actual scheduler/app phase seam (or explicitly narrow acceptance to a library adapter), bound candidate collection/sort work or document an accepted indexed owner boundary, expose over-budget requests as typed outcomes, and settle parent candidate semantics before repeat test.

# Second corrective impl result

`SimulationContext` and `SimulationContextSnapshot` now own additive `autonomous_policy` configuration and bounded `autonomous_policy_requests` queue (`serde(default)` preserves old payload decoding). The scheduler-compatible `advance_autonomous_policy_system` consumes that context-owned config/queue; `queue_autonomous_policy_request` enforces the fixed request capacity. Candidate planning takes only the bounded canonical `world.sims` prefix and preserves its deterministic order; over-budget input is reported through `budget_exceeded` plus typed `RequestBudgetExceeded` outcome; birth validation requires all declared parents to be in the planned candidate set.

Persistence materialization initializes the new fields with defaults. This is an explicit additive compatibility decision: existing save/compaction/replay payloads without policy fields remain decodable; populated policy queue/config continuation requires corrective test evidence and digest review.

Implementation verification: `rustfmt` on changed production files, `cargo fmt --all -- --check`, `cargo check --workspace --lib` and `cargo check -p replatform-app --bins` passed. Tests require a new explicit `test` transition.

# Second corrective test result

Добавлены regressions для context-owned scheduler queue, additive snapshot roundtrip, bounded candidate prefix, typed request-budget overflow и all-parent birth validation. Focused `cargo test -p replatform-simulation policy` прошёл: 11 matching tests, 0 failures. Repeat `cargo test --workspace` прошёл: simulation 96, persistence 47, app 3, performance 4, remaining crates and doc-tests without failures. Final `cargo fmt --all -- --check` прошёл.

Evidence confirms old payload defaults and populated policy continuation at the `SimulationContext` snapshot boundary. It does not claim enabled production career/social policy semantics or long-running autonomous feedback; those remain TASK-033..038.

# Second corrective review result

CHANGES REQUESTED. Код и тесты на review этапе не изменялись.

1. **P1 — compaction drops policy state.** `materialize_compacted` constructs `SimulationContextSnapshot` with `AutonomousPolicyConfig::default()` and an empty request vector, regardless of the source context. A save → compact/materialize → continue path therefore loses enabled policy configuration and pending autonomous requests, violating the additive continuation contract.
2. **P1 — persisted policy queue has no restore/validation bound.** `SimulationContext::from_snapshot` accepts an arbitrary `autonomous_policy_requests` vector, and persistence validation has no `AUTONOMOUS_POLICY_REQUEST_CAPACITY` check. A crafted payload can restore unbounded policy work and bypass the queue API bound.
3. **P2 — scheduler adapter discards typed outcomes.** `advance_autonomous_policy_system` drains requests, calls the report-returning adapter and ignores the report; trace records only queued count. Disabled-stage, candidate, budget and capacity failures are not observable through the actual scheduler path despite the typed outcome contract.

Required next corrective impl: preserve policy config/request queue through `CompactedSnapshot` and materialization (or explicitly reject compaction with pending policy state), validate restored queue bounds before acceptance, and expose typed outcome counts/codes through the scheduler-owned trace/report boundary.

# Third corrective impl result

`CompactedSnapshot` now carries additive `autonomous_policy` and `autonomous_policy_requests` fields; `compact` copies them from the source, `materialize_compacted` restores them, and compacted validation rejects queues above `AUTONOMOUS_POLICY_REQUEST_CAPACITY`. Save validation applies the same bound to restored `SimulationContextSnapshot` payloads. The scheduler adapter now emits separate typed outcome counters for queued, already-present, rejected and budget-exceeded requests instead of dropping the report.

Implementation verification: `rustfmt` on changed production files, `cargo fmt --all -- --check`, `cargo check --workspace --lib` and `cargo check -p replatform-app --bins` passed. Persistence/replay and scheduler behavior require the next explicit `test` transition.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-24 | Code-first inspection verified population ledger/order/bounds, scheduler Background adapter, headless/performance orchestration and save/replay/compaction contracts. Concrete non-generic pipeline, owner handoff, compatibility boundary, open decisions, Scope Ledger and verification plan recorded; product code/tests unchanged |
| impl | - [x] | completed | 2026-08-24 | Added concrete read-only stable-ID policy plan and bounded PopulationEvent request executor in `simulation::policy`; no direct domain mutation or schema expansion. `rustfmt`, workspace format check and simulation all-target check passed; tests deferred |
| test | - [x] | completed | 2026-08-24 | Added 4 policy regressions. Focused policy run passed (5 matching tests); `cargo test --workspace` passed (simulation 90, persistence 47, app/performance/remaining crates and doc-tests without failures); final fmt check passed |
| review | - [x] | completed | 2026-08-24 | CHANGES REQUESTED: runtime orchestration wiring (P1), owner-side event identity/semantic idempotency (P2), typed request outcomes (P2) and declared event/stage mapping (P2) were not closed. No code changes made; corrective `impl` transition approved |
| impl (corrective) | - [x] | completed | 2026-08-24 | Corrective runtime adapter/wiring, allocator-owned IDs, semantic deduplication, typed outcomes and explicit stage mapping implemented. Library and app-bin checks passed; old tests are stale against the new request API |
| test (corrective) | - [x] | completed | 2026-08-24 | Migrated policy tests and added allocator-ID, semantic deduplication, typed rejection, stage mapping and scheduler adapter regressions. Focused policy run: 7 matching tests passed; workspace: simulation 92, persistence 47, app 3, performance 4 and remaining crates/doc-tests passed; final fmt check passed |
| impl (second corrective) | - [x] | completed | 2026-08-24 | Added context-owned additive policy config/request queue, real scheduler consumption, bounded prefix planning, typed budget overflow and all-parent validation. Format, workspace library and app-bin checks passed; repeat test required |
| test (second corrective) | - [x] | completed | 2026-08-24 | Added runtime queue, bounded-prefix, typed overflow, all-parent and additive snapshot continuation regressions. Focused policy run: 11 matching tests passed; workspace: simulation 96, persistence 47, app 3, performance 4 and remaining crates/doc-tests passed; final fmt check passed |
| review (second corrective) | - [x] | completed | 2026-08-24 | CHANGES REQUESTED: compaction retention, restored queue bounds and aggregate scheduler counters were corrected; checksum compatibility and typed runtime rejection identity require another corrective impl/test cycle |
| impl (third corrective) | - [x] | completed | 2026-08-24 | Preserved policy state through compact/materialize, validated restored queue capacity and emitted scheduler outcome counters. Format, workspace library and app-bin checks passed; repeat test required |
| test (third corrective) | - [x] | completed | 2026-08-24 | Compacted policy config/request retention, oversized save/compacted queue rejection and scheduler outcome-counter regressions pass; focused policy 11/11, persistence 3/3 and full workspace tests pass; fmt check passes; repeat review required |
| review (third corrective) | - [x] | completed | 2026-08-24 | CHANGES REQUESTED: same-version checksummed save/compacted artifacts without policy fields fail after serde reserialization; wired scheduler exposes only aggregate rejection counts and discards typed rejection identity |
| impl (fourth corrective) | - [x] | completed | 2026-08-24 | Save and compacted decode accept legacy checksums computed without additive policy fields; scheduler emits stable per-error rejection trace events. `cargo fmt --all -- --check`, workspace library check and app-bin check passed; tests deferred to explicit `test` |
| test (fourth corrective) | - [ ] | blocked | 2026-08-24 | Focused policy 11/11 and legacy persistence 7/7 pass, but full workspace fails existing v0 migration checksum regression: implementation accepts stripped legacy representation but not current-shaped v0 payload; requires impl correction before test completion |
| impl (fifth corrective) | - [x] | completed | 2026-08-24 | v0 migration now accepts both current-shaped and policy-field-omitted checksums. `cargo fmt --all -- --check`, workspace library check and app-bin check passed; repeat test required |
| test (fifth corrective) | - [x] | completed | 2026-08-24 | Legacy save/compacted checksum and typed scheduler trace regressions pass; policy 11/11, persistence 7/7 focused, full workspace simulation 96/persistence 52/app 3/performance 4 and remaining crates/doc-tests pass; fmt check passes; repeat review required |
| review (fourth corrective) | - [x] | completed | 2026-08-24 | CHANGES REQUESTED: checksum fallback is accepted even when policy fields are present, so policy state can be modified while retaining the legacy checksum; another impl/test correction is required |
| impl (sixth corrective) | - [x] | completed | 2026-08-24 | Legacy checksum fallback is now allowed only when both policy fields are absent; artifacts containing policy fields require current checksum. `cargo fmt --all -- --check`, workspace library check and app-bin check passed; tests deferred |
| test (sixth corrective) | - [x] | completed | 2026-08-24 | Save, compacted and v0 tamper regressions pass 3/3; policy 11/11, persistence legacy 7/7, full workspace simulation 96/persistence 55/app 3/performance 4 and remaining crates/doc-tests pass; fmt check passes; repeat review required |
| review (fifth corrective) | - [x] | completed | 2026-08-24 | APPROVED: legacy checksum fallback is restricted to field-omitted artifacts; save, compacted and v0 tamper regressions close the integrity finding. Quality remains pending |
| quality | - [ ] | blocked | 2026-08-24 | `cargo fmt --all -- --check` and `cargo check --workspace --all-targets` pass; Clippy `--workspace --all-targets --all-features -- -D warnings` fails on `clippy::match_like_matches_macro` in `stage_accepts_event` at `crates/simulation/src/policy.rs:331`; requires lint-only impl correction before tests/smoke |
| impl (quality correction) | - [x] | completed | 2026-08-24 | `stage_accepts_event` converted to `matches!` without behavior change. `cargo fmt --all -- --check`, `cargo check --workspace --all-targets` and app-bin check passed; repeat quality required |
| quality (repeat) | - [x] | completed | 2026-08-24 | fmt, workspace check, Clippy `-D warnings`, workspace tests and headless smoke pass; simulation 96, persistence 55, app 3, performance 4, tick 1728015, replay hash 4934821821064291360, replay digest 8158756836279008845 |
| docs | - [x] | completed | 2026-08-24 | Final implementation, persistence compatibility, tamper boundary, quality evidence and residual risks recorded; roadmap and PROJECT_MAP synchronized; explicit `done` transition remains |

# Quality result

Repeat quality passed after the lint-only correction.

- `cargo fmt --all -- --check` passed;
- `cargo check --workspace --all-targets` passed;
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` passed;
- `cargo test --workspace` passed: simulation 96, persistence 55, app 3, performance 4 and all remaining crates/doc-tests;
- `cargo run -p replatform-app --bin replatform-headless` passed with tick `1728015`, replay hash `4934821821064291360` and replay digest `8158756836279008845`; its fixture round-trip and deterministic repeat assertions passed.

Quality evidence covers the repository's current test/smoke boundary. GUI runtime, production-scale workload and enabled autonomous domain policies remain outside TASK-032.

# Docs result

TASK-032 documents the implemented concrete autonomous policy/orchestrator slice and its corrective history.

Changed responsibilities:

- `crates/simulation/src/policy.rs` owns the bounded deterministic policy plan, explicit stage/event mapping, semantic request deduplication, owner-side population event IDs, typed outcomes and scheduler trace codes. It does not mutate lifecycle, household, genealogy, social, work or economy owners directly.
- `crates/simulation/src/types.rs` owns additive policy configuration and bounded pending request state in `SimulationContext`/`SimulationContextSnapshot`.
- `crates/app/src/bin/headless.rs` and `crates/app/src/bin/performance.rs` register the policy adapter at `SimulationPhase::Autonomy`; enabled production policy generation remains outside this task's verified runtime boundary.
- `crates/persistence/src/save.rs` and `crates/persistence/src/compacted.rs` preserve policy state through save/compact/materialize and validate queue capacity. Legacy checksummed artifacts without policy fields remain readable; artifacts containing policy fields require the full current checksum. Typed tamper regressions protect this integrity boundary.
- `crates/simulation/src/test_modules/policy.rs`, `crates/persistence/src/test_modules/save.rs` and `compaction.rs` contain focused behavioral, compatibility and tamper coverage.

Quality evidence is recorded above: fmt, workspace check, Clippy with `-D warnings`, workspace tests, headless replay fixture round-trip and deterministic repeat all pass. The quality smoke reached tick `1728015`, replay hash `4934821821064291360` and replay digest `8158756836279008845`.

Residual risks and unverified surfaces: enabled career/relationship/household/birth/estate gameplay semantics, production-scale autonomous feedback, GUI authority, multi-process/concurrent execution and deployment behavior remain outside TASK-032 and are owned by TASK-033..038 or later quality/runtime work. The repository has no usable Git metadata in the workspace, so a Git diff/status audit remains unavailable.

# Quality corrective impl result

The Clippy-only correction replaces the match-like `stage_accepts_event` predicate with `matches!`, preserving the existing stage/event mapping and removing the `clippy::match_like_matches_macro` blocker.

Implementation verification: `cargo fmt --all -- --check`, `cargo check --workspace --all-targets` and `cargo check -p replatform-app --bins` passed. Tests and Clippy remain pending the explicit repeat `quality` transition.

# Quality result

Quality is blocked by the repository lint policy. `cargo fmt --all -- --check` passed and `cargo check --workspace --all-targets` passed. `cargo clippy --workspace --all-targets --all-features -- -D warnings` failed because `stage_accepts_event` is a match-like expression and triggers `clippy::match_like_matches_macro` at `crates/simulation/src/policy.rs:331`. No code was changed during `quality`; workspace tests and headless smoke remain pending after the explicit impl correction.

# Sixth corrective impl result

The save, compacted and v0 migration checksum paths now distinguish genuinely legacy artifacts from artifacts that contain policy state. The field-omitted checksum fallback is accepted only when neither autonomous policy field exists in the raw payload; if either field is present, only the full serialized current checksum is accepted.

Implementation verification: `cargo fmt --all -- --check`, `cargo check --workspace --lib` and `cargo check -p replatform-app --bins` passed. Repeat tamper/compatibility tests are required; no tests were run during this impl stage.

# Sixth corrective test result

Tamper regressions confirm that a checksum calculated from a field-omitted representation is rejected when policy fields are present and altered, across save, compacted and v0 migration paths.

Evidence:

- `cargo fmt --all -- --check` passed;
- tamper regressions: 3/3 passed;
- `cargo test -p replatform-simulation policy` passed: 11 matching tests;
- `cargo test -p replatform-persistence legacy_` passed: 7 matching tests;
- `cargo test --workspace` passed: simulation 96, persistence 55, app 3, performance 4, all remaining crates and doc-tests passed.

The reviewed integrity finding is covered by regression tests. Quality and repeat review remain pending explicit transitions.

# Fifth corrective review result

APPROVED.

The checksum correction closes the integrity finding: current and v0 payloads containing either policy field require the full checksum, while genuinely field-omitted legacy artifacts retain compatibility. Save, compacted and v0 tamper regressions cover the previously exploitable path. No new correctness, ownership, persistence or scheduler-observability findings were identified in the reviewed scope.

Evidence: focused tamper 3/3, policy 11/11, persistence legacy 7/7, full workspace tests passed (simulation 96, persistence 55, app 3, performance 4 and remaining crates/doc-tests), and `cargo fmt --all -- --check` passed.

# Fourth corrective review result

CHANGES REQUESTED. Код на review этапе не изменялся.

1. **P1 — legacy checksum fallback allows tampering with policy state.** `decode` computes `legacy_checksum` by removing `autonomous_policy` and `autonomous_policy_requests`, then accepts it whenever the current checksum does not match (`crates/persistence/src/save.rs:122-133`). The same logic exists for compacted snapshots (`crates/persistence/src/compacted.rs:215-228`) and the v0 migration (`crates/persistence/src/save.rs:205-212`). Therefore an artifact that contains policy fields can have its policy configuration or pending requests modified while retaining a checksum calculated from the representation with those fields removed; the decoder accepts it as intact. This violates the persistence integrity contract and can alter future autonomous decisions after restore. Required correction: permit the legacy checksum branch only when both policy fields are absent in the raw artifact; when either field is present, require the full current checksum. Add save, compacted and v0 tamper regressions that mutate policy state while preserving the field-omitted checksum.

The successful tests prove compatibility for genuinely field-omitted artifacts and current-shaped v0 fixtures, but do not cover this integrity distinction. Quality remains blocked until the correction and repeat test are complete.
| quality | - [ ] | pending | — | — |
| docs | - [ ] | pending | — | — |
| done | - [x] | completed | 2026-08-24 | TASK-032 закрыт после approved review, quality и docs; residual enabled domain policy semantics, GUI, production-scale, concurrency and deployment boundaries переданы последующим задачам |

# Third corrective test result

Added regressions for policy-state retention through `compact`/`materialize_compacted`, capacity validation for save and compacted payloads, and scheduler trace visibility for queued/already-present/rejected/budget-exceeded outcomes.

Evidence:

- `cargo fmt --all -- --check` passed;
- `cargo test -p replatform-simulation policy` passed: 11 matching tests;
- `cargo test -p replatform-persistence autonomous_policy` passed: 3 matching tests;
- `cargo test --workspace` passed: simulation 96, persistence 50, app 3, performance 4, remaining crates and doc-tests without failures.

The evidence verifies additive save/compaction continuation and bounded restored policy queues. Enabled production career/social policy semantics, GUI authority, production SLA and long-running autonomous feedback remain outside TASK-032.

# Third corrective review result

CHANGES REQUESTED. Код на review этапе не изменялся.

1. **P1 — additive policy fields break checksum compatibility for existing same-version artifacts.** `SimulationContextSnapshot` and `CompactedSnapshot` add serialized fields with `#[serde(default)]`, while `CURRENT_SCHEMA_VERSION` and `CURRENT_COMPACTED_SCHEMA_VERSION` remain unchanged. `decode`/`decode_compacted` deserialize an old payload, reserialize the now-defaulted struct, and compare that new byte representation with the checksum stored over the old representation (`crates/persistence/src/save.rs:106-125`, `crates/persistence/src/compacted.rs:193-221`). Any pre-policy save/compacted artifact that omitted these fields will therefore fail with checksum mismatch before materialization. Required correction: version/migrate and recompute the canonical checksum for old representations, or preserve the original representation for checksum verification; add decode regressions for old save and compacted envelopes with omitted policy fields.

2. **P2 — scheduler runtime still discards typed rejection identity.** `advance_autonomous_policy_system` drains the queue and ignores the returned `AutonomousPolicyReport` (`crates/simulation/src/policy.rs:149-158`). The trace emitted by the called adapter contains only aggregate `autonomous_policy_rejected` and `autonomous_policy_budget_exceeded` counts (`crates/simulation/src/policy.rs:185-205`); disabled stage, candidate absence, invalid stage mapping, past-due, event-ID exhaustion and enqueue-capacity failures remain indistinguishable on the actual scheduler path. Required correction: expose stable typed rejection codes/outcomes through the scheduler-owned report/trace boundary, with regressions for disabled-stage, candidate and capacity/error-code distinctions.

The workspace tests pass, but they do not exercise old checksummed envelopes without the policy fields. Quality remains blocked until these findings are corrected and retested.

# Fourth corrective impl result

Persistence decode now accepts both the current serialized policy representation and the legacy checksum representation with `autonomous_policy` / `autonomous_policy_requests` omitted. This preserves same-version additive compatibility without changing the schema version. The v0 migration checksum path uses the same legacy normalization.

The scheduler policy adapter now emits bounded, stable trace event names for each typed rejection variant, including disabled stage, candidate absence, invalid mapping, past-due request, event-ID exhaustion and population enqueue errors. The aggregate counters remain for existing observability.

Implementation verification: `cargo fmt --all -- --check`, `cargo check --workspace --lib` and `cargo check -p replatform-app --bins` passed. Tests were not run during `impl`; the next explicit `test` stage must add and execute legacy save/compacted checksum regressions and scheduler typed-rejection trace regressions.

# Fourth corrective test result

Added:

- `legacy_save_without_autonomous_policy_fields_keeps_checksum_compatibility`;
- `legacy_compacted_without_autonomous_policy_fields_keeps_checksum_compatibility`;
- scheduler trace assertion for `autonomous_policy_rejected_candidate_not_in_plan`.

Focused evidence: `cargo fmt --all -- --check`, policy 11/11 and persistence legacy-filter 7/7 passed. Full `cargo test --workspace` was not green before this correction because existing `tests::save::checksum_and_schema_rejections_happen_before_restore` failed during v0 migration with `IntegrityFailure`. The repeat test must verify both v0 checksum representations.

# Fifth corrective impl result

The v0 migration checksum validation now accepts either the checksum of the deserialized current-shaped payload or the checksum of the legacy representation with additive autonomous policy fields removed. This preserves existing v0 migration behavior while supporting genuinely old payloads.

Implementation verification: `cargo fmt --all -- --check`, `cargo check --workspace --lib` and `cargo check -p replatform-app --bins` passed. Repeat test is required; no tests were run during this impl stage.

# Fifth corrective test result

The repeat test confirms both v0 checksum representations: save and compacted artifacts with policy fields omitted, and the existing current-shaped v0 migration fixture. The scheduler trace regression confirms the stable `autonomous_policy_rejected_candidate_not_in_plan` event alongside aggregate counters.

Evidence:

- `cargo fmt --all -- --check` passed;
- `cargo test -p replatform-simulation policy` passed: 11 matching tests;
- `cargo test -p replatform-persistence legacy_` passed: 7 matching tests;
- `cargo test --workspace` passed: simulation 96, persistence 52, app 3, performance 4, all remaining crates and doc-tests passed.

Quality and repeat review remain pending explicit workflow transitions.
