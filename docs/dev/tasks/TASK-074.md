---
id: TASK-074
title: "Ordinary Demographic Position Availability"
status: done
current_step: done
step_status: completed
updated: 2026-10-01
---

# Цель

Установить, почему ordinary bounded demographic characterization содержит Sims с `sim_lots`, но не содержит `sim_positions`, из-за чего local relationship target availability остаётся нулевой. Это продолжение диагностической цепочки TASK-072/073; причинность ограничивается проверяемым workload и source/runtime evidence.

# Основание и зависимости

TASK-073 завершена и зафиксировала в ordinary characterization для каждого из 9 профилей `same-lot=500`, `positioned=0`, `unique_eligible_local_edges=0`, `unique_eligible_local_pairs=0`, при `repeated_equal=true`, `continuation_equal=true`, `invariants=0`. TASK-073 не проверяла runtime повторно в рамках собственной спецификации; эти числа являются её записанным smoke evidence, а не новым запуском TASK-074.

# Проверенное текущее поведение

- `crates/app/src/relationship_policy.rs::collect_local_target_stages` сначала формирует same-lot candidates из `SimulationContext::sim_lots`, затем удаляет цели, отсутствующие в `WorldState::sim_positions`. При отсутствии positioned target actor не попадает в `population_actors_with_positioned_target`.
- `eligible_local_targets` применяет тот же факт наличия `sim_positions` как обязательный фильтр перед dispatch. Сам observer read-only и не размещает Sims.
- В положительном relationship smoke fixture в `crates/app/src/relationship_policy.rs::run_autonomous_relationship_scenario` два Sims явно помещаются в `world.sim_positions`; bounded ordinary characterization setup/initialization и остальные writers требуют отдельного end-to-end tracing на impl.
- `crates/simulation/src/movement.rs` записывает позиции при старте/продвижении перемещения. Существование этого writer не доказывает, что ordinary characterization создаёт начальные позиции или проходит через него.
- `crates/world` владеет world topology; `SimulationContext::sim_lots` и `WorldState::sim_positions` принадлежат разным state owners. Их согласованность в сохранении/restore не означает автоматическое первичное позиционирование.
- До работы `git status --short` показал pre-existing untracked `target/`; он не относится к задаче и должен быть сохранён.

# Целевой контракт

- Проследить ordinary characterization setup и runtime lifecycle от создания/регистрации Sims и назначения Lot до `sim_positions`, включая применимый restore/compaction path только если он действительно используется этим workload.
- Найти фактического owner и причину отсутствия позиций; отличать intentional unplaced Sims от пропущенной инициализации, несогласованного состояния и неисполненного movement path.
- Минимально расширить opt-in read-only diagnostics только если имеющегося evidence недостаточно; определить denominator, identity semantics и deterministic repeat/continuation для новых counters.
- Не менять production relationship policy, default runtime, position authority, persistence schema или serialized contracts в рамках диагностического scope. Если исследование выявит требуемое поведенческое изменение, остановиться на фактах и вынести target behavior как открытое решение.
- Не делать выводов о production частоте или причинности за пределами проверенного bounded workload.

# Scope

- In scope: code-first tracing и specification для diagnosis Sim lot assignment → position presence в ordinary demographic characterization; при обоснованной необходимости — additive opt-in characterization observations и их evidence contract.
- Out of scope: автоматическое позиционирование/телепортация Sims, изменение movement/navigation/relationship policy, topology redesign, production runtime behavior, save schema/migration, GUI, broad refactor и claims о production-wide demographics.

# Критерии приемки

- Указаны owners и фактические call paths для обычной генерации/инициализации, lot assignment, position creation и любого relevant persistence continuation.
- Наблюдаемое отсутствие позиции классифицируется проверяемыми состояниями, либо остаётся `Unresolved` с перечислением недостающих evidence.
- Определены bounded workload, identity/denominator semantics и repeat/continuation evidence, необходимые для различения setup gap от отсутствия runtime positioning path.
- Зафиксированы неизменяемые контракты, scope, out-of-scope, open decisions и минимальный verification plan.
- На `spec` не меняются product code/tests и не запускается runtime characterization.

# План проверки

- Impl после отдельного явного перехода: добавить только минимальные opt-in observations на owning characterization boundary; не создавать/перемещать Sims ради улучшения метрик.
- Test после отдельного явного перехода: покрыть valid positioned, intentionally unpositioned и population/lot/position mismatch cases согласно установленным владельцам; проверить aggregation uniqueness и deterministic repeat/continuation при изменении report.
- Review, quality и docs выполнять только после соответствующих отдельных переходов; в качестве evidence указывать точные команды и bounded поверхности.

# Решения и открытые вопросы

- Рабочее предположение, выведенное из TASK-073 evidence: следующий диагностический барьер — отсутствие `sim_positions`, предшествующее local-target predicate; задача устанавливает факты и не предрешает, является ли отсутствие позиций defect.
- Нужно подтвердить на impl, какой именно ordinary runner/setup создаёт 9 profiles и какие lifecycle callbacks он действительно исполняет; историческая smoke запись сама по себе это не доказывает.
- Если ordinary workload по замыслу является abstract demographic model без cell positions, следует зафиксировать несовместимость этой модели с local movement-based relationship policy как открытое product decision, а не добавлять синтетические позиции в diagnostics.

# Вывод spec

TASK-074 выделена как bounded follow-up к наблюдению TASK-073: 500 same-lot identities при 0 positioned targets в каждом ordinary profile. Код подтверждает, что `sim_positions` — обязательный фильтр policy и read-only observer, а положительная fixture задаёт позиции явно. Это пока не отвечает, почему обычный workload их не имеет. Scope ограничен tracing owner/call paths и минимальным opt-in evidence; любые policy, placement, persistence и default-runtime изменения исключены без нового решения. Product code, tests и runtime не менялись/не запускались. Следующий переход к `impl` требует отдельного явного подтверждения.

## Итог реализации

В существующий read-only `relationship_selection_reachability` observer добавлены bounded sets по population SimId: population IDs, IDs с `sim_lots`, IDs с `sim_positions`, IDs с lot assignment без позиции, а также position-map IDs без соответствующего Sim. `DemographicSelectionReachabilityProfile` агрегирует distinct IDs, наблюдавшиеся хотя бы на одном relationship reachability checkpoint. Эти counters имеют собственные denominators и могут пересекаться во времени/между условиями; это не взаимно исключающие снимки состояния. Headless `--demographic-characterization` reachability row экспортирует новые значения.

Owner/source trace: `build_milestone_fixture` создаёт population, записывает `SimulationContext::sim_lots` и household homes, но не инициализирует `WorldState::sim_positions`. `advance_profile` регистрирует Autonomy и Background systems; World Movement phase/system там не подключён. `simulation::movement::{set_sim_position, begin_movement, advance_movement}` остаются существующими writers. Это объясняет отсутствие позиции в текущем bounded setup по source; не доказывает production-wide отсутствие позиционирования и не устанавливает, что abstract ordinary workload должен моделировать cell positions.

## Изменённые файлы

- `crates/app/src/relationship_policy.rs` — read-only identity sets в существующем reachability observation; relationship eligibility, dispatch и state mutation не менялись.
- `crates/app/src/demographic_characterization.rs` — additive profile counters и distinct-ID aggregation across observed checkpoints; новые observation sets входят в существующие equality comparisons repeat/checkpoint continuation.
- `crates/app/src/bin/headless.rs` — печать пяти новых counters в opt-in reachability report.
- `crates/app/src/test_modules/demographic_selection_reachability.rs` — классификация positioned/unpositioned/lot-assigned/orphan IDs, dedup и bounded repeat/continuation regressions.
- `docs/PROJECT_MAP.md`, `docs/dev/roadmap.md` и TASK-074 — task/harness state и evidence.

Публичная source-level profile type получила additive fields. Serde/persistence/schema, default runtime, production placement/movement, relationship policy, save/load, event ordering и serialized contracts не менялись. Политика не позиционирует Sims; изменения ограничены opt-in diagnostic output.

## Проверки, review и runtime evidence

- `cargo fmt --all -- --check` — passed.
- `cargo check --workspace --all-targets` — passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed.
- `cargo test -p replatform-app demographic_selection_reachability --lib -- --test-threads=1` — passed, 7/7; 86 filtered.
- `cargo test --workspace --quiet -- --test-threads=1` — exit 0; app library 93/93 за 1988.19s, persistence 75/75, simulation 131/131, остальные workspace unit/integration/doc-test suites без failures.
- `cargo run -q -p replatform-app --bin replatform-headless` — passed; Tick `1728015`, replay hash `4934821821064291360`, replay digest `628143981352285991`.
- `git diff --check` — passed.
- Два независимых `gpt-6-luna high` reviewer/critic blind first passes и взаимная критика завершились `APPROVED`, findings нет. Кандидат был привязан к base `323f07945a3da7bc286ffd79273d54a1e428b9d3` и selected diff SHA-256 `90a2f7eb7521986986a22e371859f282f785488d3afc7ef15dc6ac30a5a49182`; все семь файловых hashes совпали непосредственно перед verdict.

Полный default-size `cargo run -q -p replatform-app --bin replatform-headless -- --demographic-characterization` был запущен в `test`, но остановлен через Ctrl-C после примерно пяти минут без вывода (exit 130). Он не является passing evidence. Малый deterministic report regression подтверждает counters и repeat/continuation, но не проверяет полный 9-profile CLI runtime output.

## Residual risks и ограничения

- Обычный characterization fixture остаётся без начальных positions; диагноз привязан к source path и текущему bounded fixture. Не установлено, является ли это intended abstract workload или missing fixture setup для spatial relationship policy.
- Полный 9-profile CLI output не верифицирован; production runtime, production demographic frequency/causality, GUI и deployment surfaces не проверялись.
- Position/counter unions отвечают на вопрос «какие IDs соответствовали условию хотя бы на одном наблюдавшемся checkpoint», а не «сколько Sims удовлетворяли условию одновременно». Для временного перехода одного ID между категориями snapshot counts потребовались бы отдельные.
- Следующее продуктовое решение о spatial placement принадлежит отдельному подтверждённому scope; текущая задача не добавляет synthetic placement.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-10-01 | Определён scope по TASK-073 evidence и source owners; зафиксированы границы diagnostics, criteria, open questions и verification plan. Product code/tests/runtime не менялись/не запускались. Следующий переход требует отдельного подтверждения. |
| impl | - [x] | completed | 2026-10-01 | Добавлены read-only identity aggregates: population Sims, lot assignments, positions, assigned-without-position и orphan position IDs; CLI печатает их для bounded profiles. Зафиксировано по source tracing: milestone setup назначает lots без positions, а установленный scheduler не advances movement. `cargo fmt --all -- --check` и `cargo check -p replatform-app --all-targets` прошли; tests не менялись/не запускались и ожидают отдельный `test`. Следующий переход не выполнен. |
| test | - [x] | completed | 2026-10-01 | В `demographic_selection_reachability.rs` добавлены exact identity classification, repeated-observation dedup и bounded report repeat/continuation assertions. `cargo fmt --all -- --check` и `cargo test -p replatform-app demographic_selection_reachability --lib -- --test-threads=1` прошли: 7/7, app lib 86 filtered. `cargo run -q -p replatform-app --bin replatform-headless -- --demographic-characterization` запущен для полной CLI поверхности, но остановлен через Ctrl-C после ~5 минут без вывода (exit 130); это не passing evidence и полный 9-profile CLI smoke остаётся unverified. Два начальных неудачных прогона обнаружили только ошибки в fixture expectations, исправленные в test code до успешного финального запуска. Следующий переход отдельно не подтверждён. |
| review | - [x] | completed | 2026-10-01 | Два независимых `gpt-6-luna high` blind first pass, затем взаимная критика и повторная candidate binding завершены; оба согласны `APPROVED`, findings нет. Base `323f07945a3da7bc286ffd79273d54a1e428b9d3`; selected diff SHA-256 `90a2f7eb7521986986a22e371859f282f785488d3afc7ef15dc6ac30a5a49182`; все семь файловых SHA совпали до/после verdict. Полный 9-profile CLI smoke и production-wide поведение остаются unverified. Следующий переход к `quality` требует отдельного подтверждения. |
| quality | - [x] | completed | 2026-10-01 | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --quiet -- --test-threads=1` и `git diff --check` прошли. Workspace unit/integration/doc-tests green; app lib 93/93 (1988.19s), persistence 75/75, simulation 131/131, прочие suite результаты без failures. Default headless smoke прошёл: Tick 1728015, replay hash 4934821821064291360, digest 628143981352285991. Полный 9-profile `--demographic-characterization` smoke не повторялся: предыдущий запуск остановлен примерно через 5 минут без вывода (exit 130), CLI runtime report остаётся unverified. Незатронутые untracked files сохранены. Следующий переход к `docs` требует отдельного подтверждения. |
| docs | - [x] | completed | 2026-10-01 | Зафиксированы read-only counters, setup owner/source path, изменённые файлы и совместимость, exact test/review/quality evidence, непроверенный full CLI smoke и residual decisions. Product code не менялся на docs. Следующий переход к `done` требует отдельного подтверждения. |
| done | - [x] | completed | 2026-10-01 | Пользователь подтвердил `done`; полный workflow TASK-074 завершён. Bounded read-only position availability diagnostics, 7 focused regressions, независимый review APPROVED, workspace quality и docs зафиксированы. Полный 9-profile CLI characterization smoke остаётся unverified и явно не входит в verified evidence. |
