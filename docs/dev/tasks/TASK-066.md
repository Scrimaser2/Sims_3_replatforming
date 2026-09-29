---
id: TASK-066
title: "Social Eligibility and Candidate Funnel Diagnosis"
status: done
current_step: done
step_status: completed
updated: 2026-09-24
---

# Цель

Установить, что именно означает вход `social_eligibility` и как bounded relationship policy формирует actor/target candidates. Результат — согласованные единицы измерения, проверяемый breakdown отбора и evidence по cohort coverage; продуктовые правила пока не менять.

# Основание и зависимости

Продолжает TASK-065: report показывает `social_to_interaction` как `Unresolved / measurement gap`; сохранённый TASK-065 run имел `runtime_born=0`, `runtime_born_policy_participants=0`, `G2+=0`. Код раскрывает две конкретные границы измерения: demographic report суммирует `candidates_considered` после policy filters по checkpoint, а bounded policy выбирает actor/target только из первых `max_candidates` Sims. Требуется отделить эти code facts от runtime outcome и определить корректную единицу funnel counters.

Зависимости: TASK-065. Следующая TASK-067 использует найденные значения и definitions.

# Предварительный scope

- На `spec` проверить фактический расчёт eligibility, candidate prefix, canonical ordering, policy budgets и run aggregation; разделить source-level implementation от runtime evidence.
- При последующем одобрении определить минимальную bounded app-owned instrumentation, которая различает eligible population, prefix truncation, фильтры и pair budget без второго source of truth.
- Сохранить текущие policy semantics, default runtime, serialization и persistence contracts.
- Не менять thresholds, candidate ordering, planner, simulation owner или gameplay balance.

## Spec result — 2026-09-23

### Проверенное текущее поведение

- `crates/app/src/milestone.rs::build_milestone_fixture` строит canonical Sims с ID `1..=500`. `crates/app/src/demographic_characterization.rs::advance_profile` вызывает relationship policy на каждом checkpoint с `max_candidates=8`, `max_pairs_per_step=2`; перед вызовом social need каждого Sim выставляется в `0.2`.
- `crates/simulation/src/types.rs::has_canonical_sim_order` требует строго возрастающий `SimId`. `crates/app/src/relationship_policy.rs::advance_autonomous_relationship_policy` берёт `.iter().take(max_candidates)` до фильтров; следовательно, при этой fixture policy доступен только cohort `SimId(1..=8)` как actor candidates и targets. `crates/simulation/src/population.rs::next_sim_id_candidate` назначает Birth ID выше максимального существующего. Поэтому runtime-born Sims не могут попасть в этот relationship candidate pool при текущем `max_candidates=8`, даже если остальные eligibility filters их пропускают. Это подтверждённое ограничение выборки на уровне кода, но не самостоятельное runtime доказательство полного `social_to_interaction` causal chain.
- `is_live_policy_eligible` допускает существующий live Sim без lifecycle record для legacy compatibility; с record допускает только живых Adult/Elder. Relationship policy затем последовательно исключает `Background`/`Historical`, social need `>= SOCIAL_NEED_INTENT_THRESHOLD`, и Sims с front action `Queued`/`Running`. Busy set формируется в том же bounded prefix.
- `candidates_considered` — число оставшихся actor candidate IDs после этих filters, не число всех eligible Sims в мире и не число попыток interaction. `select_local_target` ищет минимальный candidate ID кроме actor, требуя тот же lot, position, отсутствие movement и отсутствие busy state. Actor без lot или без такого target не образует пару. `pairs_considered` увеличивается для уникальной пары после выбора target, но до cooldown check; затем действует `max_pairs_per_step`.
- Demographic runner складывает `candidates_considered` по checkpoints. Один Sim может учитываться снова на каждом checkpoint. В `relationship_rate_bps` это repeated actor-candidate visits делятся на positive relationship interaction completions; completion относится к паре, поэтому numerator и denominator не являются взаимно-однозначными событиями/единицами конверсии. Существующий report не сохраняет prefix truncation, sequential filter counts, no-target reasons или pair-budget remainder.
- `AutonomousRelationshipConfig` default-disabled; `AutonomousRelationshipReport` и функция публичны в `replatform-app`, но report не сериализуется. Demographic report — app-owned bounded output; save/compact continuation сравнивает retained semantic state и report, а не сохраняет эти локальные checkpoint accumulators в persistence.
- TASK-065 зафиксировал bounded output `runtime_born=0` и `G2+=0`. Исполняемый профиль устанавливает active-Sim cap равным стартовым 500 Sims, что является отдельной upstream Birth-capacity границей и остаётся вне TASK-066.

### Принятый task-local contract

- Диагностика должна различать total world population, bounded prefix size, sequential actor exclusions, post-filter actor candidate visits, actors without a feasible local target, unique pair consideration, cooldown skips и actors/potential work left behind by pair budget. Не делать дополнительный full-world pass; счётчики получать в существующих bounded loops.
- Для repeated checkpoints отдельно обозначить `visits/opportunities` и distinct Sim identities, если identity metric нужна; не называть repeated visits уникальными Sims.
- Считать eligibility, actor candidacy, pair availability и completed interaction разными стадиями с разными единицами. Не интерпретировать candidate visits → dyadic completions как causal conversion rate и не повышать `social_to_interaction` до confirmed bottleneck только по такому отношению.
- Сохранить prefix selection/order, filters, budgets, cooldown, default-disabled runtime, coordinator ownership, simulation semantics и persistence schema. Никакого policy rotation/fairness/tuning в этой задаче.
- Новые observations остаются app-owned и bounded. Не менять save schema: per-run/per-checkpoint counters не являются canonical simulation state. Сохранить deterministic report/repeat и TASK-065 continuation expectations.

### Implementation surface после отдельного перехода

Ограниченный app diagnostic расширяет relationship report/characterization так, чтобы counters снимались в существующем bounded selection path и были агрегированы по каждому seed × horizon. Перед выбором публичной формы additive report fields необходимо сохранить существующие call sites; не добавлять вторую policy implementation или новый simulation owner. Если exact filter provenance требует дублировать predicate logic, остановиться и выбрать общий bounded decision result внутри существующего app policy boundary.

### Acceptance / verification plan

- Для 500-Sim fixture каждый checkpoint показывает prefix `8` из population `500`; IDs вне prefix (включая runtime-born IDs выше текущего максимума) не отражаются как policy candidates.
- Независимые deterministic cases различают sequential actor filters, отсутствие локального target, cooldown и pair budget; assertions проверяют точные значения, а не повторяют production formula.
- Demographic report называет candidate visit denominator и dyadic completion numerator отдельно; не формирует причинное `social_to_interaction` ranking из несовпадающих единиц.
- Equal-seed report repeat и existing save/restore plus compact/materialize continuation сохраняют equality; canonical runtime/persistence state не изменён диагностикой.
- Runtime causal finding ограничивается измеренными seed/horizon observations. Исходное TASK-065 `runtime_born=0` остаётся историческим evidence, а не результатом повторного запуска.

### Открытые вопросы и residual boundaries

- Exact per-filter counts должны быть mutually exclusive в documented predicate order; implementation review проверит, что они собираются в том же bounded pass.
- Public report evolution должен сохранять существующие constructors/callers; решается в impl после проверки call sites.
- Этот spec локализует structural cohort truncation в текущем profile, но причины отсутствия successful local pair и downstream relationship qualification требуют runtime breakdown. TASK-067 отвечает за dispatch/commit causes.
- Runtime policy effects вне opt-in demographic profile, fairness over arbitrary world sizes, production-scale throughput, GUI authority и allocator-capacity changes не проверяются здесь.

### Runtime evidence

- `cargo run -p replatform-app --bin replatform-headless -- --demographic-characterization` завершилась успешно после первой полной локальной сборки (5m 53s).
- Output: `profiles=9`, `repeated_equal=true`, `continuation_equal=true`, `invariants=0`, `g0=500`, `g1=0`, `g2_plus=0`, `runtime_born=0`, `runtime_born_policy_participants=0`, `generational_status=Deferred`, `observed_shortfall=social_to_interaction`.
- CLI summary не печатает per-profile/per-checkpoint `candidates_considered` и не позволяет подтвердить фактические eligibility/filter/pair counters для каждого seed × horizon. Никакой count из source code не представлен как observed runtime count.

Product code и tests на `spec` не менялись. Следующий явный переход — `impl`.

# Критерии результата

- Каждый counter имеет точное определение, owner, denominator и aggregation boundary.
- Отдельно видны причины нулевого выхода: no eligible Sims, prefix/budget truncation, no viable local target либо measurement unavailable.
- Equal-seed и bounded continuation expectations определены, если потребуется новый report state.
- Causal status остаётся `Unresolved`, пока runtime evidence не локализует переход.

# Вне scope

Interaction dispatch/commit failure analysis (TASK-067), downstream relationship/family/Birth diagnosis (TASK-068), policy tuning, remote-social redesign и implementation до отдельного перехода.

## Итог реализации и evidence

В `crates/app/src/relationship_policy.rs` добавлены bounded typed selection diagnostics, снятые в существующем policy pass, и additive opt-in entrypoint `advance_autonomous_relationship_policy_with_diagnostics`. Существующие `AutonomousRelationshipReport` и `advance_autonomous_relationship_policy` сохранены. Диагностика различает population/prefix, взаимоисключающие sequential exclusions, actor candidates, availability локальной цели, duplicate pairs и остаток pair budget; cooldown и interaction outcomes остаются отдельными counters.

`run_demographic_characterization_with_diagnostics` возвращает отдельные selection aggregates на каждый seed × horizon. Повторные checkpoint observations названы visits, не unique Sims; диагностика включена в repeat/continuation comparison, но не добавлена в canonical persistence state/schema. Headless `--demographic-characterization` печатает breakdown для каждого профиля.

### Quality evidence

- `cargo fmt --all -- --check` — passed.
- `cargo check --workspace --all-targets` — passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed.
- `cargo test --workspace --quiet` — все workspace test targets passed.
- `cargo test -p replatform-app relationship_policy_tests` — 13 passed, 0 failed; покрыты lifecycle/social-need/inactive/busy exclusions, `Queued` и `Running`, precedence, prefix, target absence, pair budget и cooldown.
- `cargo run -p replatform-app --bin replatform-headless -- --demographic-characterization` — passed: 9 profiles, `repeated_equal=true`, `continuation_equal=true`, `invariants=0`.

### Наблюдения bounded smoke

Каждый из 9 seed × horizon profiles сообщил 10 evaluated steps, population observation total 4,990, prefix visits 80, outside-prefix observations 4,910, exclusions 0, candidate visits 80, actors with local target 0, actors without local target 80, unique pairs 0 и interactions 0. В этом opt-in профиле все actor candidates, следовательно, не нашли feasible local target. Это ограничено данной fixture/configuration и не доказывает production-wide или универсальную causal причину `social_to_interaction`; общий causal status остаётся unresolved. Dispatch/commit failure analysis относится к TASK-067.

### Residual boundaries

- В workspace отсутствует `.git`; Git status и full diff/base/candidate binding не доступны.
- Runtime evidence ограничено default demographic manifest (3 seeds × 3 horizons) и app headless harness; production workloads, deployment, GUI, performance SLA и произвольные размеры мира не проверялись.
- Population/prefix/filter counters здесь суммируются по checkpoints и не хранят отдельную историю каждого шага; population totals и visits не являются distinct-Sim counts.
- Причины downstream dispatch/commit и иные policy configurations находятся вне TASK-066.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-09-23 | Проверены policy/lifecycle/milestone/persistence boundaries и app report aggregation. Source-level: 500 IDs `1..500`, policy prefix 8, monotonic Birth IDs, filters и pair selection; counters сейчас суммируют repeated candidate visits, а numerator — dyadic completions. Opt-in command `cargo run -p replatform-app --bin replatform-headless -- --demographic-characterization` прошёл: 9 profiles, repeat/continuation true, invariants 0, runtime-born 0, G2+ 0, observed shortfall `social_to_interaction`. CLI не выводит per-profile candidate breakdown. Product code/tests unchanged; next explicit transition is `impl`. |
| impl | - [x] | completed | 2026-09-23 | Добавлены bounded typed selection counters в существующий policy pass и отдельные opt-in diagnostic entrypoints; прежние report structs/functions и serialized/persistence contracts сохранены. Demographic diagnostics агрегируют repeated visits по seed × horizon и участвуют в repeat/continuation equality; headless печатает breakdown для каждого профиля. Scoped rustfmt check и `cargo check -p replatform-app --all-targets` прошли. Tests не менялись и не запускались; Git diff/status недоступны без repository metadata. Файл demographic_characterization.rs (1062 строки до правки) рассмотрен на декомпозицию; code оставлен у app-owned report/orchestration, поскольку изменение не переносит ownership и не требует отдельной границы. Следующий явный переход — `test`. |
| test | - [x] | completed | 2026-09-24 | Закрыт finding независимого reviewer только test changes: добавлены точные assertions для `excluded_inactive`, `excluded_busy` отдельно для `Queued` и `Running`, и overlap case доказывает, что inactive attribution имеет precedence над busy. `cargo fmt --all -- --check` прошёл; `cargo test -p replatform-app relationship_policy_tests` прошёл: 13 passed, 0 failed. Product code не менялся. `.git` отсутствует, поэтому status/diff недоступны. Следующий переход — повторный `review`, требуется явное подтверждение. |
| review | - [x] | completed | 2026-09-24 | Независимый read-only subagent `Goodall`: `APPROVED`, actionable findings не обнаружены. Подтверждены точные inactive-only assertions, Queued/Running busy cases и overlap precedence, плюс policy filtering, repeated-visit aggregation, legacy API/persistence compatibility и CLI profile mapping. Агент tests не запускал; актуальный локальный evidence: `cargo fmt --all -- --check` и `cargo test -p replatform-app relationship_policy_tests` — 13 passed, 0 failed. `.git` отсутствует, поэтому verdict ограничен текущим source/task contract и не подтверждает конкретный diff/base/candidate. Следующий явный переход — `quality`. |
| quality | - [x] | completed | 2026-09-24 | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --quiet` и `cargo run -p replatform-app --bin replatform-headless -- --demographic-characterization` прошли. Smoke: 9 profiles, repeat/continuation true, invariants 0; каждый профиль показал population observation total 4,990, prefix visits 80, actor candidate visits 80, без local target 80, pair/start/completion 0. Это bounded opt-in harness evidence; production/runtime-wide causal claim не делается. `.git` отсутствует, status/diff недоступны. Следующий явный переход — `docs`. |
| docs | - [x] | completed | 2026-09-24 | TASK-066 итоговый contract, API/persistence compatibility, focused/workspace test evidence, exact 9-profile smoke observations и non-claims записаны здесь; PROJECT_MAP обновлена с актуальным статусом и результатом очереди TASK-066..068. Consistency pass подтвердил актуальный snapshot; `.git` отсутствует, Git diff/status недоступны. Следующий workflow переход — `done`. |
| done | - [x] | completed | 2026-09-24 | TASK-066 закрыта после завершения и подтверждения всех этапов `spec → impl → test → review → quality → docs → done`. Bounded selection diagnostics, regression/quality evidence, независимый review и residual limits зафиксированы. TASK-067/068 остаются отдельными готовыми задачами; их workflow не запускался. `.git` отсутствует, candidate diff/base не подтверждён. |
