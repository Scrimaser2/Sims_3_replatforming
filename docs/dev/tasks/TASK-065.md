---
id: TASK-065
title: "Autonomous Society Causal Bottleneck Discovery"
status: done
current_step: done
step_status: completed
updated: 2026-08-28
---

# Цель

На основе существующих autonomous runs определить, как ведёт себя общество на длинном горизонте и какое конкретное ограничение сильнее всего мешает самостоятельному поддержанию многопоколенного общества. Результат — evidence-backed ranked causal bottleneck report, а не заранее выбранная gameplay-механика.

# Основание и зависимости

Зависит от TASK-062, TASK-063 и TASK-064. TASK-062 подтвердил bounded causal loop relationship → household formation → Birth → newborn/N+1 и параллельную mortality → estate chain. TASK-063 уже добавил bounded 500-Sim/100-household characterization для 3 seeds × 10/50/100 лет с funnel/rate metrics, provenance, deterministic repeat и persistence continuation. TASK-064 закрыл bounded repeated Birth/N+1 residual-risk slice. Этот task должен использовать эти seams и не подменять их новым scheduler, controller или source of truth.

# Task-local contract

- Провести observation-only characterization на существующих bounded deterministic manifests: начальный профиль 500 Sims / 100 households, несколько seeds и horizons 10/50/100 лет; расширять bounds только после оценки стоимости и boundedness.
- Для каждого `seed × horizon` сохранить абсолютные counters, denominators, conversion rates, lifecycle и household distributions, genealogy depth (G0/G1/G2+), Birth/death balance, family funnel, estate/economy outcomes, pending/applied/failed events, typed bottlenecks, provenance overflow и invariant violations.
- Отдельно проверить, возвращаются ли runtime-born Sims через обычный autonomous policy loop и создают ли G2+ без fixture-only/N+1 shortcut. Большое число G1 детей само по себе не считать доказательством self-sustaining society.
- Разобрать retained-empty semantics: total/occupied/empty households, household size distribution, homes/accounts/objects на empty households и долю household identities, выпавших из активной simulation. GC и новые property/inheritance semantics не вводить.
- Для remote social явно различать `Deferred`, `Unavailable` и наблюдаемое ограничение; не считать remote social необходимым только из-за отсутствия Verified evidence.
- Для каждого существенного падения conversion восстановить цепь `social eligibility → interaction → relationship qualification → family decision → HouseholdJoin → Birth eligibility → BirthRequest → newborn → aging → N+1 participation → mortality → estate` и классифицировать причину как `mechanism`, `eligibility/policy`, `constant`, `capacity`, `missing mechanic` или `measurement gap`.
- Ранжировать ограничения по причинному влиянию на generational continuation. Для каждого ограничения записать `Observation → Evidence → Causal location → Classification → Impact → Existing owner → Missing capability`, если она действительно отсутствует.
- Завершить направление выбором только первого подтверждённого bottleneck и описанием следующего implementation direction. Не создавать заранее TASK-066+ под fertility, mortality, remote social, GC или inheritance.

# Verified current boundary

- `crates/app/src/demographic_characterization.rs` владеет opt-in bounded report с seeds/horizons, population/lifecycle/household/genealogy/estate/economy counters, relationship/family funnel, basis-point rates, provenance/overflow и typed remote status.
- `crates/app/src/integrated_society.rs` и `crates/app/src/autonomous_century.rs` предоставляют app-owned orchestration и checkpoint reports; canonical population, lifecycle, genealogy, household, estate и policy invariants остаются в `crates/simulation/src/`.
- Existing evidence verifies deterministic repeat and save/load/compact continuation for bounded reports, но сама устойчивость общества на 10–100-летнем горизонте и causal ranking ещё не установлены. Код, compilation и passing tests не считаются runtime доказательством непроверенных dimensions.
- Remote arrival остаётся Deferred в текущем bounded fixture; это observation boundary, не решение о необходимости remote social.
- Allocator exhaustion, production-scale execution, demographic realism/equilibrium, GUI authority, concurrency/distributed execution и crash/power-loss guarantees остаются unverified/out of scope.

# Аналитические вопросы и гипотезы для различения

Это не заранее выбранные причины, а проверяемые направления:

1. Population decline/growth может быть следствием Birth-vs-natural-mortality balance, но вывод допустим только при per-seed/per-horizon denominators и typed event accounting.
2. Низкий Birth rate может находиться в social eligibility, relationship qualification, family decision, household capacity, Birth eligibility/commit или N+1 return; final population недостаточна для локализации.
3. Низкий genealogy depth может быть следствием lifecycle/age-window policy, отсутствия ordinary consumer participation, household accumulation или measurement gap.
4. Рост empty households и retained assets может стать structural/economic bottleneck, но только если он коррелирует с потерей active simulation capacity или downstream transition failures.
5. Remote social может быть limiting factor, topology-irrelevant, orchestration gap, отсутствием runtime opportunity или measurement gap; report обязан различать эти cases.

# Scope ledger

| Surface | Existing owner/evidence | In scope | Explicit non-claim |
| --- | --- | --- | --- |
| Characterization/orchestration | `app` reports and existing runners | bounded manifest, per-seed/horizon causal observations and ranking | new scheduler/controller or gameplay ownership |
| Social/relationship/family | autonomy, relationship, household and population owners | denominators, conversions, typed unavailable/deferred causes | remote rewrite, marriage/divorce or new family mechanic |
| Birth/N+1/lifecycle | simulation population, genealogy, lifecycle | G2+ depth and ordinary policy participation | fertility tuning, genetics or equilibrium |
| Household/economy/estate | simulation household/economy/estate | retained-empty and structural-leftover diagnostics | GC, inheritance/property redesign |
| Persistence/replay | persistence save/restore/compaction | repeat equality and continuation equality for retained state | crash durability, concurrent writers, older-binary compatibility |
| Bottleneck decision | report plus verified runtime evidence | ranked causal report and one next direction | pre-decomposed implementation backlog |

# Вне scope

Не реализовывать заранее fertility/mortality balancing, population target/equilibrium controller, marriage/divorce, inheritance/property transfer, empty-household GC, genetics/names, remote-social rewrite, GUI, production concurrency redesign или distributed simulation. Не подменять `Unavailable`/`Deferred` эвристическими proxy и не считать setup fixture runtime evidence.

# Acceptance / verification plan

- Bounded manifest валиден, deterministic и отражает per-seed/per-horizon результаты без silently dropped profiles.
- Report позволяет восстановить полный causal funnel с raw counters, denominators, rates, outcome/provenance и typed unavailable/deferred markers.
- Для runtime-born Sims отдельно подтверждены или опровергнуты обычное прохождение policy loop и genealogy depth G2+; fixture-only ветки не засчитываются.
- Household accumulation, empty-household assets, estate leftovers, Birth/death balance и lifecycle distributions представлены как наблюдения с owner-level evidence.
- Equal-seed repeat и checkpoint save/load/compact continuation сохраняют заявленные semantic comparisons; transient state исключён только согласно persistence contract.
- Каждое существенное ограничение имеет observation, evidence, causal location, classification, impact и owner; итог содержит ranked bottlenecks и ровно один first bottleneck для следующего implementation direction либо честный вывод, что bounded evidence недостаточен.
- Default headless behavior и существующие canonical invariants не меняются; implementation/tests возможны только после явных workflow transitions.

# Spec result — 2026-08-28

## Runtime evidence

- `cargo run -p replatform-app --bin replatform-headless -- --demographic-characterization` завершился успешно: `profiles=9`, `repeated_equal=true`, `continuation_equal=true`, `invariants=0`. Это подтверждает работоспособность bounded report boundary, но не объясняет причинную устойчивость общества.
- `cargo run -p replatform-app --bin replatform-headless -- --autonomous-society` завершился успешно: `seeds=2`, `steps=32`, `local_interactions=62`, `remote_attempts=0`, `remote_arrivals=0`, `relationships=62`, `households=4`, `births=8`, `next_generation=8`, `natural_deaths=4`, `estate_outcomes=4`, `applied=16`, `failed=71`, `pending=0`, `repeated_equal=true`, `checkpoint_continuation_equal=true`, `compact_continuation_equal=true`, `bottleneck=None`, `disposition=Verified`.
- `cargo run -p replatform-app --bin replatform-headless -- --joined-generational-risk` завершился успешно и подтвердил один bounded runtime `HouseholdJoin → Birth → Newborn → Adult → downstream interaction`: child `SimId(3)`, `genealogy_edges=2`, `save_load_equal=true`, `compact_equal=true`.
- Эти прогоны доказывают заявленные bounded fixtures и continuation contracts. Они не доказывают long-horizon population equilibrium, G2+ continuation, отсутствие structural household/economy bottlenecks или production-scale behavior.

## Code-first findings

- `demographic_characterization.rs` уже имеет bounded manifest (`500 Sims`, `100 households`, максимум `4` seeds, максимум `3` horizons, максимум `100` лет), per-profile population/lifecycle/household/relationship/family/Birth/death/estate/economy counters, basis-point rates, pending/applied/failed totals, provenance/overflow, typed statuses и semantic repeat/continuation comparison.
- Текущая genealogy метрика — `context.genealogy.edges.len()`. Для TASK-065 этого недостаточно: implementation должна вычислять глубину по canonical parent edges и отделять G1 от G2+ без изменения genealogy owner или добавления второго графа.
- Текущая household метрика считает total households и empty households по отсутствию активных Sims. Отдельные homes/accounts/objects и доля retained identities в report не представлены; их нельзя выводить proxy из одного `empty_households` counter.
- Family funnel уже разделяет queued/applied/failed provenance; Birth/death ledgers принадлежат simulation population/lifecycle owners. Любое новое diagnostic поле должно быть derived read-only observation, а не вторым ledger.
- Remote arrival в текущем bounded fixture не исполняется (`remote_attempts=0`, `remote_arrivals=0`); это не позволяет классифицировать remote social как bottleneck без отдельного owner-level evidence.
- Интегрированный report сейчас может быть `Verified` при bounded repeated chain и одновременно не иметь long-horizon sustainability verdict. Эти claims должны оставаться раздельными.

## Architecture decision for implementation

1. Оставить orchestration/report в `crates/app/src/demographic_characterization.rs` или в отдельном app-owned analysis module, если размер файла потребует decomposition; не менять canonical simulation ownership.
2. Получать genealogy depth, household occupancy/retained references, lifecycle distribution, event balance и bottleneck classification из существующих `WorldState`/`SimulationContext` snapshots и owner validators. Не добавлять scheduler, equilibrium controller, GC, inheritance semantics или production policy.
3. Представлять отсутствие owner-level факта как typed `Unavailable`/`Deferred`, а не как `0` и не как эвристический proxy. `remote_status` нельзя повышать до `Verified` только из-за добавления report fields.
4. Расширять report additive/versioned и сохранить default headless behavior, существующую CLI opt-in boundary, persistence schema и equality semantics. Transient queues не включать в compact continuation, если persistence owner их очищает.
5. Сначала реализовать минимальный diagnostic slice, достаточный для raw causal funnel + G2+ + household/estate structural evidence; rank/first-bottleneck выводить только из фактически измеренных dimensions. Не создавать отдельные tasks под найденные гипотезы до завершения characterization.

## Open questions / decision gate

- Какой именно bottleneck окажется первым, неизвестно и не должен быть выбран на spec: current smoke показывает bounded `bottleneck=None`, а не отсутствие bottleneck на длинном горизонте.
- Если existing runtime cannot expose a required denominator, owner outcome или retained reference без semantic mutation, report должен зафиксировать `Unavailable`/`Deferred`, а не расширять production semantics ради полноты отчёта.
- Расширение seeds/horizons выше текущего bounded manifest допускается только после измерения стоимости и подтверждения bounded execution.

Spec completed: verified current code/runtime boundaries, exact baseline smoke evidence, additive app-owned diagnostic architecture, acceptance gates, open questions and non-claims are recorded. Product code and tests were not changed. Следующий явный переход — `impl`.

# Test result — 2026-08-28

- Focused characterization: `cargo test -p replatform-app demographic_characterization --lib -- --test-threads=1` — `3 passed; 0 failed`.
- App regression coverage: `cargo test -p replatform-app --lib` — `63 passed; 0 failed`.
- Default headless smoke: passed with Tick `1728015`, replay hash `4934821821064291360`, replay digest `628143981352285991`.
- Opt-in demographic smoke: passed with `profiles=9`, `repeated_equal=true`, `continuation_equal=true`, `invariants=0`, final profile `g0=500`, `g1=0`, `g2_plus=0`, `empty_households=0`, `empty_with_accounts=0`, `empty_with_objects=0`, first observed shortfall `social_to_interaction`.
- Assertions cover bounded profile shape, generation partition/bounds, household occupancy/distribution, retained-reference bounds, deterministic candidate ranking, explicit `measurement gap` classification and equal-seed report equality.
- This evidence verifies the exercised app/report boundary and preserved default runtime. It does not verify workspace-wide quality, Clippy, production-scale execution, G2+ existence, demographic equilibrium or causal proof that `social_to_interaction` is the first product bottleneck.

Test completed: focused and app-wide test evidence plus default/opt-in runtime smoke are green. Следующий явный переход — `review`.

# Repeat test result — 2026-08-29

- Focused corrective characterization: `cargo test -p replatform-app demographic_characterization --lib -- --test-threads=1` — `3 passed; 0 failed`.
- App regression coverage: `cargo test -p replatform-app --lib` — `63 passed; 0 failed`.
- Default headless smoke passed with unchanged Tick `1728015`, replay hash `4934821821064291360`, replay digest `628143981352285991`.
- Demographic opt-in smoke passed: `profiles=9`, repeat/continuation `true`, invariants `0`, `g0=500`, `g1=0`, `g2_plus=0`, `runtime_born=0`, `runtime_born_policy_participants=0`, `generational_status=Deferred`, empty households/accounts/objects `0`, observed shortfall `social_to_interaction`.
- Updated assertions independently verify normalized ranking (`loss_bps` then raw shortfall), unresolved status, runtime-born bounds/status, object-level retained counts and estate disposition totals.
- The result confirms bounded determinism and honest zero-result classification. It does not claim G2+ existence, long-horizon sustainability, causal proof of the observed shortfall, workspace-wide quality or production-scale behavior.

Repeat test completed: corrective focused/app/runtime evidence is green. Следующий явный переход — повторный `review`.

# Итог docs — 2026-08-29

## Delivered slice

- App-owned demographic report расширен derived genealogy depth (`G0/G1/G2+`, unresolved), runtime Birth-only child tracking, Adult transition/policy participation counters, typed `generational_status`, household-size distribution, occupied/empty household metrics, empty-household home/account/object references, object-level retained count и estate disposition distribution.
- Funnel shortfalls теперь ранжируются по normalized `loss_bps` с deterministic tie-break; observed shortfalls имеют `status="Unresolved"` и `classification="measurement gap"`. Headless output называет их `observed_shortfall` и не выдаёт за confirmed bottleneck.
- Birth counter считает только реально applied `PopulationEventKind::Birth`, отделяя его от applied `BirthRequest`. Existing simulation owners, policy constants, persistence schema, default runtime и opt-in boundary сохранены.

## Evidence

- `cargo fmt --all -- --check` — passed.
- `cargo check --workspace --all-targets` — passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed после corrective config refactor.
- `cargo test --workspace --quiet` — passed; workspace tests/doc-tests green.
- Default headless smoke — passed: Tick `1728015`, replay hash `4934821821064291360`, replay digest `628143981352285991`.
- Demographic opt-in smoke — passed: `profiles=9`, `repeated_equal=true`, `continuation_equal=true`, `invariants=0`, `g0=500`, `g1=0`, `g2_plus=0`, `runtime_born=0`, `runtime_born_policy_participants=0`, `generational_status=Deferred`, empty households/accounts/objects `0`, observed shortfall `social_to_interaction`.
- Focused demographic tests `3/3` and app library tests `63/63` passed; tests independently cover normalized ranking, unresolved status, runtime-born/G2+ bounds/status, retained object counts и estate distribution.

## Causal conclusion and residual risk

В текущем bounded manifest не доказано self-sustaining generational society: runtime-born Sims не появились, G2+ отсутствует, а значит causal chain после Birth и first implementation bottleneck остаются `Deferred`/`Unresolved`. `social_to_interaction` — только измеренный normalized shortfall, не подтверждённая причина. Empty-household accumulation и estate/economy leftovers в этом run не наблюдались. Remote arrival остаётся `Deferred` и не объявляется необходимой механикой.

Остаются вне verified scope: production-scale workload, demographic realism/equilibrium, G2+ positive path, causal attribution beyond measured shortfall, allocator exhaustion, GUI, concurrency/distributed execution, crash/power-loss durability и older-binary compatibility. Git metadata в workspace отсутствует; diff/index audit не заявляется.

Docs result completed: фактический delivered slice, exact evidence, causal non-conclusion, changed artifacts и residual risks зафиксированы. Следующий явный переход — `done`.

# Review result — 2026-08-28

## Findings

- **[P1] `bottleneck_candidates` не являются причинным ranking.** В `crates/app/src/demographic_characterization.rs:771-837` кандидаты сортируются по абсолютному `input - output`, а не по conversion loss или сопоставимому impact denominator. Более того, каждый кандидат получает одинаковые `classification="measurement gap"` и `status="ObservedShortfall"`, независимо от того, есть ли owner-level evidence. Поэтому текущий smoke может назвать `social_to_interaction` первым просто из-за большего upstream denominator; это нарушает acceptance о causal location/classification и может направить следующую реализацию к ложному bottleneck. Требуется разделить observed shortfall и confirmed causal bottleneck, использовать stage-appropriate denominators/rates и не выдавать first bottleneck без достаточного evidence.
- **[P1] G2+ не доказывает ordinary policy participation runtime-born Sims.** `genealogy_depth` в `crates/app/src/demographic_characterization.rs:667-720` вычисляет только финальную глубину графа. В report нет identity/provenance для child → Adult → policy participation, а synthetic test (`crates/app/src/test_modules/demographic_characterization.rs:117-130`) проверяет лишь algebraic bounds и repeat equality. `birth_to_g2_plus` также сравнивает количество Births с количеством G2+ (`:811`), что не является переходом `runtime-born Sim → ordinary policy → next Birth`. Acceptance о self-sustaining G2+ остаётся непроверенной и может быть ошибочно интерпретирована как zero-depth observation.
- **[P1] Household/estate structural evidence неполно.** `empty_households_with_owned_objects` (`:743-752`) считает household identities с хотя бы одним объектом, а не количество retained objects; report не содержит estate disposition outcomes, ownership/account totals по empty households или correlation с downstream failures. Это не позволяет восстановить требуемую estate/economy structural leftover causal picture. Нужны явные bounded counts и typed `Unavailable`/`Deferred`, если owner не позволяет их получить.
- **[P2] Tests закрепляют дефектную семантику вместо независимой проверки.** Тест требует для всех кандидатов именно `measurement gap` и проверяет сортировку по тому же полю `shortfall`, которое реализует production code (`:66-81`). Такой assertion не обнаружит ошибочную классификацию или ranking metric. Нужны независимые cases с различными denominators/statuses и regression на отсутствие false first-bottleneck claim.

## Review disposition

**CHANGES REQUESTED.** Product code не изменялся на review. Требуется corrective `impl`, затем повторный `test` и review. Не переходить к `quality` до закрытия P1/P2 findings.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-28 | Проверены code/runtime seams и bounded manifests; выполнены demographic, integrated-society и joined-generational smokes. Зафиксированы additive app-owned diagnostic contract, G2+/household/estate evidence gaps, typed `Unavailable`/`Deferred` policy, compatibility constraints и open questions. Product code/tests не изменялись. Следующий явный переход — `impl`. |
| impl | - [x] | completed | 2026-08-28 | Добавлены derived genealogy depth G0/G1/G2+, household-size и retained-empty reference counters, а также deterministic ranked observed funnel shortfalls с owner/status/classification. Расширены app exports и demographic headless summary; simulation semantics, policy constants, persistence schema и default runtime не менялись. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; тесты и smoke отложены до явного `test`. |
| impl | - [x] | completed | 2026-08-28 | Corrective impl: ranking теперь использует normalized `loss_bps` и status `Unresolved`, headless не объявляет observed shortfall confirmed bottleneck; runtime Birth-only child tracking, Adult/policy participation и G2+ birth counters/status добавлены; empty-account/object counts и estate disposition distribution добавлены; Birth count отделён от applied BirthRequest. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли. Tests отложены до явного `test`. |
| test | - [x] | completed | 2026-08-28 | Focused characterization `3/3`, app library `63/63`, default headless и demographic opt-in smoke прошли. Проверены generation partition/bounds, household retained-reference invariants, deterministic ranked shortfalls и equal-seed report equality; runtime output: `g0=500`, `g1=0`, `g2_plus=0`, `empty_households=0`, first observed shortfall `social_to_interaction`. Следующий явный переход — `review`. |
| impl | - [x] | completed | 2026-08-29 | Corrective impl после review: normalized `loss_bps`, unresolved observed-shortfall semantics, runtime-born Adult/policy/G2+ evidence, object-level retained counts, estate disposition distribution и Birth-only count. fmt/check прошли; repeat test required. |
| impl | - [x] | completed | 2026-08-29 | Corrective quality impl: параметры bottleneck calculation сгруппированы в локальный `BottleneckCandidateConfig`, что устраняет Clippy `too_many_arguments` без изменения поведения. `cargo fmt --all`, `cargo check --workspace --all-targets` и Clippy `--workspace --all-targets --all-features -- -D warnings` прошли; tests остаются за отдельным переходом `test`. |
| test | - [x] | completed | 2026-08-29 | Corrective focused characterization `3/3`, app library `63/63`, default headless и demographic opt-in smoke прошли. Проверены normalized `loss_bps` ranking, `Unresolved` status, runtime-born/G2+ deferred semantics, retained object counts и estate distribution. Следующий явный переход — повторный `review`. |
| review | - [x] | completed | 2026-08-29 | **APPROVED**: normalized `loss_bps` ranking и `Unresolved` status не выдают observed shortfall за confirmed bottleneck; runtime Birth-only child tracking, Adult/policy participation counters и typed G2+ `Deferred` status закрывают прежний false-claim risk; retained object counts и estate disposition distribution добавлены; corrective tests проверяют новую семантику независимо. Остаточные long-horizon/G2+ zero-result и causal-confirmation ограничения явно не заявляются. Следующий явный переход — `quality`. |
| review | - [x] | completed | 2026-08-29 | **APPROVED repeat review**: `BottleneckCandidateConfig` устраняет quality blocker без behavior change; `loss_bps`/`Unresolved`, runtime-born/G2+ status, retained object counts, estate distribution и updated tests согласованы. Clippy `-D warnings` повторно проходит. Остаточные bounded zero-result/causal-confirmation non-claims сохранены. Следующий явный переход — `quality`. |
| test | - [x] | completed | 2026-08-29 | Повторный focused characterization `3/3`, app library `63/63`, default headless и demographic opt-in smoke прошли после `BottleneckCandidateConfig`; output сохранён: `g0=500`, `g1=0`, `g2_plus=0`, `runtime_born=0`, `generational_status=Deferred`, invariants `0`. Следующий явный переход — повторный `review`. |
| quality | - [x] | completed | 2026-08-29 | Full quality workflow passed: `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, Clippy `--workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --quiet`, default headless и demographic opt-in smoke. Workspace tests/doc-tests green; default Tick `1728015`, replay hash `4934821821064291360`, replay digest `628143981352285991`; demographic `profiles=9`, repeat/continuation `true`, invariants `0`, `g0=500`, `g1=0`, `g2_plus=0`, `runtime_born=0`, `generational_status=Deferred`. Следующий явный переход — `docs`. |
| docs | - [x] | completed | 2026-08-29 | Зафиксированы delivered slice, changed artifacts, exact quality/test/runtime evidence, causal non-conclusion (`runtime_born=0`, `G2+=0`, observed shortfall `Unresolved`) и residual risks. PROJECT_MAP/roadmap синхронизированы. Следующий явный переход — `done`. |
| done | - [x] | completed | 2026-08-29 | TASK-065 закрыта после полного workflow `spec → impl → test → review → quality → docs → done`. Bounded diagnostic slice, tests, quality evidence, causal non-conclusion и residual risks зафиксированы; confirmed bottleneck и implementation direction не выбраны из-за `runtime_born=0`/`G2+=0`. |
