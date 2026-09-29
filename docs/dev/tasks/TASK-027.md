---
id: TASK-027
title: "Careers Runtime и Persistence Risk Closure"
status: done
current_step: done
step_status: completed
updated: 2026-08-23
---

# Основание

TASK-018 реализовала semantic career/schedule boundary и прошла review/quality. Остались residual risks production-scale workload, полного scheduler/headless runtime coverage, populated persistence/compaction longevity и concurrent-writer policy. Downstream economy/motive consumers принадлежат TASK-019 и не дублируются здесь.

# Проверенное текущее состояние

- `crates/app/src/bin/performance.rs` уже имеет deterministic active/near-background/background matrix и semantic `Scheduler::advance_to` years path; work system зарегистрирован в Background phase, но career schedules/effect counters и continuation assertions отсутствуют.
- `crates/app/src/bin/headless.rs` регистрирует `advance_work_system` в Background phase для bounded smoke/daily paths; текущий headless evidence доказывает deterministic run, но не production-scale work population or long-lived populated save continuation.
- `SimulationContext`/`SimulationContextSnapshot` и `CompactedSnapshot` уже хранят work assignments, definitions, schedules, due index, transition keys и typed effects с validation; existing tests cover small populated fixtures only.
- `DurableSaveStore` — synchronous filesystem boundary с `current`/`previous`, temp cleanup и documented caller precondition: same-slot concurrent/multi-process writers unsupported; TASK-026 отдельно подтвердил crash/restart на текущем Unix host, но не Windows/network filesystem/real power loss.
- GUI launch требует GPU и не является текущей semantic work acceptance boundary; wall-clock real-time consumer отсутствует.

# Архитектурные решения spec

1. **Workload owner:** performance/headless harness остаётся app-owned orchestration boundary; domain counters и invariant validation принадлежат simulation/persistence owners. Не создавать отдельный parallel benchmark framework.
2. **Determinism:** canonical input order — `(SimId, ScheduleId, WorkUnitId)`; equal-run comparison включает terminal schedule state, due index, effect ledger, bounded counters и serialized continuation state.
3. **Persistence:** проверять обычный `SavePayload`/`DurableSaveStore` и `CompactedSnapshot` как отдельные boundaries; не менять schema version без отдельного compatibility decision.
4. **Writer policy:** сохраняется serialized caller precondition из TASK-014/026. TASK-027 не вводит lock/Arc/mutex или distributed writer abstraction без конкретного consumer; concurrency evidence ограничивается deterministic rejection/unsupported contract и не обещает thread/process safety.
5. **Economy handoff:** TASK-019 получает typed transition/effect input contract и idempotency key; TASK-027 не мутирует wages, money, motives или ownership.
6. **Measured vs guaranteed:** host-specific measurements и synthetic limits маркируются evidence, а не production guarantee. Windows/network filesystem, power-loss и GUI/real-time остаются unverified unless a supported test environment exists.
7. **Effect codec compatibility:** `work_effects` serializes as a deterministic pair-list because JSON object keys cannot represent structured `WorkTransitionKey`. Existing schema-v1 payloads without this additive field decode as an empty ledger via `serde(default)`; no populated legacy ledger migration is required because the former encoder rejected such payloads before writing them. The schema version remains unchanged.
8. **Replay digest compatibility:** because replay digest records are serialized JSON, the effect-ledger codec change is intentionally bound to `replay-digest-v2`; existing v1 digest artifacts are not silently treated as equivalent to v2. Replay fixture schema remains unchanged.

# Цель

Закрыть проверяемые runtime и persistence residual risks semantic work без перехода к workplace topology, wages/economy или generic job framework.

# Scope

- production-scale bounded workload для career assignments, due index, terminal transitions и typed effect ledger;
- long-gap и repeated scheduler/headless scenarios для Active/NearBackground/Background semantic equivalence;
- populated save/load/compaction continuation с pending/running/terminal schedules и effect ledger;
- deterministic queue/capacity/cleanup measurements и failure-path evidence;
- explicit same-slot/concurrent-writer policy для work state persistence;
- handoff contract и evidence boundary для TASK-019 downstream economy/motive consumers;
- обновление TASK-018, PROJECT_MAP и roadmap только фактическими результатами.

# Out of scope

- workplace/building topology, commute/navigation routes и literal movement;
- wages, money, ownership, market/economy, motive mutation и progression — TASK-019;
- GUI/renderer acceptance и real-time wall-clock guarantees без существующего consumer;
- network/cloud/database backend, distributed locking и universal power-loss guarantees;
- generic job/behavior-tree/GOAP framework;
- изменение replay/save schema без отдельного compatibility decision.

# Зависимости

TASK-018, TASK-012, TASK-013, TASK-014, TASK-026.

# Verified baseline и решения

- `simulation::work` владеет stable IDs, assignments, definitions, schedules, due index, terminal transitions и typed effect ledger.
- Save/compaction имеют additive-compatible work state и identity/effect validation; quality evidence покрывает headless smoke, но не production-scale workload или concurrent writers.
- Work runtime должен оставаться deterministic при одинаковом input/order; measurements не должны менять public/serialized contracts.
- Concurrent writer result должен быть explicit: serialized caller precondition с regression/documentation либо отдельная bounded lock mechanism после architecture decision. Нельзя объявлять thread/process safety по sequential tests.
- TASK-019 получает documented consumer boundary: accepted work transition/effect inputs, idempotency key и unsupported downstream semantics.

# Acceptance

- bounded production-scale/headless workload имеет reproducible limits для schedule count, due entries, effect ledger и cleanup; no unbounded growth или stale terminal entries;
- repeated Active/NearBackground/Background and semantic fast-forward scenarios дают одинаковые terminal outcomes/effect sets для одинакового accepted input;
- populated save/load/compaction continuation сохраняет pending/running/terminal work state, due cleanup и typed effect identity без duplicate application;
- invalid/mismatched identity, stale due, capacity overflow и failed continuation paths имеют typed deterministic outcomes;
- concurrent/same-slot writer policy явно зафиксирована как serialized caller precondition/unsupported и проверена contract-level regression/documentation; lock/thread/process safety не заявляется;
- TASK-019 handoff содержит verified input contract, а downstream economy/motive implementation не считается закрытой этим task;
- GUI, wall-clock real-time, Windows/network filesystem и universal power-loss claims явно отмечены как unverified, если evidence недоступна.

# Verification plan / risks

- focused simulation workload and state-machine tests;
- headless repeated/long-gap equal-run fixture with counters, queue bounds, cleanup and terminal distribution;
- populated persistence/compaction roundtrip plus corrupted/mismatched effect fixtures;
- deterministic same-slot policy test at the actual supported persistence boundary; no timing-based concurrency claims;
- workspace quality: fmt, check, Clippy, tests/doc-tests and headless smoke;
- review must distinguish measured host limits from production deployment guarantees.

# Risk closure matrix

| Residual risk TASK-018 | Closure evidence | Status after TASK-027 |
| --- | --- | --- |
| production-scale semantic work workload | bounded performance/headless matrix with schedule/due/effect/cleanup counters and repeat-run equality | measurable on current host; production deployment remains unverified |
| long-gap/background equivalence | scheduler fixed-step vs semantic fast-forward populated fixture | in scope |
| populated save/compaction longevity | pending/running/terminal work roundtrip, materialize/continue, corruption and identity validation | in scope |
| same-slot/concurrent writers | explicit unsupported serialized-caller contract and boundary regression | unsupported, not silently guaranteed |
| downstream economy/motive effects | typed TASK-019 handoff only | deferred to TASK-019 |
| GUI/wall-clock real-time | no current consumer; explicit non-acceptance | unverified/out of scope |
| Windows/network filesystem/power-loss | platform matrix and evidence if available | host/platform dependent |

# Scope Ledger

| Контур | Решение | Владелец |
| --- | --- | --- |
| scheduler / GameTime / activity cadence | in scope | simulation |
| work runtime / due / effect boundedness | in scope | simulation |
| headless repeated workload | in scope | app / headless |
| save / compaction populated continuation | in scope | persistence |
| same-slot concurrency policy | narrow decision/evidence only | persistence + architect |
| economy/motive consumer implementation | out of scope; handoff to TASK-019 | future economy |
| GUI / renderer / wall-clock real-time | unverified or out of scope | presentation/runtime |
| workplace topology / navigation / literal movement | out of scope | world/navigation |

# Residual risks before implementation

- Production-scale limits depend on host/runtime and cannot be generalized from one local machine.
- Existing persistence writer contract may remain serialized-only; distributed/process safety requires separate architecture evidence.
- No authoritative economy/motive consumer exists yet; TASK-019 must accept or revise the work-effect handoff.
- GUI and wall-clock behavior have no current semantic work acceptance boundary.

## Фактический результат

- Performance harness пополняет Active/NearBackground/Background scenarios bounded career/work schedules и измеряет schedule count, due entries, terminal outcomes, typed effects, capacity rejections и `validate_work_state`; equal-run и CLI `--assert` evidence проходят без invariant violations.
- Save и compaction continuation покрывают pending/running/terminal schedules, due cleanup, typed effects, legacy compacted payload без `work_effects`, duplicate effect keys и invalid identity/effect paths.
- Structured `WorkTransitionKey` сериализуется deterministic pair-list с duplicate-key rejection. Старые schema-v1 artifacts без additive `work_effects` читаются как empty ledger; populated legacy ledger migration не заявляется, поскольку прежний encoder не мог записать такой map.
- Replay digest marker повышен до `replay-digest-v2`, потому что digest включает serialized replay records. Replay fixture schema остаётся v2; новое headless evidence: tick `1728015`, replay hash `4934821821064291360`, replay digest `9484492523046894672`.
- Quality повторно прошёл: fmt check, Clippy `--workspace --all-targets --all-features -- -D warnings`, workspace tests/doc-tests и headless smoke. Текущие totals: simulation 49, persistence 39, performance 4.

## Остаточные риски после закрытия

- Same-slot concurrent/multi-process writers остаются unsupported serialized-caller precondition; lock/process/distributed safety не доказаны.
- Production-scale limits измерены на текущем host и bounded synthetic workload, а не подтверждены deployment workload.
- GUI/renderer, wall-clock real-time consumer, Windows/network filesystem и universal power-loss guarantees остаются unverified.
- TASK-019 должен принять typed work transition/effect handoff и определить economy/motive semantics; wages, money, ownership и motives этим task не реализованы.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-08-23 | Проверены performance/headless, work persistence/compaction и DurableSaveStore boundaries; зафиксированы workload ownership, deterministic equal-run contract, serialized writer precondition, TASK-019 handoff, risk closure matrix и host/platform limits. Product code и tests не изменялись |
| impl | - [x] | completed | 2026-08-23 | Основная реализация добавила bounded deterministic career/work workload и measurements. Corrective impl объединил serde-атрибуты `default`, deterministic pair-list codec для `CompactedSnapshot::work_effects` и marker `replay-digest-v2` для явной digest compatibility boundary. `cargo fmt --all` и `cargo check --workspace --all-targets` прошли; corrective tests не запускались по контракту impl |
| test | - [x] | completed | 2026-08-23 | Corrective replay compatibility проверена focused replay 9/9; полный `cargo test --workspace` прошёл (simulation 49, persistence 39, performance 4, остальные crates/doc-tests без failures). Headless smoke прошёл: tick `1728015`, replay hash `4934821821064291360`, replay digest `9484492523046894672`; `cargo fmt --all` выполнен |
| review | - [x] | completed | 2026-08-23 | Corrective review без новых code findings: `replay-digest-v2` явно отделяет новый serialized effect codec, persistence/replay schema versions не изменены, legacy/default и duplicate-key regressions проходят. После corrective impl требуется повторить quality workflow |
| quality | - [x] | completed | 2026-08-23 | Повторный quality workflow после `replay-digest-v2` прошёл: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` и headless smoke. Headless: tick `1728015`, replay hash `4934821821064291360`, replay digest `9484492523046894672`; simulation 49, persistence 39, performance 4 |
| docs | - [x] | completed | 2026-08-23 | Зафиксированы final workload/persistence/replay evidence, `replay-digest-v2` compatibility decision, TASK-019 handoff и residual/unverified risks в TASK-027, TASK-018, PROJECT_MAP и roadmap |
| done | - [x] | completed | 2026-08-23 | TASK-027 закрыта после spec, impl, test, corrective review/impl/test, повторного quality и docs. Verified: bounded work workload, populated save/compaction continuation, legacy/default codec compatibility, explicit replay-digest-v2 boundary, workspace quality и headless smoke. Residual: concurrent writers, deployment-scale guarantees, GUI/real-time, Windows/network filesystem, universal power-loss и TASK-019 economy/motive consumers |
