---
id: TASK-084
title: "100-Sim / 1-Year Engineering Gate"
status: done
current_step: done
step_status: completed
updated: 2026-10-09
---

# Цель

Добавить воспроизводимый локальный engineering characterization для workload ровно из 100 Sims на один симулируемый год. Gate должен показывать детерминизм, checkpoint continuation и фактически измеряемые ресурсы, не выдавая локальное измерение за universal hardware SLA или production-scale доказательство.

# Зависимости

TASK-083 — интегрированный 10-Sim alpha-day orchestration и persistence restore boundary.

# Проверенное текущее состояние

- `crates/app/src/bin/performance.rs` содержит `local-characterization-v1` (16 active, 16 near-background, 64 background) и `generational-local-characterization-v1` (16 active, 16 near-background, 468 background, 100 лет). Это synthetic scheduler workload, не интегрированный gameplay workload.
- Performance runner прогоняет матрицу historical summary `[0, 1k, 10k, 100k, 1M]`, вызывает scheduler и сравнивает семантические отчёты для повторного запуска только в generational profile. `--assert` применяет 30-секундный host-wall-clock предел на один case только к текущему local profile; его нельзя автоматически считать TASK-084 threshold.
- Сам runner перечисляет `queue_insert_remove_peak`, `retries`, GOAP/A* expansions, residency evictions, save bytes, peak memory и production historical no-tick как unavailable. Текущие счётчики очереди/работы и elapsed доступны, но не являются измерением этих unavailable dimensions.
- `crates/app/src/integrated_alpha_day.rs` предоставляет 10-Sim orchestration на один день с checkpoint, persistence restore и сравнением continuation с uninterrupted run. Он не является 100-Sim/year runner.
- `TICKS_PER_DAY` определён в `crates/simulation/src/lib.rs`; годовой horizon в текущем performance runner вычисляется как `years * 365 * TICKS_PER_DAY`. Текущие тесты и код не дают подтверждённого календарного/leap-year контракта сверх этого convention.
- На момент начала spec `docs/PROJECT_MAP.md` и `docs/dev/roadmap.md` уже содержали более новые TASK-083 записи, чем дата создания TASK-084; TASK-084 находилась в pending/spec ready. Последующие stage transitions отражены в текущем workflow log и roadmap snapshot.

# Целевой контракт

- Добавить отдельный versioned, opt-in TASK-084 профиль/режим существующего headless engineering harness либо app-owned runner, который создаёт ровно 100 Sims, проходит `365 * TICKS_PER_DAY`, выполняет scheduler-owned workload и печатает manifest с версией сценария, source task, seed, числом Sims, horizon и режимом измерения.
- Сравнивать два equal-seed полных прогона по canonical semantic state/report, исключая wall-clock поля и прочие недетерминированные измерения. Также сохранить checkpoint в середине года, восстановить его существующим persistence boundary и сравнить resumed конечное состояние с uninterrupted прогоном. Ошибки создания/валидации/restore должны приводить к явному failed gate, а не к пропуску сравнения.
- Зафиксировать в manifest точный состав 100 Sims и включённые системы/события. Использовать существующие owners и зависимости: app owns orchestration; simulation owns scheduler/domain state; persistence owns snapshot encoding/restore. Не переносить orchestration в `simulation` и не добавлять production-default workload.
- `--assert` должен проверять корректный профиль/horizon, ноль зарегистрированных invariant violations, equal-seed semantic equality, checkpoint continuation equality и только те resource thresholds, которые заданы в versioned profile и доступны с определённой единицей/методом измерения. Порог должен печататься вместе с измерением; неизвестный/неподдержанный ресурс не может молча проходить как нулевой.
- Отчёт должен по каждой метрике различать: измерено локально; поддерживается кодом, но не измерено этим запуском; недоступно в среде; production-unverified. Wall-clock результаты — только host-local characterization. Не заявлять SLA, cloud/deployment, concurrency или 500/10k Sims.
- Performance growth policy проверяется через persistence owner boundary: зафиксировать один runtime payload с теми же 100 активными Sims; создать compacted snapshots с 0 и 1,000,000 валидных synthetic persistence `HistoricalSummary`; обе ветки провести через compact → encode/decode → materialize → restore, затем выполнить один и тот же scheduler workload. Подтвердить заявленную summary cardinality, сохранение тех же 100 runtime Sims и равенство полных `WorkCounters`. Это доказывает только local compacted-persistence-to-runtime characterization, не production catalog/no-tick boundary.

# Scope

- TASK-084 versioned 100-Sim/365-day local workload и immutable manifest.
- Persistence-boundary cardinality experiment over valid historical-summary counts 0 and 1,000,000, replaying the same active workload after materialization.
- Version 3 manifest and report lock the growth boundary/cardinalities and profile sanity thresholds with units.
- Deterministic equal-seed repeat и mid-year persistence checkpoint/restore continuation.
- Небольшой набор существующих subsystem invariant checks, реально применимых к выбранным системам, с typed/reportable failures.
- Explicit tick-time/host-time policy и threshold metadata для `--assert`; очередь/сохранение/память включать только при наличии обоснованного измерителя и заданного порога.
- Определение supported, measured, unavailable и production-unverified dimensions в машиночитаемом или однозначно parseable report.
- Tests на manifest lock, равенство/неравенство семантического результата, checkpoint continuation, порог и unavailable-маркировку.

# Не входит

- Universal hardware SLA, production performance claim, cloud/deployment или concurrency proof.
- Расширение runtime population claims за ровно 100 active Sims; 500/10k active Sims остаются вне scope. До 1,000,000 persistence-only historical summary rows разрешены отдельно и не materialize-ятся как active Sims.
- Замена/миграция persistence schema, изменение production defaults или общий performance/telemetry framework.
- Утверждения о bounded peak memory, очереди insert/remove, retries, navigation expansion, residency eviction либо save bytes без доступного валидированного измерителя.
- GUI/устройство и визуальная проверка.

# Неизменяемые контракты и side effects

- Default app/runtime и обычный headless запуск остаются без изменений; сценарий запускается только явным opt-in флагом.
- Не менять serialized/save contract, simulation semantics, Cargo features/dependency policy или scheduler phase order ради harness.
- Не интерпретировать кодовый результат как production/runtime evidence.
- Сохранять текущую независимость `presentation` от `app` и направление зависимостей между app, simulation и persistence.

# Архитектурная рекомендация

Переиспользовать app-owned harness и existing persistence `compact`, `encode_compacted`, `decode_compacted`, `materialize_compacted`, `restore` APIs с конкретными типами. Источником cardinality являются domain persistence summaries в `CompactedSnapshot`, не local report-only struct. Existing materializer validates/retains the compacted artifact but creates active `WorldState.sims` only from `CompactedSim`; historical rows do not become active Sims. App fixture restores transient due/background queues identically after materialize. Оба cardinality branches исполняются последовательно, compacted artifacts освобождаются до следующей ветки; это не создаёт bounded-memory claim. Не передавать persistence summaries непосредственно в simulation и не менять persistence schema, simulation API, production defaults или scheduler phase order.

# Решения и открытые вопросы

- Зафиксировано для этой спецификации: один год означает 365 игровых дней, то есть `365 * TICKS_PER_DAY`, по текущей convention.
- Зафиксировано: текущий 30-секундный порог для одного case в другом performance profile не наследуется TASK-084 без отдельной измерительной основы.
- Locked workload mix: 16 Active / 16 NearBackground / 68 Background; autonomous-policy, autonomous-career, activity, work and population systems.
- Historical rows use valid distinct Sim IDs outside the 100 active Sim IDs, a household present in the source payload, historical activity, and a last_tick not later than source save time. The same canonical source payload, seed, simulation systems and scheduler targets are used for both cardinalities.
- The report exposes cardinality endpoints, boundary name, retained row counts, materialized Sim count, paired WorkCounters, and both profile minimum thresholds with units.
- User-approved scope expansion (2026-10-08): keep growth criterion and route synthetic history through existing persistence `compact`, `encode_compacted`, `decode_compacted`, `materialize_compacted`, and `restore` owner APIs before running the identical active workload. This remains local characterization, not a production catalog claim. Elapsed stays observation-only; no host-time cap is set from a single local smoke.
- Queue peak, serialized save size и bounded memory остаются unsupported, если в текущей среде и owning APIs нет корректного способа измерить их без изменения production semantics. Отчёт должен перечислить причину.

# Acceptance criteria

1. Зафиксированные scenario version/manifest содержат ровно 100 Sims, 365 дней, seed, workload mix, checkpoint position, включённые системы, compacted-persistence growth boundary/cardinality endpoints и все threshold values с единицами.
2. Runner завершает horizon и checkpoint continuation; equal-seed repeat и uninterrupted-versus-restored final semantic state совпадают.
3. Applicable invariant checks дают ноль нарушений; ошибка harness или инварианта делает `--assert` ненулевым.
4. Growth branch starts from the same canonical 100-Sim payload and varies only valid compacted historical-summary cardinality (0 vs 1,000,000); each branch traverses compact/encode/decode/materialize/restore and reports the actual retained row count.
5. Both materialized runtimes retain the exact same 100 active Sim IDs; transient due/background queues are rebuilt by the same deterministic fixture helper. The same seeded scheduler workload produces equal full `WorkCounters`, otherwise `--assert` fails. This does not claim production catalog or no-tick behavior.
6. Manifest/report print `growth_boundary=compacted_persistence_v1`, `historical_summary_counts=0,1000000`, `min_activity_entity_lookups=32 unit=entity_lookups`, and `min_trace_events_emitted=100 unit=events` next to measured values; predicate constants are bound to manifest tests. Any profile, boundary, or threshold change requires a scenario version bump.
7. Report keeps unsupported dimensions explicit and separates local characterization from production-unverified claims. Tests cover the boundary roundtrip, summary cardinalities, runtime population/counter equality, manifest-threshold linkage, deterministic equality, checkpoint continuation, and negative gates.

# Реализация

- Добавлен opt-in запуск `replatform-performance --task-084-local [--seed N] [--assert]`; обычный performance CLI сохраняет прежний путь.
- Профиль v3 создаёт ровно 100 Sims (16 Active / 16 NearBackground / 68 Background), выполняет 365 semantic daily fast-forward шагов через `Scheduler::advance_to` с autonomous-policy, autonomous-career, activity, work и population systems. Это characterization workload, не fixed-tick replay на 31.5M тиков и не полноценная player/gameplay simulation.
- Для growth gate один и тот же canonical runtime payload проходит persistence owner path с 0 и 1,000,000 валидных historical summaries: compact → encode/decode → materialize → restore. Обе ветки сохраняют те же 100 active Sim IDs; transient queues восстанавливаются одним fixture helper; идентичный scheduler workload даёт равные полные `WorkCounters`.
- Runner выполняет equal-seed repeat и mid-year save/decode/restore continuation. `--assert` проверяет профиль, horizon, применимые invariants, semantic equality, checkpoint continuation, growth boundary/cardinality и пороги `32 entity_lookups` и `100 events`, связанные с manifest tests. Elapsed остаётся наблюдением, без host-time порога.
- Не изменены persistence schema, default runtime, simulation API и scheduler phase order. Queue peak, peak memory, полный fixed-tick год, GUI, production runtime/catalog, deployment и другие hosts/scales не проверялись.

# Итог

TASK-084 реализована в `crates/app/src/bin/performance/` как versioned opt-in v3 characterization gate. Кодовый scope — runner и его тесты; публичные serialized/persistence contracts и production defaults не менялись. Основное проверенное поведение: 100 Sims на 365 игровых дней, equal-seed повтор, checkpoint continuation и сравнение одинаковой активной нагрузки после компактизации/восстановления с 0 и 1,000,000 исторических записей.

Исправленный код-кандидат `67f78fe5cef23685ff1218b53c5524387c5a0798` получил два независимых blind review с взаимной критикой (`gpt-6-luna high`), итог `APPROVED`, без оставшихся findings. Repository quality на этом код-кандидате прошёл: `cargo fmt --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, v3 `--assert` smoke и `git diff --check`. Полные результаты и seed-42 локальные показатели приведены в Test evidence ниже. Документационный commit `03ecc3be` содержит review approval record поверх проверенного code commit.

Evidence подтверждает только локальный characterization на текущем host. Production catalog/no-tick behavior, runtime/deployment, GUI/device, peak memory/queue, полный fixed-tick год и масштабирование за пределы заявленной persistence cardinality остаются unverified. Work schedules в daily fast-forward могут завершаться как missed; успешное выполнение/доход не является acceptance этого gate.

# Verification plan

- На `test`: focused tests for 0/1M summary compact→encode/decode→materialize→restore, exact 100 active Sim identity, transient queue rehydration and equal WorkCounters; manifest threshold-to-predicate linkage; full installed workspace workflow; opt-in v3 `--assert` smoke.
- Сохранять фактические команды, seed, manifest, измерения, elapsed policy и итоговые counters.
- На `review`: проверить candidate-bound код/manifest и все claims о детерминизме, checkpoint boundary, росте затрат и ресурсах.
- На `quality`: использовать repository-defined fmt/check/Clippy/workspace tests и opt-in smoke. Не запускать фиксаторы на грязном дереве до проверки rewrite scope.
- Runtime, GUI, production, другие машины и масштабы остаются unverified, если не получены отдельные соответствующие evidence.

# Test evidence

- В v1 было пять focused tests; в v2 прежняя synthetic historical-summary equality проверка удалена и заменена manifest unsupported-label assertion. Добавлен regression на report-only/counter-only divergence при одинаковом save, а также проверено исключение elapsed/checkpoint-only bytes из semantic equality.
- Первый workspace test attempt выявил, что Cargo трактовал прямые `.rs`-файлы в `src/bin` как standalone binaries. Modules перемещены под `src/bin/performance/` и подключены через path attribute; повторный focused и workspace runs прошли.
- v1 evidence above applies to the earlier scenario. Corrective v2 test: `cargo test -p replatform-app --bin replatform-performance` passed 14/14, 0 failed; it is historical and stale for v3.
- `cargo test --workspace`: completed without failures; app library 128/128 (518.43s), performance binary 14/14, simulation 131/131, world 4/4; remaining workspace targets and doc-tests also completed without failures.
- `cargo run -p replatform-app --bin replatform-performance -- --task-084-local --assert`: exit 0. Manifest: version 2, seed 42, 100 Sims (16/16/68), 365 days / 630720000 ticks, checkpoint day 182, `active_work_growth=unsupported_no_runtime_historical_catalog`. Report: profile/repeat/continuation true, invariant violations 0, activity lookups 1168000, trace events 11848, 100 work schedules, 100 terminal schedules, 100 effects, checkpoint save 52551 bytes, final save 52552 bytes; elapsed 50–87 ms across branches on this host.
- Reported elapsed values are this host's observation only. Queue peak and peak memory remain unavailable; full fixed-tick year, GUI, deployment and production runtime are not exercised.
- v3 repeat test: `rustfmt --edition 2021 crates/app/src/bin/performance/task_084_gate.rs crates/app/src/bin/performance/task_084_gate_tests.rs` and `cargo test -p replatform-app --bin replatform-performance` passed; 15/15 tests, including the v3 full assert scenario and threshold predicate/manifest linkage.
- v3 CLI smoke: `cargo run -p replatform-app --bin replatform-performance -- --task-084-local --assert` exited 0 (seed 42). Manifest: version 3, 100 Sims (16/16/68), 365 days / 630720000 ticks, checkpoint day 182, history counts 0/1000000, minima 32 entity lookups and 100 events. Report: profile/repeat/continuation/growth all true; both materialized branches retained 100 active Sims, counters equal, invariant violations 0; activity lookups 1168000 (min 32), trace events 11848 (min 100), compacted bytes 37853/69927256, elapsed 67012/26968198 µs for baseline/expanded growth branches on this host. These are local observations, not production or memory bounds.
- First `cargo test --workspace` attempt was interrupted while app characterization tests were running and is not evidence. Rerun completed without failures: app library 128/128 (508.04s), performance binary 15/15, simulation 131/131, world 4/4; remaining workspace targets, integration tests and doc-tests also completed without failures.

# Scope Ledger

| Контур | Включён | Evidence/граница |
|---|---:|---|
| 100-Sim, 365-day local scheduler workload | Да | Versioned opt-in fixture; characterization only |
| Equal-seed repeat | Да | Canonical semantic state/report; exclude elapsed |
| Mid-year checkpoint continuation | Да | Existing persistence boundary; compare final state |
| Active-work counters across historical summary cardinality | Да | Existing compacted persistence boundary, 0 vs 1,000,000 records; local characterization only, production catalog/no-tick not claimed |
| Host wall-clock | Да | Local observation only; no host-time threshold in v1 |
| Queue peak / retries / A* / evictions | Условно | Report unavailable absent owner-backed counters |
| Encoded save bytes | Да | Actual checkpoint/final JSON envelope byte lengths |
| Peak memory | Условно | Report unavailable absent validated measurement |
| Production / cloud / concurrency / universal SLA | Нет | Explicitly unclaimed |
| GUI/device visuals | Нет | Explicitly unclaimed |

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
|---|---|---|---|---|
| spec | - [x] | completed | 2026-10-08 | User approved scope expansion: use existing compacted persistence owner path for 0 vs 1,000,000 summaries, materialize/restore and compare identical runtime WorkCounters; lock profile sanity thresholds and units. No production catalog claim. |
| impl | - [x] | completed | 2026-10-09 | Returned from quality after Clippy `clone_on_copy`: transient queue reconstruction now copies `ActivityState` instead of cloning. `rustfmt --edition 2021 crates/app/src/bin/performance/task_084_gate.rs`, `cargo check -p replatform-app --bin replatform-performance`, and `git diff --check` passed. Downstream test/review/quality evidence for pre-fix candidate `b2ebbb99` is stale. |
| test | - [x] | completed | 2026-10-09 | After the `ActivityState: Copy` correction, `cargo test -p replatform-app --bin replatform-performance` passed 15/15 and `cargo run -p replatform-app --bin replatform-performance -- --task-084-local --assert` exited 0 with profile/repeat/continuation/growth true, both branches at 100 Sims, equal counters, and 0 invariants. `cargo test --workspace` passed on the immediately preceding candidate before this isolated clone→copy source edit (app 128/128, performance 15/15, simulation 131/131, persistence 78/78, presentation 17/17, world 4/4, other tests/doc-tests passed); it was not repeated after the copy-only correction. |
| review | - [x] | completed | 2026-10-09 | Two independent blind `gpt-6-luna high` reviewers plus reciprocal critique approved candidate `67f78fe5cef23685ff1218b53c5524387c5a0798`, no findings. The debate confirmed `ActivityState` and its fields are `Copy`; `*activity` preserves the prior cloned value. Reviewer A ran targeted Clippy `-D warnings` successfully; Reviewer B ran candidate diff check. Workspace suite remains verified only on the immediately preceding candidate and must be covered in quality if required by the repository workflow. |
| quality | - [x] | completed | 2026-10-09 | On corrected code commit `67f78fe5cef23685ff1218b53c5524387c5a0798` (HEAD `03ecc3be` adds review documentation only), `cargo fmt --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo run -p replatform-app --bin replatform-performance -- --task-084-local --assert`, and `git diff --check` passed. Workspace: app library 128/128 (619.33s), performance 15/15, simulation 131/131, persistence 78/78, presentation 17/17, world 4/4; remaining workspace targets/integration/doc-tests passed. Smoke seed 42: profile/repeat/continuation/growth true, 100 materialized Sims each branch, equal counters, invariants 0; activity lookups 1,168,000 (min 32), trace events 11,848 (min 100). Queue peak, peak memory, full fixed-tick, GUI and production runtime/catalog behavior remain unverified. Docs completed; awaiting explicit transition to done. |
| docs | - [x] | completed | 2026-10-09 | Зафиксированы итоговое поведение v3, изменённый контур, review/quality evidence и residuals; roadmap синхронизирован. Awaiting explicit transition to done. |
| done | - [x] | completed | 2026-10-09 | Пользователь подтвердил закрытие после completed docs; принятый scope, evidence и residuals зафиксированы. |

## Spec clarification after corrective review

### Verified owner boundaries

- In `crates/app/src/bin/performance.rs`, the local `HistoricalSummary { entities }` at lines 57–60 is created from a scalar at lines 264–266 and copied to `CaseReport`; it is not passed to the scheduler or a runtime system.
- Persistence owns a different domain `HistoricalSummary` type stored in `CompactedSnapshot.historical` (`crates/persistence/src/compacted.rs:62,77–84`) and accepted by `compact` (`:118–134`). `materialize_compacted` validates and materializes the artifact at `:284–346`; it creates runtime Sims only from `snapshot.sims`, not `snapshot.historical`. TASK-084 v3 exercises this existing path before its scheduler workload; the v3 implementation and evidence are recorded above.
- Simulation's `advance_action_queues` counts entities by their runtime `ActivityLevel` while iterating `WorldState.sims` (`crates/simulation/src/actions.rs:175–193`). TASK-084 v2 does not register this Actions phase, and those runtime Sims are not compacted historical summaries. Substituting them would change the requested workload boundary rather than validate the current summary contract.
- TASK-084 v2's `profile_valid` additionally requires `activity_entity_lookups >= 32` (entity lookups) and `trace_events_emitted >= 100` (events), at `task_084_gate.rs:252–259`. These deterministic thresholds are currently absent from the manifest/report. The expanded spec locks those values and units and require manifest tests to bind them to the predicates.

### Accepted scope expansion

The user selected expansion on 2026-10-08. The accepted growth criterion is implemented through the existing persistence owner boundary; the runner does not use the report-only local struct or pass persistence summaries into simulation. The exact path and invariants are recorded above under target contract/acceptance and implementation.

The profile minimums are locked: `activity_entity_lookups >= 32 entity_lookups` and `trace_events_emitted >= 100 events`; manifest/report print those values next to observations, and tests bind the constants to the predicates.

### Implementation and evidence impact

The final change is app-owned orchestration/tests in `crates/app` using existing public persistence APIs. No production default, persistence schema, scheduler phase order, or simulation API changed. Candidate `353c7625c7fdbec6279eca4d80497a9c643e58cb` lacked the boundary and threshold fields; its test/review receipts remain historical and were superseded by v3 implementation, testing, review, and quality evidence recorded above.

## Review findings

### Corrective review round — candidate `b2ebbb99de6ff66480d9fe140781241808ac0029`

- Reviewer A and Reviewer B independently reviewed the exact commit with `gpt-6-luna high`; both initially approved with no findings.
- In reciprocal critique, Reviewer B raised a provisional P2: `profile_valid` does not dynamically count the 16/16/68 activity mix. Reviewer A agreed this could allow a future fixture drift to pass under the declared manifest.
- After exchanging the counterargument, both reviewers withdrew the finding. `task_084_build` constructs each activity entry by iterating `TASK_084_ACTIVE`, `TASK_084_NEAR`, and `TASK_084_BACKGROUND`, while the manifest prints those same constants; no override or independent source currently permits a mismatch. A dynamic assertion is optional future hardening, not a candidate defect.
- Both reviewers also discussed work schedules becoming `Missed` when daily fast-forward jumps from tick 0 to 86400. They agreed successful work/income is not a v3 acceptance criterion; this remains a non-blocking characterization limitation.
- Final reciprocal verdict: `APPROVED`, no actionable findings. Reviewer B additionally ran candidate diff check; Reviewer A independently reran focused 15/15 and the v3 `--assert` CLI. Neither reviewer reran the full workspace suite.

Candidate: `5a370fe576d2971a9af59613f6a287b29976bd20` (`TASK-084 add 100-Sim yearly engineering gate`). Два независимых reviewers провели blind review, затем прочитали выводы друг друга и обменялись критикой. Оба независимо подтвердили оба finding; verdict: `CHANGES REQUESTED`.

1. **Important — historical-summary growth gate не измеряет влияние historical summary.** В [`task_084_gate.rs`](../../crates/app/src/bin/performance/task_084_gate.rs) runner вызывает `scenario` с `historical=0` и `historical=1_000_000` (строки 236–257), но `performance.rs` лишь сохраняет это число в локальный `HistoricalSummary` (строки 264–266); оно не передаётся scheduler/system runtime. Поэтому равенство counters построено по fixture и не подтверждает acceptance claim о неизменности active-work costs при росте исторического каталога. Убрать claim либо подключить реальную owner boundary и измерить её.
2. **Important — deterministic gate сравнивает только encoded saves, не report/counters.** В [`task_084_gate.rs`](../../crates/app/src/bin/performance/task_084_gate.rs#L258) repeat и checkpoint continuation сводятся к `final_save` equality. Trace/counter/report fields из `Task084Result` отдельно не сравниваются и не gate-ятся, хотя acceptance требует равенства семантического результата. Сравнивать детерминированную часть report и добавить regression для расхождения только в report/counters.

Предыдущий candidate `5a370fe576d2971a9af59613f6a287b29976bd20` получил `CHANGES REQUESTED`; corrective changes committed as `353c7625c7fdbec6279eca4d80497a9c643e58cb`. Два независимых `gpt-6-luna high` blind review и reciprocal critique дали итог `CHANGES REQUESTED`:

1. **Important — v2 не выполняет принятое historical-summary growth требование.** Целевой контракт выше требует сравнить active-work counters при неизменном числе активных Sims и изменении synthetic historical-summary cardinality. V2 помечает это dimension unsupported, но целевой контракт/acceptance не изменён и отдельное решение пользователя об уменьшении scope не зафиксировано. Исходная v1 проверка была vacuous, поскольку значение не поступало в runtime; честная маркировка limitation не закрывает критерий. Требуется либо подключить валидную owner boundary, либо вернуться к `spec` и согласовать изменение acceptance.
2. **Important — `profile_valid` thresholds отсутствуют в manifest/report.** Runner требует `activity_entity_lookups >= active + near` и `trace_events_emitted >= sims` (task_084_gate.rs:258–259), но `task_084_manifest_line` и report не сериализуют значения и единицы этих порогов. Их можно изменить без изменения scenario version/manifest, что нарушает locked threshold policy. Добавить пороги в manifest/report и regression, связывающий их с predicate.

Reviewer A сначала оценил оба замечания как minor после reciprocal critique; reviewer B подтвердил growth conflict как important и повысил threshold gap с minor до important по acceptance criteria 1/4. Оба подтвердили фактические gaps; итоговый verdict `CHANGES REQUESTED`. Отдельный residual, не поднятый до finding: schedules имеют окно tick 0–1, а первый fast-forward достигает tick 86400, поэтому workload проверяет missed terminal transitions, но не successful work/income. Runtime, GUI и production surfaces не проверялись в review.
