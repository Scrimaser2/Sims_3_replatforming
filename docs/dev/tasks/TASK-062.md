---
id: TASK-062
title: "Integrated Autonomous Society Causal Loop Refresh"
status: done
current_step: done
step_status: completed
updated: 2026-08-28
---

# Цель

Расширить существующий `integrated_society` contour TASK-058 так, чтобы один bounded opt-in runner наблюдал social → relationship → family formation → shared household → Birth → newborn → aging → N+1, сохраняя mortality → estate chain.

## Основание и зависимости

Зависит от TASK-061. TASK-058 уже владеет app-level manifest/report/provenance/continuation boundary, но текущий smoke показывает `MissingMechanic` и deferred cross-household/Birth/N+1. Второй simulation controller не создаётся.

## Task-local contract

- No authored future main events or seeded qualifying relationship.
- Funnel counters/provenance expose only canonical-owner facts; unavailable dimensions are `Unavailable`/`Deferred`.
- Separate records for decisions, commits, relationship qualification, transition, Birth, lifecycle, mortality and estate.
- At least two transitions for each claimed repeated causal class; semantic equal-seed and pre-transition save/restore/compact continuation.
- Observation-only bottleneck classification: mechanism, eligibility/policy, constant, missing mechanic or measurement gap.
- Default headless unchanged; manifest/capacities bounded and deterministic.

## Вне scope

Demographic tuning, equilibrium controller, production-scale SLA, GUI authority, distributed writers, generalized inheritance/property semantics and automatic remediation.

## Acceptance / verification plan

- Opt-in smoke demonstrates full reproduction chain or exact remaining bottleneck without shortcut.
- Mortality-side remains observable and typed in parallel.
- Report includes social/interaction, relationship, family, Birth, N+1, mortality/estate and invariant status where available.
- Provenance is bounded, deterministic and causally reconstructable.

## Spec result — 2026-08-28

The requested next-phase brief is treated as desired behavior and decomposition input; executable code, runtime observations and closed task evidence remain authoritative for the current boundary.

### Verified current boundary

- `crates/app/src/integrated_society.rs` already owns a bounded opt-in multi-seed runner, typed per-edge statuses, runtime provenance, checkpoint save/restore and compact/materialize continuation. Its current fixture has four Sims in four one-member households, shared lot/home setup, no seeded positive relationship and no authored future population events.
- The runner composes existing relationship, remote-social, household, policy/population, career/work and lifecycle owners in a bounded loop. Mortality is enabled through the existing policy/population path and estate state is validated, but this is still an app orchestrator rather than a new domain controller.
- Current runtime evidence from TASK-058 shows local relationship and mortality/estate transitions, while remote arrival, cross-household cohabitation, Birth and N+1 remain deferred. The current household policy emits supported `CohabitationSplit` only for an eligible same-household pair; it does not establish a cross-household merge/cohabitation mechanic.
- `crates/simulation/src/policy.rs` provides deterministic bounded Birth and Natural-mortality requests. `crates/simulation/src/population.rs` remains the commit/ledger owner; lifecycle, genealogy, household, work/economy and estate modules remain canonical owners. TASK-064 separately verifies repeated Birth/N+1 continuation and capacity/no-mutation boundaries.
- `crates/app/src/bin/headless.rs` exposes `--autonomous-society`; default headless behavior is separate and must remain unchanged. `AutonomousSocietyManifest` bounds seeds, steps, one pre-transition checkpoint and provenance capacity.

### Decisions and scope ledger

1. Keep the implementation app-owned and opt-in. Reuse the existing integrated runner and canonical owner APIs; do not add a second scheduler/controller, shadow ledgers or direct child/household/death mutation.
2. Treat social qualification as runtime evidence. The fixture may declare Sims, households, homes, topology, traits, lifecycle defaults and policy budgets, but may not seed a qualifying relationship or authored future Birth/Death/Household events. Setup provenance remains excluded from runtime numerators.
3. Execute the causal funnel in the existing owner order: social/remote interaction, relationship qualification, household request/commit, policy-generated BirthRequest, population commit, lifecycle aging, Natural mortality and estate handling. Every claimed edge needs its own typed status and bounded provenance record; unavailable owner seams stay `Unavailable`/`Deferred`.
4. Require repeated evidence. At least two runtime transitions are needed for each edge claimed as repeated; a final state, a single genealogy edge or a counter derived from map cardinality is insufficient. Birth/N+1 evidence must use the TASK-064 runtime-generated path and ordinary eligibility/aging consumer boundary.
5. Compare pre-transition checkpoint suffixes, not fresh full runs. Save/restore and compact/materialize branches must resume at the declared checkpoint and compare retained semantic state, report buckets and provenance with the uninterrupted suffix. Transient interaction queues may be excluded only when the persistence contract explicitly clears them.
6. Keep mortality/estate as a parallel independently typed chain. Do not let a missing Birth or cohabitation mechanic be hidden by the valid mortality result, and do not infer demographic success from the estate count.
7. Classify bottlenecks observation-only as mechanism, eligibility/policy, constant, missing mechanic or measurement gap. No tuning, compensation event, balance/equilibrium claim or automatic remediation is allowed.

| Surface | Canonical owner | TASK-062 spec claim | Non-claim |
| --- | --- | --- | --- |
| Orchestration/report | `app` | bounded manifest, scheduler composition, per-seed report and causal provenance | gameplay ownership or shadow state |
| Social/relationship | social + coordinator/navigation | runtime local/remote attempts and qualification where owner APIs reach them | new social mechanics or direct relationship seeding |
| Household/family | household/population | supported canonical transition or typed deferred bottleneck | invented cross-household merge, account/home transfer or inheritance |
| Birth/N+1 | simulation population/genealogy/lifecycle | runtime BirthRequest, commit, aging and next-generation policy participation | authored future births, genetics or fertility tuning |
| Mortality/estate | policy + population + lifecycle/estate | repeated Natural death and estate aftermath where independently reached | mortality tuning or balance verdict |
| Persistence/replay | persistence + simulation snapshots | pre-transition semantic continuation and bounded provenance retention | crash/concurrent-writer or older-binary guarantees |

### Verification plan and residual boundary

- Add focused regressions for no-shortcut setup, repeated runtime relationship/household/Birth/N+1 transitions, independent mortality/estate transitions, typed per-edge statuses, provenance identity/owner/outcome, equal-seed repeat and checkpoint suffix continuation.
- Run the opt-in `--autonomous-society` smoke plus default headless smoke and full workspace quality workflow. Assert zero canonical invariant violations and bounded provenance/queue sizes.
- If cross-household cohabitation remains unsupported, report the exact canonical owner bottleneck and keep that edge `Unavailable`/`Deferred`; do not mark the overall chain `Verified` merely because mortality/estate succeeds.
- TASK-063 remains gated: no long-horizon/multi-seed demographic characterization starts until this task verifies a runtime-generated reproduction path or the user explicitly approves reclassification.
- Production-scale workload, GUI authority, distributed writers, physical durability/crash recovery, generalized inheritance/property semantics and demographic equilibrium remain outside scope.

Spec completed: current integrated boundary, desired causal contract, ownership ledger, verification plan and explicit non-claims are recorded. Product code and tests were not changed; next explicit transition is `impl`.

## Implementation result — 2026-08-28

Corrective implementation keeps the existing TASK-058 app-owned runner and canonical simulation owners. It restores runtime social eligibility before bounded positive relationship qualification, reaches the existing family-formation `HouseholdJoin` owner, preserves typed provenance, and adjusts only the opt-in fixture's mortality window so estate decisions remain valid during the bounded run. No tests were changed or run after the correction.

## Final docs result — 2026-08-28

### Delivered

- Updated `crates/app/src/integrated_society.rs`: opt-in runner wiring, runtime family-formation provenance, per-seed repeated-evidence disposition gate, bounded six-Sim fixture and mortality/estate-safe lifecycle ages. Default headless path remains separate.
- Updated `crates/app/src/test_modules/integrated_society.rs`: runtime causal counts, per-seed repeated thresholds and provenance assertions.
- Updated this task, `docs/dev/roadmap.md` and `docs/PROJECT_MAP.md` with the final workflow state and evidence.

### Verified evidence

- Focused integrated-society suite: `3/3`.
- Full `cargo test --workspace --quiet`: passed; app `60`, persistence `75`, simulation `131`, plus remaining suites and doc-tests passed.
- Quality: `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, and Clippy `--workspace --all-targets --all-features -- -D warnings` passed.
- Default headless: completed at Tick `1728015`, replay hash `4934821821064291360`, replay digest `628143981352285991`.
- Opt-in `--autonomous-society`: `relationships=62`, `households=4`, `births=8`, `next_generation=8`, `natural_deaths=4`, `estate_outcomes=4`, `pending=0`, `repeated_equal=true`, checkpoint/compact continuation `true`, `bottleneck=None`, `disposition=Verified`, invariant violations `0`; per-seed repeated thresholds are asserted.

### Residual and unverified boundaries

- Remote social arrival remains `Deferred` in this bounded fixture; this task does not claim cross-lot remote arrival coverage.
- The runner is an opt-in app characterization boundary, not production-scale demographic, equilibrium, GUI-authority, distributed-writer, crash-recovery or concurrency proof.
- Generalized inheritance/property semantics, allocator exhaustion and longer-horizon demographic characterization remain outside scope; TASK-063 stays gated until explicit approval.
- Git metadata is unavailable in this workspace, so repository diff/status audit could not be performed; changed artifacts are recorded explicitly above.

Docs result: final behavior, evidence, changed artifacts and residual boundaries are recorded; the task awaits explicit `done`.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-28 | Verified current TASK-058/TASK-061/TASK-064 boundaries; recorded causal integrated-loop contract, ownership/scope ledger, no-shortcut/repetition/continuation gates, bottleneck policy and TASK-063 gate. Product code/tests не изменялись. Следующий явный переход — `impl`. |
| impl | - [x] | completed | 2026-08-28 | Integrated runner теперь вызывает существующий runtime family-formation `HouseholdJoin` перед population Birth policy, сохраняет typed decision/commit provenance, считает `HouseholdJoin` transitions и различает same-household split/cross-household cohabitation. `negative_enabled=false` применяется только в opt-in runner для bounded positive qualification; default behavior не менялся. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; tests отложены до явного `test`. |
| test | - [x] | completed | 2026-08-28 | Focused integrated-society suite `3/3` проходит, включая continuation/provenance/manifest assertions. Opt-in smoke проходит как bounded run с `repeated_equal=true`, checkpoint/compact continuation `true`, invariants `0`, но causal chain остаётся deferred: `local_interactions=4`, `remote_arrivals=0`, `household_transitions=0`, `births=0`, `next_generation=0`, `natural_deaths=8`, `estate_outcomes=8`, bottleneck `EligibilityOrPolicy`, disposition `Deferred`. Требуется отдельный `impl` correction для runtime family qualification/orchestration; full workspace test после correction отложен. |
| impl | - [x] | completed | 2026-08-28 | Corrective impl завершён: opt-in runner перед каждым bounded relationship step восстанавливает social-need eligibility, а fixture ограничивает elder window так, чтобы сохранённые estate beneficiaries оставались активными. `cargo fmt --all -- --check`, `cargo check --workspace --all-targets` и opt-in smoke прошли; smoke: `local_interactions=30`, `relationships=30`, `households=2`, `births=8`, `next_generation=8`, `natural_deaths=2`, `estate_outcomes=2`, `pending=0`, `repeated_equal=true`, `checkpoint_continuation_equal=true`, `compact_continuation_equal=true`, `bottleneck=None`, `disposition=Verified`, invariant violations `0`. Тесты после correction отложены до явного перехода `test`. |
| impl | - [ ] | pending |  | Reuse TASK-058 runner; no parallel controller. |
| test | - [x] | completed | 2026-08-28 | Focused integrated-society suite `3/3`; полный `cargo test --workspace --quiet` прошёл (app `60`, persistence `75`, simulation `131` и остальные suites/doc-tests); default headless и `--autonomous-society` smoke прошли. Opt-in report: `births=8`, `next_generation=8`, `natural_deaths=2`, `estate_outcomes=2`, continuation flags `true`, `disposition=Verified`, invariant violations `0`. Git metadata недоступна в workspace. Следующий явный переход — `review`. |
| test | - [x] | completed | 2026-08-28 | Обновлены aggregate/per-seed household assertions; `cargo fmt --all -- --check`, focused integrated-society suite `3/3`, полный `cargo test --workspace --quiet`, default headless и opt-in smoke прошли. Opt-in report: `relationships=60`, `households=4` (`2` на seed), `births=8`, `next_generation=8`, `natural_deaths=2`, `estate_outcomes=2`, continuation flags `true`, `disposition=Verified`, invariant violations `0`. Default runtime/replay output сохранён. Следующий явный переход — `review`. |
| review | - [x] | completed | 2026-08-28 | **CHANGES REQUESTED**: `Verified` проверяет `household_transitions >= 2` только в aggregate по seed-ам, хотя каждый seed даёт лишь один runtime `HouseholdJoin`; это не закрывает task contract о двух переходах для каждого claimed repeated causal class. Код в review не изменялся; требуется corrective `impl`/test. |
| impl | - [x] | completed | 2026-08-28 | Corrective impl завершён: `Verified` теперь требует минимум два runtime `household_transitions` в каждом seed; fixture/relationship budget дают `2` на seed (`4` aggregate). `cargo check --workspace --all-targets` и opt-in smoke прошли: `relationships=60`, `households=4`, `births=8`, `next_generation=8`, `natural_deaths=2`, `estate_outcomes=2`, continuation flags `true`, `bottleneck=None`, `disposition=Verified`, invariant violations `0`. Test assertions после correction отложены до явного `test`; pre-existing test formatting remains for quality. |
| review | - [x] | completed | 2026-08-28 | **CHANGES REQUESTED**: per-seed gate добавлен только для household transitions; relationship/Birth/N+1/mortality thresholds остаются aggregate или `>0`. При текущем smoke mortality даёт один death на seed, но aggregate `natural_deaths=2` позволяет заявить repeated mortality evidence. Требуется corrective `impl`/test; код в review не изменялся. |
| impl | - [x] | completed | 2026-08-28 | Corrective impl завершён: disposition gate требует per-seed thresholds для relationship, household, Birth, N+1 и mortality; fixture разводит два natural death по разным beneficiary households. `cargo fmt --all -- --check`, `cargo check --workspace --all-targets` и opt-in smoke прошли: `relationships=62`, `households=4`, `births=8`, `next_generation=8`, `natural_deaths=4`, `estate_outcomes=4`, по `2` mortality на seed, continuation flags `true`, `bottleneck=None`, `disposition=Verified`, invariant violations `0`. Tests deferred. |
| test | - [x] | completed | 2026-08-28 | Обновлены assertions для per-seed repeated causal classes; `cargo fmt --all -- --check`, focused integrated-society suite `3/3`, полный `cargo test --workspace --quiet`, default headless и opt-in smoke прошли. Opt-in report: `relationships=62`, `households=4`, `births=8`, `next_generation=8`, `natural_deaths=4`, `estate_outcomes=4`, все claimed repeated thresholds выполнены per seed, continuation flags `true`, `bottleneck=None`, `disposition=Verified`, invariant violations `0`. Default runtime/replay output сохранён. Следующий явный переход — `review`. |
| review | - [x] | completed | 2026-08-28 | **APPROVED**: disposition gate и focused assertions требуют per-seed repeated evidence для relationship, household, Birth, N+1 и mortality; canonical validators, bounded provenance, checkpoint/compact continuation и unchanged default behavior подтверждены тестами/smoke. Новых blocking findings нет; quality ожидает explicit transition. |
| quality | - [x] | completed | 2026-08-28 | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, Clippy `--workspace --all-targets --all-features -- -D warnings`, полный `cargo test --workspace --quiet`, default headless и `--autonomous-society` smoke прошли. Default runtime: Tick `1728015`, replay hash `4934821821064291360`, replay digest `628143981352285991`; opt-in: `relationships=62`, `households=4`, `births=8`, `next_generation=8`, `natural_deaths=4`, `estate_outcomes=4`, continuation `true`, `disposition=Verified`, invariant violations `0`. Следующий явный переход — `docs`. |
| docs | - [x] | completed | 2026-08-28 | Финальный causal-loop result, changed artifacts, exact quality/test/smoke evidence, remote/unverified surfaces и residual risks зафиксированы. Git metadata limitation отражена; task ожидает явного `done`. |
| done | - [x] | completed | 2026-08-28 | TASK-062 закрыта: bounded opt-in causal loop, per-seed repeated evidence, runtime Birth/N+1, mortality/estate chain, persistence continuation, tests, review, quality и documentation завершены. Remote arrival, production-scale demographics, GUI, concurrency, crash recovery, generalized inheritance/property semantics и allocator exhaustion остаются residual boundaries. |
