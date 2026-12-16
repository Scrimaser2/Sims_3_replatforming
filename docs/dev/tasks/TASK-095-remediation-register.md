# TASK-095 Remediation Register

- **Задача:** TASK-095 «Technical Audit Remediation and Simulation Reliability Hardening».
- **Исходный аудит:** `docs/dev/audits/TECHNICAL_AUDIT-2026-12-14.md`.
- **Baseline commit:** `cdd9fc2ef3ba9444b28c0f3cdf6779f23664a767`.
- **Дата сверки:** 2026-12-14.
- **Назначение:** единый реестр каждой находки аудита с подтверждением по коду, первопричиной, критериями приёмки и привязкой к фазе.

## Легенда и правила

### Статусы подтверждения

| Статус | Значение |
| --- | --- |
| `CONFIRMED` | Дефект/нарушение видно в текущем коде или следует из детерминированных свойств. |
| `PARTIALLY_CONFIRMED` | Часть утверждения доказана по коду, часть зависит от runtime, исторического артефакта или требует дополнительного evidence. |
| `NOT_REPRODUCED` | Утверждение не подтверждается текущим кодом/поведением. |
| `ALREADY_FIXED` | В текущем baseline дефект уже устранён; нужен regression test/evidence. |
| `REQUIRES_INVESTIGATION` | Нужны runtime-воспроизведение, исторический fixture или решение владельца. |

### Статусы реализации

`OPEN` → `IN_PROGRESS` → `FIXED_PENDING_VERIFICATION` → `VERIFIED`; либо `REJECTED_WITH_EVIDENCE`, `DEFERRED_WITH_JUSTIFICATION`.

Находка не закрывается на основании предположения, изменения документации или прохождения существующих тестов. `VERIFIED` требует regression test, negative control и evidence в фазовом task.

### Severity

- `High` — потеря данных, необратимая остановка подсистемы, утечка ресурсов, ложное acceptance evidence или нарушение канонического инварианта.
- `Medium` — ограниченная потеря/искажение, восстанавливаемое зависание, неполная валидация с реальным путём отказа.
- `Low` — диагностика, API-гигиена, производительность без подтверждённой деградации, технический долг.
- `Recommendation` — не дефект, а улучшение контракта/репозитория.

### Ограничения реестра

- Строки кода относятся к `cdd9fc2`; Phase 0 (TASK-096) обязана переякорить их после любых изменений.
- Severity частично основана на статическом чтении. Opt-in harness-пути (`integrated_alpha_day`, `remote_social`, demographic) имеют условный impact до runtime-воспроизведения, что не отменяет дефект.
- GUI-находки presentation статические: на машине аудита не было GPU.
- `I-2` не может быть подтверждён полностью без подлинного legacy-артефакта; текущий fallback и тавтологичные тесты подтверждены.

## 1. Important findings

### I-1 · Потеря нечитаемого или версионно несовместимого `current.save`

- **Audit ref:** I-1 · **Subsystem:** persistence / durable storage · **Severity:** High · **Phase:** 2 (TASK-098)
- **Location:** `crates/persistence/src/storage.rs:158-207` (`save`), `:288-305` (`inspect_generation`)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096 baseline
- **Исходная формулировка:** `save` молча перезаписывает нечитаемый/версионно несовместимый `current.save`.
- **Первопричина:** ротация текущего поколения выполняется только при `GenerationStatus::Valid`; при `Invalid`/`Missing` выполняется `rename(temp, current)`, который замещает нечитаемый или более новый файл.
- **Нарушенный инвариант:** несовместимое сохранение не уничтожается автоматически; неуспешная запись не повреждает предыдущую валидную генерацию; результат операции однозначно отражает состояние публикации.
- **Последствия:** сборка A → сохранение сборкой B (schema 2) → снова A → сохранение A уничтожает более новое сохранение и возвращает `Ok`. Тихая потеря данных.
- **Воспроизведение:** создать `current.save` с `UnsupportedVersion` (или повреждённый), вызвать `DurableSaveStore::save`; проверить, что старый файл исчез, `previous` отсутствует, результат `Ok`.
- **Обоснование severity:** `High` — необратимая потеря пользовательских данных без диагностики.
- **Предлагаемое исправление:** отличать corrupt от unsupported; отказывать в записи при нечитаемом current либо ротировать его в `previous` до публикации; typed error с сохранением причины; документировать политику.
- **Regression tests:** unsupported current сохраняется/восстанавливается после попытки save; corrupt current; валидная ротация; failure injection на `RotateCurrent`, `PublishCurrent`, `SyncDirectory`.
- **Критерии приёмки:** после неуспешной/отказанной записи старый несовместимый save остаётся доступным; `previous` не теряется; результат `save` однозначен; тесты различают corrupt/unsupported/valid.
- **Источник доказательства устранения:** нет (`OPEN`).

### I-2 · Legacy-checksum fallback не доказан; тесты тавтологичны

- **Audit ref:** I-2 · **Subsystem:** persistence / save + compacted · **Severity:** Medium · **Phase:** 2 (TASK-098)
- **Location:** `crates/persistence/src/save.rs:110-137, 187-238, 240-253`; `compacted.rs:233-262`; тесты `test_modules/save.rs:482-498, 527-548`, `test_modules/compaction.rs:154-186`
- **Confirmation:** `PARTIALLY_CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096 (inventory исторических артефактов)
- **Исходная формулировка:** fallback, вероятно, не воспроизводит реальные исторические артефакты; тесты тавтологичны.
- **Первопричина:** штатный writer хэширует typed-сериализацию, а fallback клонирует `serde_json::Value` (ключи отсортированы, `preserve_order` не включён) и хэширует уже его; тесты строят stored checksum тем же fallback-способом.
- **Нарушенный инвариант:** существующие поддерживаемые сохранения остаются совместимыми; доказательство совместимости не может использовать тот же алгоритм, который проверяется.
- **Последствия:** для payload с порядком полей ≠ алфавитному (например `SimulationContextSnapshot.version` первым) легитимный legacy checksum не совпадёт → `IntegrityFailure`; либо fallback маскирует реальное повреждение.
- **Воспроизведение:** взять typed payload с неалфавитным порядком полей, вычислить checksum по typed-байтам и по `Value`; значения различаются. Реальный исторический артефакт отсутствует, поэтому совместимость недоказуема.
- **Обоснование severity:** `Medium` — возможен отказ загрузки legacy save, но без подтверждённого реального артефакта; основной доказанный дефект — недостоверность тестов.
- **Предлагаемое исправление:** получить fixture от исторического writer или доказательно воспроизвести его формат; иначе убрать fallback и возвращать явную migration-ошибку. Тесты обязаны использовать независимый fixture.
- **Regression tests:** подлинный legacy fixture декодируется; tampered fixture отвергается; отсутствие fallback даёт typed error; тест не вычисляет stored checksum проверяемым алгоритмом.
- **Критерии приёмки:** либо доказанная историческая совместимость, либо явное решение о поддерживаемых версиях и корректная диагностика; ни один тест не является тавтологией.
- **Источник доказательства устранения:** нет (`OPEN`).

### I-3 · Stale `social_decay_last` после eviction отношения

- **Audit ref:** I-3 · **Subsystem:** simulation / social · **Severity:** High · **Phase:** 3 (TASK-099)
- **Location:** `crates/simulation/src/social.rs:310-334` (eviction), validator `:187-227`
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096 baseline
- **Исходная формулировка:** при достижении capacity вытесняется отношение, но его decay-запись остаётся.
- **Первопричина:** eviction удаляет ключ из `relationships`, но не из `social_decay_last`; удаляется только decay нового ключа.
- **Нарушенный инвариант:** mutation API сохраняет те же инварианты, которые проверяет validator; ошибка одного изменения не делает каноническое состояние невалидным.
- **Последствия:** `validate_social_components` отвергает decay-key без relationship и длину > capacity; состояние перестаёт сохраняться/валидироваться. Существующий eviction test вставляет отношения без decay-записей и дефект не видит.
- **Воспроизведение:** заполнить relationships до `SOCIAL_RELATIONSHIP_CAPACITY`, добавить decay-записи, выполнить новое взаимодействие, вызвать validator/save.
- **Обоснование severity:** `High` — блокируется persistence после достижения лимита.
- **Предлагаемое исправление:** удалять вытесненный ключ из `social_decay_last` и prune-ить decay-ключи без relationship; регрессия с decay-записями.
- **Regression tests:** eviction при полном social state с decay; повторная валидация и save/load roundtrip.
- **Критерии приёмки:** после eviction validator проходит, размеры в пределах capacity, save/restore успешен.
- **Источник доказательства устранения:** нет (`OPEN`).

### I-4 · Estate-решение не пересматривается при смерти/уходе бенефициара

- **Audit ref:** I-4 · **Subsystem:** simulation / estate + lifecycle · **Severity:** High · **Phase:** 3 (TASK-099)
- **Location:** `crates/simulation/src/estate.rs:60-100` (validator), `:130-230` (plan/apply); `crates/persistence/src/save.rs:378-382`
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096 baseline
- **Исходная формулировка:** `RetainHouseholdAssets` требует активного beneficiary, а `estate_decisions` только вставляются.
- **Первопричина:** decision фиксируется навсегда; hook на `retire_sim`/household transitions отсутствует; validator проверяет текущую активность beneficiary.
- **Нарушенный инвариант:** удаление субъекта не оставляет недействительных ссылок; terminal state имеет определённый lifecycle.
- **Последствия:** вторая смерть или split/join делает beneficiary недействительным; `validate_estate_decisions` падает; `save` не может записать состояние; mortality harness считает это ошибкой фикстуры.
- **Воспроизведение:** применить estate decision, затем удалить/переселить beneficiary, вызвать validator/save.
- **Обоснование severity:** `High` — необратимая блокировка сохранения.
- **Предлагаемое исправление:** закрывать/заменять решения при выходе beneficiary (hook в lifecycle/household) либо валидировать только стабильные факты, зафиксированные на момент применения; политика должна быть явной.
- **Regression tests:** вторая смерть beneficiary; household split/join; save после перехода; idempotent replay.
- **Критерии приёмки:** ни один допустимый lifecycle-переход не оставляет невалидное estate-состояние; save проходит; история решения не теряется без политики.
- **Источник доказательства устранения:** нет (`OPEN`).

### I-5a · Терминальный work schedule навсегда блокирует смерть Sim

- **Audit ref:** I-5 (schedule part) · **Subsystem:** simulation / work + lifecycle + estate · **Severity:** High · **Phase:** 3 (TASK-099)
- **Location:** `crates/simulation/src/estate.rs:139-177`; `lifecycle.rs:274-291`; `work.rs:227-251`
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096 baseline
- **Исходная формулировка:** любая schedule классифицируется как `ActiveWork/PendingIncome/SettledWork` и отвергается estate-путём; `retire_sim` отвергает любую schedule.
- **Первопричина:** `work_schedules` никогда не удаляются; `retire_sim` требует отсутствия любой schedule; estate отклоняет все три класса.
- **Нарушенный инвариант:** terminal state имеет определённый lifecycle; удаление субъекта не оставляет недействительных ссылок.
- **Последствия:** Sim, которому когда-либо выдали карьеру, не может умереть; population теряет поколение.
- **Воспроизведение:** назначить career/schedule, довести до Completed/Settled, запросить Death/Estate.
- **Обоснование severity:** `High` — смерть невозможна для employed Sim.
- **Предлагаемое исправление:** разрешить reclaim терминальных/завершённых schedules или завершать их вместе с Sim; сохранить pending-income settlement до reclaim; не ослаблять estate-инварианты.
- **Regression tests:** employed Elder умирает; pending income settle-ится затем death; settled schedule reclaim; active work по-прежнему отклоняется.
- **Критерии приёмки:** terminal schedules не блокируют death; income не теряется; active work остаётся защищённым.
- **Источник доказательства устранения:** нет (`OPEN`).

### I-5b · Исчерпание `failed_events` необратимо останавливает population

- **Audit ref:** I-5 (failed-events part) · **Subsystem:** simulation / population + policy · **Severity:** High · **Phase:** 3 (TASK-099)
- **Location:** `crates/simulation/src/population.rs:360-405`; `policy.rs:366-405`
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096 baseline
- **Исходная формулировка:** после failure capacity `process_due_events` постоянно возвращает `FailureCapacityExceeded`, `advance_population_system` только трассирует ошибку.
- **Первопричина:** при Mortality каждый тик генерируется новый Death с новым `due_tick`; семантический dedupe сравнивает точный tick; failed-события не имеют terminal disposition/retry policy.
- **Нарушенный инвариант:** ошибка обработки одного события не останавливает всю подсистему; retry имеет ограниченную и явную семантику.
- **Последствия:** после 4096 failures останавливаются рождения и вся population-обработка.
- **Воспроизведение:** включить Mortality для Sim, чьё Death стабильно отвергается, прогнать > failure capacity тиков.
- **Обоснование severity:** `High` — полная остановка ключевой подсистемы.
- **Предлагаемое исправление:** dedupe по `(subject, kind)`, bounded retry/backoff, terminal failed disposition, не останавливать обработку остальных событий; диагностика причины вместо тихого halt.
- **Regression tests:** > failure capacity; population продолжает обрабатывать другие события; retry ограничен; повторный запуск детерминирован.
- **Критерии приёмки:** ни один набор отвергаемых событий не блокирует бессрочно все остальные; счётчики и причина видимы в отчёте.
- **Источник доказательства устранения:** нет (`OPEN`).

### I-6 · Out-of-order settlement экономики безвозвратно теряет доход

- **Audit ref:** I-6 · **Subsystem:** simulation / economy · **Severity:** High · **Phase:** 3 (TASK-099)
- **Location:** `crates/simulation/src/economy.rs:240-270` (order check), `:380-405` (work income), `:526-563` (settlement/failure taxonomy)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096 baseline
- **Исходная формулировка:** транзакции ниже `(tick, id)` отвергаются; settlement использует `completion_tick`; `OutOfOrder` терминален; future-dated транзакции «отравляют» порядок.
- **Первопричина:** маркер порядка монотонен, но settlement может прийти позже уже применённой транзакции; проверка `transaction.tick <= world.time.tick` отсутствует; `OutOfOrder` попадает в failed навсегда.
- **Нарушенный инвариант:** business-операция атомарна на уровне канонического состояния; восстанавливаемая ошибка порядка не превращается в потерю результата.
- **Последствия:** после restore + fast-forward зарплата теряется; future transaction блокирует последующие.
- **Воспроизведение:** применить транзакцию с большим тиком, затем settle работы с меньшим completion tick; повторить после restore.
- **Обоснование severity:** `High` — необратимая финансовая потеря и poisoning.
- **Предлагаемое исправление:** проверять `tick <= now`; сеттлить по фактическому тику (эффективный тик зарплаты отдельно) либо разрешать out-of-order settlement; `OutOfOrder` не считать терминальным; retry с явной семантикой.
- **Regression tests:** restore + fast-forward; future-dated отклоняется до мутации; out-of-order settle не теряет income; bounded retry.
- **Критерии приёмки:** доход не теряется ни в одном допустимом порядке; будущие транзакции не отравляют ledger; failed disposition явная.
- **Источник доказательства устранения:** нет (`OPEN`).

### I-7 · `move_household_home` может поселить две семьи на один home lot

- **Audit ref:** I-7 · **Subsystem:** simulation / household · **Severity:** Medium · **Phase:** 3 (TASK-099)
- **Location:** `crates/simulation/src/household.rs:262-299` (move), validator `:301-338`; сравнить `split_household` `:218-226`
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096 baseline
- **Исходная формулировка:** `split_household` отвергает занятый лот, а `move_household_home` проверяет только known lot и epoch; validator не проверяет уникальность.
- **Первопричина:** occupancy-check не применён в move; `validate_households` не проверяет duplicate home lots.
- **Нарушенный инвариант:** validator проверяет те же инварианты, что mutation API; топология household уникальна.
- **Последствия:** два household на одном лоте; последующие split в этот лот отвергаются навсегда.
- **Воспроизведение:** переместить household A на лот, уже занятый B; validator и persistence принимают состояние; затем split в этот лот отвергается.
- **Обоснование severity:** `Medium` — состояние валидно выглядит, но блокирует будущие операции.
- **Предлагаемое исправление:** тот же occupancy-check в `move_household_home` (исключая перемещаемую семью) + duplicate-home проверка в `validate_households`.
- **Regression tests:** move на занятый лот отвергается без мутации; validator ловит дубликат; move на свободный лот работает; split после move.
- **Критерии приёмки:** ни один путь не создаёт duplicate home lot; validator и API согласованы.
- **Источник доказательства устранения:** нет (`OPEN`).

### I-8 · Append-only ledger’ы и capacity-лимиты не освобождаются

- **Audit ref:** I-8 · **Subsystem:** simulation + persistence / архитектура состояния · **Severity:** High · **Phase:** 4 (TASK-100; cross-review TASK-099/101)
- **Location:** `population.rs:377-390`; `lifecycle.rs:207-211`; `work.rs:134-136`; `estate.rs:206-208`; `household.rs:238-240`; `persistence/src/compacted.rs`
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096, inventory из TASK-099
- **Исходная формулировка:** в production-коде нет `remove/retain/clear` для `population.applied/failed`, `lifecycle.records`, `work_schedules`, `estate_decisions`, `world.households`; compacted snapshot сохраняет их целиком.
- **Первопричина:** отсутствует политика retention/compaction; caps спроектированы как lifetime-лимиты сохранения, а не цикла.
- **Нарушенный инвариант:** контролируемое потребление памяти; многопоколенная симуляция не останавливается из-за неконтролируемого исчерпания lifetime-лимитов.
- **Последствия:** после достижения caps (8192 birth records, 16384 applied, 4096 failures и т.д.) прогресс останавливается необратимо.
- **Воспроизведение:** длительная многопоколенная симуляция с save/restore до пересечения хотя бы одного cap.
- **Обоснование severity:** `High` — архитектурный предел жизни сохранения.
- **Предлагаемое исправление:** провести инвентаризацию всех структур (владелец, назначение, max size, growth, lifetime, deletion, archive, compaction, limit behavior, determinism, replay, persistence); разделить active/runtime/historical/archive/idempotency/diagnostic; определить retention/compaction; документировать продуктовые hard limits. Не увеличивать константы и не отключать memory limits.
- **Regression tests:** симуляция реально превышает прежние lifetime-лимиты и продолжает обрабатывать события; replay/genealogy/idempotency сохраняются; save/restore после compaction.
- **Критерии приёмки:** каждая структура имеет владельца и политику; ни один обязательный геймплей/genealogy/replay/idempotency-путь не теряет нужную историю; hard limits обоснованы и проверены; exceeding test проходит.
- **Источник доказательства устранения:** нет (`OPEN`).

### I-9 · Утечка `MacroRouteProgress` на multi-link маршруте

- **Audit ref:** I-9 · **Subsystem:** app / navigation · **Severity:** High · **Phase:** 5 (TASK-101)
- **Location:** `crates/app/src/integrated_alpha_day.rs:751-775`; `crates/navigation/src/macro_routes.rs:285-310, 319-333`
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Исходная формулировка:** `advance_macro_route_progress` возвращает `Some(lot)` после каждого ребра, освобождение leases/claims только в конце; caller сбрасывает route на первом `Some`.
- **Первопричина:** `Some` означает «продвинулись», а не «завершили»; caller не проверяет `finished`.
- **Нарушенный инвариант:** завершённый/прерванный маршрут не удерживает ресурсы; ресурс имеет владельца.
- **Последствия:** для маршрута >1 link теряются region-leases и `MacroLinkReservations`; регионы остаются загруженными.
- **Воспроизведение:** маршрут из ≥2 macro links через `integrated_alpha_day`; проверить leases/reservations.
- **Обоснование severity:** `High` — утечка runtime-ресурсов.
- **Предлагаемое исправление:** использовать `is_complete()`/`finished`, а не `Some`; либо owner-guard, освобождающий ресурсы детерминированно.
- **Regression tests:** multi-link route; leases zero; reservations empty; single-link и terminal cleanup.
- **Критерии приёмки:** после любого исхода маршрута leases/reservations освобождены; caller не теряет progress.
- **Источник доказательства устранения:** нет (`OPEN`).

### I-10 · Preemption оставляет stale reservations/active requests

- **Audit ref:** I-10 · **Subsystem:** navigation + app · **Severity:** High · **Phase:** 5 (TASK-101)
- **Location:** `crates/navigation/src/reservations.rs:350-395`; `crates/navigation/src/movement.rs:50-75, 395-402`; `crates/app/src/interaction.rs:417-421`
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Исходная формулировка:** вытеснение удаляет только точные конфликтующие `(tick, portal)`; остальные резервации, `active_requests` и `replan_attempts` остаются; движение/действие прерываются без release/re-plan.
- **Первопричина:** preemption cleanup точечный; нет tick-based expiry; единственный cleanup — `release_sim`.
- **Нарушенный инвариант:** прерванный маршрут не блокирует участника навсегда; один владелец не освобождает чужой ресурс.
- **Последствия:** участник навсегда busy; тест preemption использует один портал и скрывает дефект.
- **Воспроизведение:** preemption на multi-tick/multi-portal маршруте; проверить `active_requests`, reservations, replan attempts.
- **Обоснование severity:** `High` — устойчивая блокировка участника.
- **Предлагаемое исправление:** после interrupt очищать всё reservation/request состояние вытесненных или перепланировать; expiry; owner tokens/generation IDs; multi-tick регрессия.
- **Regression tests:** multi-portal preemption; повторный release; expiry; no stuck participant; детерминизм.
- **Критерии приёмки:** после preemption нет stale state; повторный release не вредит; участник может двигаться снова.
- **Источник доказательства устранения:** нет (`OPEN`).

### I-11 · Одноцеллюлярный маршрут навсегда застревает

- **Audit ref:** I-11 · **Subsystem:** navigation + simulation / movement · **Severity:** Medium · **Phase:** 5 (TASK-101)
- **Location:** `crates/navigation/src/reservations.rs:16-42`; `crates/simulation/src/movement.rs:23-51`; `crates/navigation/src/movement.rs:80-100`
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Исходная формулировка:** `find_route(origin == target)` возвращает план из одной клетки; `begin_movement` ставит `next_step = 1`; `advance_*` делает `route.get(1)?` → `None` навсегда.
- **Первопричина:** нет трактовки `next_step >= route.len()` как завершения; запись не удаляется.
- **Нарушенный инвариант:** same-cell route корректно завершается; завершённое движение не удерживает ресурсы.
- **Последствия:** planner вечно отдаёт `ContinueMovement`; состояние персистится (`next_step == route.len()` принимается).
- **Воспроизведение:** запросить маршрут в ту же клетку, продвинуть движение.
- **Обоснование severity:** `Medium` — зависание одного Sim, восстанавливаемое только внешним cleanup.
- **Предлагаемое исправление:** трактовать `next_step >= route.len()` как завершение и освобождать; не создавать движение из одной клетки.
- **Regression tests:** origin == target; запись удалена; planner не зацикливается; save/restore.
- **Критерии приёмки:** same-cell route завершается детерминированно и не оставляет movement.
- **Источник доказательства устранения:** нет (`OPEN`).

### I-12 · Persisted streaming leases без владельца

- **Audit ref:** I-12 · **Subsystem:** world + persistence · **Severity:** High · **Phase:** 2 (TASK-098; runtime-владелец TASK-101)
- **Location:** `crates/world/src/lib.rs:170-180, 306-321`; `crates/persistence/src/lib.rs:30-36`; `save.rs:543-567`
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Исходная формулировка:** `StreamingState` сериализуется; validator принимает `Loaded` с `lease_count > 0`; после restore нет owner-объекта, а eviction требует `lease_count == 0`.
- **Первопричина:** lease counts персистятся как авторитет, но owner-token не сохраняется; документация называет leases runtime-only.
- **Нарушенный инвариант:** runtime-only ресурсы не восстанавливаются без подтверждённого владельца; ресурс не существует без владельца.
- **Последствия:** бюджет streaming навсегда занят после restore.
- **Воспроизведение:** save с ненулевым lease, restore, попытка eviction/acquire.
- **Обоснование severity:** `High` — необратимое исчерпание streaming-бюджета.
- **Предлагаемое исправление:** не персистить lease counts как авторитет (нормализовать при restore) либо персистить owner-token и согласовывать; документировать решение; регрессия save/restore с ненулевым lease.
- **Regression tests:** restore с lease > 0; eviction возможен; acquire нового региона; mismatch owner отвергается.
- **Критерии приёмки:** после restore нет lease без владельца; бюджет восстанавливается; контракт документирован.
- **Источник доказательства устранения:** нет (`OPEN`).

### I-13 · Presentation: мутирующий advance в `Update` по неограниченному `Time<Real>`

- **Audit ref:** I-13 · **Subsystem:** presentation · **Severity:** High · **Phase:** 6 (TASK-102)
- **Location:** `crates/presentation/src/lib.rs:358-375` (schedule), `:557-580` (advance/projection)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Исходная формулировка:** все системы, включая advance и projection, зацеплены в `Update`; `FixedUpdate` отсутствует; `advance_presentation_simulation` умножает незажатый real delta на speed и выполняет `while accumulator >= tick_duration` без cap; Bevy 0.15 не клампит `Time<Real>`.
- **Первопричина:** presentation использует render time как источник simulation steps; catch-up не ограничен.
- **Нарушенный инвариант:** simulation time отделено от render time; fixed-tick authority; catch-up ограничен по объёму работы за кадр.
- **Последствия:** после длинного стопа на 4× один кадр выполняет тысячи шагов → зависание UI; противоречит claim TASK-049/082; schedule-regression удалён.
- **Воспроизведение:** большой `Time<Real>` delta при speed 4; измерить шаги за кадр.
- **Обоснование severity:** `High` — зависание интерфейса и нарушение архитектурного авторитета.
- **Предлагаемое исправление:** вернуть advance/projection в `FixedUpdate` с `Time<Fixed>` 20 Hz; `Time<Virtual>` для pause/speed; ограничить catch-up (например 4 тика/кадр) и клампить delta; либо официально снять claim `fixed_tick_authority` (предпочтительно первое).
- **Regression tests:** headless schedule regression с большим delta; cap; pause/speed semantics; реальная GUI-проверка после запуска приложения.
- **Критерии приёмки:** число шагов за кадр ограничено; pause/speed определены; fixed-tick authority соответствует документации; GUI acceptance подтверждён фактическим запуском или явно не закрыт.
- **Источник доказательства устранения:** нет (`OPEN`).

### I-14 · `playable_save_load.replay_equal` тавтологичен

- **Audit ref:** I-14 · **Subsystem:** app / acceptance evidence · **Severity:** High · **Phase:** 1 (TASK-097)
- **Location:** `crates/app/src/playable_save_load.rs:199-220`; поле `:50-51`
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Исходная формулировка:** `uninterrupted_transcript = events.clone(); restored_transcript = events;` оба digest считаются от одинаковых events.
- **Первопричина:** «независимые» ветки используют одну и ту же копию транскрипта; replay-executor в workspace отсутствует.
- **Нарушенный инвариант:** acceptance evidence не является тавтологией; continuous и restored ветки исполняются независимо.
- **Последствия:** `replay_equal` не может обнаружить расхождение веток по построению.
- **Воспроизведение:** намеренно изменить restored-состояние/транскрипт; `replay_equal` всё равно true.
- **Обоснование severity:** `High` — ложное доказательство корректности.
- **Предлагаемое исправление:** реально воспроизвести транскрипт из начального состояния и сравнить world/context, либо считать digest по фактическому финальному состоянию каждой независимой ветки.
- **Regression tests:** negative control с намеренным расхождением обязан давать FAIL; positive equal-case; restored-only branch.
- **Критерии приёмки:** доказательство имеет два независимых execution branches и negative control.
- **Источник доказательства устранения:** нет (`OPEN`).

### I-15 · `cross_lot.checkpoint_continuation_matches` тавтологичен

- **Audit ref:** I-15 · **Subsystem:** app / acceptance evidence · **Severity:** High · **Phase:** 1 (TASK-097)
- **Location:** `crates/app/src/cross_lot.rs:60-100`
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Исходная формулировка:** `continuous`, `equal_seed` и `resumed` восстанавливаются из одних и тех же bytes; «непрерывная» ветка также стартует с restore.
- **Первопричина:** все три ветки используют один checkpoint; исходные in-memory world/context применяются только для snapshot.
- **Нарушенный инвариант:** checkpoint-only continuation подтверждается независимыми ветками; continuous не проходит restore.
- **Последствия:** доказывается только детерминизм продолжения после restore; потерянные snapshot-поля теряются во всех трёх одинаково.
- **Воспроизведение:** удалить/повредить поле в checkpoint; все ветки одинаково его теряют, отчёт остаётся зелёным.
- **Обоснование severity:** `High` — ложное acceptance evidence.
- **Предлагаемое исправление:** одна ветка от исходного in-memory состояния, другая строго из encoded checkpoint; equal-seed отдельно.
- **Regression tests:** negative control с потерей поля; equal-seed; restored-only.
- **Критерии приёмки:** continuous не вызывает restore; restored использует только checkpoint и разрешённые внешние зависимости.
- **Источник доказательства устранения:** нет (`OPEN`).

### I-16 · `integrated_alpha_day` restored-ветка не checkpoint-only

- **Audit ref:** I-16 · **Subsystem:** app / acceptance evidence · **Severity:** High · **Phase:** 1 (TASK-097)
- **Location:** `crates/app/src/integrated_alpha_day.rs:160-207, 331-340`
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Исходная формулировка:** ветка прогоняется до checkpoint в памяти, затем из checkpoint заменяются только `world/context/district/streaming`; `trace`, `interactions`, `reservations`, `owner_events`, `action_progress`, `stalled_actions` остаются от pre-checkpoint прогона.
- **Первопричина:** restore применяется частично; скрытое состояние переносится из исходного процесса.
- **Нарушенный инвариант:** запрещено переносить скрытое состояние; restored ветка восстанавливается исключительно из checkpoint.
- **Последствия:** `event_equal`/`replay_equal` сравнивают перенесённое состояние, а не восстановленное; coordinator и reservations не входят в checkpoint.
- **Воспроизведение:** «отравить» pre-checkpoint transient state; restored-ветка унаследует его.
- **Обоснование severity:** `High` — недостоверная квалификация жизненного цикла.
- **Предлагаемое исправление:** строить resumed-ветку только из `restore(snapshot(...))` или явно сбрасывать все не-checkpointed поля; сравнивать event evidence отдельно от canonical state.
- **Regression tests:** checkpoint-only ветка; poisoned hidden state negative control; canonical state comparison.
- **Критерии приёмки:** restored-ветка не содержит состояния, которого нет в checkpoint; negative control FAIL.
- **Источник доказательства устранения:** нет (`OPEN`).

### I-17 · `birth_residual_risk` report-поля захардкожены

- **Audit ref:** I-17 · **Subsystem:** app / acceptance evidence · **Severity:** High · **Phase:** 1 (TASK-097)
- **Location:** `crates/app/src/birth_residual_risk.rs:209-212`; `crates/app/src/bin/headless.rs:1473-1476`
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Исходная формулировка:** `births_requested: 3`, `births_applied: 3`, `genealogy_edges: 6` — литералы; headless smoke ассертит ровно эти литералы.
- **Первопричина:** report не выводит значения из фактического состояния/ledger; проверка дублирует константы.
- **Нарушенный инвариант:** report-поля вычисляются из фактического результата; запрещены захардкоженные acceptance metrics.
- **Последствия:** регресс в применённых рождениях/рёбрах не обнаруживается; identity `children` ловит только смену идентификаторов.
- **Воспроизведение:** изменить фактическое число applied births/edges, оставив литералы; smoke остаётся зелёным.
- **Обоснование severity:** `High` — self-referential acceptance.
- **Предлагаемое исправление:** выводить значения из фактического состояния/ledger, сохранить сильные проверки (identity, invariants, negative no-mutation).
- **Regression tests:** negative control с изменённым ledger; positive case; identity/инварианты.
- **Критерии приёмки:** report меняется при изменении факта; smoke не сравнивает константу с той же константой.
- **Источник доказательства устранения:** нет (`OPEN`).

### I-18 · Daily autonomy обходит recovery и queue-cap

- **Audit ref:** I-18 · **Subsystem:** autonomy + app · **Severity:** Medium · **Phase:** 5 (TASK-101)
- **Location:** `crates/autonomy/src/lib.rs:232-256` (`choose_daily_decision` → `false`), `:252-274`, `:335-357`; `crates/app/src/daily.rs:70-90`
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Исходная формулировка:** recovery `Interrupted` и `MAX_ACTION_QUEUE_LENGTH` выполняются только при `use_trait_emotion_priority == true`; daily использует `choose_daily_decision` (`false`); `advance_action_queues` не удаляет `Interrupted`; legacy planner не возвращает `RecoverInterrupted`.
- **Первопричина:** legacy entrypoint оставлен без общих guard-ов; recovery-ветка недостижима в daily.
- **Нарушенный инвариант:** retry/recovery имеет определённую семантику; action queue ограничена.
- **Последствия:** план бесконечно дописывается за заблокированным действием.
- **Воспроизведение:** поставить `Interrupted` в front и заполнить очередь; вызвать daily step.
- **Обоснование severity:** `Medium` — деградация и рост очереди без остановки всей симуляции.
- **Предлагаемое исправление:** сделать recovery и queue-cap безусловными (или удалить legacy entrypoint); `advance_action_queues` должен обрабатывать `Interrupted`.
- **Regression tests:** `Interrupted` front action; полная очередь; recovery path; daily runtime.
- **Критерии приёмки:** daily не может обойти recovery/cap; очередь ограничена.
- **Источник доказательства устранения:** нет (`OPEN`).

### I-19 · Remote-social macro-перемещение меняет `sim_lots`, но не `sim_positions`

- **Audit ref:** I-19 · **Subsystem:** app + navigation · **Severity:** High · **Phase:** 5 (TASK-101)
- **Location:** `crates/app/src/remote_social.rs:262-308`; `crates/navigation/src/macro_routes.rs:421-440`; также `crates/app/src/cross_lot.rs:174-191`, `crates/app/src/daily.rs:128-145`
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Исходная формулировка:** legacy `MacroMovement::advance` вызывает только `set_sim_lot`; после «прибытия» позиция остаётся клеткой исходного лота.
- **Первопричина:** legacy macro API не обновляет позицию; несколько entrypoints используют его.
- **Нарушенный инвариант:** позиция Sim принадлежит его текущему lot; все movement entrypoints соблюдают единый набор инвариантов.
- **Последствия:** локальный маршрут строится от устаревшей клетки; фикстура маскирует дефект (`CellId(1)` в обоих лотах).
- **Воспроизведение:** разные клетки в lot-ах; macro-шаг; проверить `sim_lots`/`sim_positions`.
- **Обоснование severity:** `High` — нарушение канонического пространственного инварианта.
- **Предлагаемое исправление:** после macro-шага выставлять каноническую клетку целевого лота либо перейти на `MacroRouteProgress`, который вызывает `set_sim_position`.
- **Regression tests:** каждый movement entrypoint; позиция принадлежит текущему лоту; multi-lot; same-cell.
- **Критерии приёмки:** ни один macro-путь не оставляет позицию в старом лоте; инвариант проверяется во всех entrypoints.
- **Источник доказательства устранения:** нет (`OPEN`).

## 2. Minor findings

### 2.1 Persistence

#### M-P-01 · `Err` после уже опубликованной генерации; `.save.tmp` блокирует запись

- **Audit ref:** Minor/Persistence #1 · **Location:** `crates/persistence/src/storage.rs:158-207, 250-260, 330-345` · **Severity:** Medium · **Phase:** 2 (TASK-098)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Проблема:** `sync_directory` вызывается после `rename(temp, current)`; при ошибке вызывающий получает `Err`, хотя генерация уже опубликована. Обычные IO-ошибки оставляют `.save.tmp`, блокирующий следующую запись до `repair`.
- **Первопричина:** нет явной границы commit point и cleanup на error path.
- **Инвариант:** результат операции однозначно отражает состояние публикации; неуспешная запись не блокирует последующую.
- **Последствия/воспроизведение:** инжектировать сбой `SyncDirectory`; проверить `current` опубликован, `temp` существует, повторный `save` возвращает `ConcurrentWriterUnsupported`.
- **Обоснование severity:** `Medium` — двусмысленный результат и ручное восстановление, без потери валидных данных.
- **Исправление:** определить commit point; возвращать typed «опубликовано, durability не подтверждена» либо откатывать/убирать temp; cleanup на всех error paths.
- **Regression tests:** сбой на каждой границе; inspect/recovery; retry и repair.
- **Критерии приёмки:** после любого сбоя состояние инспектируемо, а путь retry явно определён; нет скрытого temp.
- **Доказательство:** нет (`OPEN`).

#### M-P-02 · Ротация удаляет `previous` до `rename(current→previous)`

- **Audit ref:** Minor/Persistence #2 · **Location:** `crates/persistence/src/storage.rs:190-203` · **Severity:** Medium · **Phase:** 2 (TASK-098)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Проблема:** при сбое rename `previous` уже удалён, recovery depth уменьшается.
- **Первопричина:** деструктивное удаление до успешной ротации.
- **Инвариант:** неуспешная запись не повреждает предыдущую валидную генерацию.
- **Последствия/воспроизведение:** инжектировать сбой `RotateCurrent` после удаления `previous`.
- **Обоснование severity:** `Medium` — потеря fallback-поколения.
- **Исправление:** ротировать атомарно (rename current→previous после безопасного перемещения старого previous) или удалять previous только после успешного rename.
- **Regression tests:** injected rename failure; оба поколения остаются валидными.
- **Критерии приёмки:** сбой ротации не уменьшает число восстановимых поколений.
- **Доказательство:** нет (`OPEN`).

#### M-P-03 · Нет fsync родительской директории после создания slot-каталога и `repair`

- **Audit ref:** Minor/Persistence #3 · **Location:** `crates/persistence/src/storage.rs:162, 250-260, 330-345` · **Severity:** Low · **Phase:** 2 (TASK-098)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Проблема:** `create_dir_all` и удаление temp не сопровождаются sync родительской директории.
- **Первопричина:** directory durability применяется только к slot-директории после публикации.
- **Инвариант:** crash consistency на документированном Unix-контуре.
- **Последствия/воспроизведение:** crash после создания каталога/repair; метаданные могут не сохраниться.
- **Обоснование severity:** `Low` — узкое окно, зависит от FS.
- **Исправление:** sync parent после create/remove; документировать платформенную границу.
- **Regression tests:** durability harness на границах; Unix evidence.
- **Критерии приёмки:** все метаданные операции на документированном контуре имеют sync-политику.
- **Доказательство:** нет (`OPEN`).

#### M-P-04 · Нет лимита размера входа; повторный парсинг и клонирование контекста

- **Audit ref:** Minor/Persistence #4 · **Location:** `crates/persistence/src/storage.rs:266-286`; `crates/persistence/src/save.rs:110-137, 350-515` · **Severity:** Medium · **Phase:** 2 (TASK-098)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Проблема:** `fs::read` читает целиком, JSON парсится несколько раз, контекст клонируется для ~7 валидаторов; FIFO/symlink на `/dev/zero` может дать hang/OOM.
- **Первопричина:** отсутствует resource-bounded вход и borrowing в валидаторах.
- **Инвариант:** загрузка ограничена по потреблению ресурсов; malformed input обрабатывается контролируемо.
- **Последствия/воспроизведение:** подать oversized/FIFO/symlink/special file; измерить память/время.
- **Обоснование severity:** `Medium` — DoS/исчерпание памяти локальным файлом.
- **Исправление:** проверять metadata size и regular-file, открывать без следования symlink, читать bounded, парсить один раз, валидаторам передавать borrow.
- **Regression tests:** oversized; FIFO; symlink; специальный файл; malformed JSON; пиковое потребление.
- **Критерии приёмки:** вход ограничен, special files отвергаются typed error, нет неограниченного клонирования.
- **Доказательство:** нет (`OPEN`).

#### M-P-05 · `migrate` возвращает невалидированные байты; типизация ошибок v0/v1 различается

- **Audit ref:** Minor/Persistence #5 · **Location:** `crates/persistence/src/save.rs:187-238` · **Severity:** Medium · **Phase:** 2 (TASK-098)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Проблема:** публичный `migrate` не валидирует результат; v0/v1 дают разные error types.
- **Первопричина:** миграция и валидация разделены неявно; ветки писались отдельно.
- **Инвариант:** миграция не возвращает невалидное состояние.
- **Последствия/воспроизведение:** вызвать `migrate` на payload, который не пройдёт `validate`.
- **Обоснование severity:** `Medium` — невалидное состояние может попасть в дальнейший restore.
- **Исправление:** валидировать перед возвратом; унифицировать typed errors.
- **Regression tests:** v0/v1 invalid payload; error kind matrix.
- **Критерии приёмки:** успешный `migrate` гарантирует валидность; ошибки типизированы одинаково.
- **Доказательство:** нет (`OPEN`).

#### M-P-06 · Streaming восстанавливается без `district`, инварианты не проверяются

- **Audit ref:** Minor/Persistence #6 · **Location:** `crates/persistence/src/save.rs:160-186, 543-567` · **Severity:** Medium · **Phase:** 2 (TASK-098)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Проблема:** `restore_into_full` принимает streaming без district; проверки lease/status выполняются только при наличии обоих.
- **Первопричина:** опциональность полей не связана отношением «streaming требует district».
- **Инвариант:** topology validation; persistence contract явный.
- **Последствия/воспроизведение:** save с streaming и без district; restore проходит.
- **Обоснование severity:** `Medium` — несогласованное состояние после restore.
- **Исправление:** требовать district при streaming; валидировать инварианты всегда.
- **Regression tests:** streaming+no district отвергается; streaming+district проходит.
- **Критерии приёмки:** ни один restore не создаёт streaming без topology.
- **Доказательство:** нет (`OPEN`).

#### M-P-07 · Topology не валидируется на persistence-границе

- **Audit ref:** Minor/Persistence #7 · **Location:** full check только в `crates/app/src/alpha_neighborhood.rs:242-559`; в `world` валидатора нет · **Severity:** Medium · **Phase:** 2 (TASK-098)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Проблема:** persistence принимает топологически невалидный district; проверка живёт в app fixture.
- **Первопричина:** ownership валидации не определён.
- **Инвариант:** validator на границе владельца контракта.
- **Последствия/воспроизведение:** подменить district на несогласованный; restore проходит.
- **Обоснование severity:** `Medium` — невалидная топология попадает в runtime.
- **Исправление:** world-owned topology validator; persistence вызывает его.
- **Regression tests:** duplicate lot cell, ссылка на unknown region/lot, пустой region.
- **Критерии приёмки:** persistence отвергает невалидную топологию typed error.
- **Доказательство:** нет (`OPEN`).

#### M-P-08 · Публичные persistence-типы не `#[non_exhaustive]`

- **Audit ref:** Minor/Persistence #8 · **Location:** `crates/persistence/src/lib.rs:30-44`; `save.rs:72-81`; `storage.rs:50-73` · **Severity:** Low · **Phase:** 7 (TASK-103)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Проблема:** `SavePayload`, `SaveEnvelope`, `SaveError`, `StorageError` открыты для исчерпывающего конструирования/матчинга.
- **Первопричина:** public API не защищён от добавления вариантов.
- **Инвариант:** явные контракты сериализации/API.
- **Последствия/воспроизведение:** downstream exhaustive match ломается при добавлении варианта.
- **Обоснование severity:** `Low` — semver-совместимость.
- **Исправление:** добавить `#[non_exhaustive]` там, где это не ломает текущих потребителей.
- **Regression tests:** compile/API review; workspace builds.
- **Критерии приёмки:** публичные enum/struct имеют явную extensibility-политику.
- **Доказательство:** нет (`OPEN`).

#### M-P-09 · `ReplayFixture` без checksum; события не сверяются с world

- **Audit ref:** Minor/Persistence #9 · **Location:** `crates/persistence/src/save.rs:36-75` · **Severity:** Medium · **Phase:** 2 (TASK-098)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Проблема:** fixture не имеет checksum, а external events не проверяются на согласованность с world/context.
- **Первопричина:** replay-контракт валидирует только context version и save payload.
- **Инвариант:** replay integrity; явные контракты.
- **Последствия/воспроизведение:** подменить/переупорядочить events; fixture декодируется.
- **Обоснование severity:** `Medium` — недостоверный replay.
- **Исправление:** checksum/typed envelope и семантическая проверка событий.
- **Regression tests:** tampered event; wrong tick/sim; valid fixture.
- **Критерии приёмки:** повреждённый fixture отвергается.
- **Доказательство:** нет (`OPEN`).

#### M-P-10 · Неполная валидация action queue

- **Audit ref:** Minor/Persistence #10 · **Location:** `crates/persistence/src/save.rs:419-452` · **Severity:** Medium · **Phase:** 2 (TASK-098)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Проблема:** нет `id < next_action_id`, связи `effect_applied` со статусом, bound длины.
- **Первопричина:** валидатор покрывает только часть mutation-инвариантов.
- **Инвариант:** validator проверяет те же инварианты, что API.
- **Последствия/воспроизведение:** save с action id ≥ next, несогласованным статусом или огромной очередью принимается.
- **Обоснование severity:** `Medium` — невалидное состояние после restore.
- **Исправление:** добавить проверки и лимит.
- **Regression tests:** каждый невалидный случай.
- **Критерии приёмки:** очередь после restore эквивалентна runtime-инвариантам.
- **Доказательство:** нет (`OPEN`).

#### M-P-11 · FNV-1a покрывает только payload и не tamper-evident

- **Audit ref:** Minor/Persistence #11 · **Location:** `crates/persistence/src/lib.rs:24-28` · **Severity:** Low · **Phase:** 2 (TASK-098)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Проблема:** non-cryptographic checksum; envelope metadata не покрыта.
- **Первопричина:** выбрана быстрая хэш-функция без контракта безопасности.
- **Инвариант:** не заявлять tamper-evidence без криптографической защиты.
- **Последствия/воспроизведение:** коллизия/модификация metadata не обнаруживается.
- **Обоснование severity:** `Low` — это integrity check, не security boundary, если документировано.
- **Исправление:** документировать ограничение либо ввести версионированный сильный digest без поломки совместимости.
- **Regression tests:** known vector; metadata tamper behavior.
- **Критерии приёмки:** контракт честно документирован или усилен.
- **Доказательство:** нет (`OPEN`).

#### M-P-12 · Unknown fields молча отбрасываются; duplicate JSON keys колапсируют

- **Audit ref:** Minor/Persistence #12 · **Location:** persistence serde-контракты · **Severity:** Medium · **Phase:** 2 (TASK-098)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN` · **Depends on:** TASK-096
- **Проблема:** нет `deny_unknown_fields`; serde_json берёт последнее значение duplicate key до валидации.
- **Первопричина:** дефолтная политика serde.
- **Инвариант:** явные контракты сериализации; malformed saves обрабатываются диагностируемо.
- **Последствия/воспроизведение:** сохранить с опечаткой поля/дубликатом; данные тихо теряются/подменяются.
- **Обоснование severity:** `Medium` — скрытая потеря/подмена полей.
- **Исправление:** версионированная политика unknown fields и duplicate-key detection.
- **Regression tests:** unknown field (старая/новая версия), duplicate key, forward compatibility.
- **Критерии приёмки:** политика явная и протестирована для каждой версии.
- **Доказательство:** нет (`OPEN`).

### 2.2 Simulation

#### M-S-01 · `acquire_object` при replay после dispose снова вставляет ownership

- **Audit ref:** Minor/Simulation #1 · **Location:** `crates/simulation/src/economy.rs:301-323` · **Severity:** Low · **Phase:** 3 (TASK-099)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** при `apply_transaction → AlreadyApplied` ownership вставляется заново, хотя объект уже был disposed.
- **Первопричина:** ownership mutation не обусловлена результатом `Applied`.
- **Инвариант:** повторное применение события не изменяет состояние.
- **Последствия/воспроизведение:** replay acquire → dispose → acquire.
- **Обоснование severity:** `Low` — нарушает идемпотентность при узком сценарии.
- **Исправление:** вставлять ownership только на `Applied`; `AlreadyApplied` не мутирует.
- **Regression tests:** replay-сценарий и повторный dispose.
- **Критерии приёмки:** повторный acquire не восстанавливает ownership.
- **Доказательство:** нет (`OPEN`).

#### M-S-02 · `enqueue_event` инкрементирует `next_event_id` для отвергнутых событий

- **Audit ref:** Minor/Simulation #2 · **Location:** `crates/simulation/src/population.rs:294-330` · **Severity:** Low · **Phase:** 3 (TASK-099)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** ID обновляется до проверки due_tick/duplicate/capacity.
- **Первопричина:** mutation до полной валидации.
- **Инвариант:** идемпотентность и предсказуемое выделение ID.
- **Последствия/воспроизведение:** отвергнуть событие; следующий allocated ID отличается от ожидаемого.
- **Обоснование severity:** `Low` — детерминизм сохраняется, но ID расходуются.
- **Исправление:** валидировать, затем обновлять allocator.
- **Regression tests:** rejected event не меняет allocator; accepted event меняет.
- **Критерии приёмки:** allocator меняется только на принятом событии.
- **Доказательство:** нет (`OPEN`).

#### M-S-03 · `set_activity_level`: stale `due_activities` и обход capacity guard

- **Audit ref:** Minor/Simulation #3 · **Location:** `crates/simulation/src/activity.rs:10-50` · **Severity:** Medium · **Phase:** 3 (TASK-099)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** старые due-записи не удаляются; guard пропускается, если Sim уже запланирован.
- **Первопричина:** обновление индекса неполное; guard проверяет только новые ключи.
- **Инвариант:** validator и API согласованы; bounded state.
- **Последствия/воспроизведение:** дважды изменить activity level; в индексе остаются оба тика.
- **Обоснование severity:** `Medium` — устаревшие события и рост индекса.
- **Исправление:** удалять все due-записи Sim перед вставкой; guard применять всегда.
- **Regression tests:** повторная смена уровня; capacity.
- **Критерии приёмки:** в `due_activities` ровно одна актуальная запись Sim.
- **Доказательство:** нет (`OPEN`).

#### M-S-04 · `register_birth` при `AlreadyApplied` всё равно вставляет родительские рёбра

- **Audit ref:** Minor/Simulation #4 · **Location:** `crates/simulation/src/genealogy.rs:105-125` · **Severity:** Low · **Phase:** 3 (TASK-099)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** edges вставляются независимо от результата lifecycle.
- **Первопричина:** mutation не обусловлена `Applied`.
- **Инвариант:** идемпотентность.
- **Последствия/воспроизведение:** повторный register с другими parents.
- **Обоснование severity:** `Low` — возможна ложная genealogy-связь.
- **Исправление:** вставлять только на `Applied`; для `AlreadyApplied` проверить совпадение.
- **Regression tests:** повтор с теми же/другими parents.
- **Критерии приёмки:** повтор не меняет edges.
- **Доказательство:** нет (`OPEN`).

#### M-S-05 · `register_birth` не проверяет канонический порядок; policy молча отключается

- **Audit ref:** Minor/Simulation #5 · **Location:** `crates/simulation/src/lifecycle.rs:195-228`; `policy.rs:199-205` · **Severity:** Medium · **Phase:** 3 (TASK-099)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** неканонический порядок Sims принимается, а autonomous policy возвращает пустой результат без диагностики.
- **Первопричина:** неявное предусловие вместо валидации.
- **Инвариант:** business-операции атомарны и диагностируемы.
- **Последствия/воспроизведение:** переупорядочить `world.sims`; policy тихо перестаёт работать.
- **Обоснование severity:** `Medium` — скрытая деградация автономности.
- **Исправление:** сортировать/требовать канонический порядок с typed error и диагностикой.
- **Regression tests:** canonical/non-canonical; policy report.
- **Критерии приёмки:** нет тихого отключения policy.
- **Доказательство:** нет (`OPEN`).

#### M-S-06 · `from_snapshot` игнорирует persisted `version`

- **Audit ref:** Minor/Simulation #6 · **Location:** `crates/simulation/src/types.rs:718-736` · **Severity:** Medium · **Phase:** 2 (TASK-098)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** snapshot.version не проверяется и заменяется текущей константой.
- **Первопричина:** восстановление не валидирует схему контекста.
- **Инвариант:** schema version validation.
- **Последствия/воспроизведение:** restore snapshot с чужим version.
- **Обоснование severity:** `Medium` — несовместимое состояние принимается.
- **Исправление:** сравнить version с поддерживаемой, вернуть typed error.
- **Regression tests:** equal/mismatched version.
- **Критерии приёмки:** несовместимый version отвергается до мутации.
- **Доказательство:** нет (`OPEN`).

#### M-S-07a · Lifecycle validator: stage vs policy и `death_tick <= now`

- **Audit ref:** Minor/Simulation #7 (lifecycle) · **Location:** `crates/simulation/src/lifecycle.rs:344-391` · **Severity:** Medium · **Phase:** 3 (TASK-099)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** stage не сверяется с policy, нет `death_tick <= now`.
- **Первопричина:** validator проверяет только birth/death relative order.
- **Инвариант:** validator проверяет те же инварианты, что mutation API.
- **Последствия/воспроизведение:** записать death_tick в будущем или несогласованный stage.
- **Обоснование severity:** `Medium` — неконсистентный lifecycle после restore.
- **Исправление:** добавить проверки.
- **Regression tests:** future death, stage mismatch.
- **Критерии приёмки:** невалидный lifecycle отвергается.
- **Доказательство:** нет (`OPEN`).

#### M-S-07b · Work validator: статус vs applied transitions

- **Audit ref:** Minor/Simulation #7 (work) · **Location:** `crates/simulation/src/work.rs:514-600` · **Severity:** Low · **Phase:** 3 (TASK-099)
- **Confirmation:** `PARTIALLY_CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** validator уже проверяет terminal due entries и work effects, но не проверяет, что `Scheduled/Running` не имеет применённого terminal transition, и не покрывает полную матрицу статусов.
- **Первопричина:** проверка добавлена частично.
- **Инвариант:** status согласован с applied transitions.
- **Последствия/воспроизведение:** schedule `Running` с уже applied `WorkCompleted`.
- **Обоснование severity:** `Low` — узкое невалидное состояние.
- **Исправление:** полная матрица status × transitions.
- **Regression tests:** все статусы и переходы.
- **Критерии приёмки:** матрица покрыта, невалидные комбинации отвергаются.
- **Доказательство:** нет (`OPEN`).

#### M-S-07c · Emotions не валидируются

- **Audit ref:** Minor/Simulation #7 (emotions) · **Location:** `crates/simulation/src/social.rs:170-183` · **Severity:** Medium · **Phase:** 3 (TASK-099)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** `validate_social_components` не проверяет emotions (bounds, expiry, kind, capacity).
- **Первопричина:** validator social не включает emotion state.
- **Инвариант:** validator и mutation API согласованы.
- **Последствия/воспроизведение:** save с invalid emotion intensity/expiry.
- **Обоснование severity:** `Medium` — невалидное эмоциональное состояние.
- **Исправление:** добавить emotion-валидацию и capacity.
- **Regression tests:** invalid intensity, expiry, capacity.
- **Критерии приёмки:** emotions валидируются на persistence-границе.
- **Доказательство:** нет (`OPEN`).

#### M-S-07d · Genealogy validation — O(E²) BFS

- **Audit ref:** Minor/Simulation #7 (genealogy) · **Location:** `crates/simulation/src/genealogy.rs:147-167` · **Severity:** Low · **Phase:** 3 (TASK-099; complexity review TASK-103)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** `path_exists` вызывается для каждого ребра, каждый раз обходя граф.
- **Первопричина:** отсутствует один топологический проход.
- **Инвариант:** контролируемая algorithmic complexity.
- **Последствия/воспроизведение:** заполнить 16k edges; измерить validator.
- **Обоснование severity:** `Low` до измерения на production scale.
- **Исправление:** один cycle check (topological sort/DFS).
- **Regression tests:** cycle/no-cycle; benchmark bound.
- **Критерии приёмки:** линейный/квазилинейный проход, поведение сохранено.
- **Доказательство:** нет (`OPEN`).

#### M-S-07e · Economy validator: `next_transaction_id`, балансы, строгий порядок тиков

- **Audit ref:** Minor/Simulation #7 (economy) · **Location:** `crates/simulation/src/economy.rs:575-715` · **Severity:** Medium · **Phase:** 3 (TASK-099)
- **Confirmation:** `PARTIALLY_CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** order marker и applied-event index проверяются, но `next_transaction_id`, соответствие балансов транзакциям и монотонность `(tick,id)` не проверяются.
- **Первопричина:** validator покрывает идентичность и источники, но не агрегаты.
- **Инвариант:** каноническое экономическое состояние внутренне согласовано.
- **Последствия/воспроизведение:** подменить next id/баланс/порядок; restore проходит.
- **Обоснование severity:** `Medium` — недостоверное финансовое состояние.
- **Исправление:** добавить агрегатные проверки.
- **Regression tests:** каждое расхождение.
- **Критерии приёмки:** validator выводит балансы и порядок из ledger.
- **Доказательство:** нет (`OPEN`).

#### M-S-08 · `Eq` на типах, несущих `f32`

- **Audit ref:** Minor/Simulation #8 · **Location:** `crates/simulation/src/population.rs:253-263` · **Severity:** Low · **Phase:** 3 (TASK-099)
- **Confirmation:** `PARTIALLY_CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** вручную реализован `Eq` для `PopulationEventKind/Event/Failure/State`, при этом `Birth` несёт `Sim` с `f32`-потребностями. NaN нарушил бы рефлексивность.
- **Первопричина:** `Eq` выведен из предположения, что NaN недопустим.
- **Инвариант:** контракты `Eq` корректны.
- **Последствия/воспроизведение:** каноническая валидация отвергает non-finite needs, поэтому практический путь зависит от полноты валидаторов; прямой конструктор с NaN ломает `Eq`.
- **Обоснование severity:** `Low` при условии полной валидации.
- **Исправление:** убрать `Eq` либо доказать и закрепить отсутствие NaN на всех путях.
- **Regression tests:** NaN rejection во всех входах.
- **Критерии приёмки:** контракт `Eq` обоснован или не заявлен.
- **Доказательство:** нет (`OPEN`).

#### M-S-09 · `TraceEvent` выводит `Deserialize` при `name: &'static str`

- **Audit ref:** Minor/Simulation #9 · **Location:** `crates/simulation/src/types.rs:386-391` · **Severity:** Low · **Phase:** 7 (TASK-103)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** контракт десериализации неисполним для обычного JSON без `'static` источника.
- **Первопричина:** derive несовместим с borrow-типом.
- **Инвариант:** явные контракты сериализации.
- **Последствия/воспроизведение:** попытаться десериализовать обычный JSON.
- **Обоснование severity:** `Low` — тип в основном write-only.
- **Исправление:** `Cow<'static, str>` или убрать `Deserialize`.
- **Regression tests:** roundtrip/compile contract.
- **Критерии приёмки:** заявленный контракт исполним.
- **Доказательство:** нет (`OPEN`).

#### M-S-10 · `replay_hash` не учитывает `ContentTraceEvent`

- **Audit ref:** Minor/Simulation #10 · **Location:** `crates/simulation/src/types.rs:498-521` · **Severity:** Medium · **Phase:** 3 (TASK-099)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** content events не входят в hash.
- **Первопричина:** hash исторически покрывает только domain events.
- **Инвариант:** replay integrity.
- **Последствия/воспроизведение:** изменить content effect; replay hash не меняется.
- **Обоснование severity:** `Medium` — маскирует расхождение.
- **Исправление:** включить content events либо явно документировать область.
- **Regression tests:** change content event → hash changes (если включён).
- **Критерии приёмки:** контракт hash явный, расхождения не маскируются.
- **Доказательство:** нет (`OPEN`).

#### M-S-11 · Дублирующее social-взаимодействие мутирует `expire_social_state`

- **Audit ref:** Minor/Simulation #11 · **Location:** `crates/simulation/src/social.rs:260-285` · **Severity:** Low · **Phase:** 3 (TASK-099)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** expiry выполняется до проверки duplicate.
- **Первопричина:** mutation до idempotency-check.
- **Инвариант:** повторное применение не меняет состояние.
- **Последствия/воспроизведение:** повторить interaction ID; decay изменился.
- **Обоснование severity:** `Low` — узкая мутация на duplicate path.
- **Исправление:** duplicate-check первым.
- **Regression tests:** duplicate не меняет snapshot.
- **Критерии приёмки:** duplicate path полностью no-mutation.
- **Доказательство:** нет (`OPEN`).

#### M-S-12 · `enqueue_actions` неограничен и использует `+= 1`

- **Audit ref:** Minor/Simulation #12 · **Location:** `crates/simulation/src/actions.rs:1-9` · **Severity:** Medium · **Phase:** 3 (TASK-099; boundedness TASK-100)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** нет capacity, `next_action_id += 1` может переполниться.
- **Первопричина:** low-level API без guard.
- **Инвариант:** action queue ограничена; checked arithmetic.
- **Последствия/воспроизведение:** добавить больше лимита/на границе u64.
- **Обоснование severity:** `Medium` — неограниченный рост.
- **Исправление:** checked increment и capacity по политике.
- **Regression tests:** overflow, capacity.
- **Критерии приёмки:** очередь ограничена, ID не переполняется.
- **Доказательство:** нет (`OPEN`).

#### M-S-13 · Внешние лимиты autonomous birth не клампятся к caps; O(candidates²)

- **Audit ref:** Minor/Simulation #13 · **Location:** `crates/simulation/src/policy.rs:260-340` · **Severity:** Medium · **Phase:** 3 (TASK-099; boundedness TASK-100)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** `max_pairs_per_step`/`max_births_per_step` из внешней конфигурации могут превысить capacity; перебор пар квадратичен.
- **Первопричина:** нет clamp и bounded iterator.
- **Инвариант:** загрузка ограничена; внешние лимиты не обходят caps.
- **Последствия/воспроизведение:** задать огромные лимиты; измерить requests/time.
- **Обоснование severity:** `Medium` — DoS/лишняя работа.
- **Исправление:** clamp к canonical caps, bounded candidate window, диагностика.
- **Regression tests:** override > cap; время на больших population.
- **Критерии приёмки:** запросы ≤ capacity при любых внешних лимитах.
- **Доказательство:** нет (`OPEN`).

#### M-S-14 · `SimulationTrace::new(0)` паникует через `assert!`

- **Audit ref:** Minor/Simulation #14 · **Location:** `crates/simulation/src/types.rs:422-432` · **Severity:** Low · **Phase:** 7 (TASK-103)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** нулевая capacity вызывает panic.
- **Первопричина:** публичный конструктор с assertion.
- **Инвариант:** ни один подтверждённый вход не приводит к panic.
- **Последствия/воспроизведение:** `SimulationTrace::new(0)`.
- **Обоснование severity:** `Low` — явный неверный аргумент.
- **Исправление:** `Result`/минимальная capacity.
- **Regression tests:** zero input.
- **Критерии приёмки:** нет паники на публичном входе.
- **Доказательство:** нет (`OPEN`).

#### M-S-15 · `schedule_work` принимает терминальные статусы и индексирует их как due

- **Audit ref:** Minor/Simulation #15 · **Location:** `crates/simulation/src/work.rs:227-251` · **Severity:** Medium · **Phase:** 3 (TASK-099)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** Completed/Interrupted/Missed можно запланировать; они попадают в `due_work`.
- **Первопричина:** нет проверки статуса на входе.
- **Инвариант:** due index содержит только активные schedules.
- **Последствия/воспроизведение:** schedule с terminal status.
- **Обоснование severity:** `Medium` — неконсистентный due index.
- **Исправление:** отвергать terminal или не индексировать.
- **Regression tests:** все терминальные статусы.
- **Критерии приёмки:** в due index только Scheduled/Running.
- **Доказательство:** нет (`OPEN`).

#### M-S-16 · Устаревшее pending-событие блокирует save; API отмены нет

- **Audit ref:** Minor/Simulation #16 · **Location:** `crates/simulation/src/population.rs:810-850, 915-1035` · **Severity:** Medium · **Phase:** 3 (TASK-099; retention TASK-100)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** `validate_population` проверяет pending payload против world; устаревшее событие остаётся и блокирует save, отменить его нечем.
- **Первопричина:** нет lifecycle для устаревших pending events.
- **Инвариант:** отсутствие отмены устаревших событий; save не блокируется навсегда.
- **Последствия/воспроизведение:** изменить субъект после enqueue; save падает.
- **Обоснование severity:** `Medium` — блокировка persistence.
- **Исправление:** cancel/supersede API с диагностикой и terminal disposition.
- **Regression tests:** stale event отменяется; save проходит; audit trail.
- **Критерии приёмки:** устаревшее событие не блокирует бессрочно.
- **Доказательство:** нет (`OPEN`).

### 2.3 Navigation

#### M-N-01 · Replan-бюджет не сбрасывается после исчерпания

- **Audit ref:** Minor/Navigation #1 · **Location:** `crates/navigation/src/movement.rs:100-180` (`replan_attempts`) · **Severity:** Medium · **Phase:** 5 (TASK-101)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** после `MAX_REPLAN_ATTEMPTS` счётчик остаётся максимальным; новый запрос снова упирается в исчерпание.
- **Первопричина:** budget хранится в таблице без reset/expiry.
- **Инвариант:** прерванный маршрут не блокирует участника навсегда; retry имеет определённую семантику.
- **Последствия/воспроизведение:** исчерпать replans, освободить Sim, начать новый маршрут.
- **Обоснование severity:** `Medium` — повторная блокировка при новом запросе.
- **Исправление:** сбрасывать при release/new request или привязать к generation.
- **Regression tests:** exhaustion → release → new route.
- **Критерии приёмки:** новый запрос получает полный budget.
- **Доказательство:** нет (`OPEN`).

#### M-N-02 · A* раскрывает stale open entries

- **Audit ref:** Minor/Navigation #2 · **Location:** `crates/navigation/src/reservations.rs:45-95` · **Severity:** Low · **Phase:** 5 (TASK-101)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** при извлечении нет проверки `current.cost > best_cost[cell]`; expansion bound расходуется впустую.
- **Первопричина:** отсутствует stale-entry skip.
- **Инвариант:** bounded search.
- **Последствия/воспроизведение:** граф с несколькими путями к клетке.
- **Обоснование severity:** `Low` — производительность/качество bound.
- **Исправление:** skip stale entries.
- **Regression tests:** expanded_nodes до/после.
- **Критерии приёмки:** bound расходуется на реальные раскрытия.
- **Доказательство:** нет (`OPEN`).

#### M-N-03 · `reverse_costs` не ограничен (полный Dijkstra)

- **Audit ref:** Minor/Navigation #3 · **Location:** `crates/navigation/src/reservations.rs:106-137` · **Severity:** Low · **Phase:** 5 (TASK-101; complexity review TASK-103)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** эвристика строит полный reverse-граф O(V·E) на каждый запрос.
- **Первопричина:** нет bound/caching.
- **Инвариант:** контролируемая algorithmic complexity.
- **Последствия/воспроизведение:** большой DistrictLayout; измерить.
- **Обоснование severity:** `Low` до production-scale измерения.
- **Исправление:** bound, cache по topology epoch или упрощённая эвристика.
- **Regression tests:** benchmark, корректность маршрута.
- **Критерии приёмки:** стоимость ограничена и измерена.
- **Доказательство:** нет (`OPEN`).

#### M-N-04 · Saturating `u32`-стоимость, переполнение tick-арифметики, `max(1)` vs raw cost

- **Audit ref:** Minor/Navigation #4 · **Location:** `crates/navigation/src/reservations.rs:83-167, 290-305`; `macro_routes.rs:350-369` · **Severity:** Low · **Phase:** 5 (TASK-101)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** стоимость сатурируется, `reservation_tick.0 + ...`/`arrival_tick.0 + ...` могут переполниться, `traversal_ticks.max(1)` расходится с raw cost.
- **Первопричина:** смешаны cost и duration; unchecked addition.
- **Инвариант:** checked arithmetic; единицы измерения согласованы.
- **Последствия/воспроизведение:** экстремальные traversal ticks/начальный tick.
- **Обоснование severity:** `Low` из-за экстремальных значений.
- **Исправление:** checked/saturating tick arithmetic с typed failure; единая duration-функция.
- **Regression tests:** boundary values.
- **Критерии приёмки:** нет wrap/panic, cost и duration согласованы.
- **Доказательство:** нет (`OPEN`).

#### M-N-05 · Occupancy только на тик прибытия; origin не резервируется; нет `PortalId` в `MovementState`

- **Audit ref:** Minor/Navigation #5 · **Location:** `crates/navigation/src/reservations.rs:297-314`; `movement.rs:84-97` · **Severity:** Medium · **Phase:** 5 (TASK-101)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** стоящие Sims и origin не резервируются; при параллельных порталах возможна ложная инвалидация, потому что portal ищется по from/to.
- **Первопричина:** модель резервирования неполна.
- **Инвариант:** один владелец ресурса; корректная occupancy.
- **Последствия/воспроизведение:** два параллельных портала между теми же клетками.
- **Обоснование severity:** `Medium` — ложные конфликты/пропуск конфликтов.
- **Исправление:** хранить PortalId в MovementState; резервировать стоянку/origin; явная occupancy-модель.
- **Regression tests:** parallel portals; standing Sims.
- **Критерии приёмки:** нет ложной инвалидации и незарезервированной occupancy.
- **Доказательство:** нет (`OPEN`).

#### M-N-06 · Legacy `MacroMovement` не валидирует план/топологию/время, не резервирует links, обновляет только `sim_lots`

- **Audit ref:** Minor/Navigation #6 · **Location:** `crates/navigation/src/macro_routes.rs:421-440` · **Severity:** Medium · **Phase:** 5 (TASK-101; пересечение I-19)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** advance не проверяет план/топологию/время, не резервирует links и меняет только lot.
- **Первопричина:** legacy API сохранён без инвариантов нового пути.
- **Инвариант:** все movement entrypoints соблюдают единый набор инвариантов.
- **Последствия/воспроизведение:** вызвать legacy advance на невалидном плане.
- **Обоснование severity:** `Medium` как отдельный API-дефект (позиция учтена в I-19).
- **Исправление:** удалить/обернуть legacy API над валидированным `MacroRouteProgress`.
- **Regression tests:** invalid plan, time, topology, position.
- **Критерии приёмки:** legacy путь либо удалён, либо делегирует каноническому.
- **Доказательство:** нет (`OPEN`).

#### M-N-07 · `MacroRouteLease::start_movement` принимает невалидированный публичный план

- **Audit ref:** Minor/Navigation #7 · **Location:** `crates/navigation/src/macro_routes.rs:388-420` · **Severity:** Medium · **Phase:** 5 (TASK-101)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** проверяются только пустота/длина/regions; топология, lots, positions не валидируются.
- **Первопричина:** публичный API доверяет плану.
- **Инвариант:** явные контракты; все entrypoints валидируют.
- **Последствия/воспроизведение:** подсунуть план с несогласованными lots/links.
- **Обоснование severity:** `Medium` — некорректный runtime-маршрут.
- **Исправление:** канонический `validate_macro_plan` до старта.
- **Regression tests:** каждый вид невалидного плана.
- **Критерии приёмки:** невалидный план отвергается без мутации.
- **Доказательство:** нет (`OPEN`).

#### M-N-08 · Приоритет `(tick, sim_id, sequence)` делает `request_sequence` бесполезным между Sims

- **Audit ref:** Minor/Navigation #8 · **Location:** `crates/navigation/src/reservations.rs:315-350` · **Severity:** Low · **Phase:** 5 (TASK-101)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** sim_id доминирует над sequence.
- **Первопричина:** порядок tuple не отражает намерение.
- **Инвариант:** приоритет определён явно.
- **Последствия/воспроизведение:** два Sims с разными sequence.
- **Обоснование severity:** `Low` — fairness/семантика.
- **Исправление:** согласовать tuple с документированной политикой или убрать поле.
- **Regression tests:** приоритетные сценарии.
- **Критерии приёмки:** политика приоритета проверяема.
- **Доказательство:** нет (`OPEN`).

### 2.4 World

#### M-W-01 · `Loading`/`Evicting` могут застрять и быть недоступны после restore

- **Audit ref:** Minor/World #1 · **Location:** `crates/world/src/lib.rs:225-300` · **Severity:** Medium · **Phase:** 5 (TASK-101)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** acquire на `Loading` возвращает `Ok`, не завершая загрузку; `begin_load` требует `Requested`; `Evicting` отвергается.
- **Первопричина:** переходы не имеют complete/cancel для восстановленных промежуточных состояний.
- **Инвариант:** runtime-only ресурсы не восстанавливаются без владельца; region lifecycle детерминирован.
- **Последствия/воспроизведение:** restore с `Loading`/`Evicting`, затем acquire.
- **Обоснование severity:** `Medium` — регион недоступен до ручного вмешательства.
- **Исправление:** нормализация при restore и явные retryable transitions.
- **Regression tests:** restore в каждом статусе.
- **Критерии приёмки:** любой статус после restore имеет определённый переход к `Loaded`/`Unloaded`.
- **Доказательство:** нет (`OPEN`).

#### M-W-02 · `release_interest` без владельца и saturating; двойной release «крадёт» lease

- **Audit ref:** Minor/World #2 · **Location:** `crates/world/src/lib.rs:306-312` · **Severity:** Medium · **Phase:** 5 (TASK-101)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** нет owner-проверки; saturating_sub скрывает двойной release, искажая LRU/лимит.
- **Первопричина:** lease — счётчик без идентичности.
- **Инвариант:** один владелец не освобождает чужой ресурс; повторный release не вредит.
- **Последствия/воспроизведение:** release дважды для одного interest.
- **Обоснование severity:** `Medium` — тихое искажение бюджета.
- **Исправление:** owner tokens/generation IDs и typed error на mismatch/underflow.
- **Regression tests:** double release, wrong owner, valid release.
- **Критерии приёмки:** освобождение только своим владельцем; повторный release диагностируется и не вредит.
- **Доказательство:** нет (`OPEN`).

#### M-W-03 · `evict_unused` best-effort O(n²); при `loaded_count == budget` не освобождает место

- **Audit ref:** Minor/World #3 · **Location:** `crates/world/src/lib.rs:339-361` · **Severity:** Medium · **Phase:** 5 (TASK-101)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** `while loaded_count() > budget`, удаление из `Vec` через `remove(0)`; при равенстве budget eviction не запускается, новый регион не загрузить.
- **Первопричина:** условие и структура данных.
- **Инвариант:** streaming budget управляем.
- **Последствия/воспроизведение:** заполнить бюджет, запросить новый регион.
- **Обоснование severity:** `Medium` — блокировка загрузки, O(n²) на больших картах.
- **Исправление:** eviction перед acquire при равенстве; heap/BTreeSet вместо Vec.
- **Regression tests:** budget-full acquire, many candidates.
- **Критерии приёмки:** новый регион загружается, стоимость ограничена.
- **Доказательство:** нет (`OPEN`).

#### M-W-04 · Entries регионов никогда не удаляются

- **Audit ref:** Minor/World #4 · **Location:** `crates/world/src/lib.rs:185-191, 324-338` · **Severity:** Low · **Phase:** 5 (TASK-101; boundedness TASK-100)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** `complete_eviction` ставит `Unloaded`, но запись остаётся навсегда.
- **Первопричина:** map чистится только логически.
- **Инвариант:** контролируемое потребление памяти.
- **Последствия/воспроизведение:** многократная загрузка/эвикция разных регионов.
- **Обоснование severity:** `Low` при ограниченном DistrictLayout.
- **Исправление:** удалять записи с нулевым lease и `Unloaded` либо документировать bounded by layout.
- **Regression tests:** repeat load/evict.
- **Критерии приёмки:** размер map ограничен топологией или уменьшается.
- **Доказательство:** нет (`OPEN`).

#### M-W-05 · Нет topology-валидации

- **Audit ref:** Minor/World #5 · **Location:** `crates/world/src/lib.rs:126-162` · **Severity:** Medium · **Phase:** 5 (TASK-101; persistence aspect M-P-07)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** `DistrictLayout` не имеет владельца валидации.
- **Первопричина:** проверка реализована в app fixture.
- **Инвариант:** topology validation на границе владельца.
- **Последствия/воспроизведение:** несогласованный layout попадает в world.
- **Обоснование severity:** `Medium` — runtime-нарушения.
- **Исправление:** world-owned validator и его вызовы.
- **Regression tests:** duplicate/unknown/empty topology.
- **Критерии приёмки:** единый validator используется всеми границами.
- **Доказательство:** нет (`OPEN`).

### 2.5 Autonomy

#### M-A-01 · План проверяет только наличие объекта, не локацию/исполнимость; нет revalidation при исполнении

- **Audit ref:** Minor/Autonomy #1 · **Location:** `crates/autonomy/src/lib.rs:480-545` · **Severity:** Medium · **Phase:** 5 (TASK-101)
- **Confirmation:** `PARTIALLY_CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** `has_food_object`/bed ищутся без привязки к доступной локации; исполнение не перепроверяет план. В текущей модели `WorldObject` вообще не имеет location-поля, поэтому «неверная локация» пока не представима, но revalidation отсутствует.
- **Первопричина:** planner доверяет snapshot, executor не перепроверяет.
- **Инвариант:** план исполним на момент исполнения; policy revalidation.
- **Последствия/воспроизведение:** изменить объект/участника между plan и execute.
- **Обоснование severity:** `Medium` при будущем появлении локаций; сейчас частично латентно.
- **Исправление:** execution-time revalidation capability/participant/object; typed rejection.
- **Regression tests:** stale plan.
- **Критерии приёмки:** stale plan отвергается без мутации.
- **Доказательство:** нет (`OPEN`).

#### M-A-02 · Diagnostic `emotion_pressure` не совпадает с расчётом порогов

- **Audit ref:** Minor/Autonomy #2 · **Location:** `crates/autonomy/src/lib.rs:163-217` · **Severity:** Low · **Phase:** 5 (TASK-101)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** пороги берут `max` по Anger/Fear и игнорируют Joy, а diagnostic суммирует Anger/Fear и вычитает Joy.
- **Первопричина:** две независимые формулы.
- **Инвариант:** диагностика соответствует решению.
- **Последствия/воспроизведение:** эмоции с несколькими инстансами одного kind.
- **Обоснование severity:** `Low` — диагностика вводит в заблуждение.
- **Исправление:** одна общая функция расчёта.
- **Regression tests:** multi-emotion cases.
- **Критерии приёмки:** diagnostic == decision input.
- **Доказательство:** нет (`OPEN`).

### 2.6 Presentation

#### M-PR-01 · `run()` индексирует `world.sims[0]`

- **Audit ref:** Minor/Presentation #1 · **Location:** `crates/presentation/src/lib.rs:296-310` · **Severity:** Low · **Phase:** 6 (TASK-102)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** паника при пустом мире; выбор Sim произволен.
- **Первопричина:** demo-путь предполагает непустой мир.
- **Инвариант:** корректная обработка пустого мира.
- **Последствия/воспроизведение:** запустить `run()` с пустым world.
- **Обоснование severity:** `Low` — demo entrypoint.
- **Исправление:** пустой мир как валидное presentation-состояние.
- **Regression tests:** empty world.
- **Критерии приёмки:** нет паники; UI показывает пустое состояние.
- **Доказательство:** нет (`OPEN`).

#### M-PR-02 · Неограниченное клонирование/форматирование проекции и HUD каждый кадр

- **Audit ref:** Minor/Presentation #2 · **Location:** `crates/presentation/src/lib.rs:581-653, 786-806` · **Severity:** Medium · **Phase:** 6 (TASK-102)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** `project` и `project_sim_inspection` клонируют состояние, HUD форматирует строки каждый кадр даже на паузе; O(entities × snapshot).
- **Первопричина:** нет change detection/dirty flag.
- **Инвариант:** presentation не создаёт неограниченную работу.
- **Последствия/воспроизведение:** большая популяция, пауза; измерить CPU.
- **Обоснование severity:** `Medium` — деградация UI.
- **Исправление:** обновлять только при изменении tick/selection; инкрементальная проекция.
- **Regression tests:** paused workload, entity count.
- **Критерии приёмки:** работа за кадр ограничена и пропорциональна изменениям.
- **Доказательство:** нет (`OPEN`).

#### M-PR-03 · Нет reconciliation сущностей после startup

- **Audit ref:** Minor/Presentation #3 · **Location:** `crates/presentation/src/lib.rs:391-456, 823-838` · **Severity:** Medium · **Phase:** 6 (TASK-102)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** entity spawn только на старте; новые/удалённые Sims/objects не синхронизируются.
- **Первопричина:** отсутствует reconcile.
- **Инвариант:** изменения симуляции отражаются в presentation.
- **Последствия/воспроизведение:** добавить/удалить сущность после старта.
- **Обоснование severity:** `Medium` — устаревшая сцена.
- **Исправление:** reconcile по stable ID.
- **Regression tests:** add/remove/reorder.
- **Критерии приёмки:** сцена соответствует snapshot.
- **Доказательство:** нет (`OPEN`).

#### M-PR-04 · Tab при пустом выборе выбирает второй Sim

- **Audit ref:** Minor/Presentation #4 · **Location:** `crates/presentation/src/lib.rs:505-511` · **Severity:** Low · **Phase:** 6 (TASK-102)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** `unwrap_or(0)` + `(index+1)%len` выбирает элемент 1.
- **Первопричина:** отсутствие отдельной ветки None.
- **Инвариант:** корректный выбор Sim.
- **Последствия/воспроизведение:** Tab без выбора.
- **Обоснование severity:** `Low` — UX-несогласованность.
- **Исправление:** None → первый элемент.
- **Regression tests:** empty selection.
- **Критерии приёмки:** Tab цикличен и предсказуем.
- **Доказательство:** нет (`OPEN`).

#### M-PR-05 · Camera refit только при смене viewport; дублируются константы панелей

- **Audit ref:** Minor/Presentation #5 · **Location:** `crates/presentation/src/lib.rs:684-763` · **Severity:** Low · **Phase:** 6 (TASK-102)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** scene bounds меняются, а framing кэшируется по viewport; `352.0`, `12.0`, `0.96`, `400.0`, `48.0` дублируются.
- **Первопричина:** кэш не учитывает bounds; константы разбросаны.
- **Инвариант:** согласованность viewport и UI constants.
- **Последствия/воспроизведение:** изменить сцену без resize.
- **Обоснование severity:** `Low` — визуальная неточность.
- **Исправление:** ключ кэша (viewport, bounds) и единые константы.
- **Regression tests:** bounds change, resize.
- **Критерии приёмки:** камера соответствует сцене, константы едины.
- **Доказательство:** нет (`OPEN`).

#### M-PR-06 · Неиспользуемый `tracing` в presentation

- **Audit ref:** Minor/Presentation #6 · **Location:** `crates/presentation/Cargo.toml:12` · **Severity:** Low · **Phase:** 7 (TASK-103)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** зависимость объявлена, но не используется.
- **Первопричина:** остаточная зависимость.
- **Инвариант:** не добавлять/держать зависимости без необходимости.
- **Последствия/воспроизведение:** grep использования.
- **Обоснование severity:** `Low` — supply-chain/сборочная стоимость.
- **Исправление:** удалить после проверки всех targets/features.
- **Regression tests:** cargo check workspace.
- **Критерии приёмки:** зависимость удалена без поломки сборки.
- **Доказательство:** нет (`OPEN`).

### 2.7 Asset adapter

#### M-AA-01 · Нет проверки glTF-версии; неверные типы → 0; полный `Value` из 8 MB

- **Audit ref:** Minor/Asset adapter #1 · **Location:** `crates/asset-adapter/src/lib.rs:35-67` · **Severity:** Low · **Phase:** 7 (TASK-103)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** любая строка version принимается; `array_len` возвращает 0 для неверного типа; документ полностью материализуется в `Value`.
- **Первопричина:** loose JSON inspection.
- **Инвариант:** asset parsing диагностирует неверные входы; bounded потребление.
- **Последствия/воспроизведение:** glTF 1.0/1.1, `meshes: "x"`, 8 MB документ.
- **Обоснование severity:** `Low` — metadata-only boundary, но контракт неявный.
- **Исправление:** поддерживаемые версии, typed errors для неверных полей, потоковый/bounded разбор или меньший лимит.
- **Regression tests:** versions, wrong types, size boundary.
- **Критерии приёмки:** неподдерживаемое отвергается typed error, пик памяти измерен.
- **Доказательство:** нет (`OPEN`).

### 2.8 App

#### M-APP-01 · Eviction attempts-map берёт минимальный ключ, а не самый старый

- **Audit ref:** Minor/App #1 · **Location:** `crates/app/src/interaction.rs:575-590` · **Severity:** Low · **Phase:** 5 (TASK-101)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** `BTreeMap::keys().next()` удаляет минимальный pair, а не давно использованный.
- **Первопричина:** нет timestamp/LRU.
- **Инвариант:** bounded retry state сохраняет релевантную историю.
- **Последствия/воспроизведение:** переполнить attempts разными парами.
- **Обоснование severity:** `Low` — качество retry-политики.
- **Исправление:** хранить tick/sequence и удалять самый старый.
- **Regression tests:** eviction order.
- **Критерии приёмки:** удаляется самая старая запись.
- **Доказательство:** нет (`OPEN`).

#### M-APP-02 · Отсутствие actor классифицируется как `SocialNeedSatisfied`

- **Audit ref:** Minor/App #2 · **Location:** `crates/app/src/interaction.rs:255-280` · **Severity:** Low · **Phase:** 5 (TASK-101)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** `is_none_or` трактует отсутствие Sim как удовлетворённость.
- **Первопричина:** сверхширокий predicate.
- **Инвариант:** typed failure отражает причину.
- **Последствия/воспроизведение:** удалить actor во время interaction.
- **Обоснование severity:** `Low` — неверная диагностика.
- **Исправление:** отдельный `MissingActor`.
- **Regression tests:** actor removed.
- **Критерии приёмки:** причина различается.
- **Доказательство:** нет (`OPEN`).

#### M-APP-03 · `last_interaction?` прерывает scan пар; `MAX_PAIRS` маскируется под отсутствие пары

- **Audit ref:** Minor/App #3 · **Location:** `crates/app/src/household_policy.rs:110-140` · **Severity:** Low · **Phase:** 5 (TASK-101)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** отсутствие tick у одного отношения завершает весь поиск; превышение лимита возвращает `None` как «нет пары».
- **Первопричина:** `?` и общий `None` для разных исходов.
- **Инвариант:** диагностируемые отказы.
- **Последствия/воспроизведение:** пара без last_interaction; много пар.
- **Обоснование severity:** `Low` — скрытая причина, но без порчи состояния.
- **Исправление:** `continue` и typed outcome.
- **Regression tests:** missing tick, limit exceeded.
- **Критерии приёмки:** причины различаются.
- **Доказательство:** нет (`OPEN`).

#### M-APP-04 · Pending interaction накручивает `failed` для всех следующих пар

- **Audit ref:** Minor/App #4 · **Location:** `crates/app/src/relationship_policy.rs:545-660` · **Severity:** Low · **Phase:** 5 (TASK-101)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** после `Ok(None)` координатор остаётся active; последующие start получают отказ и учитываются как failed.
- **Первопричина:** цикл не останавливается на pending.
- **Инвариант:** счётчики отражают реальные исходы.
- **Последствия/воспроизведение:** pending на первой паре, много следующих.
- **Обоснование severity:** `Low` — искажённые метрики.
- **Исправление:** break на pending или отдельный счётчик busy.
- **Regression tests:** pending затем пары.
- **Критерии приёмки:** failed не завышается.
- **Доказательство:** нет (`OPEN`).

#### M-APP-05 · `report.failure` не сбрасывается; `actor_arrived_lot` перезаписывается origin-лотом при rollback

- **Audit ref:** Minor/App #5 · **Location:** `crates/app/src/remote_social.rs:196-260, 291-310` · **Severity:** Medium · **Phase:** 1 (TASK-097)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** ошибка одного target сохраняется при последующем успехе; после rollback отчёт показывает origin как «прибыл».
- **Первопричина:** общий mutable report и порядок присваивания.
- **Инвариант:** report-поля вычисляются из фактического результата.
- **Последствия/воспроизведение:** сначала no-route target, затем успех; rollback после движения.
- **Обоснование severity:** `Medium` — недостоверная диагностика acceptance.
- **Исправление:** сбрасывать failure на успехе; фиксировать arrival до rollback отдельным полем.
- **Regression tests:** failure→success; rollback telemetry.
- **Критерии приёмки:** отчёт однозначен.
- **Доказательство:** нет (`OPEN`).

#### M-APP-06a · `semantic_context_equal` очищает канонические поля

- **Audit ref:** Minor/App #6 (comparison) · **Location:** `crates/app/src/demographic_characterization.rs:564-579` · **Severity:** High · **Phase:** 1 (TASK-097)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** сравнение исключает `applied_interactions`, `applied_interaction_order`, `due_activities`, `background_events`.
- **Первопричина:** очистка вместо семантического объяснения исключения.
- **Инвариант:** сравнение охватывает полное каноническое состояние; исключение требует документированного архитектурного основания.
- **Последствия/воспроизведение:** намеренно разойтись в этих полях; сравнение проходит.
- **Обоснование severity:** `High` в контексте acceptance evidence.
- **Исправление:** сравнивать canonically; если поле транзиентно — нормализовать явно и документировать, с negative control.
- **Regression tests:** negative control на каждом исключённом поле.
- **Критерии приёмки:** каждое исключение обосновано и защищено тестом.
- **Доказательство:** нет (`OPEN`).

#### M-APP-06b · При `checkpoints == 1` restore не выполняется, но `continuation_equal: true` захардкожен

- **Audit ref:** Minor/App #6 (continuation) · **Location:** `crates/app/src/demographic_characterization.rs:772-776, 971-1010, 1281` · **Severity:** High · **Phase:** 1 (TASK-097)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** `split_checkpoint = checkpoints / 2 = 0`, цикл начинается с 1; restore недостижим, а поле true.
- **Первопричина:** граничный случай не учтён, отчёт не вычисляется.
- **Инвариант:** report-поля вычисляются из фактического исполнения.
- **Последствия/воспроизведение:** manifest с одним checkpoint.
- **Обоснование severity:** `High` как ложное evidence.
- **Исправление:** корректный split index либо `continuation_equal: false/not_applicable`.
- **Regression tests:** checkpoints=1.
- **Критерии приёмки:** нет невыполненной проверки со статусом true.
- **Доказательство:** нет (`OPEN`).

#### M-APP-07 · Seed-дубликаты проверяются только соседние

- **Audit ref:** Minor/App #7 · **Location:** `crates/app/src/demographic_characterization.rs:1835`; `integrated_society.rs:462` · **Severity:** Low · **Phase:** 1 (TASK-097)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** `windows(2)` ловит только соседние дубликаты.
- **Первопричина:** неполная проверка уникальности.
- **Инвариант:** воспроизводимость тестовых сценариев.
- **Последствия/воспроизведение:** seeds `[1,2,1]`.
- **Обоснование severity:** `Low` — лишний прогон, но не ложный PASS сам по себе.
- **Исправление:** BTreeSet-проверка.
- **Regression tests:** non-adjacent duplicate.
- **Критерии приёмки:** любой дубликат отвергается.
- **Доказательство:** нет (`OPEN`).

#### M-APP-08 · `natural_deaths` считает запросы, а не смерти

- **Audit ref:** Minor/App #8 · **Location:** `crates/app/src/mortality_risk.rs:92-136` · **Severity:** Medium · **Phase:** 1 (TASK-097)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** `natural_deaths += requests`, при этом applied/failed считаются отдельно.
- **Первопричина:** смешаны request и outcome.
- **Инвариант:** измеряемая величина названа точно.
- **Последствия/воспроизведение:** запрос отвергнут, счётчик вырос.
- **Обоснование severity:** `Medium` — недостоверный acceptance-показатель.
- **Исправление:** считать применённые смерти; requests оставить отдельным полем.
- **Regression tests:** rejected request.
- **Критерии приёмки:** поле равно фактическим смертям.
- **Доказательство:** нет (`OPEN`).

#### M-APP-09 · `setup_events_excluded: true` литерал; утверждение о `sims != 500`

- **Audit ref:** Minor/App #9 · **Location:** `crates/app/src/gameplay_balance.rs:145-176` · **Severity:** Low · **Phase:** 1 (TASK-097)
- **Confirmation:** `PARTIALLY_CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** флаг — литерал, не вычисляется из фактического набора событий. Утверждение аудита о том, что `sims != 500` сначала принимается, а позже отвергается с потерей причины, на указанных строках не подтверждено: validator ограничивает `sims` общим максимумом, константы 500 там нет.
- **Первопричина:** report-флаг не выводится; вторая часть требует поиска в другом слое.
- **Инвариант:** report-поля вычисляются из факта.
- **Последствия/воспроизведение:** изменить состав setup events; флаг не изменится.
- **Обоснование severity:** `Low` до подтверждения второй части.
- **Исправление:** вычислять флаг; проверить путь `sims`-ограничения и сохранить причину отказа.
- **Regression tests:** setup/non-setup events; boundary sims.
- **Критерии приёмки:** флаг фактический, причина отказа не теряется.
- **Доказательство:** нет (`OPEN`).

#### M-APP-10 · Story-progression rationale не совпадает с проверкой

- **Audit ref:** Minor/App #10 · **Location**: `crates/app/src/story_progression.rs:100-130` · **Severity:** Low · **Phase:** 1 (TASK-097)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** rationale требует «как минимум два перехода», код проверяет `.any(owner_applied)` (одно событие).
- **Первопричина:** текст и условие разошлись.
- **Инвариант:** классификация соответствует доказательству.
- **Последствия/воспроизведение:** одно событие → `Verified`.
- **Обоснование severity:** `Low` — завышенная классификация.
- **Исправление:** согласовать условие с rationale (≥2 переходов) или исправить rationale.
- **Regression tests:** 0/1/2 events.
- **Критерии приёмки:** текст и проверка эквивалентны.
- **Доказательство:** нет (`OPEN`).

#### M-APP-11a · `generational.rs` индексирует `parents[0..2]`

- **Audit ref:** Minor/App #11 (indexing) · **Location:** `crates/app/src/generational.rs:225-250` · **Severity:** Low · **Phase:** 7 (TASK-103; panic-path review)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** прямой доступ к двум элементам `Vec<SimId>` без проверки длины.
- **Первопричина:** неявное предусловие canonical BirthRequest.
- **Инвариант:** ни один подтверждённый вход не приводит к panic.
- **Последствия/воспроизведение:** pending BirthRequest с <2 parents (если такой может попасть в очередь).
- **Обоснование severity:** `Low`, если population гарантирует ≥2; иначе `Medium`.
- **Исправление:** `get(0)/get(1)` или pattern-match с typed error.
- **Regression tests:** malformed parents.
- **Критерии приёмки:** нет паники.
- **Доказательство:** нет (`OPEN`).

#### M-APP-11b · Continuation сравнивает подмножество полей

- **Audit ref:** Minor/App #11 (continuation) · **Location:** `crates/app/src/generational.rs:81-103` · **Severity:** Medium · **Phase:** 1 (TASK-097)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** `joined_semantic_equal` сравнивает не весь `SimulationContext` (например activities, due_activities, background_events, emotions, applied_interactions, rng, trace отсутствуют).
- **Первопричина:** ручной список полей.
- **Инвариант:** сравнение охватывает полное каноническое состояние.
- **Последствия/воспроизведение:** разойтись в неучтённом поле; continuation true.
- **Обоснование severity:** `Medium` в контексте evidence.
- **Исправление:** сравнить полный snapshot либо явно документировать каждое исключение + negative control.
- **Regression tests:** negative control по исключённым полям.
- **Критерии приёмки:** каждое исключение обосновано.
- **Доказательство:** нет (`OPEN`).

#### M-APP-12 · `generational_concurrency`: прямой `.save.tmp`, overlap не ассертится, temp root от wall-clock

- **Audit ref:** Minor/App #12 · **Location:** `crates/app/src/generational_concurrency.rs:96-160, 186-245, 253-280` · **Severity:** Low · **Phase:** 1 (TASK-097)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** тест пишет stale temp напрямую; исход overlap классифицируется, но не имеет обязательного ожидаемого assertion; путь зависит от времени.
- **Первопричина:** characterization собирает evidence, но не фиксирует ожидание.
- **Инвариант:** воспроизводимость тестовых сценариев; evidence имеет negative control.
- **Последствия/воспроизведение:** повторный запуск в другую наносекунду; overlap может измениться.
- **Обоснование severity:** `Low` для concurrency evidence, но оно не должно считаться гарантией.
- **Исправление:** детерминированный temp root, явные допустимые исходы overlap, assertion.
- **Regression tests:** repeat с одинаковым seed/root.
- **Критерии приёмки:** evidence детерминировано и проверяет ожидаемый исход.
- **Доказательство:** нет (`OPEN`).

#### M-APP-13a · Неизвестные CLI-флаги молча игнорируются

- **Audit ref:** Minor/App #13 (unknown flags) · **Location:** `crates/app/src/bin/headless.rs:741-785` · **Severity:** Low · **Phase:** 7 (TASK-103)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** неизвестный аргумент не диагностируется.
- **Первопричина:** ручной разбор без whitelist.
- **Инвариант:** CLI argument handling явный.
- **Последствия/воспроизведение:** передать опечатку; запустится дефолтный сценарий.
- **Обоснование severity:** `Low` — операторская ошибка.
- **Исправление:** reject unknown args с usage.
- **Regression tests:** unknown/typo.
- **Критерии приёмки:** неизвестный флаг → exit 2.
- **Доказательство:** нет (`OPEN`).

#### M-APP-13b · `--save-load-alpha` берёт следующий аргумент без проверки

- **Audit ref:** Minor/App #13 (argument value) · **Location:** `crates/app/src/bin/headless.rs:744-760` · **Severity:** Low · **Phase:** 7 (TASK-103)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** следующим аргументом может быть другой флаг.
- **Первопричина:** нет проверки значения.
- **Инвариант:** CLI argument handling явный.
- **Последствия/воспроизведение:** `--save-load-alpha --foo`.
- **Обоснование severity:** `Low`.
- **Исправление:** валидировать значение/формат.
- **Regression tests:** missing/flag-like value.
- **Критерии приёмки:** некорректное значение отвергается.
- **Доказательство:** нет (`OPEN`).

#### M-APP-13c · Нет `--help`

- **Audit ref:** Minor/App #13 (help) · **Location:** `crates/app/src/bin/headless.rs` main · **Severity:** Low · **Phase:** 7 (TASK-103)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** отсутствует справка по флагам.
- **Первопричина:** ручной разбор.
- **Инвариант:** CLI понятен и проверяем.
- **Последствия/воспроизведение:** `--help` запускает дефолтный сценарий.
- **Обоснование severity:** `Low`.
- **Исправление:** добавить `--help` с полным списком.
- **Regression tests:** help exit 0.
- **Критерии приёмки:** справка перечисляет все флаги.
- **Доказательство:** нет (`OPEN`).

#### M-APP-13d · Отсутствие/невалидность `REPLATFORM_CONCURRENCY_*` паникует через `expect`

- **Audit ref:** Minor/App #13 (env panic) · **Location:** `crates/app/src/bin/headless.rs:1000-1025` · **Severity:** Low · **Phase:** 7 (TASK-103)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** worker паникует вместо typed diagnostic.
- **Первопричина:** `expect` на внешних env.
- **Инвариант:** ни один подтверждённый вход не приводит к panic.
- **Последствия/воспроизведение:** удалить env.
- **Обоснование severity:** `Low` — служебный worker.
- **Исправление:** typed error и exit code.
- **Regression tests:** missing/invalid env.
- **Критерии приёмки:** нет паники; код возврата определён.
- **Доказательство:** нет (`OPEN`).

#### M-APP-14 · `NavigationOutcome::Completed` пушится безусловно; результат advance игнорируется

- **Audit ref:** Minor/App #14 · **Location:** `crates/app/src/bin/headless.rs:515-565` · **Severity:** Medium · **Phase:** 1 (TASK-097)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** событие Completed добавляется после фиксированного числа шагов, даже если `advance_reserved_movement` вернул `None`/`false`.
- **Первопричина:** цикл считает шаги, а не фактические исходы.
- **Инвариант:** replay transcript отражает фактическое исполнение.
- **Последствия/воспроизведение:** заставить advance завершиться ошибкой.
- **Обоснование severity:** `Medium` — недостоверный replay.
- **Исправление:** пушить исход по фактическому результату; обрабатывать ошибки.
- **Regression tests:** failed/partial/completed.
- **Критерии приёмки:** transcript соответствует runtime.
- **Доказательство:** нет (`OPEN`).

#### M-APP-15 · Repeat-проверка headless не сравнивает `trace_hash`

- **Audit ref:** Minor/App #15 · **Location:** `crates/app/src/bin/headless.rs:1803-1823` · **Severity:** Medium · **Phase:** 1 (TASK-097)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** сравниваются world/context/district/streaming/digest, но не `trace_hash`.
- **Первопричина:** неполный набор полей.
- **Инвариант:** repeat evidence полное.
- **Последствия/воспроизведение:** изменить trace при равном digest.
- **Обоснование severity:** `Medium` — маскировка расхождения trace.
- **Исправление:** добавить сравнение.
- **Regression tests:** negative control trace-only divergence.
- **Критерии приёмки:** trace входит в repeat equality.
- **Доказательство:** нет (`OPEN`).

#### M-APP-16 · Performance thresholds зависят от wall-clock

- **Audit ref:** Minor/App #16 · **Location:** `crates/app/src/bin/performance.rs:315-330`; `crates/app/src/bin/performance/task_084_gate.rs` · **Severity:** Low · **Phase:** 8 (TASK-104)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** elapsed micros измеряется host wall-clock и участвует в threshold gate; возможна флаки-деградация.
- **Первопричина:** отсутствует разделение измеряемой работы и host latency.
- **Инвариант:** performance regression оценивается относительно baseline и не превращается в случайный FAIL.
- **Последствия/воспроизведение:** нагрузка на хост во время gate.
- **Обоснование severity:** `Low` при документированном local-characterization контракте TASK-046.
- **Исправление:** несколько повторов/медиана, явные допуски, отдельные счётчики работы от wall-clock.
- **Regression tests:** repeat stability.
- **Критерии приёмки:** threshold не флакует на неизменном коде и ловит реальную регрессию.
- **Доказательство:** нет (`OPEN`).

## 3. Repository findings

#### REPO-01 · Нет `.gitignore`; `target/` untracked; `.DS_Store` и `.idea/` в Git

- **Audit ref:** Repository #1 · **Location:** корень репозитория · **Severity:** Medium · **Phase:** 7 (TASK-103)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** `target/` (сейчас 5.4 GB локально) не игнорируется, `.DS_Store` отслеживается, `.idea/` в индексе.
- **Первопричина:** отсутствует политика игнорирования.
- **Инвариант:** генерируемые и IDE-артефакты не попадают в Git; пользовательские файлы на диске сохраняются.
- **Последствия/воспроизведение:** `git status` показывает target и .DS_Store.
- **Обоснование severity:** `Medium` — шум и риск случайного коммита.
- **Исправление:** `.gitignore` для target, .DS_Store, IDE; `git rm --cached` только с сохранением файлов на диске; отдельное решение владельца.
- **Regression tests:** `git status --short` чист от генерируемых артефактов.
- **Критерии приёмки:** правила покрывают фактические артефакты; файлы не удалены.
- **Доказательство:** нет (`OPEN`).

#### REPO-02 · Нет README и LICENSE-файлов при заявленной лицензии; нет CI

- **Audit ref:** Repository #2 · **Location:** корень; `Cargo.toml` `license = "MIT OR Apache-2.0"` · **Severity:** Medium · **Phase:** 7 (TASK-103)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** лицензия заявлена в манифесте, но файлов нет; README отсутствует; CI отсутствует.
- **Первопричина:** packaging/documentation не завершены.
- **Инвариант:** заявленная лицензия должна быть проверяема; quality gates доступны локально.
- **Последствия/воспроизведение:** пользователь не видит условий лицензии и инструкции запуска.
- **Обоснование severity:** `Medium` для дистрибуции, не для runtime.
- **Исправление:** README с локальными командами, LICENSE-файлы, соответствующие заявлению. CI не добавлять; документировать локальный quality workflow.
- **Regression tests:** документальная проверка; `cargo metadata` license field.
- **Критерии приёмки:** README/LICENSE существуют и согласованы с манифестом.
- **Доказательство:** нет (`OPEN`).

#### REPO-03 · `bevy` с `default-features = true` при placeholder-сцене

- **Audit ref:** Repository #3 · **Location:** `Cargo.toml` workspace dependencies · **Severity:** Medium · **Phase:** 7 (TASK-103)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** 503 пакета, audio/winit/gltf и системные зависимости; presentation использует ограниченную 2D-сцену.
- **Первопричина:** дефолтный feature set.
- **Инвариант:** не добавлять зависимости/features без доказанной необходимости.
- **Последствия/воспроизведение:** `cargo tree`, размер сборки.
- **Обоснование severity:** `Medium` — build/supply-chain cost.
- **Исправление:** исследовать минимальный feature set, сохранив GUI-возможности; доказать необходимые features.
- **Regression tests:** GUI launch на доступном GPU-хосте; workspace build.
- **Критерии приёмки:** каждый включённый feature обоснован; GUI не сломан.
- **Доказательство:** нет (`OPEN`).

#### REPO-04 · Устаревшая документация

- **Audit ref:** Repository #4 · **Location:** `docs/PROJECT_MAP.md:65`; `docs/dev/roadmap.md:9`; общий размер PROJECT_MAP
- **Severity:** Low · **Phase:** 7 (TASK-103)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** PROJECT_MAP утверждает отсутствие Git metadata (`.git` есть); roadmap держит TASK-001 `in_progress`; PROJECT_MAP разросся в исторический лог.
- **Первопричина:** append-only исторический стиль без поддержки актуальности.
- **Инвариант:** документация соответствует фактической реализации.
- **Последствия/воспроизведение:** чтение документа вводит в заблуждение.
- **Обоснование severity:** `Low` — документация, не runtime.
- **Исправление:** актуализировать утверждения; вынести историю из карты, оставив актуальную карту.
- **Regression tests:** документальная сверка.
- **Критерии приёмки:** карта описывает текущее состояние; roadmap не содержит ложных статусов.
- **Доказательство:** нет (`OPEN`).

#### REPO-05 · Monster-файлы `headless.rs` (1829) и `demographic_characterization.rs` (1856)

- **Audit ref:** Repository #5 · **Location:** `crates/app/src/bin/headless.rs`; `crates/app/src/demographic_characterization.rs` · **Severity:** Medium · **Phase:** 7 (TASK-103)
- **Confirmation:** `CONFIRMED` · **Implementation:** `OPEN`
- **Проблема:** оба файла >1200 строк; исключение задокументировано в TASK-068/072, но декомпозиция отсутствует.
- **Первопричина:** исторический рост CLI/characterization.
- **Инвариант:** module boundaries и отсутствие monster-файлов.
- **Последствия/воспроизведение:** измерение `wc -l`; сложность review.
- **Обоснование severity:** `Medium` для поддерживаемости.
- **Исправление:** behavior-preserving декомпозиция по ownership; отдельная задача/этап.
- **Regression tests:** существующие suites до/после.
- **Критерии приёмки:** файлы <1200 строк или документированное исключение с причиной и планом.
- **Доказательство:** нет (`OPEN`).

#### REPO-06 · Добавить `#![forbid(unsafe_code)]` в собственные крейты

- **Audit ref:** Repository recommendation · **Location:** все собственные crate roots · **Severity:** Recommendation · **Phase:** 7 (TASK-103)
- **Confirmation:** `CONFIRMED` (отсутствует) · **Implementation:** `OPEN`
- **Проблема:** `unsafe` сейчас отсутствует, но контракт не закреплён атрибутом.
- **Первопричина:** нет crate-level политики.
- **Инвариант:** отсутствие `unsafe` в собственном коде.
- **Последствия/воспроизведение:** будущий `unsafe` не будет отвергнут компилятором.
- **Обоснование severity:** `Recommendation` — превентивная мера.
- **Исправление:** добавить `#![forbid(unsafe_code)]` во все собственные крейты, если это соответствует внешним зависимостям.
- **Regression tests:** workspace build.
- **Критерии приёмки:** атрибут присутствует и сборка зелёная.
- **Доказательство:** нет (`OPEN`).

## 4. Фазовый индекс

| Phase | Task | Findings (primary) | Всего |
| --- | --- | --- | --- |
| 0 | TASK-096 | Baseline/reproduction всех записей; новых дефектов не фиксирует | 0 |
| 1 | TASK-097 | I-14, I-15, I-16, I-17, M-APP-05, M-APP-06a, M-APP-06b, M-APP-07, M-APP-08, M-APP-09, M-APP-10, M-APP-11b, M-APP-12, M-APP-14, M-APP-15 | 15 |
| 2 | TASK-098 | I-1, I-2, I-12, M-P-01..M-P-07, M-P-09..M-P-12, M-S-06 | 15 |
| 3 | TASK-099 | I-3, I-4, I-5a, I-5b, I-6, I-7, M-S-01..M-S-05, M-S-07a..M-S-08, M-S-10, M-S-11, M-S-12, M-S-13, M-S-15, M-S-16 | 23 |
| 4 | TASK-100 | I-8, инвентаризация всех накопительных структур; boundedness review для M-S-12/13/16, M-W-04 | 1 |
| 5 | TASK-101 | I-9, I-10, I-11, I-18, I-19, M-N-01..M-N-08, M-W-01..M-W-05, M-A-01, M-A-02, M-APP-01..M-APP-04 | 24 |
| 6 | TASK-102 | I-13, M-PR-01..M-PR-05 | 6 |
| 7 | TASK-103 | REPO-01..REPO-06, D-01 (derived), M-P-08, M-PR-06, M-AA-01, M-S-09, M-S-14, M-APP-11a, M-APP-13a..M-APP-13d | 16 (+D-01) |
| 8 | TASK-104 | M-APP-16, integrated qualification всех исправлений | 1 |
| 9 | TASK-105 | Независимый повторный аудит; новых findings не назначает | 0 |

## 5. Сводка статусов

- **Important:** 20 записей из 19 audit items. `CONFIRMED` — 19, `PARTIALLY_CONFIRMED` — 1 (I-2).
- **Minor:** 75 записей. `CONFIRMED` — 70, `PARTIALLY_CONFIRMED` — 5 (M-S-07b, M-S-07e, M-S-08, M-A-01, M-APP-09).
- **Repository:** 6 записей, все `CONFIRMED` (REPO-06 — recommendation-level отсутствие атрибута).
- **NOT_REPRODUCED / ALREADY_FIXED / REQUIRES_INVESTIGATION:** 0. Причина: аудит выполнен на текущем HEAD, а спорные runtime-зависимые утверждения отмечены `PARTIALLY_CONFIRMED` вместо преждевременного закрытия.
- **Implementation status:** все 101 записей `OPEN`. Ни одна не исправлена и не верифицирована в этом запуске.

## 6. Правило обновления

- Phase 0 (TASK-096) переякоривает строки и подтверждает/меняет статусы evidence.
- Каждая фаза обновляет только свои записи и прикладывает evidence report.
- `VERIFIED` ставится только с regression test, negative control и ссылкой на evidence.
- При появлении нового дефекта создаётся новая запись, а не переписывается историческая.

