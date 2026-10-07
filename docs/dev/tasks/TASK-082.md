---
id: TASK-082
title: "Playable GUI Controls and Sim Inspection"
status: in_progress
current_step: test
step_status: completed
updated: 2026-10-07
---

# Цель

Превратить текущий presentation placeholder в минимально playable alpha GUI, сохранив simulation/world authoritative ownership.

## Зафиксированный контракт (spec, 2026-10-07)

### Проверенное текущее поведение

- `crates/presentation/src/lib.rs` содержит Bevy 0.15 приложение, запускаемое через `crates/app/src/bin/presentation.rs`. `PresentationSimulation` владеет `WorldState`, `SimulationContext`, trace, scheduler и world streaming state; каждый `FixedUpdate` безусловно выполняет один scheduler step, затем строит `PresentationSnapshot`.
- `project()` является read-only проекцией, но текущий snapshot содержит только tick/hash, hunger, position, front action, objects и counts district. `Update` отображает HUD и синхронизирует позиции; камера/фон и цветные placeholder sprites создаются в `Startup`. Pause/speed/input selection, панель Sim, навигация, action controls и typed GUI failure UI сейчас не обнаружены.
- `Sim` хранит household ID, motives и очередь actions. Traits, emotions и household home/lot relationships принадлежат `SimulationContext` (`traits`, `emotions`, `household_homes`, `sim_lots`); lot/building/cell topology принадлежит `DistrictLayout`. Поэтому панель должна получать согласованную read-only projection из этих владельцев, а GUI selection не становится domain state.
- `crates/app/src/alpha_neighborhood.rs` предоставляет `build_alpha_neighborhood()` и deterministic fixture на 10 Sims/несколько households. `replatform-presentation` зависит только от simulation/world, тогда как app зависит от presentation; прямой импорт app fixture из presentation создаст обратное dependency направление.
- В репозитории тестируется purity projection и fixed tick mapping; это source/test evidence, не наблюдение GUI в runtime. TASK-081 закрыта; её результат не содержит GUI runtime evidence.

### Целевое поведение и scope

- Запускаемый GUI показывает canonical alpha fixture на 10 Sims с несколькими households. Подготовка fixture остаётся в app composition root; presentation принимает/запускает переданные начальные runtime данные через направление зависимости без цикла crates.
- Pause и три скорости (1x, 2x, 4x) управляют только числом fixed simulation ticks, допускаемых presentation clock за wall-clock interval. При pause canonical tick и simulation state не меняются; rendering, input и projection продолжают обновляться. Tick duration и simulation scheduler остаются authoritative у simulation, GUI не пишет в domain state.
- Camera pan/zoom и выбранный Sim — presentation state. Выбор адресуется стабильным `SimId`; исчезновение/отсутствие выбранного ID безопасно сбрасывает selection либо показывает typed unavailable state, без изменения `WorldState`.
- Read-only Sim panel выводит needs, traits/emotions, текущий action и household/location из canonical owners. World/lot navigation feedback отражает canonical projection и streaming state; GUI не утверждает успешную навигацию до результата соответствующего runtime/domain пути.
- Action queue и interaction affordance ограничиваются существующими поддержанными commands/use cases. Отправка ввода проходит через явную app/runtime command boundary; widget не мутирует `WorldState` напрямую. Unsupported/deferred/error paths представлены typed состоянием, видимым игроку.
- HUD и panel используют устойчивый Bevy UI layout без clipping в целевом desktop окне; это должно быть проверено визуально на конкретном runtime candidate.

### Сохраняемые контракты и границы

- Simulation/world остаются владельцами времени, состояния, идентичности, household membership, traits/emotions, location, streaming и результатов действий. Render/update читает projection и меняет только presentation/ECS presentation state.
- Существующие save/replay/serialized contracts, fixed tick semantics при 1x, simulation rules и headless entrypoints не меняются в рамках этой задачи.
- `replatform-presentation` не зависит от app; fixture assembly и app-level commands остаются на app side, либо передаются через конкретную типизированную границу, достаточную для этих consumers. Новые trait/generic/plugin слои не предполагаются.
- Scope включает desktop playable GUI controls и inspection; не включает build/buy, full UX, animation/final art, mobile, renderer authority, production deployment или новые simulation mechanics.

### Acceptance criteria

1. GUI стартует deterministic 10-Sim alpha fixture и отображает все Sims; fixture/household/location data согласованы с canonical state.
2. Pause/1x/2x/4x дают проверяемое число simulation ticks; pause сохраняет tick/state, а 1x сохраняет прежнее fixed-tick поведение.
3. Pan/zoom и выбор Sim работают; panel выводит canonical needs, traits/emotions, action queue/current action, household и location.
4. Navigation feedback различает подтверждённый результат и loading/deferred/unsupported/failure без ложного успеха.
5. Action/interaction UI использует существующий поддержанный runtime path и показывает typed результат/отказ.
6. Update/render/input projection не мутируют canonical domain state; layout без clipping подтверждён на запущенном GUI.
7. Ошибки и deferred capabilities видимы через typed presentation state/UI.

### Verification plan

- На `test`: focused projection/clock/control/input/action regressions, negative/read-only boundary assertions; затем только обоснованные app/presentation targets.
- На `review`: проверить exact candidate, crate dependency direction, ownership/authority, fixed-tick semantics, typed failures и согласованность GUI claims с фактически проверенным runtime.
- На `quality`: только после явного перехода выполнить установленные для репозитория fmt/check/Clippy/tests и GUI launch/smoke. Визуально проверить layout на конкретной desktop resolution; fixture smoke не выдавать за production/deployment evidence.
- Сохранить pre-existing dirty state (`docs/PROJECT_MAP.md`, `docs/dev/roadmap.md`, `docs/dev/tasks/TASK-078.md`, `crates/app/.DS_Store`, `target/`); текущий этап меняет только TASK-082 и синхронизирующую строку roadmap.

### Открытые решения

- В scope названы «минимум три скорости», но набор не определён исходной формулировкой; для проверяемого alpha-контракта предложен набор `1x/2x/4x`.
- «Basic interaction affordance» не задаёт доступные игроку действия. На impl следует ограничиться существующими командами, которые app/runtime может безопасно завершить; новые gameplay mechanics требуют отдельного решения.
- GUI failure/deferred states должны быть видны, но конкретное оформление/каталог пользовательских сообщений оставлен implementation choice при сохранении typed distinctions.

# Зависимости

TASK-075..081.

# Scope

- pause и минимум три скорости времени;
- camera pan/zoom и выбор Sim;
- Sim panel с needs, traits/emotions, current action и household;
- world/lot navigation feedback;
- action queue и basic interaction affordance;
- HUD без clipping и с устойчивым layout.

# Acceptance

- GUI запускает alpha fixture и показывает несколько Sims;
- pause/speed меняют только simulation clock по defined contract;
- selected Sim и panel state соответствуют canonical projection;
- Update/render не мутирует domain state;
- GUI failure/deferred capabilities typed и видимы.

# Out of scope

Полный UX, build/buy mode, animation system, final art, mobile UI и renderer authority.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
|---|---|---|---|---|
| spec | - [x] | completed | 2026-10-07 | По запросу пользователя начат и завершён spec. Сверены Bevy presentation schedule/projection, simulation/context/world owners и app alpha fixture. Зафиксированы dependency direction, clock/control contract, scope, acceptance, verification plan и open product choices; код/tests не менялись. GUI runtime/layout пока не наблюдались. Ожидается явный переход к `impl`. |
| impl | - [x] | completed | 2026-10-07 | `crates/app/src/bin/presentation.rs` собирает и передаёт deterministic alpha fixture в presentation без обратной зависимости crate. `crates/presentation/src/lib.rs` добавляет pause/1x/2x/4x clock, camera WASD/wheel controls, Sim selection и read-only panel с needs/traits/emotions/actions/household/location, streaming-based navigation feedback и typed queued Eat/Sleep affordances. UI commands отдельным runtime шагом применяются к существующей action queue; `project()` API и прежний `run()` entrypoint сохранены. `cargo fmt -- crates/presentation/src/lib.rs crates/app/src/bin/presentation.rs`, `cargo check -p replatform-presentation --lib`, `cargo check -p replatform-app --bin replatform`, `git diff --check` прошли. Tests не менялись/не запускались; GUI runtime, визуальный clipping/layout и input behavior не наблюдались. Ожидается отдельный переход к `test`. |
| impl (corrective) | - [x] | completed | 2026-10-07 | Закрыт подтверждённый `B0001`: все три mutable `Text` queries в `refresh_hud` получили парные `Without` filters, поэтому ECS может доказать их непересечение. Regression test сохранён, test files не менялись в corrective impl. `cargo fmt -- crates/presentation/src/lib.rs`, `cargo check -p replatform-presentation --lib`, `cargo check -p replatform-app --bin replatform`, `git diff --check` прошли. Это compile evidence; navigation/runtime tests пока stale/blocked и должны быть повторены после отдельного перехода к `test`. |
| test (previous round) | - [ ] | blocked | 2026-10-07 | Добавлены focused tests projection purity, pause/1x/2x/4x, typed action queue и invalid selection; presentation target 11/11 и alpha fixture 1/1 прошли. Новый navigation feedback system test воспроизвёл Bevy `B0001`: три mutable queries `Text` в `refresh_hud` не были статически disjoint, system panic до проверки поведения. Этот finding вызвал подтверждённый возврат к corrective `impl`; после коррекции test evidence нужно повторить. |
| test (corrective) | - [x] | completed | 2026-10-07 | После corrective impl `cargo test -p replatform-presentation --lib navigation_feedback_reflects_streaming_and_selected_sim_location -- --test-threads=1` прошёл 1/1; `cargo test -p replatform-presentation --lib -- --test-threads=1` прошёл 12/12; `cargo test -p replatform-app --lib alpha_neighborhood_tests::neighborhood_builds_stable_two_to_four_household_layouts -- --exact --test-threads=1` прошёл 1/1. Покрыты streaming Loaded/Loading/Evicting navigation feedback, pause и 1x/2x/4x tick counts, typed action queue и отказ для invalid Sim без domain mutation, canonical Sim inspection projection и purity, и детерминированный fixture на 10 Sims/2–4 households. Вначале прежний `B0001` failure не повторился после `Without` filters. Оконный GUI, реальные pointer/key events, визуальный clipping/layout и production runtime не запускались; fixture test подтверждает сборку данных, не фактический GUI render. Ожидается отдельное подтверждение перехода к `review`. |
| review | - [ ] | pending | - | Ожидает отдельного подтверждения перехода. |
| quality | - [ ] | pending | - | Ожидает отдельного подтверждения перехода. |
| docs | - [ ] | pending | - | Ожидает отдельного подтверждения перехода. |
| done | - [ ] | pending | - | Ожидает отдельного подтверждения перехода. |
