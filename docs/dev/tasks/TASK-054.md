---
id: TASK-054
title: "Lifecycle-Aware Policy Eligibility"
status: done
current_step: done
step_status: completed
updated: 2026-08-26
---

# Цель

Зафиксировать policy-specific lifecycle eligibility для career, social, household и family/birth consumers без универсального неявного `AdultOnly` gate.

## Основание и verified baseline

- `simulation::lifecycle` канонически вычисляет `LifeStage`; TASK-043 доказала adult handoff newborn в обычные consumers.
- Текущие policies имеют неодинаковые и частично implicit preconditions; корректность не должна зависеть от порядка fixture/scheduler вызовов.
- Birth уже имеет canonical adult eligibility; остальные consumers требуют явного domain answer и commit-time повторной проверки.

## Task-local contract

- Для каждой затронутой policy определить допустимые stages, deterministic rejection/no-op outcome и transition-time revalidation.
- Child/Adult/Elder/Historical semantics не расширять без domain decision; eligibility проверяется по canonical state.
- Save/restore и compact/materialize сохраняют совместимость; policy не дублирует lifecycle owner и не мутирует state при rejection.

## Spec result — 2026-08-26

### Verified current behavior and gap

- `simulation::lifecycle::LifeStagePolicy::stage_at` канонически вычисляет `Newborn`, `Adult` или `Elder` по persisted birth tick и `world.time.tick`; `death_tick` отдельно делает lifecycle record terminal. `advance_lifecycle` обновляет stage, а `validate_lifecycle_state` проверяет active/dead identity consistency и event ledger.
- Birth policy в `simulation::policy::build_autonomous_birth_requests` уже требует live `Adult` parents, положительную relationship, same-household pair, canonical ordering и bounded pair/birth budgets. Однако apply-side `PopulationEventKind::BirthRequest` validation проверяет форму и membership, поэтому commit-time stage revalidation остаётся явным gap для queued stale requests.
- Career policy в `simulation::career` bounded/canonical and skips dead Sims and existing assignments, but currently has no explicit `LifeStage` gate. Relationship policy в `app::relationship_policy` rejects `Background`/`Historical` activity and busy/moving Sims, but does not read lifecycle stage. Household split policy skips terminal records but does not define a stage-specific rule.
- Existing `SimulationContextSnapshot`/compaction carry lifecycle and policy state through additive serde defaults. No separate universal policy-eligibility owner exists; introducing one would duplicate lifecycle ownership.

### Decisions

1. **Canonical eligibility helper, policy-specific rules.** Add a small lifecycle read/validation boundary in the owning domain and have each consumer call it at candidate selection and commit/apply time. Do not add an implicit global `AdultOnly` gate.
2. **Career.** Allow live `Adult` and `Elder` Sims; reject `Newborn` and terminal/dead records with a typed deterministic outcome. Existing assignment/work validation remains authoritative.
3. **Relationship/social.** Allow live `Adult` and `Elder` Sims when existing activity, need, position, busy and coordinator preconditions pass; reject `Newborn` and terminal records. This is an explicit policy decision, not a claim about all social mechanics.
4. **Household split.** Allow live `Adult` and `Elder` members subject to existing positive-relationship, source-size, destination-home and topology validation; reject `Newborn` and terminal members before queueing and revalidate before apply. No new household/family law is introduced.
5. **Birth/family.** Preserve the existing `Adult` parent rule. Both request generation and population apply must revalidate parent liveness, lifecycle stage, household membership and relationship/cooldown facts at the commit boundary; stale requests become typed `Ineligible`/lifecycle rejection without partial mutation.
6. **Historical and persistence semantics.** `Historical` activity and lifecycle terminal state are not interchangeable. Dead Sims remain non-consumers; no historical Sim is resurrected. Save/restore and compact/materialize retain existing lifecycle data and rejection semantics with additive/default-compatible fields only if required.
7. **Bounds and activation.** Reuse current per-policy candidate/request capacities and default-disabled autonomous stages. No new scheduler, demographic controller, fertility/genetics rule, mortality rule or balance tuning is part of this task.

## Ownership and Scope Ledger

| Surface | Canonical owner | In scope | Evidence required | Explicit non-claim |
| --- | --- | --- | --- | --- |
| Stage facts and terminal identity | `simulation::lifecycle` | read-only eligibility/revalidation inputs | stage-at-tick and terminal-state matrix | new lifecycle model or mortality |
| Career consumer | `simulation::career` | Adult/Elder live eligibility at selection and assignment | typed rejection, no assignment mutation, deterministic ordering | career progression/balance |
| Relationship consumer | `app::relationship_policy` + `simulation::social` | Adult/Elder live eligibility at selection and coordinator start | typed rejection/no-op and unchanged social state | universal social gate or new mechanics |
| Household consumer | `app::household_policy` + `simulation::population` | Adult/Elder member eligibility and stale queue rejection | no queued/committed split for forbidden stage | family law, cohabitation semantics |
| Birth consumer | `simulation::policy` + population/genealogy/lifecycle | preserve Adult parent rule and apply-time revalidation | stale parent request typed failure/no mutation | fertility/genetics |
| Persistence/replay | `persistence` + existing simulation snapshots | compatibility and continuation of eligibility inputs/outcomes | equal-seed/save-restore/compact continuation | historical catalog authority |

## Acceptance / verification plan

- Build a policy × lifecycle matrix for Newborn, Adult, Elder and terminal records, including candidate selection and commit-time stale-stage changes.
- Verify forbidden-stage paths return typed deterministic outcomes and leave relationships, career assignments, household membership, pending queues and lifecycle state unchanged.
- Verify allowed Adult/Elder paths continue through existing owners without a duplicate lifecycle registry or special child identity branch.
- Verify birth request generation and apply reject stale/non-Adult parents, while valid Adult parent behavior remains unchanged.
- Compare equal-seed runs and save/restore plus compact/materialize continuation at a policy decision boundary; compare canonical state, policy ledgers, outcomes and trace/provenance rather than replay hash alone.
- Run focused policy/lifecycle tests, workspace quality workflow and an opt-in characterization/headless path. Keep default autonomous stages disabled and label unsupported pre-adult semantics outside this contract.

## Residual risks intentionally preserved

This task does not establish a universal pre-adult rule for arbitrary future consumers, does not implement mortality or fertility, and does not prove production-scale, GUI, concurrent-writer or network/distributed execution. Existing caller ordering and lifecycle owner boundaries remain authoritative.

## Review findings — 2026-08-26

Review disposition: **CHANGES REQUESTED**.

1. **P1 — generic Birth envelope bypasses the Adult parent contract.** `build_autonomous_policy_plan` intentionally leaves `AutonomousPolicyStage::Birth` candidates unfiltered to preserve the legacy request envelope, but `PopulationEventKind::Birth` with non-empty `parents` is accepted through `register_birth_with_parents` without lifecycle-stage validation. A queued/stale Birth request can therefore use an explicit Newborn or Elder parent if it reaches this generic path, while TASK-054 requires the existing Adult parent rule and commit-time revalidation. Required: preserve legacy no-record compatibility where intended, but make parent-aware Birth apply validate live canonical Adult parents (and household/relationship facts where this path claims them), or narrow the event boundary and add focused no-mutation rejection evidence. The existing `BirthRequest` validation is correct but does not cover this sibling event variant.

Other reviewed surfaces—read-only lifecycle helper, Career/Relationship/Household Adult/Elder gates, Household apply revalidation, default behavior and persistence compatibility—are directionally consistent. No code changes were made during review. Corrective impl and repeat test/review require explicit approval.

## Repeat review — 2026-08-26

Review disposition: **APPROVED**. The corrective guard rejects explicit dead/Newborn/Elder parents on the generic parent-aware Birth apply path before genealogy/lifecycle mutation and preserves legacy payloads without lifecycle records. The focused regression proves typed `Ineligible`, unchanged world/lifecycle/genealogy state and consumed failed-event bookkeeping. Existing BirthRequest Adult validation, policy-specific Career/Relationship/Household gates, persistence compatibility and no-universal-gate decision remain consistent with the task contract. Residual: generic content Birth with legacy no-record parents intentionally retains its pre-lifecycle semantics; fertility, mortality, production scale, GUI and concurrent/distributed execution remain out of scope. Next explicit stage is quality.

## Corrective implementation 1 — 2026-08-26

- `PopulationEventKind::Birth` with non-empty parents now rejects explicit dead/Newborn/Elder parent records as `PopulationFailureCode::Ineligible` before delegating to genealogy/lifecycle mutation; records absent from legacy payloads remain compatible.
- Existing `BirthRequest` Adult validation is unchanged; no relationship/fertility rule or universal policy gate was added.
- `cargo fmt --all` and `cargo check --workspace --all-targets` pass. Repeat tests remain deferred to the explicit test transition.

## Ownership, scope и non-claims

Lifecycle остаётся owner stage facts; autonomy/policy owners принимают решения; population доставляет transitions. Вне scope: fertility/genetics, new social mechanics, demographic controller, mortality model, GUI и balance tuning.

Dependencies: TASK-020, TASK-021, TASK-032..036, TASK-043.

## Acceptance / verification

- Matrix tests cover allowed/forbidden stages per policy, typed outcomes and commit-time stale-stage rejection.
- Equal-seed and save/restore continuation preserve decisions and no-mutation rejection semantics.
- Integrated characterization distinguishes lifecycle bottleneck from policy/configuration bottleneck; no universal gate is inferred from one fixture.

## Docs result — 2026-08-26

### Итог

TASK-054 реализует policy-specific lifecycle eligibility без universal `AdultOnly` gate. Lifecycle остаётся canonical owner stage/terminal facts; Career, Relationship и Household используют live `Adult/Elder` eligibility с legacy compatibility для Sims без lifecycle metadata. Birth сохраняет existing `Adult` parent rule и теперь revalidates explicit parent records на generic parent-aware apply boundary.

### Изменённые артефакты

- `crates/simulation/src/lifecycle.rs` — read-only `current_life_stage` и `is_live_policy_eligible` boundaries.
- `crates/simulation/src/career.rs` — Career candidate/assignment lifecycle gate.
- `crates/simulation/src/policy.rs` — stage-aware candidate planning с сохранением generic Birth envelope compatibility.
- `crates/simulation/src/population.rs` — generic parent-aware Birth commit-time Adult/liveness rejection и Household split revalidation.
- `crates/app/src/relationship_policy.rs` — Relationship candidate/start revalidation.
- `crates/app/src/household_policy.rs` — Household candidate eligibility.
- `crates/app/src/autonomous_century.rs`, `crates/app/src/generational.rs` — opt-in fixture compatibility with explicit lifecycle stages.
- Focused test modules and `docs/dev/**` task records provide regression/evidence history.

### Evidence

- `cargo fmt --all -- --check` — pass.
- `cargo check --workspace --all-targets` — pass.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — pass after corrective lint implementation.
- `cargo test --workspace --quiet` — pass; simulation `120`, app `43`, all remaining workspace suites green.
- Focused matrix: Career `5/5`, policy `20/20`, Relationship `8/8`, Household `8/8`.
- `--autonomous-century` — exit 0; `sims=501`, `births=1`, `repeated_equal=true`, `continuation_equal=true`, `invariants=0`.
- `--generational-risk` — exit 0; Adult transition, Career assignment, downstream interaction and Household apply confirmed.
- `git status --short` unavailable because the working directory has no accessible Git metadata; no diff-based claim is made.

### Ограничения

Legacy no-record Sims intentionally retain pre-lifecycle consumer semantics. This task does not define eligibility for arbitrary future consumers, fertility/genetics, mortality, household law, balance tuning, production-scale behavior, GUI, concurrent/distributed execution or platform-specific persistence. Existing caller ordering and lifecycle/persistence owners remain authoritative.

Документация завершена; следующий явный переход — `done`.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-26 | Проверены lifecycle owner, birth/career/relationship/household consumers и persistence boundaries. Зафиксированы policy-specific Adult/Elder eligibility, commit-time stale revalidation, сохранение existing Adult birth rule, typed no-mutation rejection, additive compatibility и отсутствие universal AdultOnly gate; product code/tests не изменялись. Следующий явный переход — impl |
| impl | - [x] | completed | 2026-08-26 | Добавлен read-only `current_life_stage` lifecycle boundary; Career, Relationship и Household policy ограничивают consumers live Adult/Elder Sims, policy plan фильтрует stage candidates, Household split повторно проверяет stage перед canonical apply, а parent-aware generic Birth commit-time проверяет explicit live Adult parents. Legacy no-record path сохранён. Quality correction заменил `get(...).is_none()` на `!contains_key(...)`. `cargo fmt --all -- --check` и `cargo check --workspace --all-targets` прошли; следующий явный переход — repeat quality |
| test | - [x] | completed | 2026-08-26 | Repeat test после corrective impl: generic parent-aware Birth regression добавлен и policy suite прошёл 20/20; полный `cargo test --workspace --quiet` прошёл без failures (simulation 120, app 43, остальные suites green). Matrix eligibility, legacy compatibility, stale Household no-mutation и generic Birth Newborn rejection подтверждены; следующий явный переход — repeat review |
| review | - [x] | completed | 2026-08-26 | Repeat review: **APPROVED**. Generic parent-aware Birth теперь revalidates explicit live Adult parents before mutation; focused no-mutation regression и workspace repeat tests подтверждают закрытие P1. Legacy no-record compatibility и policy-specific gates сохранены. Следующий явный переход — quality |
| quality | - [x] | completed | 2026-08-26 | Repeat quality завершён: Git metadata недоступен; fmt/check/Clippy `-D warnings` прошли, `cargo test --workspace --quiet` прошёл без failures (simulation 120, app 43, остальные suites green). `--autonomous-century`: sims=501, births=1, repeated/continuation=true, invariants=0; `--generational-risk`: adult transition, career, downstream interaction и household apply подтверждены. Следующий явный переход — docs |
| docs | - [x] | completed | 2026-08-26 | Зафиксированы итоговый lifecycle-policy contract, изменённые артефакты, corrective review, quality/test/headless evidence, legacy compatibility и residual risks. Следующий явный переход — done |
| done | - [x] | completed | 2026-08-26 | Полный workflow завершён после явного перехода `done`. Реализация policy-specific lifecycle eligibility, корректирующая Birth revalidation, focused/full tests, review, quality evidence и документация зафиксированы; residual risks и unverified boundaries сохранены. |

## Закрытие

TASK-054 закрыта после полного workflow. Реализованный slice и evidence остаются описанными выше; дальнейшие cohabitation, mortality и integrated continuation вопросы переданы в TASK-055..058.
