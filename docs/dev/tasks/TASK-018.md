---
id: TASK-018
title: "Careers и Semantic Schedules"
status: done
current_step: done
step_status: completed
updated: 2026-08-23
---

# Цель

Добавить минимальную semantic work boundary для career assignment и расписаний, сохраняя meaningful causality без буквального моделирования недоступного игроку движения.

## Scope

Career identity/content IDs, schedule ownership, WorkStarted/WorkCompleted-style transitions, typed effects, missed/interrupted/unavailable terminal semantics и active/background cadence.

## Out of scope

Полный workplace simulation, сложная labor market/economy, literal movement и generic job system.

## Зависимости

TASK-010, TASK-012, TASK-017.

## Acceptance

- due schedule использует unified GameTime;
- distant Sim может получить deterministic semantic outcome без full active simulation;
- start/completion effects atomic/typed и не применяются дважды;
- missed schedule, interruption и unavailable Sim имеют terminal outcome;
- work transitions observably влияют на household/motive/economy consumers только после их наличия; на этом task эффекты только типизированы и не изобретают отсутствующие consumers.

## Verification / risks

Headless schedule fast-forward, duplicate-event и background-vs-active equivalence tests. Literal-vs-semantic choice должна быть evidence-backed для каждого consumer; production-scale, real-time, GUI и concurrent-writer behavior остаются непроверенными.

# Проверенное текущее состояние

- `replatform_simulation` уже владеет canonical `GameTime`, phased `Scheduler`, activity levels и semantic fast-forward через `advance_to_with_external`.
- Active cadence — один tick; NearBackground — 10 ticks; Background и Historical не имеют literal tick cadence. Due activities обрабатываются по unified `GameTime` и упорядочиваются детерминированно.
- `SimulationContext` и его snapshot являются владельцами runtime/persistence state; snapshot schema versioned и backward-compatible. Career/job/work assignment, wage/economy, employer/workplace и work transitions в репозитории пока отсутствуют.
- Autonomy сейчас ограничена hunger/rest/social решениями. Не следует молча расширять её до generic job/behavior-tree системы.
- Headless — текущая deterministic integration boundary; production-scale и GUI не являются evidence.

# Ownership и решения spec

1. Ввести стабильные типизированные ссылки `CareerId`, `ScheduleId`, `WorkUnitId`. Definitions остаются content inputs; simulation хранит только validated references, assignment и bounded schedule/runtime state.
2. Simulation владеет assignment, schedule entries, due index и transition state machine; world topology, workplace и navigation остаются вне scope.
3. Набор terminal transitions: `WorkStarted`, `WorkCompleted`, `WorkMissed`, `WorkInterrupted`, `WorkUnavailable`. Постоянное состояние Running, stale due и unbounded retry не допускаются.
4. Due schedule считается через unified `GameTime` и named day boundaries. При одинаковом due моменте порядок: `(SimId, ScheduleId, WorkUnitId)`.
5. Active и background/fast-forward должны давать одинаковый accepted input → terminal outcome и effect set; cadence и trace могут отличаться.
6. Distant Sim получает semantic start/completion либо typed terminal outcome без workplace route. Effects применяются атомарно на transition boundary и идемпотентны; wage/economy/motive mutation откладывается до появления соответствующих consumers.
7. Missing/removed/unknown Sim, unavailable career/work unit, missed/interrupted schedule и bounded queue overflow получают typed terminal outcome с bounded cleanup/retry.
8. Persistence и compaction расширяются additive-compatible references. Dangling IDs должны быть typed validation errors; schema/version change требует отдельного решения. Existing replay schema не изменять молча: trace-only или additive event variant выбрать в impl с migration note.

# Scope Ledger

| Контур | Решение | Владелец |
| --- | --- | --- |
| time / scheduler / activity cadence | in scope | simulation |
| career / schedule / work runtime state | in scope | simulation + `SimulationContext` |
| autonomy | только узкий work intent при необходимости | autonomy |
| persistence | additive state и validation | persistence / simulation context |
| app / headless | integration evidence | app / headless |
| world / navigation / workplace topology | out of scope | world / navigation |
| economy / wages / ownership / skills / population / UI | out of scope | future tasks |

# Residual risks before implementation

- В репозитории нет authoritative career/content/employer catalog; impl не должен выдумывать business definitions.
- Нет wage/economy/motive consumers, поэтому пока нельзя доказать downstream household/economy effects.
- Snapshot compatibility и dangling references требуют отдельной проверки на populated state и compaction.
- Active/background equivalence будет доказана только на headless deterministic scenarios, не на production workload или concurrent mutation.

Residual-risk ownership: TASK-027 закрывает проверяемые runtime/persistence/workload boundaries; downstream economy/motive consumers переданы TASK-019. GUI и wall-clock real-time остаются unverified без отдельного consumer.

# Итог docs-этапа

## Изменённые контуры

- `crates/simulation/src/work.rs` и facade `simulation` — stable career/schedule/work IDs, definitions, assignments, bounded due processing, terminal state machine, typed `WorkEffect`, idempotency keys, cleanup и missed policy.
- `crates/simulation/src/types.rs` — additive `SimulationContext`/snapshot work state с serde defaults для legacy snapshots.
- `crates/persistence/src/save.rs`, `crates/persistence/src/compacted.rs`, `crates/persistence/src/lib.rs` — save/compaction work state, identity/effect validation и backward-compatible defaults.
- `crates/app/src/bin/headless.rs`, `crates/app/src/bin/performance.rs` — Background phase wiring.
- `crates/simulation/src/test_modules/work.rs`, `crates/persistence/src/test_modules/work.rs` — focused regressions и persistence contract tests.
- `docs/PROJECT_MAP.md`, `docs/dev/roadmap.md` — verified evidence и residual-risk ownership.

## Public и serialized contracts

Work state добавлен additive-полями с `serde(default)`; существующие save/replay schema versions не изменялись. Stable IDs и `WorkTransitionKey` задают idempotency boundary. Save/compaction reject unknown Sims, mismatched map identities, stale due references, capacity overflow и mismatched `WorkEffect` payloads.

## Evidence

- Focused correction tests: simulation 9/9, persistence 4/4.
- Workspace tests: simulation 48, persistence 37, остальные workspace crates и app integrations прошли; все doc-tests прошли.
- Quality: `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; `cargo test --workspace`.
- Headless smoke: `cargo run -p replatform-app --bin replatform-headless`; tick `1728015`, replay hash `4934821821064291360`, replay digest `11584414595323938947`.

## Остаточные риски

- Production-scale limits, GUI, wall-clock real-time и concurrent-writer behavior не доказаны; TASK-027 теперь добавила bounded workload/persistence evidence, но эти deployment/platform claims остаются residual.
- Windows/network filesystem и universal power-loss guarantees не проверялись.
- Нет downstream wage/economy/motive consumers; handoff закреплён за TASK-019.
- Проверяемые runtime/persistence residual risks переданы TASK-027; TASK-027 завершила bounded workload, populated persistence continuation и replay-digest compatibility boundary. TASK-019 остаётся владельцем economy/motive handoff.

Git diff audit недоступен: рабочая директория не содержит Git metadata.

# Review findings — CHANGES REQUESTED

1. **[P1] Terminal transition оставляет stale due-entry и делает state несохраняемым.** `interrupt_work` и `miss_work` переводят schedule в terminal status, но не удаляют его из `context.due_work`. `validate_work_state` затем отвергает любой terminal schedule, присутствующий в due index, поэтому save/compaction сразу после interruption или miss возвращает `InvalidPayload`; до следующего due tick stale entry также остаётся в runtime. Требуется атомарно удалять schedule из всех due buckets при terminal transition и добавить persistence regression.
2. **[P1] Persistence не проверяет identity ключей work maps.** `validate_work_state` проверяет ссылки на Sim и capacity, но не проверяет, что `BTreeMap<ScheduleId, WorkSchedule>` key совпадает с `WorkSchedule.id`, `BTreeMap<WorkUnitId, WorkDefinition>` key совпадает с `definition.work_unit_id`, а due/transition references согласованы с embedded IDs. Повреждённый или вручную собранный snapshot может содержать duplicate embedded schedule IDs и неоднозначный transition/due routing. Требуется typed validation этих invariants и regression на dangling/mismatched IDs.
3. **[P1] Acceptance про typed/atomic effects не закрыта.** Реализация публикует только string-named `TraceEvent`; отдельного typed `WorkEffect`/effect set и atomic transition result нет. `WorkTransition` является typed status event, но не effect contract для downstream consumers. Требуется определить минимальный typed effect boundary (без wages/economy consumers), применять его вместе с status transition и покрыть duplicate-effect behavior.
4. **[P1] Missed schedule не возникает из scheduler path.** `advance_work_system` при просроченном due schedule запускает работу и затем завершает её; `WorkMissed` достигается только отдельным ручным вызовом `miss_work`, который не подключён к activity/scheduler policy. Поэтому обычное пропущенное расписание не получает terminal missed outcome. Требуется зафиксировать deterministic lateness/missed policy и подключить её к due processing, либо явно изменить acceptance/task contract.

# Repeat review finding — CHANGES REQUESTED

5. **[P1] Typed effect ledger допускает payload/key mismatch при restore.** `validate_work_state` и `validate_compacted` проверяют, что `work_effects` key присутствует в `applied_work_transitions`, но не проверяют, что значение `WorkEffect` содержит тот же `schedule_id` и тот же transition variant, что и key. Повреждённый или вручную собранный snapshot может пройти validation, а будущий consumer получить effect для другого schedule/transition. Требуется typed consistency validator и regression для mismatched effect payload.

# Final review result — APPROVED

Все пять findings закрыты correction и повторными regressions. `work_effect_matches` проверяет variant и embedded `schedule_id`; save/compaction validation и regression на mismatched payload согласованы. Остаточные риски production-scale, GUI/real-time, concurrent-writer behavior и downstream economy consumers остаются явно вне scope.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-23 | Проверены scheduler/activity/time/persistence boundaries; зафиксированы stable IDs, simulation ownership, semantic active/background transitions, typed terminal outcomes, idempotency, persistence compatibility, Scope Ledger и residual risks. Product code и tests не изменялись |
| impl | - [x] | completed | 2026-08-23 | Добавлен `work_effect_matches` и его проверка в simulation/save/compaction validation; mismatched typed effect payload теперь отклоняется. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; тесты не запускались |
| test | - [x] | completed | 2026-08-23 | Добавлена regression на mismatched `WorkEffect` payload/key. Simulation focused 9/9, persistence focused 4/4, workspace tests (simulation 48, persistence 37, остальные crates/integration), doc-tests, `cargo fmt --all -- --check` и headless smoke прошли; tick `1728015`, replay hash `4934821821064291360`, replay digest `11584414595323938947` |
| review | - [x] | completed | 2026-08-23 | APPROVED: все review findings закрыты correction и повторным test; остаточные риски перечислены как unverified/out of scope |
| quality | - [x] | completed | 2026-08-23 | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace`, doc-tests и headless smoke прошли. Headless: tick `1728015`, replay hash `4934821821064291360`, replay digest `11584414595323938947` |
| docs | - [x] | completed | 2026-08-23 | Финальный result, changed contours, serialized compatibility, evidence и residual-risk ownership зафиксированы; TASK-027 создана для отдельного residual-risk closure |
| done | - [x] | completed | 2026-08-23 | TASK-018 закрыта после approved review, quality и docs; residual risks переданы TASK-027 и downstream economy handoff — TASK-019 |
