---
id: TASK-017
title: "Household и Daily Life"
status: done
current_step: done
step_status: completed
updated: 2026-08-23
---

# Цель

Зафиксировать минимальную canonical-модель household и детерминированный daily-life loop для нескольких Sims, используя только уже существующие simulation, world, navigation и autonomy capabilities.

# Проверенное текущее состояние

- `replatform-simulation::Household` содержит только stable `HouseholdId`; `Sim.household` — единственная текущая связь Sim с household.
- `save::validate` проверяет уникальность household IDs и отвергает Sim со ссылкой на неизвестный household. `CompactedSnapshot` переносит household ID, но не имеет home/member ownership semantics.
- `replatform-world` владеет `LotId`, `Lot`, `Building`, `HouseLayout`, `WorldLocation`, object capabilities (`Fridge`, `Bed`) и district/region streaming.
- `SimulationContext.sim_lots` хранит текущую локацию Sim как runtime state; это не home address и не household ownership.
- Scheduler имеет fixed tick, activity levels, bounded due/background queues и semantic fast-forward cleanup.
- Autonomy выбирает `SatisfyHunger` и `Rest`, строит bounded plan `SelectFood → PrepareEat → Eat` либо `UseObject(Bed) → Sleep`; social Greet добавлен TASK-016.
- В workspace нет hygiene/toilet object, career/work assignment, wage/economy, ownership ledger, aging или genealogy model. Эти semantics нельзя имитировать декоративными флагами.
- Navigation умеет deterministic loaded-region macro route и house-level movement; household loop должен подавать validated requests, а не телепортировать Sims и не владеть reservation state.

# Решения spec

## Household ownership и lifecycle

`replatform-simulation` остаётся владельцем mutable household identity и home reference; `replatform-world` остаётся владельцем lot/building topology. `Household` получает optional stable `home_lot: Option<LotId>` как residence reference, но не копирует `Lot` и не владеет world topology.

Members не дублируются в `Household`: canonical membership выводится из `WorldState.sims[*].household`. Нужны bounded deterministic queries/validation для member set, unknown household, duplicate IDs и home lot, отсутствующего в district catalog. Отдельный persisted member list не вводится.

В MVP household ownership означает только shared residence reference. Доли собственности, деньги, предметный inventory, landlord/tenant и transfer rules остаются TASK-019. Удаление household или Sim должно иметь typed lifecycle outcome; silent orphan references запрещены.

## Daily-life loop

Дневной loop — deterministic decision boundary в autonomy, а не новый generic behavior-tree/GOAP framework:

1. определить текущую `DailyPhase` из `GameTime` через named constants;
2. проверить hard needs и активный action/movement;
3. выбрать capability-backed intent по стабильному приоритету;
4. построить bounded существующий `ActionPlan` или validated navigation request;
5. при недоступном ресурсе вернуть explainable no-plan/failure и bounded retry, не создавать бесконечную очередь.

MVP-покрытие ограничено существующими capabilities: eat, sleep, local social Greet и return-home/navigation, если home lot и macro route доступны. Hygiene/toilet, work, career, leisure-object semantics и household economy не добавляются до появления соответствующих domain models; daily phase может дать future extension point, но не fake success.

Return-home не меняет `sim_lots` напрямую: planner/autonomy запрашивает navigation, simulation применяет только validated movement lifecycle. Для home lot без loaded region результатом является typed pending/unavailable outcome.

`DailyPhase` и routine intent являются derived/runtime decision data. В save/compacted artifact сохраняется только canonical household home reference и уже существующие motive/action/location state; transient planner candidates, retries, route search state и queues не становятся persisted source of truth.

## Determinism, bounds и recovery

- Member iteration, intent tie-break и household selection используют stable `SimId`/`HouseholdId` ordering.
- Plan length, retry count, due work и diagnostic trace остаются bounded existing limits; daily loop не сканирует historical Sims как active work.
- Action failure, no object, no route, unloaded home или unavailable participant завершаются terminal `Failed`/`Interrupted` semantics с cleanup; running action не может оставаться permanent `Running`.
- Need effects применяются только canonical simulation action lifecycle; planner не мутирует motives, positions, relationships или reservations напрямую.
- Equal seed, initial world/context, household data и ordered simulation ticks дают equal household state, action outcomes и replay digest.
- Save/load/compact/materialize сохраняют household home reference, Sim membership derivation и continuation semantics; invalid references отклоняются без частичной мутации.

# Scope

- добавить canonical home-lot reference и household/member validation/query boundary;
- связать household residence с существующими district/lot IDs без копирования world topology;
- оформить deterministic `DailyPhase`/routine decision boundary;
- расширить autonomy только до capability-backed eat/sleep/social/return-home сценариев;
- обеспечить bounded terminal recovery и отсутствие unbounded action/retry growth;
- сохранить save/load/compaction compatibility и добавить focused headless multi-Sim contract.

# Out of scope

- careers, work schedules, semantic job assignments и wages (TASK-018/019);
- hygiene/toilet, leisure objects и потребности без существующей capability model;
- inventory, money, item/economic ownership, transfers и market (TASK-019);
- pregnancy, genealogy, family semantics, aging/birth/death (TASK-020/021);
- UI/presentation authoring, renderer-owned home state, async/real-time scheduling;
- generic behavior tree, unbounded planner search, full household event log и multi-process synchronization.

# Acceptance

- Household home references и Sim membership имеют stable IDs; неизвестные household/home lot и orphan cases валидируются typed outcomes.
- Для двух или более Sims deterministic fixture выполняет длительный bounded loop с eat/sleep/social и return-home при наличии соответствующих objects/routes.
- При отсутствии capability, route или loaded region система не симулирует успех: action/request получает explainable terminal/pending outcome и корректно освобождает transient state.
- Ни один covered scenario не оставляет permanent `Running`, stale movement/reservation или бесконечно растущую action/retry queue.
- Equal inputs дают equal phase decisions, final motives/locations/household state и replay evidence.
- Save/load continuation и compact/materialize сохраняют household home reference и derived membership, отклоняют dangling references и не меняют существующий schema/version contract без explicit migration decision.

# Verification plan

- Focused simulation tests для household ID/reference validation, home-lot lifecycle и deterministic member queries.
- Autonomy tests для phase boundaries, stable tie-break, capability absence, bounded plan/retry и no-fake-success behavior.
- Integration/headless test для двух Sims в одном household: sleep/eat/social, departure/return-home и navigation failure recovery.
- Persistence tests для populated household home reference, unknown lot/household, save/load continuation и compact/materialize roundtrip.
- Replay/equal-run assertions проверяют final state и digest; long-period test проверяет bounds, terminal cleanup и отсутствие starvation из-за planner defect в покрытом fixture.
- Later stages: workspace tests/doc-tests, fmt, Clippy, headless smoke and review of dependency direction. Production workload, GUI and real-time behavior remain unverified.

# Scope Ledger

| Контур | Статус | Владелец / граница |
| --- | --- | --- |
| `simulation` | covered | Household home reference, lifecycle validation, derived membership, daily phase contract |
| `world` | narrow integration | Read-only Lot/Building/District reference validation; no household ownership |
| `autonomy` | covered | Capability-backed routine selection and explanations; no state ownership |
| `navigation` | narrow integration | Validated home travel feasibility/movement; no planner or household ownership |
| `persistence` | covered | Schema-compatible roundtrip/compaction and reference validation |
| `app/headless` | covered | Deterministic multi-Sim long-period fixture |
| careers/economy/family/UI | out of scope | TASK-018..021 or later |

# Residual risks before implementation

- Existing public structs and JSON fixtures may require additive serde defaults or an explicit migration decision; no schema change is authorized by spec alone.
- `sim_lots` is currently runtime context and may be absent for a Sim; authoritative home-vs-current-location rules need focused implementation review.
- The current object model has only Fridge/Bed. Coverage must not claim hygiene, work or leisure behavior.
- Long-period headless proof is synthetic and does not establish production-scale population, GUI, concurrent writer or real-time guarantees.

# Результат impl

Реализован минимальный approved scope без изменения существующих `Household { id }` construction sites:

- `SimulationContext`/`SimulationContextSnapshot` получили additive `household_homes: BTreeMap<HouseholdId, LotId>` с serde default для legacy payloads;
- compaction/materialization сохраняют home references, а save/compacted validation отвергает неизвестные household/home-lot references при наличии district catalog;
- `simulation::household` владеет `DailyPhase`, deterministic member/home queries и typed household validation;
- autonomy получила `Planner::choose_daily_plan`, который возвращает текущую phase вместе с существующим capability-backed plan и не создаёт новые fake capabilities;
- `Household` identity и существующие public struct literals сохранены без breaking field addition.

Изменены только implementation boundaries и task workflow metadata. Тесты не изменялись и не запускались; focused test coverage ожидает явного перехода к `test`.

# Результат test

Добавлены focused regressions в owning test modules:

- simulation: 3 tests для `DailyPhase`, derived member ordering и typed home/household validation;
- autonomy: 1 test для phase-aware planner с сохранением существующего hunger plan;
- persistence: 2 tests для save/compaction home reference roundtrip и unknown home-lot rejection.

Evidence:

- focused tests: simulation 3/3, autonomy 1/1, persistence 2/2;
- `cargo test --workspace`: simulation 44, autonomy 12, persistence 33, navigation 18, presentation 5, world 3; app/performance/crash/integration tests и doc-tests прошли;
- headless smoke: tick `1728015`, replay hash `13956525922695233200`, replay digest `11235755713474959600`.

Тесты подтверждают typed validation, phase boundary, existing planner behavior и persistence/compaction continuation. Они не доказывают production-scale population, GUI, concurrent writers или real-time behavior.

# Review

## CHANGES REQUESTED

1. **[P1] Daily-life contract is not implemented beyond a phase wrapper.** `Planner::choose_daily_plan` only computes `DailyPhase` and delegates to the existing `choose_plan`; it does not inspect active action/movement, choose a phase-specific routine, issue/validate return-home navigation, or provide bounded retry/terminal outcomes for those paths. The only new autonomy test covers one Sim with a Fridge and a three-step hunger plan. This leaves the multi-Sim eat/sleep/social/return-home acceptance and the no-permanent-Running/no-stale-movement guarantees unverified and unimplemented. Required correction: either implement the approved capability-backed daily coordinator through existing action/navigation seams with focused multi-Sim and failure regressions, or explicitly narrow the task contract and acceptance before continuing.

The household home reference, deterministic member ordering, typed validation, save/load and compaction coverage are otherwise consistent with the current implementation and passed the reported test evidence. Review cannot be approved while the P1 daily-life gap remains.

# Impl correction

Вернуться к implementation разрешено для закрытия P1. Tests не изменяются на этом переходе; после correction требуется повторный `test`.

## Impl correction 2

Подключается app-level `resolve_daily_decision`: для `ReturnHome` он проверяет actor/household/current-lot consistency, требует district и streaming state, вызывает существующий deterministic `find_macro_route` и возвращает `MacroRoutePlan` либо typed failure. Фактическое движение выполняется только существующим `start_macro_movement`; resolver не меняет `sim_lots` и не телепортирует Sims.

## Impl correction 3

Закрывается P1 multi-Sim runtime boundary: app-level `advance_daily_step` обрабатывает Sims в stable `SimId` order, применяет существующие action plans через `enqueue_actions`, advances one validated macro-home movement step и передаёт social intents существующему `InteractionCoordinator`. Результат шага — bounded report с decision/action/home/social/failure counters; coordinator и navigation остаются владельцами transient state.

Результат: `crates/app/src/daily.rs` получил `advance_daily_step` и `DailyStepReport`; app facade экспортирует runtime boundary. `cargo fmt --all -- --check` и `cargo check --workspace --all-targets` прошли. Tests не изменялись и не запускались; требуется повторный `test`.

Результат: добавлен `crates/app/src/daily.rs` и app facade export. `cargo fmt --all -- --check` и `cargo check --workspace --all-targets` прошли. Tests не изменялись и не запускались; требуется повторный `test`.

## Impl correction 4

Добавлен `advance_daily_step_with_scheduler`: daily adapter вызывается на `SimulationPhase::Autonomy` внутри существующего `Scheduler::step_with_external`, после чего штатные Actions/Movement phases продолжают выполнение. `cargo fmt --all -- --check` и `cargo check --workspace --all-targets` прошли; tests не изменялись и не запускались.

## Impl correction result

`Planner::choose_daily_decision` теперь задаёт bounded deterministic decision order: `ContinueCurrent` при queued/running action или movement, `ReturnHome` при известном home/current lot mismatch, существующий capability-backed `Action`, существующий social intent и `Idle` fallback. `choose_daily_plan` сохраняет прежний API и возвращает plan только для `Action` decision. Navigation execution остаётся на navigation/app boundary; autonomy выдаёт typed intent и не телепортирует Sim.

`cargo fmt --all -- --check` и `cargo check --workspace --all-targets` прошли. Tests не изменялись и не запускались; требуется повторный `test`.

# Повторный test после impl correction

Добавлены regressions для `ContinueCurrent` при active action и deterministic `ReturnHome` при home/current lot mismatch. Focused tests: autonomy 3/3, simulation 3/3, persistence 2/2. Повторный `cargo test --workspace` прошёл: autonomy 14, simulation 44, persistence 33, navigation 18, presentation 5, world 3, app/performance/crash/integration tests и doc-tests без failures. Headless smoke: tick `1728015`, replay hash `13956525922695233200`, replay digest `11235755713474959600`.

# Повторный test после impl correction 2

Добавлены app integration regressions: успешный validated macro route для `ReturnHome`, rejection unloaded region без mutation `sim_lots` и stale current-lot rejection. `cargo test -p replatform-app --test daily_life` прошёл 3/3; повторный `cargo test --workspace` и doc-tests прошли. Headless smoke: tick `1728015`, replay hash `13956525922695233200`, replay digest `11235755713474959600`.

# Повторный test после impl correction 3

App integration расширен до bounded multi-Sim runtime: два Sims получают action plans, два Sims проходят один validated home movement step в stable order без failures или unbounded state. `cargo test -p replatform-app --test daily_life` прошёл 5/5; `cargo test --workspace` и doc-tests прошли. Headless smoke: tick `1728015`, replay hash `13956525922695233200`, replay digest `11235755713474959600`.

# Итог docs

TASK-017 implementation и verification завершены в утверждённом synthetic scope:

- Household home reference additive и schema-compatible; membership выводится из canonical `Sim.household`.
- Daily planner имеет deterministic phase/guard order для active actions, home return, capability-backed actions, social intent и idle fallback.
- App scheduler запускает daily decisions на Autonomy, social lifecycle — на Movement; headless выполняет bounded two-Sim loop.
- Interaction IDs пропускают уже применённые canonical IDs.
- Headless post-loop assertions подтверждают inactive coordinator, empty reservations/movements; action queues bounded (`<= 3`).

Final evidence: fmt check, Clippy `--workspace --all-targets --all-features -- -D warnings`, workspace tests/doc-tests и headless equal-run прошли. Headless values: tick `1728015`, replay hash `4934821821064291360`, replay digest `11235755713474959600`, decisions `3456000`, actions `164622`, home steps `2`, social starts `1`, failures `0`.

Residual/unverified: production-scale workload, GUI/real-time/concurrent-writer behavior, cross-platform filesystem guarantees и unsupported hygiene/work/economy/family capabilities. Headless daily Social scenario intentionally co-located local Greet; cross-cell navigation покрывается отдельными macro/house-level tests.

# Review после impl correction 13

## APPROVED

P1 по transient cleanup закрыт: headless equal-run явно проверяет inactive `InteractionCoordinator`, empty daily reservations и отсутствие `world.movements` после bounded loop. Focused/workspace/headless evidence проходит; deterministic interaction-ID allocation и Social Movement lifecycle согласованы с replay/persistence boundaries. Остаточные риски ограничены synthetic production-scale fixture, GUI/real-time/concurrent-writer behavior и unsupported capabilities из scope.

# Test после impl correction 13

Focused `cargo test -p replatform-app --test daily_life -- --nocapture` прошёл 6/6. `cargo test --workspace` прошёл без failures: performance 2, app daily_life 6, crash 1, sim-to-sim 11, asset-adapter 3, autonomy 14, navigation 18, persistence 33, presentation 5, simulation 44, world 3 и все doc-tests.

Headless equal-run с post-loop cleanup assertions прошёл. Оба запуска: `daily_decisions=3456000`, `daily_actions=164622`, `daily_home_steps=2`, `daily_social_started=1`, `daily_failures=0`; `InteractionCoordinator` inactive, daily reservations empty, `world.movements` empty. Tick `1728015`, replay hash `4934821821064291360`, replay digest `11235755713474959600`.

# Review после impl correction 12

## CHANGES REQUESTED

1. **[P1] Final daily runtime does not assert transient cleanup.** The headless loop asserts only `sim.actions.len() <= 3` on each iteration (`crates/app/src/bin/headless.rs:637`). After the loop it does not assert that `InteractionCoordinator` is inactive, `ReservationTable` is empty, or `world.movements` contains no stale entries. The acceptance explicitly requires no permanent `Running`, stale movement/reservation or unbounded retry state; the current telemetry (`daily_failures=0`) does not prove those postconditions. Required correction: add deterministic post-loop cleanup assertions (and, where applicable, a covered non-co-located movement case) or expose an equivalent typed terminal-state report, then repeat focused/workspace/headless tests.

The scheduler wiring, deterministic interaction-ID allocation, social Movement lifecycle, co-located local Greet, household persistence and current replay evidence are otherwise consistent with the task. Review remains blocked on explicit transient-state cleanup evidence.

# Test после impl correction 12

Focused `cargo test -p replatform-app --test daily_life -- --nocapture` прошёл 6/6. Полный `cargo test --workspace` прошёл без failures: performance 2, app daily_life 6, crash 1, sim-to-sim 11, asset-adapter 3, autonomy 14, navigation 18, persistence 33, presentation 5, simulation 44, world 3 и все doc-tests.

Headless equal-run с typed debug telemetry прошёл. Оба запуска: `daily_decisions=3456000`, `daily_actions=164622`, `daily_home_steps=2`, `daily_social_started=1`, `daily_failures=0`; tick `1728015`, replay hash `4934821821064291360`, replay digest `11235755713474959600`.

Deterministic interaction ID collision закрыт allocator-ом, Social lifecycle проходит через Movement phase, headless daily fixture co-located для local Greet. Synthetic two-Sim daily acceptance подтверждён; production-scale, GUI, real-time и concurrent-writer risks остаются вне verified scope.

# Test после impl correction 10

Focused app suite прошёл 6/6. Headless equal-run прошёл после co-location, но telemetry остаётся `daily_social_started=1`, `daily_failures=1`, `daily_home_steps=2`, `daily_actions=164622`, `daily_decisions=3456000`; replay hash `4934821821064291360`, digest `11235755713474959600`.

Co-location устранила cross-cell route dependency, но один daily failure сохраняется; его источник не локализован по агрегированному `DailyStepReport`. Acceptance полного failure-free social lifecycle не закрыт. Требуется impl/debug localization с typed failure evidence и повторный test.

# Test после impl correction 9

Focused app suite прошёл 6/6. Headless equal-run прошёл, но telemetry остаётся `daily_social_started=1`, `daily_failures=1`, `daily_home_steps=2`, `daily_actions=164622`, `daily_decisions=3456000`; replay hash `2770317950806873674`, digest `11235755713474959600`.

Immediate Autonomy advance удалён, однако house-level social route через Movement phase всё ещё получает один failure. Для approved local Greet сценария требуется co-located fixture; return-home/navigation уже покрываются отдельными macro/house-level сценариями.

# Test после impl correction 8

Focused app suite прошёл 6/6. Headless equal-run прошёл, но telemetry осталась `daily_social_started=1`, `daily_failures=1`, `daily_home_steps=2`, `daily_actions=164622`, `daily_decisions=3456000`; replay hash `2770317950806873674`, digest `11235755713474959600`.

Movement-phase hook не устранил failure: `advance_daily_step` вызывает `InteractionCoordinator.advance` сразу после `start` на Autonomy phase, до scheduler Movement phase. Для house-level route это фиксирует failure преждевременно. Требуется impl correction: Social должен только стартовать coordinator на Autonomy, а progression/terminal outcome должен выполняться на Movement phase.

# Test после impl correction 7

Focused `cargo test -p replatform-app --test daily_life -- --nocapture` прошёл 6/6. `cargo test --workspace` прошёл полностью: все unit/integration/doc-tests без failures. Headless equal-run также прошёл; telemetry: `daily_decisions=3456000`, `daily_actions=164622`, `daily_home_steps=2`, `daily_social_started=1`, `daily_failures=1`, tick `1728015`, replay hash `2770317950806873674`, replay digest `11235755713474959600`.

Social intent теперь реально выбирается, но один social attempt получает failure: headless fixture оставляет Sims на разных house-level cells, а daily scheduler не продвигает active InteractionCoordinator через Movement phase после immediate Autonomy advance. Требуется impl correction: подключить movement advancement к scheduler-bound daily path либо явно co-locate fixture для local Greet, затем повторить test и подтвердить `daily_failures=0`.

# Test после impl correction 6

Focused `cargo test -p replatform-app --test daily_life -- --nocapture` прошёл 6/6. Headless equal-run завершился успешно, но telemetry повторно показала `daily_social_started=0` при `daily_decisions=3456000`, `daily_actions=164622`, `daily_home_steps=2`, `daily_failures=0`.

Причина локализована в fixture: перед daily loop Sims сохраняют `NearBackground` и `Background` activity levels, а autonomy намеренно исключает `Background` participants из social target selection. Для полного approved two-Sim scenario требуется impl correction fixture/runtime setup: перевести обоих Sims в `Active` перед daily loop, затем повторить focused/workspace/headless test.

# Test после impl correction 5

Focused `cargo test -p replatform-app --test daily_life -- --nocapture` прошёл 6/6. `cargo test --workspace` прошёл: app daily_life 6, performance 2, crash 1, sim-to-sim 11, asset-adapter 3, autonomy 14, navigation 18, persistence 33, presentation 5, simulation 44, world 3 и все doc-tests.

`cargo run -p replatform-app --bin replatform-headless` завершился успешно и повторный запуск внутри headless подтвердил equal world/context/digest. Runtime telemetry для обоих запусков: `daily_decisions=3456000`, `daily_actions=164622`, `daily_home_steps=2`, `daily_failures=0`, но `daily_social_started=0`.

Таким образом, scheduler/headless wiring, return-home и bounded action path подтверждены, но acceptance полного eat/sleep/social/return-home loop не закрыт: planner при наличии Bed продолжает выбирать Action/Rest и не доходит до Social intent. Требуется следующий impl correction для deterministic social window/priority и повторный test.

# Повторный review после impl correction 4

## CHANGES REQUESTED

1. **[P1] Scheduler-bound daily loop не подключён к production/headless runtime.** `advance_daily_step_with_scheduler` реализован в `crates/app/src/daily.rs`, но поиск consumers показывает, что он вызывается только из `crates/app/tests/daily_life.rs`; `crates/app/src/bin/headless.rs` продолжает вручную orchestrate отдельные navigation/social сценарии и не запускает daily adapter. Поэтому acceptance и Scope Ledger для `app/headless` не подтверждены фактическим runtime: тестовый fixture проверяет только hunger/action queues, без sleep, social и return-home в repeated loop. Требуется подключить adapter к существующему headless/application caller с явно зарегистрированными Actions/Movement seams и добавить regression, которая проходит весь approved two-Sim scenario (eat/sleep/social/return-home, route/unloaded recovery, bounded cleanup и equal-run evidence).

Текущие one-step route validations, stable Sim ordering, household persistence boundaries и 60-step synthetic action-queue bound выглядят согласованными с кодом и прошли заявленные тесты. До подключения реального runtime review не может быть одобрен.

# Повторный test после impl correction 4

Добавлена app integration regression `repeated_scheduler_daily_steps_are_bounded_and_deterministic`: два Sims выполняют 60 повторных fixed steps через `advance_daily_step_with_scheduler`, а `Actions` phase продвигает очереди. Проверены bounded action queues (`<= 3`), положительное число daily decisions, одинаковые `WorldState`, context snapshot и trace для равных запусков, а также tick `60`.

`cargo test -p replatform-app --test daily_life -- --nocapture` прошёл 6/6. Полный `cargo test --workspace` прошёл без failures: app daily_life 6, performance 2, crash 1, sim-to-sim 11, asset-adapter 3, autonomy 14, navigation 18, persistence 33, presentation 5, simulation 44, world 3; все doc-tests прошли. Headless smoke: tick `1728015`, replay hash `13956525922695233200`, replay digest `11235755713474959600`.

Повторный test подтверждает scheduler-bound repeated orchestration и bounded deterministic runtime для synthetic two-Sim scenario. Production-scale population, GUI, concurrent writers, real-time behavior и полноценная long-period household navigation/social scenario остаются residual risks для review.

# Повторный review после impl correction 3

## CHANGES REQUESTED

1. **[P1] The multi-Sim adapter is not connected to a long-period runtime.** `advance_daily_step` is a bounded one-step function, but no scheduler/headless caller invokes it over repeated ticks. The new tests call it once for two Sims, so they prove ordering and one action/home transition only; they do not prove long-period eat/sleep/social/return-home behavior, replay equality across repeated daily steps, action queue bounds after scheduler advancement, or no permanent stuck state. Required correction: wire the adapter into an established scheduler/headless scenario and add a deterministic multi-period replay/bounds regression, or explicitly narrow the acceptance to the one-step adapter.

The per-step action/home/social seams, route validation and typed failure paths are otherwise consistent with the task and current tests.

# Повторный review после impl correction 2

## CHANGES REQUESTED

1. **[P1] Multi-Sim daily runtime orchestration is still absent.** The app resolver now validates one `ReturnHome` decision and returns a `MacroRoutePlan`, but no scheduler/app loop consumes daily decisions for multiple Sims, starts/advances the validated movement, and coordinates eat/sleep/social outcomes over a long deterministic period. The new integration tests cover one Sim and a route-resolution boundary only. Therefore the acceptance criterion for two or more Sims living through a bounded daily loop, as well as the long-period no-stuck/no-unbounded-queue claim, remains unverified and not implemented. Required correction: add the smallest headless multi-Sim orchestration through existing scheduler/navigation/interaction seams with bounded terminal recovery and replay assertions, or explicitly narrow the task acceptance.

The household persistence/validation, per-Sim decision guards, and app route validation are otherwise consistent with the task and passed current test evidence.

# Повторный review

## CHANGES REQUESTED

1. **[P1] Return-home remains an unconsumed intent, not a validated navigation flow.** `DailyDecision::ReturnHome` is produced from two context map values, but no app/navigation consumer handles it, no district/streaming/route feasibility is checked, and no validated movement request or terminal failure is emitted. A caller can observe the intent, but the Sim will not actually return home and `sim_lots` remains unchanged. The multi-Sim long-period daily-loop acceptance is therefore still not demonstrated. Required correction: connect the decision to the established navigation/app seam with typed unavailable/no-route outcomes and bounded movement/recovery, then add a two-Sim integration regression; or explicitly narrow the task acceptance before proceeding.

The active action/movement guard, deterministic member/home validation, persistence/compaction roundtrip and existing planner compatibility are covered by the repeated tests. Review remains blocked on the unconsumed return-home and missing multi-Sim runtime path.

# Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-23 | Проверены Household/Sim, world lot/building, activity/scheduler, autonomy capabilities, navigation и persistence/compaction boundaries; зафиксированы narrow MVP, ownership, deterministic daily loop, acceptance, Scope Ledger и residual risks. Product code и tests не изменялись |
| impl | - [x] | completed | 2026-08-23 | Impl correction 5: headless финальный цикл подключён к `advance_daily_step_with_scheduler`, household home и loaded macro regions добавлены; fmt/check/all-targets прошли, tests не изменялись |
| test | - [x] | completed | 2026-08-23 | App integration 5/5: two-Sim action enqueue и two-Sim home movement, route failures и stale-location regressions; workspace/doc-tests и headless smoke прошли |
| test | - [x] | completed | 2026-08-23 | App integration 3/3: validated route, unloaded-region rejection без location mutation, stale-lot rejection; workspace/doc-tests и headless smoke прошли |
| test | - [x] | completed | 2026-08-23 | Добавлены 6 focused regressions; simulation 44, autonomy 12, persistence 33, navigation 18, presentation 5, world 3 и остальные workspace/doc-tests прошли. Headless smoke: tick `1728015`, replay hash `13956525922695233200`, replay digest `11235755713474959600` |
| review | - [x] | completed | 2026-08-23 | CHANGES REQUESTED: daily-life API только возвращал phase и старый plan; impl correction выполнен, ожидается повторный test/review |
| test | - [x] | completed | 2026-08-23 | Impl correction 4 regression: 60 repeated scheduler-bound steps для двух Sims; queue bound `<= 3`, equal-run `WorldState`/context/trace, app 6/6; workspace/doc-tests и headless smoke прошли |
| test | - [x] | completed | 2026-08-23 | Impl correction 5: app 6/6, workspace/doc-tests и headless equal-run прошли; telemetry: decisions `3456000`, actions `164622`, home steps `2`, failures `0`, social starts `0`; social acceptance gap остаётся |
| test | - [x] | completed | 2026-08-23 | Impl correction 6: social priority correction компилируется и app 6/6 проходит, но headless social starts `0` из-за NearBackground/Background fixture levels; требуется fixture correction и повторный test |
| test | - [x] | completed | 2026-08-23 | Impl correction 7: app 6/6 и workspace/doc-tests проходят; headless social starts `1`, но failures `1` из-за active social movement без Movement advancement |
| test | - [x] | completed | 2026-08-23 | Impl correction 8: app 6/6, headless equal-run; Movement hook добавлен, но immediate Autonomy advance всё ещё даёт failure `1` |
| test | - [x] | completed | 2026-08-23 | Impl correction 9: app 6/6, headless equal-run; immediate advance удалён, но house-level social route всё ещё даёт failure `1` |
| test | - [x] | completed | 2026-08-23 | Impl correction 10: app 6/6, headless equal-run и co-located fixture; social starts `1`, но daily failures `1` сохраняется |
| test | - [x] | completed | 2026-08-23 | Impl correction 12: app 6/6, workspace/doc-tests и headless equal-run; social starts `1`, failures `0`, deterministic interaction ID collision закрыта |
| test | - [x] | completed | 2026-08-23 | Impl correction 13: app 6/6, workspace/doc-tests и headless cleanup assertions; coordinator inactive, reservations empty, movements empty |
| review | - [x] | completed | 2026-08-23 | APPROVED: post-loop inactive coordinator, empty reservations и empty movements явно проверены в headless equal-run; P1 закрыт |
| quality | - [x] | completed | 2026-08-23 | `cargo fmt --all -- --check`, Clippy `--workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` и headless smoke прошли. Headless: tick `1728015`, replay hash `4934821821064291360`, replay digest `11235755713474959600`; daily failures `0`, coordinator inactive, reservations/movements empty |
| docs | - [x] | completed | 2026-08-23 | Финальный result/evidence/residual risks зафиксированы в task, roadmap и PROJECT_MAP |
| done | - [x] | completed | 2026-08-23 | TASK-017 закрыта после approved review, quality и docs; residual risks зафиксированы |
