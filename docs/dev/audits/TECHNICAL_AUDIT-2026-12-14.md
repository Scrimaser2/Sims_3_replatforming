# Полный технический аудит workspace

- **Дата:** 2026-12-14
- **Кандидат:** `cdd9fc2ef3ba9444b28c0f3cdf6779f23664a767` (`master`, worktree содержит pre-existing dirty docs/`.DS_Store`)
- **Toolchain:** cargo/rustc 1.94.0 (соответствует `rust-version = "1.94"`)
- **Scope:** Rust workspace из 8 крейтов (~45 700 строк, 142 `.rs`-файла), workspace-конфигурация, зависимости, скрипты, документация
- **Режим:** read-only; исходные файлы не изменялись
- **Вердикт: `CHANGES REQUESTED`** — 19 important-находок; `critical` не подтверждено

---

## 1. Методология

1. Проверены `AGENTS.md`, `docs/PROJECT_MAP.md`, `docs/dev/roadmap.md`, reviewer skill/checklist.
2. Снят `git status --short` до и после; pre-existing изменения не затрагивались.
3. Выполнены quality-gates репозитория: fmt, workspace check, Clippy `-D warnings`, полный workspace test suite.
4. Каждый крейт разобран отдельно (production-код, тесты — только для оценки покрытия), затем важные находки повторно сверены с кодом вручную.
5. Дополнительно проверены направление зависимостей, `unsafe`, детерминизм коллекций, panic-риски, serde-контракты, boundedness и корректность evidence-отчётов.

---

## 2. Автоматические проверки (фактически выполнены)

| Проверка | Результат |
| --- | --- |
| `cargo fmt --all -- --check` | ✅ exit 0 |
| `cargo check --workspace --all-targets` | ✅ exit 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | ✅ exit 0 |
| `cargo test --workspace` | ✅ exit 0, **462 теста, 0 failed** |

Разбивка тестов: app lib 128 (523.15 с) + performance 15 + integration 40 (cross_lot 1, daily_life 6, durable_storage_crash 1, gameplay_balance 3, household_routine 4, playable_save_load 4, remote_social 8, sim_to_sim 13), simulation 131, persistence 78, navigation 26, autonomy 20, presentation 17, world 4, asset-adapter 3; doc-tests без примеров.

> Зелёный suite не доказывает корректность сценариев из раздела 3: ни один из перечисленных дефектов не покрыт тестом.

---

## 3. Important findings

### Данные и консистентность

#### I-1. `save` молча перезаписывает нечитаемый/версионно несовместимый `current.save`

- **File:** `crates/persistence/src/storage.rs:191-206`
- **Scenario:** ротация текущего поколения выполняется только для `GenerationStatus::Valid`. Если `current.save` невалиден (например, `UnsupportedVersion` от более новой сборки), он не уходит в `previous`, а замещается `rename(temp, current)`.
- **Impact:** сборка A → сохранение сборкой B (schema 2) → снова A → сохранение A уничтожает более новое сохранение; `save` возвращает `Ok`. Тихая потеря данных.
- **Fix:** отказывать в записи при нечитаемом current либо ротировать его в `previous` до публикации; отличать corrupt от unsupported.

#### I-2. Legacy-checksum fallback, вероятно, не воспроизводит реальные исторические артефакты; тесты тавтологичны

- **File:** `crates/persistence/src/save.rs:124-136, 208-218, 240-253`; `compacted.rs:233-247, 253-262`
- **Scenario:** штатный writer хэширует typed-сериализацию (порядок полей структуры). Fallback клонирует `serde_json::Value` (ключи отсортированы, `preserve_order` не включён) и хэширует уже его. Для payload, где порядок полей ≠ алфавитному (`SimulationContextSnapshot`: `version` первым), legacy checksum не совпадёт со stored → `IntegrityFailure`.
- **Evidence:** `serde_json` без `preserve_order`; тесты (`test_modules/save.rs:482-498, 527-548`; `test_modules/compaction.rs:154-186`) строят stored checksum из `Value`, т.е. тем же способом, что и fallback, и расхождение обнаружить не могут.
- **Assumption:** исторический writer хэшировал typed-байты (как текущий `encode`); реальных legacy-артефактов в репозитории нет.
- **Fix:** хэшировать реальные legacy-байты (или воспроизводимую форму), завести fixture от старого бинаря; иначе убрать fallback и возвращать явную migration-ошибку.

#### I-3. Eviction отношений оставляет stale `social_decay_last` → social state становится невалидным

- **File:** `crates/simulation/src/social.rs:310-334`; validator `:195-227`
- **Scenario:** при достижении `SOCIAL_RELATIONSHIP_CAPACITY` (4096) вытесняется самое старое отношение, но его decay-запись остаётся; удаляется только decay нового ключа.
- **Impact:** `validate_social_components` отвергает decay-key без relationship и длину > 4096 → состояние перестаёт сохраняться/валидироваться. Существующий тест eviction вставляет отношения без decay-записей, поэтому дефект не видит.
- **Fix:** удалять вытесненный ключ из `social_decay_last` (и prune-ить decay-ключи без relationship); добавить регрессию.

#### I-4. Estate-решение не пересматривается при смерти/уходе бенефициара → save блокируется навсегда

- **File:** `crates/simulation/src/estate.rs:82-94, 199-227`
- **Scenario:** `RetainHouseholdAssets` требует активного beneficiary в `world.sims`, а `estate_decisions` только вставляются. Вторая смерть (или split/join household) делает beneficiary недействительным.
- **Impact:** `validate_estate_decisions` падает, persistence `save` (`crates/persistence/src/save.rs:378-382`) не может записать состояние; mortality harness считает это ошибкой фикстуры.
- **Fix:** закрывать/заменять решения при выходе бенефициара (hook в `retire_sim`/household-переходах) либо валидировать только стабильные факты, зафиксированные на момент применения.

#### I-5. Терминальный work schedule навсегда блокирует смерть; failed-events останавливают population

- **File:** `estate.rs:139-177`; `lifecycle.rs:285-291`; `policy.rs:366-405`; `population.rs:377-417`
- **Scenario:** любая schedule Sim’а классифицируется как `ActiveWork/PendingIncome/SettledWork` и отвергается estate-путём; `retire_sim` дополнительно отвергает любую schedule. `work_schedules` нигде не удаляются. При включённой Mortality каждый тик генерируется новый `Death` с новым `due_tick`, семантический dedupe сравнивает точный тик.
- **Impact:** Sim с когда-либо выданной карьерой не может умереть. После `failure_capacity` (4096) `process_due_events` постоянно возвращает `FailureCapacityExceeded`; `advance_population_system` только трассирует ошибку → останавливаются рождения и вся population-обработка.
- **Fix:** разрешить reclaim терминальных/завершённых schedules (или завершать их вместе с Sim), ограничить retries на субъект (dedupe по `(subject, kind)`).

#### I-6. Out-of-order settlement экономики может безвозвратно потерять доход

- **File:** `crates/simulation/src/economy.rs:254-261, 392-404, 526-563`
- **Scenario:** транзакции ниже `(tick, id)` маркера отвергаются; settlement использует `schedule.completion_tick`. После restore + fast-forward completion_tick может быть позади уже применённой транзакции → `OutOfOrder`, событие навсегда помечается failed, retry нет. `apply_transaction` не проверяет `tick <= world.time.tick`, поэтому future-dated транзакции могут «отравить» порядок.
- **Fix:** проверять `transaction.tick <= world.time.tick`; сеттлить по фактическому тику (эффективный тик зарплаты отдельно) или разрешать out-of-order settlement; не считать `OutOfOrder` терминальным.

#### I-7. `move_household_home` может поселить две семьи на один home lot; валидатор этого не видит

- **File:** `crates/simulation/src/household.rs:262-299`; validator `:301-338`
- **Scenario:** `split_household` отвергает занятый лот (`:218-226`, `OccupiedHomeLot`), а `move_household_home` проверяет только known lot и epoch. `validate_households` не проверяет уникальность home-лотов, persistence это принимает.
- **Impact:** два household на одном лоте; последующие split в этот лот отвергаются навсегда.
- **Fix:** применить тот же occupancy-check в `move_household_home` (исключая перемещаемую семью) и добавить duplicate-home проверку в `validate_households`.

#### I-8. Append-only ledger’ы и capacity-лимиты никогда не освобождаются → жёсткие lifetime-лимиты

- **File:** `population.rs:377-390`; `lifecycle.rs:207-211`; `work.rs:134-136`; `estate.rs:206-208`; `household.rs:238-240`
- **Evidence:** в production-коде нет `remove/retain/clear` для `population.applied/failed`, `lifecycle.records`, `work_schedules`, `estate_decisions`, `world.households` (grep по workspace). Compacted snapshot сохраняет их целиком (`persistence/src/compacted.rs`).
- **Impact:** caps (8192 birth records, 16384 applied, 4096 failures и т.д.) — это лимиты на всю жизнь сохранения, а не на цикл; после достижения прогресс останавливается необратимо.
- **Fix:** определить политику compaction/pruning истории либо явно зафиксировать hard lifetime limits как продуктовое ограничение.

### Runtime lifecycle и ресурсы

#### I-9. Утечка `MacroRouteProgress` на multi-link маршруте

- **File:** `crates/app/src/integrated_alpha_day.rs:751-764`; `crates/navigation/src/macro_routes.rs:295-307, 319-333`
- **Scenario:** `advance_macro_route_progress` возвращает `Some(lot)` после каждого ребра, освобождение leases/claims происходит только в конце. Caller сбрасывает `state.route = None` на первом `Some`.
- **Impact:** для маршрута >1 link теряются region-leases и `MacroLinkReservations`; регионы остаются загруженными с ненулевыми leases.
- **Fix:** использовать признак завершения (`is_complete()`/`finished`), а не `Some`; либо RAII-guard.

#### I-10. Preemption оставляет stale reservations/active requests и прерванное действие

- **File:** `crates/navigation/src/reservations.rs:355-392`; `crates/navigation/src/movement.rs:57-70, 395-402`; `crates/app/src/interaction.rs:417-421`
- **Scenario:** вытеснение удаляет только точные конфликтующие `(tick, portal)`; остальные резервации, `active_requests` и `replan_attempts` вытесненного Sim остаются, его движение/действие прерываются без release/re-plan.
- **Impact:** участник навсегда считается busy; нет tick-based expiry; единственный cleanup — `release_sim`. Тест preemption использует один портал, где конфликтует всё, и дефект скрыт.
- **Fix:** после interrupt очищать всё reservation/request состояние вытесненных (или перепланировать), добавить expiry и multi-tick регрессию.

#### I-11. Односelочный маршрут навсегда застревает

- **File:** `crates/navigation/src/reservations.rs:19-39`; `crates/simulation/src/movement.rs:23-51`; `crates/navigation/src/movement.rs:84-86`
- **Scenario:** `find_route(origin == target)` возвращает валидный план из одной клетки; `begin_movement` ставит `next_step = 1`; `advance_*` делает `route.get(1)?` → `None` навсегда, запись не удаляется.
- **Impact:** планировщик видит `movements.contains_key` и вечно отдаёт `ContinueMovement`; persistence принимает `next_step == route.len()` (`save.rs:469-478`), т.е. это сохраняется.
- **Fix:** трактовать `next_step >= route.len()` как завершение и освобождать; не создавать движение из одной клетки. Добавить регрессию.

#### I-12. Persisted streaming leases без владельца → после restore регионы вечно не эвиктятся

- **File:** `crates/world/src/lib.rs:173-191, 313-321`; `crates/persistence/src/lib.rs:30-36`; `save.rs:543-567`
- **Scenario:** `StreamingState` сериализуется; валидатор принимает `Loaded` с `lease_count > 0`; после restore нет owner-объекта для `release_interest`, а `begin_eviction` требует `lease_count == 0`.
- **Impact:** бюджет streaming навсегда занят; документация при этом называет leases runtime-only (`TASK-078.md:235`).
- **Fix:** не персистить lease counts как авторитет (нормализовать при restore) либо персистить owner-token и согласовывать; регрессия save/restore с ненулевым lease.

#### I-13. Presentation выполняет мутирующий advance и проекцию в `Update` по неограниченному `Time<Real>`

- **File:** `crates/presentation/src/lib.rs:358-375, 557-579`
- **Scenario:** все системы, включая advance и projection, зацеплены в `Update`; `FixedUpdate` в крейте отсутствует. `advance_presentation_simulation` умножает незажатый real delta на speed и выполняет `while accumulator >= tick_duration` без cap. В Bevy 0.15 `Time<Real>` не клампится (только `Time<Virtual>` имеет `max_delta`).
- **Impact:** после длинного стопа на 4× один кадр выполняет тысячи шагов планировщика → зависание UI. Противоречит зафиксированной в TASK-049/082 авторитетности `FixedUpdate`; соответствующий schedule-regression удалён.
- **Fix:** вернуть advance/projection в `FixedUpdate` с `Time<Fixed>` 20 Hz, использовать `Time<Virtual>` для паузы/скорости, ограничить catch-up (например 4 тика/кадр) и клампить delta; либо изменить документацию и снять claim `fixed_tick_authority = true`.

### Целостность evidence

#### I-14. `playable_save_load.replay_equal` тавтологичен

- **File:** `crates/app/src/playable_save_load.rs:199-220` (поле `:50-51`)
- **Scenario:** `uninterrupted_transcript = events.clone(); restored_transcript = events;`, оба digest считаются от одинаковых events.
- **Impact:** `replay_equal` не может обнаружить расхождение веток по построению; replay-executor в workspace отсутствует.
- **Fix:** реально воспроизвести транскрипт из начального состояния и сравнить world/context, либо считать digest по фактическому финальному состоянию каждой ветки.

#### I-15. `cross_lot.checkpoint_continuation_matches` тавтологичен

- **File:** `crates/app/src/cross_lot.rs:67-94`
- **Scenario:** `continuous`, `equal_seed` и `resumed` восстанавливаются из одних и тех же bytes; «непрерывная» ветка также стартует с restore, а исходные `world/context` используются только для snapshot.
- **Impact:** доказывается лишь детерминизм продолжения после restore; потерянные snapshot-поля теряются во всех трёх одинаково.
- **Fix:** одна ветка от исходного in-memory состояния, другая от encoded checkpoint.

#### I-16. `integrated_alpha_day` «restored»-ветка не является checkpoint-only continuation

- **File:** `crates/app/src/integrated_alpha_day.rs:161-205, 331-333`
- **Scenario:** ветка прогоняется до checkpoint в памяти, затем из checkpoint заменяются только `world/context/district/streaming`; `trace`, `interactions`, `reservations`, `owner_events`, `action_progress`, `stalled_actions` остаются от pre-checkpoint прогона.
- **Impact:** `event_equal`/`replay_equal` сравнивают перенесённое состояние, а не восстановленное; координатор и резервации не входят в checkpoint.
- **Fix:** строить resumed-ветку только из `restore(snapshot(...))` (или явно сбрасывать не-checkpointed поля), сравнивать event evidence отдельно от canonical state.

#### I-17. `birth_residual_risk` report-поля захардкожены и проверяются против самих себя

- **File:** `crates/app/src/birth_residual_risk.rs:209-212`; `crates/app/src/bin/headless.rs:1473-1476`
- **Scenario:** `births_requested: 3`, `births_applied: 3`, `genealogy_edges: 6` — литералы; headless smoke ассертит ровно эти литералы.
- **Impact:** регресс в применённых рождениях/рёбрах не будет обнаружен (identity `children` ловит только смену идентификаторов).
- **Fix:** выводить значения из фактического состояния/ledger, сохранив сильные проверки.

#### I-18. Обычный daily-путь autonomy обходит recovery прерванного действия и лимит очереди

- **File:**
  - `crates/autonomy/src/lib.rs:252-274` (`choose_daily_decision_internal(..., false)`),
  - `crates/autonomy/src/lib.rs:335-357`,
  - `crates/app/src/daily.rs:78`
- **Scenario:** recovery `Interrupted` и `MAX_ACTION_QUEUE_LENGTH` выполняются только при `use_trait_emotion_priority == true`; daily использует `choose_daily_decision` (`false`). `advance_action_queues` не удаляет `Interrupted`, а legacy planner не возвращает `RecoverInterrupted`.
- **Impact:** ветка recovery в daily недостижима; план может бесконечно дописываться за заблокированным действием.
- **Fix:** сделать recovery и queue-cap безусловными (или удалить legacy entrypoint); регрессии на `Interrupted` front action и полную очередь.

#### I-19. Remote-social macro-перемещение меняет `sim_lots`, но не `sim_positions`

- **File:** `crates/app/src/remote_social.rs:262-308`; `crates/navigation/src/macro_routes.rs:426-435`; также `crates/app/src/cross_lot.rs:174-191`, `crates/app/src/daily.rs:128-145`
- **Scenario:** legacy `MacroMovement::advance` вызывает только `set_sim_lot`. После «прибытия» позиция Sim остаётся клеткой исходного лота; локальный маршрут строится от устаревшей клетки.
- **Impact:** нарушен инвариант «позиция принадлежит текущему лоту» (проверяется только в `integrated_alpha_day.rs:1155-1161`); фикстура маскирует дефект (`CellId(1)` в обоих лотах).
- **Fix:** после macro-шага выставлять каноническую клетку целевого лота (или перейти на `MacroRouteProgress`, который вызывает `set_sim_position`).

---

## 4. Minor findings

### Persistence

- `save` возвращает `Err` после уже опубликованной генерации (`SyncDirectory`); обычные IO-ошибки оставляют `.save.tmp`, блокирующий запись до `repair` (`storage.rs:179-208, 300-312`).
- Ротация удаляет `previous` до `rename(current→previous)`; сбой rename уменьшает recovery depth (`storage.rs:197-202`).
- Нет fsync родительской директории после создания slot-каталога и после `repair` (`storage.rs:162, 207, 328-341`).
- Нет лимита размера читаемого save: `fs::read` целиком, JSON парсится трижды, контекст клонируется для ~7 валидаторов; FIFO/symlink на `/dev/zero` может дать hang/OOM (`storage.rs:271, 285`; `save.rs:110-115, 358-515`).
- `migrate` возвращает невалидированные байты; типизация ошибок v0/v1 различается (`save.rs:188-238`).
- `streaming` восстанавливается даже без `district`, инварианты не проверяются (`save.rs:173-186, 543-567`).
- Topology не валидируется на persistence-границе; полная проверка только в app (`alpha_neighborhood.rs:242-559`), в `world` валидатора нет.
- Публичные `SavePayload/SaveEnvelope/SaveError/StorageError` не `#[non_exhaustive]` (`lib.rs:30-44`; `save.rs:72-81`; `storage.rs:50-73`).
- `ReplayFixture` без checksum; события не сверяются с world (`save.rs:36-70`).
- Action-queue валидация неполна: нет `id < next_action_id`, связи `effect_applied` со статусом, bound длины (`save.rs:419-452`).
- FNV-1a checksum покрывает только payload и не tamper-evident (`lib.rs:24-28`).
- Unknown fields молча отбрасываются; duplicate JSON keys коллапсируют до валидации.

### Simulation

- `acquire_object` при replay после dispose снова вставляет ownership, хотя результат `AlreadyApplied` (`economy.rs:301-323`).
- `enqueue_event` инкрементирует `next_event_id` для отвергнутых событий (`population.rs:298-329`).
- `set_activity_level` оставляет stale `due_activities`; capacity guard пропускается для уже запланированного Sim (`activity.rs:18-44`).
- `register_birth` при `AlreadyApplied` всё равно вставляет родительские рёбра (`genealogy.rs:116-124`).
- `register_birth` не проверяет канонический порядок; policy при неканоническом порядке молча отключается (`lifecycle.rs:195-228`; `policy.rs:199-205`).
- `from_snapshot` игнорирует persisted `version` (`types.rs:718-736`).
- Пробелы `validate_*`: lifecycle stage не сверяется с policy и нет `death_tick <= now` (`lifecycle.rs:345-391`); work status не сверяется с applied transitions (`work.rs:514-591`); emotions не валидируются (`social.rs:170-183`); genealogy — O(E²) BFS (`genealogy.rs:147-167`); economy не сверяет `next_transaction_id`, балансы и порядок тиков (`economy.rs:575-713`).
- `Eq` на типах с `f32` — NaN ломает рефлексивность (`population.rs:253-263`).
- `TraceEvent` выводит `Deserialize` при `name: &'static str` — контракт неисполним (`types.rs:386-391`).
- `replay_hash` не учитывает `ContentTraceEvent` (`types.rs:498-521`).
- Дублирующее social-взаимодействие всё равно мутирует `expire_social_state` до проверки дубликата (`social.rs:272-278`).
- `enqueue_actions` неограничен и использует `+= 1` (`actions.rs:3-9`).
- Внешние лимиты autonomous birth не клампятся к caps; O(candidates²) (`policy.rs:260-332`).
- `SimulationTrace::new(0)` паникует через `assert!` (`types.rs:425`).
- `schedule_work` принимает терминальные статусы и индексирует их как due (`work.rs:227-251`).
- Pending event с устаревшим payload блокирует save; API отмены нет (`population.rs:915-1032`).

### Navigation

- Replan-бюджет не сбрасывается после исчерпания (`movement.rs:109-130, 163-170`).
- A* раскрывает stale open entries; expansion bound может быть исчерпан впустую (`reservations.rs:51-70`).
- `reverse_costs` не ограничен (полный Dijkstra, O(V·E)) (`reservations.rs:41, 107-137`).
- `u32`-стоимость сатурируется; `reservation_tick.0 + ...` и `arrival_tick.0 + ...` могут переполниться `u64`; `traversal_ticks.max(1)` расходится с raw cost (`reservations.rs:83-167, 290-305`; `macro_routes.rs:350-369`).
- Occupancy резервируется только на тик прибытия; origin/стоящие Sims не резервируются; `MovementState` не хранит `PortalId`, при параллельных порталах возможна ложная инвалидация (`reservations.rs:297-314`; `movement.rs:84-97`).
- Legacy `MacroMovement` не валидирует план/топологию/время, не резервирует links и обновляет только `sim_lots` (`macro_routes.rs:392-435`).
- `MacroRouteLease::start_movement` принимает невалидированный публичный план (`macro_routes.rs:392-418`).
- Приоритет `(tick, sim_id, sequence)` делает `request_sequence` бесполезным между Sim’ами (`reservations.rs:315-350`).

### World

- `Loading/Evicting` могут застрять и после restore быть недоступны для acquire (`lib.rs:231-297`).
- `release_interest` без владельца и saturating; двойной release «крадёт» чужой lease и искажает LRU (`lib.rs:306-311`).
- `evict_unused` best-effort O(n²); при `loaded_count == budget` не освобождает место, и новый регион не загрузить без ручного eviction (`lib.rs:340-361`).
- Entries регионов никогда не удаляются (`lib.rs:188-191, 324-338`).
- Нет topology-валидации (`lib.rs:126-162`).

### Autonomy / Presentation / Asset adapter

- План проверяет только наличие объекта, не локацию/исполнимость; нет revalidation при исполнении (`autonomy/lib.rs:486-541`).
- Diagnostic `emotion_pressure` не совпадает с расчётом порогов (`autonomy/lib.rs:163-217`).
- `run()` индексирует `world.sims[0]` (`presentation/lib.rs:301`).
- Unbounded per-frame clone/format проекции и HUD даже на паузе; O(entities × snapshot) (`presentation/lib.rs:581-653, 786-806`).
- Нет reconciliation сущностей после startup (`presentation/lib.rs:391-456, 823-838`).
- Tab при пустом выборе выбирает второй Sim (`presentation/lib.rs:505-511`).
- Камера refit только при смене viewport; дублируются константы панелей (`presentation/lib.rs:684-763`).
- Неиспользуемый `tracing` в `crates/presentation/Cargo.toml:12`.
- Не проверяется glTF-версия; поля неверного типа превращаются в 0; полный `Value` материализуется из 8 MB (`asset-adapter/src/lib.rs:35-67`).

### App

- Eviction attempts-map берёт минимальный ключ, а не самый старый (`interaction.rs:580-584`).
- Отсутствие actor классифицируется как `SocialNeedSatisfied` (`interaction.rs:262-278`).
- `last_interaction?` прерывает весь scan пар (`household_policy.rs:130-133`); превышение `MAX_PAIRS` маскируется под `NoQualifiedCrossHouseholdPair` (`:117-119`).
- Pending interaction накручивает `failed` для всех следующих пар (`relationship_policy.rs:551-656`).
- `report.failure` не сбрасывается после успеха (`remote_social.rs:196-260`); `actor_arrived_lot` перезаписывается origin-лотом при rollback (`:291-308`).
- `semantic_context_equal` очищает канонические `applied_interactions`/`due_activities`/`background_events`, маскируя divergence (`demographic_characterization.rs:564-579`); при `checkpoints == 1` restore вообще не выполняется, но `continuation_equal: true` захардкожен (`:971-1010, 772-776, 1281`).
- Seed-дубликаты проверяются только соседние (`demographic_characterization.rs:1835`; `integrated_society.rs:462`).
- `natural_deaths` считает запросы, а не смерти (`mortality_risk.rs:127-137`).
- `setup_events_excluded: true` — литерал; `sims != 500` принимается, а позже отвергается с потерей причины (`gameplay_balance.rs:156, 169-176`).
- Story-progression rationale не совпадает с проверкой (`.any(owner_applied)` — одно событие) (`story_progression.rs:112-125`).
- `generational.rs:236-246` индексирует `parents[0..2]`; continuation сравнивает подмножество полей (`:81-103`).
- `generational_concurrency.rs` пишет `slot/.save.tmp` напрямую, outcome overlap не ассертится, temp root зависит от wall-clock.
- Headless CLI: неизвестные флаги молча игнорируются; `--save-load-alpha` берёт следующий аргумент без проверки; нет `--help`; отсутствие/невалидный `REPLATFORM_CONCURRENCY_*` паникует через `expect` (`headless.rs:741-775, 1000-1021`).
- `NavigationOutcome::Completed` пушится безусловно после фиксированного числа шагов; результат `advance_reserved_movement` игнорируется (`headless.rs:520-560`).
- Repeat-проверка headless не сравнивает `trace_hash` (`headless.rs:1803-1823`).
- Performance thresholds зависят от wall-clock (`performance.rs:324`; `task_084_gate.rs`).

---

## 5. Репозиторий, зависимости, документация

- **Нет `.gitignore`:** `target/` (232 MB) untracked и не игнорируется; `.DS_Store` отслеживается git; `.idea/` в индексе. Нет `README`, `LICENSE`-файлов при `license = "MIT OR Apache-2.0"`, нет CI.
- **`bevy` с `default-features = true`** при использовании только placeholder-2D-сцены: `Cargo.lock` содержит 503 пакета и системные зависимости audio/winit/gltf. Стоимость сборки и supply-chain surface без доказанной необходимости.
- **Документация местами устарела:** `PROJECT_MAP.md:65` утверждает отсутствие Git metadata (`.git` есть); `roadmap.md` держит TASK-001 в `in_progress`; `PROJECT_MAP.md` разросся в исторический лог и плохо выполняет роль карты.
- **Monster-файлы:** `app/src/bin/headless.rs` (1829) и `app/src/demographic_characterization.rs` (1856) превышают 1200 строк; исключение задокументировано в TASK-068/072, но декомпозиция отсутствует.
- **Positive:** направление зависимостей корректно и без циклов (`world → serde`; `simulation → world`; `navigation → simulation + world`; `autonomy → simulation`; `presentation → bevy + simulation + world`; `app → все`). `unsafe` отсутствует. В production-коде нет `HashMap/HashSet` — детерминизм через `BTree*`. Рекомендация: добавить `#![forbid(unsafe_code)]`.

---

## 6. Допущения и открытые вопросы

1. I-2 предполагает, что исторические сборки хэшировали typed-сериализацию (как текущий `encode`); реальных legacy-артефактов нет, поэтому совместимость недоказуема без fixture.
2. I-3 имеет смысл, если `materialize_compacted` предназначен для продолжения симуляции (так заявляет docstring/PROJECT_MAP). Если артефакт архивный — исправить контракт/документацию.
3. I-12: если caller обязан нормализовать leases после restore, это нужно явно задокументировать и реализовать в app.
4. Severity частично основана на статическом чтении: ряд путей (`integrated_alpha_day`, `remote_social`, demographic) являются opt-in harness’ами, а не дефолтным gameplay; impact условен до runtime-воспроизведения.

---

## 7. Непроверенное / residual risks

- **GUI не запускался на этой машине** (нет GPU): presentation-находки статические; GUI acceptance TASK-086 выполнялся на другом хосте.
- Нет evidence для реального power-loss, Windows/network filesystems, multi-process writers; durable storage остаётся `SerializedCallerOnly`.
- Production-scale производительность не измерялась; characterization-тесты в debug-сборке идут ~9 минут.
- Кросс-платформенный детерминизм (f32-мотивы, внутренности `rand_chacha`, восстановление RNG из `rng_draws * 2`) не доказан.
- Фаззинг/санитайзеры не запускались; работа с malformed save проверена статически.
- Отсутствующее покрытие по найденным дефектам: eviction с decay-записью, вторая смерть после estate-решения, terminal schedule → смерть, `move_household_home`, preemption на multi-tick маршруте, same-cell route, restore с ненулевыми leases, true checkpoint-only continuation, non-adjacent duplicate seeds и др.

---

## 8. Основание вердикта

`CHANGES REQUESTED` обусловлен 19 important-находками. Наиболее рискованные: **I-1** (потеря более нового save), **I-5** (остановка population), **I-9/I-10** (утечки runtime state), **I-13** (зависание presentation при догоне), **I-14..I-17** (acceptance-отчёты, доказывающие сами себя). Компиляция, Clippy и все 462 теста проходят, но, согласно правилам review этого репозитория, это не является доказательством корректности перечисленных сценариев.

---

## 9. Выполненные команды

```text
cargo fmt --all -- --check                                      → exit 0
cargo check --workspace --all-targets                           → exit 0
cargo clippy --workspace --all-targets --all-features -- -D warnings → exit 0
cargo test --workspace                                         → exit 0 (462 tests, 0 failed)
git status --short                                             → pre-existing dirty files preserved
```
