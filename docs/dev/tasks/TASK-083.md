---
id: TASK-083
title: "Integrated 10-Sim Alpha Day"
status: in_progress
current_step: test
step_status: completed
updated: 2026-10-07
---

# Цель

Доказать главный gameplay acceptance MVP: 10 Sims проживают один игровой день в небольшом районе с автономностью, travel, social events и сохранением.

# Зависимости

TASK-075..082.

## Исходный запрос

`task-083 spec`: подготовить evidence-backed контракт интегрированного alpha-day на 10 Sims.

## Проверенное текущее поведение

- TASK-075 задаёт детерминированный renderer-independent `AlphaNeighborhoodManifest` и builder в `crates/app/src/alpha_neighborhood.rs`; builder создаёт 10 Sims, households, residential/public lots, district и streaming state. Это локальный fixture, не runtime evidence.
- Needs/autonomy (TASK-076), career/economy (TASK-077), home/public travel (TASK-078), interaction chain (TASK-079) и aging/story (TASK-080) реализованы отдельными alpha-сценариями. Их report/test evidence относится к собственным fixture/run path; нельзя считать, что они уже выполнены вместе на одном общем world/context за день.
- `advance_daily_step_with_scheduler` в `crates/app/src/daily.rs` соединяет scheduler, autonomy decisions, navigation и `InteractionCoordinator` на общих `WorldState`, `SimulationContext`, `DistrictLayout`, streaming, reservations и trace. Это существующая точка интеграции поведения; она возвращает только текущие счётчики decisions/actions/home/social-start/failures.
- `run_career_economy_alpha_scenario`, `run_aging_story_household_continuation`, `run_household_routine_alpha` и `run_playable_save_load_alpha` каждый строят или владеют своим сценарием. `run_playable_save_load_alpha` сохраняет/восстанавливает собственный checkpoint через `DurableSaveStore`, но не принимает checkpoint общего интегрированного run. Простая последовательная композиция этих функций не докажет единый игровой день.
- Persistence snapshot включает world/context и опциональные district/streaming; текущие replay fixture/digest semantics документированы в TASK-081 и проверяются в `crates/app/src/playable_save_load.rs`. Повторное сравнение должно учитывать весь канонический state интегрированного сценария и детерминированный event transcript; transient leases/reservations необходимо либо корректно сериализовать/восстановить, либо требовать их терминального очищенного состояния на checkpoint.
- Симуляция определяет `TICKS_PER_SECOND = 20`, `TICKS_PER_DAY = 20*60*60*24`; `DailyPhase` использует суточное время. Значит «один день» в текущем контракте — ровно `TICKS_PER_DAY` scheduler ticks, а не короткий произвольный smoke.
- В этом шаге runtime и тесты не запускались. Выводы выше основаны на коде и ранее зафиксированных task-документах; standalone task results не являются доказательством интеграции.

## Целевое поведение

Один app-owned deterministic run на одном fixture/состоянии должен провести все 10 Sims через полный `TICKS_PER_DAY` с общим scheduler path и ограниченно наблюдаемыми needs/autonomy, work/economy, multi-lot travel, social interaction/event и aging/story переходами. В середине дня сохранить checkpoint, восстановить его и продолжить; финальные canonical snapshots и replay evidence uninterrupted/restored веток должны совпасть.

## Контракты и ownership

- App crate владеет orchestration/session и связывает существующие simulation, autonomy, navigation, interaction, career/economy и persistence use cases. `WorldState`/`SimulationContext` остаются владельцами игрового состояния и domain invariants; `DistrictLayout`/`StreamingState` — топологии/residency; navigation/interaction owners — reservations и transient operation state; persistence — checkpoint encoding/validation/restore.
- Сценарий использует один manifest/seed и один canonical world/context на всём протяжении. Не использовать несколько независимых standalone runners как замену интеграции и не создавать новый общий framework/trait для этой задачи.
- Checkpoint boundary должен быть детерминирован и приходиться на tick внутри дня. Восстановление должно продолжать с того же tick и включать все данные, необходимые scheduler, event handlers, persistence и replay comparison. Любое transient состояние к этому checkpoint либо входит в поддерживаемый save contract, либо перед checkpoint завершается/очищается согласно владельцу.
- Existing save schema, public serialized types, default runtime/GUI behavior, scheduler tick semantics и standalone alpha commands сохраняются. Изменение persistence schema/API не входит в scope без выявленной необходимости и отдельного решения.
- Telemetry bounded и deterministic: per-stage aggregate counts/typed outcomes, числа decision/action/route/social/story/work events, failures/stuck Sims, invariant violations, а также состояние transient reservations/leases. Не хранить неограниченный per-tick transcript в отчёте; replay digest/transcript остаётся ограниченным и canonical.

## Scope

- один versioned alpha-day manifest и единая детерминированная fixture конфигурация на 10 Sims, 2–4 households, residential/public lots;
- один integrated session, полный день scheduler ticks, в котором события возникают из общего runtime-пути, с bounded retries/termination policy;
- обязательные owner-applied evidence для needs/autonomy, work/economy, multi-lot travel, social event и aging/story event;
- mid-day checkpoint, restore и параллельное продолжение исходной ветки для canonical final-state/replay equality;
- bounded отчёт и валидация household/lifecycle/location/economy/navigation/persistence invariants, stuck/failure counts и transient cleanup.

# Acceptance

1. Manifest version валидируется; fixture содержит ровно 10 Sims, 2–4 households и residential и public lot; одинаковый manifest даёт одинаковое начальное состояние.
2. Uninterrupted branch выполняет ровно `TICKS_PER_DAY` scheduler ticks от начала сессии. Checkpoint branch восстанавливается на заранее фиксированном внутреннем tick и выполняет оставшиеся тики; wall-clock duration не является критерием.
3. В одном общем run каждый обязательный gameplay-контур имеет typed provenance, подтверждающий применение через соответствующего state owner: autonomy/action effect, work completion и settlement, успешное multi-lot перемещение, применённый social outcome и aging/story transition. Простое число попыток/queued intents не засчитывается как событие.
4. Оба branch завершаются; все 10 Sims и household/lifecycle/location/economy state проходят owning validators; stuck Sims, invariant violations, stale reservations, leaked route/interaction transient state и недопустимые route failures равны нулю. Ожидаемые typed deferred outcomes должны быть отделены от failure и не могут заменять обязательные события.
5. Final canonical state, context snapshot, district/streaming state, bounded event evidence и replay digest uninterrupted/restored branch равны побайтно/структурно согласно их canonical representation; повторный запуск того же manifest даёт тот же результат.
6. Ограничения объёма telemetry и исполнения заданы явными task-local bounds; переполнение/недостижение mandatory event завершается typed failure, не ложным pass.

# Out of scope

100-Sim/year engineering gate, production SLA, multiplayer и полный content catalog.

Также вне scope: GUI/manual-player acceptance (TASK-082 проверяется отдельно), production runtime/deployment, performance claim из одного bounded fixture, изменение общего simulation ruleset или persistence schema, произвольный контентный каталог.

## Verification plan

- На `test`: manifest/fixture validation, общий session path, owner-applied event provenance, checkpoint/restore equality, повторяемость, все финальные validators и отрицательные случаи для отсутствующего события, restore failure и transient cleanup; затем focused app tests и обоснованный headless CLI smoke.
- На `review`: проверить один state owner и непрерывность общего сценария, event provenance на фактическом apply path, checkpoint completeness, отсутствие скрытого сброса fixture/seed, bounded failure behavior и соответствие отчёта canonical source state.
- На `quality`: выполнить только установленный repository quality workflow и полный day CLI smoke после явного перехода; записать точные wall-clock/resource observations отдельно от correctness.
- GUI, deployment, production scale и gameplay UX останутся unverified без соответствующих runtime evidence.

## Открытые решения и допущения

- Принята code-derived трактовка «одного игрового дня»: `TICKS_PER_DAY` (1,728,000 scheduler ticks при текущих константах). Если продукт имел в виду ускоренный/сжатый день либо иной gameplay horizon, это требует явной смены acceptance.
- Нужно определить событие work/economy как owner-applied завершённую работу с ровно-однократным settlement в этом общем runtime, не как заранее подготовленное standalone evidence.
- Aging/story в пределах одного дня может требовать fixture-owned начальных условий или точного milestone, поскольку standalone TASK-080 использует специально подготовленное runtime-born состояние и короткий переход. Допустимая постановка такого условия должна оставаться видимой в manifest и не выдаваться за emergent population-scale progression.
- Полный день текущего fixed tick — 1.728M шагов; исполнимость/время пока не измерены. Если установленный последовательный runtime непрактичен, вернуть измерение и варианты на task/архитектурное решение, не уменьшать acceptance молча.
- Поездка и social event должны быть реально завершены owner path внутри общего расписания; заранее выбранные deterministic actors/targets допустимы как manifest fixture, если авторитетный результат выдаётся runtime owner.

## Workflow

| Этап | Готово | Состояние | Дата | Результат / основание |
|---|---|---|---|---|
| spec | - [x] | completed | 2026-10-07 | Проверены fixture, daily scheduler, standalone alpha runners и persistence boundary; сформулирован единый app-owned run, owner-applied evidence, full-day/checkpoint equality и residual limits. Код/тесты/runtime не менялись/не запускались. |
| impl | - [x] | completed | 2026-10-07 | После повторного full-day failure `ReturnHomeResolution(NoRoute)` topology дополнена directed outbound/return links от каждого household home к public lot, с household home portal cells и region snapshots. Fixture social need заморожен на удовлетворённом уровне для всех Sims, сохраняя scripted owner-applied social event и исключая нецелевые autonomous outcomes. `rustfmt --check`, `cargo check -p replatform-app --bin replatform-headless`, `git diff --check` прошли; tests не запускались на impl. |
| test | - [x] | completed | 2026-10-07 | `cargo test -p replatform-app --lib integrated_alpha_day -- --nocapture`: 2 passed, 0 failed; manifest validation и full-day acceptance завершились успешно за 432.01s (124 filtered). Acceptance проверил 10 Sims, 1,728,000 ticks, обязательные owner events, checkpoint restore/replay и repeated equality, validators, zero daily/trace failures, invariant violations, stuck Sims и transient leaks. `cargo run -p replatform-app --bin replatform-headless -- --integrated-alpha-day` прошёл: `valid=true`, три ветки по 1,728,000 ticks, work=10, income=2500, trips/social/aging=1, zero failures/leaks; owner event counts: actions=253, work=10, income=10, travel/social/aging=1, bounded samples truncated as expected. Headless path завершился успешно; GUI, production runtime и масштабирование не проверялись. |
| review | - [x] | completed | 2026-10-07 | Предыдущий результат: два независимых blind reviewer/critic, взаимная критика, `CHANGES REQUESTED` по action application, bounded replay evidence и failure/stuck reporting. **Устарело после corrective impl**; review нужно повторить на новом candidate. Persistence validation через `encode(snapshot(...))` была проверена и не является finding. |
| quality | - [ ] | pending | — | Требует отдельного подтверждения перехода. |
| docs | - [ ] | pending | — | Требует отдельного подтверждения перехода. |
| done | - [ ] | pending | — | Требует отдельного подтверждения перехода. |
