# Gameplay Phase Architecture: Playable Life Cycle & Autonomous Society

- **Status:** proposed (spec ожидает подтверждения владельца)
- **Date:** 2026-12-21
- **Program task:** [TASK-118](dev/tasks/TASK-118.md)
- **Milestone tasks:** TASK-125, TASK-127, TASK-129, TASK-133, TASK-137, TASK-138, TASK-141, TASK-142
- **Предыдущие фазы:** TASK-001..117 (spine, simulation depth, autonomous society, beta qualification)

## 1. Цель фазы

Перевести проект с инженерной зрелости симуляции на **играбельный жизненный цикл**:
игрок создаёт персонажа и домохозяйство, живёт обычный день, наблюдает автономную
жизнь соседей, формирует отношения и семью, растит детей, переживает смерть и
продолжает игру следующим поколением. Общество должно жить без вмешательства
игрока, а не только внутри opt-in harness'ов.

Фаза не переписывает существующих канонических владельцев. Она добавляет
недостающий игровой слой, расширяет контент потребностей, стадий, отношений и
экономики и подключает уже реализованные механики к основному playable runtime.

## 2. Метод и границы

- Code-first: текущее состояние взято из кода и тестов, а не из старых документов.
- Каждая задача фазы — вертикальный срез: simulation + autonomy + persistence +
  navigation + presentation, если это нужно для наблюдаемого результата.
- Механика не считается завершённой, если она существует только в headless
  harness, тестовой фикстуре или отдельном отчёте.
- Существующие public/serde/runtime-контракты сохраняются; изменения данных
  делаются additive или через явную миграцию.
- Детерминизм, bounded resources и canonical owners не ослабляются.
- GUI acceptance и beta qualification остаются отдельными направлениями
  (TASK-115/TASK-117), а не критерием каждой задачи.
- Никакой production-код не меняется на этапе планирования (TASK-118).

## 3. Текущее состояние (as-is)

### 3.1 Сводка

| Область | Состояние | Граница |
| --- | --- | --- |
| Simulation spine | реализовано и интегрировано | fixed tick 20 Hz, scheduler phases, deterministic RNG, bounded trace, activity levels |
| Needs/motives | частично | только `hunger` и `social_need`; `Motive` ленивый; фаза `Motives` не имеет зарегистрированных систем |
| Autonomy | частично | фиксированная лестница приоритетов; GOAP только для еды; отдых захардкожен; social только `Greet` |
| Daily routine | частично | `DailyPhase` вычисляется и попадает в решения, включая return-home, но не задаёт расписание и не гейтит действия по времени суток |
| Lifecycle | частично | только `Newborn`, `Adult`, `Elder`; aging opt-in; mortality opt-in |
| Social | частично | 6 interaction kinds определены, coordinator диспатчит `Greet`/`Insult`; романтики/брака/партнёрства нет |
| Household/family | частично | split/join/move, genealogy; merge и передача наследства отсутствуют |
| Work/economy | частично | расписания, зарплаты, счёт домохозяйства; career policy default-disabled; рынка и покупок нет |
| Population/society | частично | полный bounded ledger и birth/mortality policies, но все стадии default-disabled |
| Presentation | частично | Bevy 2D strip, HUD, time/selection; GUI продвигает только Time/Actions |
| Player loop | частично | TASK-082/091/093 дали select/queue/cancel/speed и story feedback; отсутствуют character creation, household setup/move-in, save/load UI, family/finance/city panels, autonomy в GUI |
| Session runtime | отсутствует | нет единого `GameSession`; default headless — scripted demo, GUI-фикстура отдельная |
| Persistence | интегрировано для full save | compacted теряет transients; coordinator/reservations не сохраняются; archival separation proposed (ADR-001) |

### 3.2 Что действительно работает

- `WorldState` + `SimulationContext` + `Scheduler` исполняют детерминированные фазы;
  `Actions` и `Background` системы реально продвигают очереди, работу, population и
  activity levels (`crates/simulation/src/{scheduler,actions,activity,work,population}.rs`).
- Навигация полноценна: house-level A*, reservations, macro routes, leases,
  bounded replans (`crates/navigation/src/**`).
- Persistence сохраняет всё доменное состояние, включая needs, relationships,
  lifecycle, genealogy, work, economy, population и policy configs
  (`crates/persistence/src/{save,compacted,storage}.rs`).
- Autonomous policy pipeline существует для Birth, Mortality, Household, Career,
  Relationship и Estate (`crates/simulation/src/policy.rs`), но по умолчанию
  `enabled_stages` пуст.
- `integrated_society` (TASK-058) даёт bounded integrated characterization
  общества в opt-in сценарии; его запись явно оставляет remote arrival,
  cross-household cohabitation, Birth и N+1 deferred. `integrated_alpha_day`
  (TASK-083) доказывает полный alpha-день; `autonomous_century` и
  `demographic_characterization` дают многолетние прогоны в bounded fixture.

### 3.3 Что отсутствует или не подключено

- **Играбельный GUI-loop.** `crates/presentation/src/lib.rs` регистрирует только
  `Time` и `Actions` фазы. Autonomy, movement, population, work, streaming не
  продвигаются. В shipped alpha fixture нет объектов (`Fridge`/`Bed`), поэтому
  кнопки `Queue Eat`/`Queue Sleep` в GUI всегда отклоняются.
- **Мульти-потребностная модель.** `Sim` содержит ровно два motive
  (`crates/simulation/src/types.rs`); `WorldObjectKind` содержит только `Fridge` и
  `Bed` (`crates/world/src/lib.rs`). `Sleep` не восстанавливает ни одной потребности.
- **Распорядок дня.** `DailyPhase` вычисляется и попадает в `DailyDecision`
  (включая return-home), но не задаёт расписание потребностей/работы и не гейтит
  действия по времени суток.
- **Детство и подростковый возраст.** `LifeStage` — только Newborn/Adult/Elder.
- **Романтика, партнёрство, брак.** Поиск по `crates/` не находит соответствующих
  понятий; family formation = positive-pair `HouseholdJoin` без учёта родства.
- **Генетика/наследование черт.** Новорождённый создаётся без traits.
- **Передача наследства.** `EstateDisposition` только сохраняет активы за
  домохозяйством; cross-household heir transfer отсутствует.
- **Рынок, покупки, прогрессия карьеры.** `acquire_object`/`transfer_object` не
  имеют runtime-потребителя; уровней карьеры и каталога покупок нет.
- **Единый playable runtime.** Default headless scenario — scripted demo с прямым
  seed'ингом мотивов, объектов, traits, отношений и позиций
  (`crates/app/src/bin/headless/default_scenario.rs`).

### 3.4 Вывод

Симуляция уже умеет жить; игра ещё не умеет в это играть. Приоритет фазы —
не новые движковые механизмы сами по себе, а их сведение в один playable session,
расширение контента жизни и доказательство естественных цепочек.

## 4. Целевой опыт и модель игрока

### 4.1 Опыт

1. Игрок создаёт персонажа, выбирает домохозяйство и вселяется в дом.
2. Игрок управляет временем и очередью действий, но персонаж способен жить сам.
3. Соседние домохозяйства живут в фоне: работают, встречаются, создают семьи,
   рождаются и умирают.
4. Игрок видит потребности, отношения, семью, финансы и события в UI.
5. Семья растёт, ребёнок взрослеет, домохозяйство разделяется.
6. После смерти управляемого персонажа игрок продолжает следующим поколением.
7. Город остаётся демографически и экономически устойчивым на длинном горизонте.
8. Прогресс сохраняется, выходит и продолжается без потери семантики.

### 4.2 Модель игрока (agency)

Фаза обязана дать не только наблюдение. В каждом milestone есть хотя бы одно
решение игрока с отложенным последствием и обратной связью:

| Milestone | Решение игрока |
| --- | --- |
| M1 | вмешаться в очередь/отменить действие или оставить автономию |
| M2 | выбрать карьеру и приоритет покупок |
| M3 | переключить управляемое домохозяйство и одобрить переезд |
| M4 | одобрить/отклонить совместное проживание |
| M5 | приоритет воспитания (карьера/ребёнок/досуг) |
| M6 | сохранить/продолжить и выбрать темп жизни |
| M7 | выбрать наследника и продолжить поколение |
| M8 | переключить управляемое домохозяйство между поколениями |

Игра остаётся sandbox с мягкими целями; отдельного win/lose состояния нет.
Автономность общества проверяется отдельно от решений игрока: M8 требует, чтобы
общество продолжало жить без вмешательства, но не запрещает игроку переключать
фокус. Точная глубина решений — продуктовый вопрос (раздел 14).

### 4.3 Что считается «playable»

- Игрок запускает основной GUI-binary и проходит заявленный сценарий без CLI.
- Все обязательные механики milestone исполняются тем же `GameSession`, что и в
  headless-проверке.
- GUI даёт достаточно обратной связи, чтобы понять причину событий.
- Save/load доступны игроку с M2.

## 5. Архитектура

### 5.1 Владение слоями

```text
replatform-app
└── GameSession (новый orchestration owner)
    ├── SessionState = WorldState + SimulationContext + DistrictLayout + StreamingState
    ├── TransientRuntime = ReservationTable + InteractionCoordinator + macro leases
    ├── TimeControl + PlayerCommandQueue
    ├── ControlledSim / ControlledHousehold
    ├── SessionSave/SessionSnapshot + autosave
    └── GameplayMetrics (read-only collector)

replatform-simulation (canonical domain)
├── needs       (motive set, decay, thresholds, effects)
├── actions     (action lifecycle, affordance execution, object slots)
├── social      (relationship graph, interaction outcomes)
├── family      (durable partnership ledger)
├── household   (membership, homes)
├── genealogy   (parent/child, family queries)
├── lifecycle   (stages, aging, death)
├── work/career (schedules, wages, assignments)
├── economy     (accounts, transactions, ownership, transfer)
├── estate      (inheritance dispositions)
├── policy      (autonomous stage requests)
└── population  (event ledger, commit-time validation)

replatform-autonomy  → utility scoring, GOAP, routine, interruption/recovery
replatform-world     → object kinds, AffordanceId, topology, object cells
replatform-navigation→ routes, reservations, leases
replatform-presentation → projection, HUD, UiIntent (read-only)
replatform-persistence  → save envelope, migration, compaction, durable storage
```

Правила:

- `GameSession` оркестрирует, но не мутирует домен в обход владельцев.
- Presentation **не мутирует** canonical state; она отправляет `UiIntent`.
- Simulation не зависит от Bevy, presentation, app.
- Autonomy не владеет состоянием мира; решения возвращаются вызывающему.
- Persistence не владеет доменной семантикой сохранения; он валидирует, хранит и
  исполняет существующий data-driven content executor как явно
  задокументированное legacy-исключение. Второй executor не создаётся.

### 5.2 GameSession и власть времени

`GameSession` живёт в `replatform-app`. Presentation не может зависеть от app,
поэтому граница разворачивается через trait:

```text
presentation::SessionDriver   (trait, UiIntent, PresentationFrame)
        ▲ реализует
app::GameSession
```

- `GameSession` владеет `TimeControl` (`Paused`, `1x`, `2x`, `4x`,
  `FastForward { ticks_per_step }`) и `Scheduler`.
- `FastForward.ticks_per_step` имеет верхнюю границу и typed validation; точное
  значение фиксируется в TASK-119 spec до прогона.
- Presentation владеет только Bevy-временем для UI/animation и аккумулирует,
  сколько fixed steps запросить у driver. `Time<Virtual>` больше не является
  источником истины симуляции.
- Один шаг = один фиксированный tick; скорость меняет число шагов на кадр, но не
  размер шага. Catch-up debt ограничен и отчётный.
- **Неразрушающее продвижение:** `advance_ticks(n)` определён как `n` вызовов
  `step_with_external` (все фазы, external systems, in-flight actions/movement
  сохраняются). Оптимизированный батчевый путь допустим только при доказанной
  эквивалентности на populated fixture.
- `advance_to_next_event()` продвигает тем же неразрушающим способом до
  следующего due domain event или завершения действия; семантика фиксируется в
  TASK-119 spec.
- Существующий `advance_to_with_external` при gap > 1 является **semantic jump**:
  он прерывает действия/движение и не исполняет `Actions`/`Movement`/`Reservations`.
  Он не используется как playable fast-forward; допустим только там, где cleanup
  явно приемлем и equivalence доказана.
- `PresentationSimulation` больше не владеет `WorldState`, `SimulationContext`
  или `Scheduler`; это предмет TASK-119/120 с regression на отсутствие второго
  владельца.
- `UiIntent` принадлежит presentation, `PlayerCommand` — app; маппинг в app.
- Очередь действий игрока остаётся в `Sim.actions`; session metadata хранит
  только controlled Sim/household, скорость, selection и UI-настройки.

### 5.3 Needs

- Единый владелец `Needs` с `NeedKind` и `Motive` на каждый вид.
- Базовый набор для M1: Hunger, Social, Energy, Hygiene, Bladder, Fun.
  Comfort — после подтверждения владельца.
- Семантика `Motive`: satisfaction `0..1`, больше = лучше, для **всех** видов.
  Направление и пороги каждого `NeedKind` задаются явно; property-тесты на
  decay/restore/монотонность.
- Материализация ленивых мотивов только в канонических точках: обработка действия
  затронутого Sim, save/encode, projection read, threshold evaluation. Никакого
  per-tick скана всех Sims.
- Фаза `Motives` используется для bounded синхронизации Active Sims, а не
  дублирует lazy-вычисление.
- Legacy `hunger`/`social_need` мигрируются одним каноническим writer'ом.
  Предпочтительный вариант: schema v2 с raw-JSON миграцией **до** типизированного
  decode и пересчётом checksum; additive dual fields отвергаются как два владельца.
  Валидатор, `CompactedSnapshot` и `ActionEffect::RestoreMotive` обновляются
  одновременно.
- Старые save/replay artifacts становятся fixtures: decode, canonical re-encode
  equality, continuation. Replay digest версионируется; старое и новое не
  сравниваются молча.

### 5.4 Affordances, actions, object slots и групповые активности

- `replatform-world` владеет: `WorldObjectKind`, `AffordanceId`, топологией,
  object cells и статическими слотами.
- `replatform-simulation` владеет: определениями affordance, typed effects,
  исполнителем, таблицей занятости слотов и групповыми сессиями.
- `replatform-persistence` владеет хранением/валидацией и существующим
  data-driven content executor'ом; он расширяется теми же типами, а не создаёт
  третью контентную систему.
- Объекты контента: туалет, душ/ванна, раковина, кровать, холодильник, плита/стол,
  диван/ТВ, рабочий стол, детская кроватка, игрушки. Минимум **два** affordance на
  ключевую потребность, одна групповая активность (общий обед/ТВ), один объект Fun.
- `ActionKind` расширяется additive content-backed вариантом (например
  `Interact(AffordanceId)`); legacy варианты остаются декодируемыми.
- Object slot: acquire при старте действия, release при completion/interrupt/
  fail/death. Слоты transient и восстанавливаются из `Sim.actions`; validator
  проверяет согласованность. Navigation reservations не используются как слоты
  объектов.
- Групповая активность: bounded `GroupAffordanceSession` с capacity, списком
  участников, синхронной длительностью, join/leave/interrupt и освобождением слота.
  `InteractionCoordinator` остаётся владельцем парных social interactions и не
  подменяется.
- Стартовый дом: TASK-121 создаёт валидный дом/лот и move-in; TASK-123 размещает
  объекты через canonical helper. Прямая вставка `world.objects` из GUI/фикстуры
  запрещена.

### 5.5 Autonomy и распорядок

- Utility score: urgency потребности × weight стадии/черт/времени суток ×
  доступность affordance − стоимость пути.
- Кандидаты детерминированно упорядочиваются и ограничиваются бюджетом.
- `DailyRoutine` смещает веса (ночь → сон, утро → гигиена/еда, рабочее окно →
  работа), а не задаёт жёсткие действия.
- Долгосрочные цели (работа, отношения, семья, ребёнок) конкурируют с срочными
  потребностями через явную цель/приоритет.
- Критическая потребность прерывает текущее действие; прерванное действие
  восстанавливается или завершается typed failure.
- Stuck detection: нет прогресса N тиков → отмена, освобождение резерваций,
  bounded retry, затем typed failure и повторная цель.
- Все пороги и веса конфигурируемы и сериализуемы; значения фиксируются в
  manifest задачи до прогона.

### 5.6 Social, family и partnership

- Relationship остаётся владельцем affinity/trust/respect/tension и decay.
- **Durable family ledger** хранит партнёрства отдельно от evictable relationships:
  bounded capacity, unique pairs, stage (`RomanticInterest`, `Dating`, `Partnered`,
  `Cohabiting`, `Separated`), since tick, children derived from genealogy.
  Валидируется persistence-слоем и не вытесняется social eviction.
- Совместимость черт вычисляется в runtime из профилей traits и истории
  взаимодействий; пары сравниваются детерминированно с записанными scores.
- Взаимодействия расширяются романтическими видами; coordinator диспатчит больше
  видов, чем `Greet`/`Insult`.
- Знакомство: основной runtime даёт встречу пар из разных household (публичный
  лот, визит или remote social), а не только same-lot.
- Родство: partner search исключает родителей/детей/сиблингов по genealogy с
  regression-тестом.
- Birth: `BirthRequest` гейтится partnership-предикатом (решение владельца о
  точной форме фиксируется в TASK-132/135). До решения `BirthRequest` не может
  порождать ребёнка от не-партнёрской пары, если UI показывает их парой;
  provenance «partner pair → BirthRequest parents» обязателен.
- Cohabitation/merge: `HouseholdJoin` + economy-owned atomic transfer primitive
  (account, objects, ledger transaction, idempotency), destination policy,
  negative matrix.
- Dissolution: TASK-132 владеет bounded `Partnered/Cohabiting → Separated`,
  household split и явно typed economy-исходом, если счёт нельзя разделить.
- Дружба/соперничество и групповая активность входят в TASK-123/130 как
  минимальная не-романтическая социальная дуга.

### 5.7 Lifecycle и смертность

- Стадии: `Newborn` (Baby в UI), `Child`, `Teen`, `Adult`, `Elder`. Legacy-варианты
  сохраняются; новые поля policy `serde(default)`.
- `StageCapabilities` — единый owner API: `can_work`, `can_romance`, `can_walk`,
  `requires_caretaker`, `can_live_alone`, `school_eligible`, `mortality_eligible`.
  Все consumers (population, policy, interaction, remote social, household) читают
  его, а не хардкодят `Adult | Elder`.
- Для каждой стадии: доступные действия, потребности, ограничения, зависимости,
  условия перехода.
- Младенец не ходит и зависит от caretaker; ребёнок ходит в школу; подросток
  получает ограниченную работу/романтику; взрослый автономен; elder имеет риск
  смертности.
- Естественная смертность включается в **playable session policy**. Legacy default
  headless runtime сохраняет текущее поведение, чтобы не ломать golden replay
  контракты; ребазирование baseline'ов оформляется явно в задаче.
- Возрастная кривая и compressed acceptance profile конфигурируемы; точные
  значения фиксируются в TASK-134/136 spec до прогона.
- Смерть атомарна с estate, household transition и genealogy; orphan/sole-member
  имеют явную политику.

### 5.8 Work, economy и покупки

- Карьера выбирается по стадии/чертам/свободным местам; расписание входит в
  routine; зарплата начисляется существующим settlement.
- Расходы: аренда/счета/еда/покупки; семейный бюджет в UI; отрицательный баланс
  имеет typed policy (clamp/долг/переезд) — решение владельца.
- Минимальный каталог покупок объектов с ценой, владельцем-домохозяйством и
  transaction в ledger через существующий `acquire_object`.
- Economy-owned `transfer` primitive для merge/inheritance: атомарный перенос
  счёта и ownership с idempotency и negative matrix.
- Смена работы и жизненные события (рождение, смерть, развод) меняют бюджет.

### 5.9 Society и activity levels

Системы по уровням:

| Система | Active | NearBackground | Background | Historical |
| --- | --- | --- | --- | --- |
| Motives | lazy + sync on action | lazy + sync on due | lazy + sync on due event | materialized at archive |
| Actions | каждый tick | каждый 10-й tick | только на due event/completion | нет |
| Movement | каждый tick | каждый 10-й tick | topology-only transition или bounded transient lease | нет |
| Work | due index | due index | due index | нет |
| Population | due events | due events | due events | нет |
| Policy | canonical policy tick | canonical policy tick | canonical policy tick | нет |
| Social | local coordinator | local coordinator | abstract canonical contact event | нет |
| Streaming | leases | leases | none (unloaded) | none |
| Presentation | full | summary | summary | archive |

- **Policy cadence не зависит от activity level.** Уровень меняет только то,
  сколько тиков обрабатывается за вызов (batching), но не набор и порядок
  policy-решений. Это обязательное условие E1.
- Background social идёт через canonical social owner (interaction ID, typed
  outcome, provenance), без прямого изменения relationships.
- Background movement: семантический переход по `DistrictLayout` без residency, либо
  bounded transient lease на время шага. Выбор фиксируется в TASK-128 spec.
- RNG: порядок потребителей канонический. Предпочтительно streams, производные
  от `(seed, domain, event_id)`; решение и реализация в TASK-128.
- Эквивалентность focus switch задаётся классами:
  - **E1 exact:** population/lifecycle/genealogy/household/family ledgers, due
    queues (drained), semantic event keys и outcomes.
  - **E2 tolerant:** motives (аналитически равны на одном tick), non-family
    relationships (документированный bound), economy (conservation exact,
    порядок транзакций canonical), `rng_draws` (документированный bound).
  - **E3 excluded:** in-flight action/movement/coordinator transients, ring-trace
    contents, wall-clock counters.
- Comparator выдаёт divergence report по классам; negative control (намеренно
  сломанный focus switch) обязан падать.
- Если полная эквивалентность недостижима, это фиксируется как bounded divergence,
  а не маскируется.

### 5.10 Persistence и save boundary

- Session metadata (controlled Sim/household, speed, selection) входит в
  сохраняемый контракт additive или через явную миграцию; `Sim.actions` не
  дублируется.
- Mid-interaction save: сохраняется только консистентная граница. Предпочтительно
  idle-boundary: при in-flight interaction/movement save либо выполняет
  детерминированный cleanup, либо возвращает typed `BusyCannotSave`; autosave
  срабатывает только на границах. Равенство веток «cleanup до save» и
  «uninterrupted» обязано быть доказано.
- `next_interaction_id` и reservations либо восстанавливаются, либо
  нормализуются; движение без резервации после restore запрещено.
- `CompactedSnapshot` остаётся архивом, а не continuation для активной сессии:
  runtime guard запрещает использовать его как продолжение сессии. Существующее
  fixture/harness compact/materialize continuation (TASK-043 и другие) остаётся
  валидным и не откатывается.
- Autosave использует существующий durable store; current/previous generations
  сохраняются.
- Long-term history separation остаётся ADR-001/TASK-107/108; эта фаза не
  ослабляет cap-инварианты и не обходит их.

## 6. Протокол приёмки и доказательств

Этот раздел обязателен для каждого milestone и slice: task card ссылается на него
и фиксирует применимые пункты в своём manifest.

### 6.1 Естественность и граница setup/runtime

Каждый milestone объявляет:

- **Разрешённый setup:** топология района, лоты, начальные домохозяйства/Sims,
  traits, стартовые деньги, стартовые объекты, конфигурация политик.
- **Разрешённый carried setup:** факты, перенесённые из checkpoint предыдущего
  milestone (партнёрство, ребёнок, наследник). Они помечаются `carried`, имеют
  provenance из save предыдущего milestone и не считаются новым seed'ингом.
- **Запрещённый setup:** queued future main events; новые отношения выше
  стартового порога и в пределах запретного margin; предзаполненные stage
  records сверх carried; новые партнёрства/дети/наследники, созданные вручную;
  pending births/deaths/estates; вручную продвинутые policy stages; заранее
  посчитанная compatibility.
- Для relationship-сценариев: стартовые участники в разных household и на разных
  лотах, interaction ledgers пусты, prior contact отсутствует, если сценарий
  явно не объявляет иное. Compatibility пересчитывается в runtime.
- **Initial-state audit:** версионированный отчёт перечисляет каждый setup-факт,
  его класс (`carried`/`authored`), и доказывает отсутствие запрещённых.
- **Audit mutation test:** инъекция запрещённого setup-факта обязана ломать audit.
- **Runtime provenance:** каждое заявленное звено имеет event ID, owner, tick и
  typed outcome. Минимум два runtime-перехода на заявленный класс (кроме
  одноразовых событий вроде смерти; для них достаточно одного).
- **Negative control:** тест, который отключает/искажает runtime-механизм и
  ожидает провал gate, а не молчаливый проход.
- **Запрет final-state-only:** gate зависит от provenance-счётчиков, а не только
  от конечного состояния.
- Setup provenance исключается из runtime-счётчиков и отчёта отдельно.

### 6.2 SemanticProjection и детерминизм

Версионированная проекция для сравнения прогонов:

```text
SemanticProjection {
  schema_version,
  tick,
  world: canonical WorldState,
  context: SimulationContextSnapshot,
  district, streaming,
  transients: coordinator, reservations, movements, macro leases,
  counters: typed semantic counters,
  provenance: bounded event list,
}
```

Правила канонизации и классы полей:

| Поле | Класс | Правило |
| --- | --- | --- |
| `WorldState.sims` order | exact | canonical SimId order |
| `Motive` | exact (value) | сравнить `value_at(tick)` и `rate_per_tick`; `updated_at` нормализуется к tick в проекции |
| `WorldState.movements` | E3 или exact на boundary | на milestone boundary должен быть пуст; иначе явно сравнить с причиной |
| due queues (`due_activities`, `due_work`, `background_events`) | E1 | drained перед сравнением или объявленный lag |
| `applied_interactions` / `applied_interaction_order` | E1 | canonical order |
| `relationships` / `social_decay_last` | E2 | exact для durable family pairs; bound для прочих |
| `rng_draws` | E2 | bound или exact на equal-seed пути |
| `streaming` leases | E3 | residency сравнивается, leases исключаются с причиной |
| transients (`coordinator`, `reservations`, `macro leases`) | E3 | на boundary inactive/empty |
| counters/provenance | E1 | derived counters |

- Сравнивается последовательность событий + projection; `replay_hash` только
  дополнение (ring trace bounded, work counters исключены).
- Exclusion allowlist явный и обоснованный; branch-specific поля исключаются
  только с причиной.
- Sensitivity test: намеренное изменение одного поля ломает сравнение.
- Continuation: сохраняется pre-transition checkpoint, restore продолжает
  непустой suffix с материальным переходом; испорченный save даёт typed error и
  negative test.
- Одинаковый seed + одинаковые команды игрока → равная projection.

### 6.3 Fast-forward equivalence

- Fast-forward использует неразрушающий `advance_ticks`/`advance_to_next_event`
  (раздел 5.2), а не semantic jump с прерыванием действий.
- На populated fixture сравниваются fixed-step и fast-forward прогоны по
  классам E1/E2: `WorldState`, context snapshot, semantic counters, due queues,
  leases, reservations, movements.
- Transients сравниваются только на boundary, где они обязаны быть пустыми;
  E3-поля не объявляются доказанными.
- Запрещено заявлять equivalence, если сравнительная ветка пропустила external
  systems.
- Catch-up debt ограничен и отчётный; при `4×` нет молчаливого drop тиков.

### 6.4 GUI acceptance protocol

- **Automated:** projection/HUD tests, session equivalence, headless milestone.
- **Manual:** человеческое наблюдение с receipt:
  `date, artifact revision, host/GPU, steps, observed checkpoints/events,
  screenshots/paths, disposition Passed/Failed/Blocked/Unverified, owner signature`.
- GUI-binary обязан использовать тот же `GameSession`, что и headless; это
  доказывается shared-code-path test.
- Для наблюдения используется поддержанный fast-forward/checkpoint path
  (TASK-119/120), а не полный real-time прогон. Receipt перечисляет checkpoint'ы и
  события, а не только финальный HUD.
- M2 GUI receipt включает save/load через GUI.
- Milestone не может быть `done`, если обязательный manual GUI `Blocked`, без
  явного residual-решения владельца в task.
- Headless evidence никогда не подменяет GUI.
- Текущий host может не иметь GPU; `Blocked` — валидный disposition, не pass.

### 6.5 Metrics schema

Каждая метрика: `name, formula, numerator, denominator, window, source,
aggregation, Unavailable(reason)`. Обязательно:

- потребности time-weighted min/avg, а не end-of-run snapshot;
- исчерпывающие time buckets по деятельности;
- typed blocked/interrupted reasons со знаменателями;
- social funnel: candidates → targets → pairs → starts → completions → failures;
- отношения/партнёрства/семьи;
- births/deaths и возрастная структура по стадиям;
- экономика: income/expenses/balance conservation/debt;
- queue/reservation peaks, retries;
- cross-seed сравнение;
- long-run trends.

Все report-флаги derived, не константы. Каждая метрика имеет sensitivity test.
`Unavailable` допустим только если у owner boundary действительно нет данных.

**M1 metrics subset:** time-weighted min/avg по шести потребностям; time
allocation buckets; action outcomes (completed/interrupted/failed) с typed
причинами; decision reasons; queue peak; invariant/stuck/orphan counts. Полная
schema принадлежит TASK-144 и не переопределяет acceptance M1.

### 6.6 Performance manifest

До прогона фиксируются: host, build profile (release), workload (Sims,
households, горизонт в тиках, checkpoint cadence), tool, число повторов,
p50/p95/p99 tick time, wall clock, peak RSS, save bytes/peak и его bound
относительно `MAX_SAVE_FILE_BYTES` и роста по возрасту, catch-up debt, pass/fail.
Бюджет либо утверждён владельцем до измерения, либо прогон называется
characterization-only без pass-claim. Явно: «host-local characterization, not
SLA». Отдельные бюджеты для M6 и M8. Semantic fast-forward time не выдаётся за
tick performance.

### 6.7 Negative/capacity/stale/interruption/continuation matrix

Каждая строка в task card: `Covered(test)` или `N/A(reason)`.
Каждый report-флаг имеет injected-failure test, где намеренная поломка меняет
значение.

| # | Проверка | Ожидание |
| --- | --- | --- |
| a | rejected player command / disabled policy | состояние до/после равно; команда применяется только на boundary |
| b | capacity full (object slots, queue 3, reservations, population/work/estate caps) | typed rejection без частичной мутации |
| c | stale due/lot/reservation/relationship после focus switch/merge/death | typed cleanup |
| d | interruption/cancel/death mid-action | bounded retry или typed failure; reservations/leases/movements освобождены |
| e | save в pre-transition checkpoint | restore продолжает равный прогон |
| f | corrupt/unsupported save | typed error; caller state не изменён |
| g | presentation projection/intents | canonical state не мутирует |
| h | `4×` | нет молчаливого drop тиков; catch-up debt отчётный |

### 6.8 Миграции и версионирование

- Для изменений `Sim`, `LifeStagePolicy`, `LifeStage`, replay digest и save schema
  фиксируется решение: additive default, alias, или schema bump + миграция.
- Старые артефакты используются как fixtures: decode, canonical re-encode equality,
  continuation.
- `SIMULATION_VERSION`, save schema и replay digest версионируются явно;
  молчаливое сравнение старых и новых артефактов запрещено.
- Stage bridge matrix (Newborn/Baby, Adult, Elder) покрывается тестом.
- Differential test: заполнение `Motives` фазы даёт то же состояние, что per-tick scan.

### 6.9 Scope Ledger

Program-level и per-task ledger с классификацией каждого seam:
`covered`, `already covered`, `extended`, `deferred`, `out of batch`.
Каждый seam имеет owner и evidence.

| Seam | Existing evidence | Delta фазы | Status |
| --- | --- | --- | --- |
| Session/GUI | TASK-049, 082, 090, 091, 093 | GameSession, creation/setup, save/load UI, family/finance/city panels | extended |
| Needs/affordances | TASK-003, 006, 076 | multi-need model, object catalog, slots, effects | extended |
| Daily routine | TASK-017, 052 | phase-driven weights, interruption/recovery | extended |
| Work/economy | TASK-018, 027, 033, 039, 077 | career choice, expenses, purchases, budget UI, transfers | extended |
| Society | TASK-005, 022, 031, 032, 058, 062, 063, 065-074 | default session activation, activity-level equivalence | extended |
| Relationships | TASK-006, 015, 034, 041, 053 | romance/compatibility, partner search, kinship guard | extended |
| Household/family | TASK-035, 042, 055, 059, 060 | durable partnership, merge, inheritance transfer | extended |
| Lifecycle | TASK-020, 054, 057, 080 | child/teen stages, capability matrix, default session mortality | extended |
| Generations | TASK-021, 036, 040, 043, 044, 045, 047 | parenting, child development, generation handoff UI | extended |
| Milestones | TASK-023, 038, 048, 058, 083, 084, 092 | playable session milestones, GUI, bounded M8 | extended |
| Save/persistence | TASK-014, 026, 028, 029, 081, 110 | session metadata, save boundary, compacted guard | extended |
| Diagnostics | TASK-012, 045, 052, 065-074 | unified gameplay metrics schema | extended |

## 7. Инварианты фазы

1. Один seed + одинаковые входные события и команды игрока → одинаковая
   `SemanticProjection`.
2. Presentation не мутирует canonical state.
3. Любая механика, объявленная в milestone, исполняется основным runtime, а не
   только harness'ом.
4. Ни один milestone не вызывает событие искусственно, чтобы пройти критерий;
   setup/runtime граница проверяется audit'ом и negative control.
5. Background/Near/Active не создают расходящихся канонических ledger'ов сверх
   объявленных классов E2/E3.
6. Capacity/limits не ослабляются; cap-crossing решается ADR-001, не удалением истории.
7. GUI-проверка не подменяется headless evidence.
8. Save/load не теряет доменную семантику и не требует replay всей истории.
9. Все новые коллекции bounded и валидируются persistence-слоем.
10. Старые save/replay артефакты либо поддерживаются явно, либо отвергаются typed
    error'ом; молчаливая несовместимость запрещена.

## 8. Milestones

Каждый milestone наследует протокол раздела 6. Численные пороги фиксируются в
manifest **самого milestone до прогона**; TASK-145 может менять константы с
before/after, но не переопределяет acceptance.

### 8.0 Матрица policy stages по milestones

| Milestone | Career | Relationship | Household | Birth | Estate | Mortality |
| --- | --- | --- | --- | --- | --- | --- |
| M1 | off | off | off | off | off | off |
| M2 | on (controlled household) | off | off | off | off | off |
| M3 | on | on | on | off | off | off |
| M4 | on | on | on | off | off | off |
| M5 | on | on | on | on (partnership-bound) | on | on (Elder) |
| M6 | on | on | on | on | on | on |
| M7 | on | on | on | on | on | on |
| M8 | on | on | on | on | on | on |

Бюджеты и cooldown'ы каждой стадии фиксируются в manifest. M3/M4 не заявляют
демографию: Birth выключен до M5, чтобы не создавать не-партнёрскую семейную
историю.

### M1 · Один полноценный игровой день (TASK-125)

- **Наблюдаемый результат:** игрок запускает GUI, создаёт/выбирает Sim и
  домохозяйство, живёт один игровой день; Sim сам ест, спит, ходит в туалет,
  моется, развлекается и общается в пределах доступных объектов.
- **Механики:** TASK-119..124.
- **Зависимости:** TASK-120, 121, 122, 123, 124.
- **Функциональная приёмка:**
  - один моделируемый день = 1 728 000 tick'ов при любом `TimeControl`; шаг тика
    и ticks/day не меняются от скорости;
  - набор потребностей M1 заморожен (6 видов); по **каждой** потребности
    successful cycle: пересечение Low → обслуживание affordance → восстановление
    выше Comfortable за N тиков; typed failures допустимы только как bounded
    исключение с причиной, не как замена цикла;
  - минимум 2 affordance на ключевую потребность; наблюдаемая смена выбора по
    `DailyPhase`; ≥1 прерывание и восстановление;
  - 0 invariant violations, 0 stuck actions, 0 orphan reservations/movements в
    контрольных точках и в конце;
  - equal-seed repeat даёт равную `SemanticProjection`.
- **Естественность:** setup audit; действия выбраны из потребностей и affordances;
  нет телепортации; provenance действий и потребностей.
- **Regression tests:** needs unit; affordance slots/group session; integration
  headless day через `GameSession`; presentation projection/intents; persistence
  roundtrip; negative matrix применимых строк.
- **GUI-проверка:** HUD времени/скорости/потребностей/очереди; выбор Sim;
  наблюдение дня через fast-forward человеком (receipt).
- **Метрики:** M1 subset из §6.5.

### M2 · Неделя самостоятельной жизни персонажа (TASK-127)

- **Наблюдаемый результат:** 7 игровых дней один управляемый Sim живёт без
  вмешательства игрока; распорядок повторяется с вариацией, работа и бюджет
  поддерживаются; mid-week save/restore продолжает равный прогон.
- **Механики:** M1 + TASK-126 + TASK-143.
- **Зависимости:** TASK-126, TASK-143.
- **Функциональная приёмка:**
  - 7 дней без ручного изменения потребностей/состояния;
  - ни одна потребность не остаётся critical без обслуживания дольше порога;
  - 0 stuck, 0 invariant violations;
  - бюджет имеет typed outcome при минусе; нет скрытого списания/дублирования;
  - mid-week checkpoint save/restore даёт равную projection;
  - equal-seed repeat идентичен.
- **Естественность:** сон в ночной фазе, еда по потребности, работа по
  расписанию; provenance; negative control отключённой карьеры.
- **Решение игрока:** выбор карьеры и приоритета покупок.
- **Regression tests:** week integration; interruption/recovery; budget
  settlement; save/load.
- **GUI-проверка:** неделя через fast-forward/checkpoint; HUD стабилен; человек
  подтверждает отсутствие застреваний; budget panel; save/load через GUI.
- **Метрики:** need satisfaction rate, time allocation, income/expenses,
  action failures, sleep/wake times, queue peaks.

### M3 · Месяц жизни нескольких домохозяйств (TASK-129)

- **Наблюдаемый результат:** 4+ домохозяйства и 10+ Sims живут 30 дней;
  неигровые домохозяйства развиваются в фоне; переключение управляемого
  домохозяйства не ломает состояние.
- **Механики:** M2 + TASK-128 + TASK-143.
- **Зависимости:** TASK-128, TASK-143.
- **Пред-регистрация:** bounds (default 10..40 Sims, 4..12 households), seeds,
  checkpoint cadence.
- **Функциональная приёмка:**
  - 30 дней, 0 invariant violations, population в пред-регистрированных bounds;
  - каждое домохозяйство имеет валидный home, экономику и membership;
  - focus-switch equivalence по классам E1/E2/E3 с divergence report; negative
    control падает;
  - mid-month save/restore продолжает равный прогон;
  - equal-seed repeat идентичен.
- **Естественность:** M3 доказывает household composition transitions
  (split/join/move) и relationship formation в runtime; «семья» в романтическом
  смысле появляется только в M4; никаких seeded отношений.
- **Решение игрока:** переключить домохозяйство и одобрить переезд.
- **Regression tests:** 30-day multi-household integration; focus equivalence
  matrix; save/load; bounds; background social provenance.
- **GUI-проверка:** список домохозяйств, переключение, корректные панели после
  переключения; наблюдение фоновых событий.
- **Метрики:** households, population, household transitions, relationships,
  births/deaths (наблюдение), mean household size, budget distribution,
  per-level work counts.
- **Граница:** 30 дней при 365-дневном годе не доказывают демографическую
  устойчивость; это policy/consistency smoke. Демография принадлежит M8/TASK-146.

### M4 · Формирование семьи естественным игровым путём (TASK-133)

- **Наблюдаемый результат:** два неродственных взрослых Sim знакомятся через
  автономную жизнь, развивают романтику, становятся партнёрами и начинают жить
  вместе; домохозяйство сформировано без seed'инга отношений.
- **Механики:** TASK-130, TASK-131, TASK-132 поверх M3.
- **Зависимости:** TASK-132, TASK-143.
- **Функциональная приёмка:**
  - provenance-цепочка: interaction IDs → relationship state → partnership
    ledger → household join;
  - ни одно звено не вставлено фикстурой; initial-state audit это доказывает;
  - выбранная пара является top compatibility candidate для seed'а, scores
    записаны; разнообразие пар между seed'ами остаётся observation, не критерием;
  - kinship исключён;
  - 0 invariant violations; save/load continuation.
- **Естественность:** отказы и повторные попытки наблюдаемы; отношения могут
  деградировать; negative control отключённого partner search не формирует пару.
- **Решение игрока:** одобрить/отклонить совместное проживание.
- **Regression tests:** partner selection determinism; romance progression;
  kinship rejection; household join + economy transfer atomicity; continuation.
- **GUI-проверка:** relationship/family panel показывает партнёра и household.
- **Метрики:** pairs met, romantic starts, partnerships, rejections, time to
  partnership, household merge outcomes.

### M5 · Рождение и взросление ребёнка (TASK-137)

- **Наблюдаемый результат:** партнёры заводят ребёнка; ребёнок проходит
  Newborn→Child→Teen→Adult, получает заботу родителей и школьное образование,
  становится самостоятельным.
- **Механики:** TASK-134, TASK-135 поверх M4.
- **Зависимости:** TASK-133, TASK-135, TASK-143.
- **Старт:** carried checkpoint M4 (партнёры и household), помеченный `carried`.
- **Функциональная приёмка:**
  - birth идёт через существующий `BirthRequest` owner; родители соответствуют
    partnership-политике;
  - traits ребёнка детерминированно наследуются по утверждённому правилу;
  - все переходы стадий происходят по policy-тикам, без ручных вызовов;
  - child не может жить без caretaker; orphan policy утверждена и typed;
    обе ветки (родитель жив / caretaker умер) покрыты;
  - ребёнок достигает Adult при живом хотя бы одном родителе или через
    утверждённую guardian policy с runtime-записью;
  - save/load на каждой стадии продолжает равный прогон.
- **Естественность:** birth model (pregnancy/instant) по решению владельца;
  ребёнок рождается в семье, а не создаётся fixture'ой; provenance birth.
- **Решение игрока:** приоритет воспитания.
- **Regression tests:** stage boundary matrix; caretaker dependency; orphan
  policy; school schedule; birth provenance; continuation by stage.
- **GUI-проверка:** family panel с ребёнком, стадия, потребности, школа.
- **Метрики:** births, stage durations, child need satisfaction, parent-child
  interactions, school attendance, guardian outcomes.

### M6 · Полный жизненный цикл персонажа (TASK-138)

- **Наблюдаемый результат:** один Sim проживает от рождения до естественной
  смерти, его estate применяется, genealogy сохраняется.
- **Механики:** M5 + TASK-136.
- **Зависимости:** TASK-137, TASK-136, TASK-143.
- **Старт:** checkpoint на рождении C из M5; управление остаётся у A до Teen, затем
  переходит к C. Все стадии C наблюдаются в одном прогоне.
- **Функциональная приёмка:**
  - все стадии наблюдаемы в одном прогоне;
  - death cause `Natural` по возрастной политике;
  - estate decision применён, genealogy содержит родителя/ребёнка;
  - у C есть хотя бы один eligible heir D к моменту смерти (для M7);
  - ни одно событие не вызвано вручную; initial-state audit;
  - save/load continuation на каждой стадии;
  - compressed acceptance profile зафиксирован до прогона.
- **Естественность:** смерть наступает по возрасту/кривой, а не по команде;
  продолжительность жизни в пределах политики; negative control: без mortality
  stage death не происходит.
- **Решение игрока:** сохранить/продолжить и выбрать темп.
- **Regression tests:** full-life integration; mortality no-forced-event;
  estate atomicity; continuation; orphan/elder boundaries.
- **GUI-проверка:** наблюдение стадий, смерть и наследники в family panel.
- **Метрики:** lifespan, stage durations, death age distribution, estate outcomes.

### M7 · Смена поколения в управляемой семье (TASK-141)

- **Наблюдаемый результат:** после смерти управляемого персонажа игрок переключается
  на наследника; домохозяйство и семейная история продолжаются.
- **Механики:** M6 + TASK-139 + TASK-140.
- **Зависимости:** TASK-139, TASK-140, TASK-128, TASK-143.
- **Старт:** pre-death checkpoint C из M6 (повторяется suffix), либо эквивалентный документированный checkpoint. M7 владеет атомарным handoff: estate transfer + control switch + household continuation.
- **Heir eligibility:** Adult child предпочтителен; minor child допустим только с guardian policy; при отсутствии наследника typed no-heir disposition. Порядок детерминирован.
- **Функциональная приёмка:**
  - controlled Sim переключается через UI/команду;
  - наследник получает estate transfer и остаётся в валидном household;
  - ровно один controlled Sim; переключение детерминировано;
  - save/load сохраняет управляемое поколение;
  - negative matrix: мёртвый/невалидный controlled Sim не выбирается.
- **Естественность:** смерть предыдущего поколения естественная; наследник уже
  существует как часть семьи; negative control без estate transfer не проходит.
- **Решение игрока:** выбрать наследника.
- **Regression tests:** generation handoff; inheritance transfer; no duplicate
  control; continuation; household/housing validity; minor heir policy.
- **GUI-проверка:** family tree, переключение управления, наследство.
- **Метрики:** generations played, inheritance amounts, household continuity.

### M8 · Многопоколенное автономное развитие города (TASK-142)

- **Наблюдаемый результат:** город из нескольких домохозяйств развивается
  поколениями без вмешательства игрока; население, возрастная структура и
  экономика остаются устойчивыми в заявленном bounded окне.
- **Механики:** M7 + TASK-128.
- **Зависимости:** TASK-141, TASK-128, TASK-143. Cap-crossing extension — TASK-108.
- **Позиционирование:** M8 доказывает **playable session**, generation
  continuation, ActivityLevel equivalence, save/load и GUI на интерактивном
  масштабе. Многолетняя демографическая состоятельность уже характеризована
  TASK-038/048/063/084/092; equilibrium и cross-seed decade claims принадлежат
  TASK-146 и здесь не дублируются.
- **Пред-регистрация до прогона:** seeds, bounds (default 40..120 Sims,
  8..30 households), горизонт в днях/тиках, stage durations (compressed
  profile), checkpoint cadence, **ledger budget**.
- **Ledger budget:** для каждого ledger'а (population applied/failed,
  lifecycle records/events, work schedules/transitions/effects, economy
  transactions/ownership, genealogy edges, estate decisions) вычисляется
  ожидаемое потребление на горизонт. Если прогноз пересекает cap, горизонт
  сокращается, либо M8 гейтится на TASK-108; заявлять независимость от 107/108
  без этого расчёта запрещено.
- **Функциональная приёмка (bounded scale):**
  - не менее 8 домохозяйств и 40 Sims;
  - runtime-born N+1 и хотя бы один полный поколенный оборот
    (рождение → взросление → собственное рождение);
  - runtime deaths присутствуют; население в пред-регистрированных границах;
    нет вымирания и экспоненциального роста;
  - возрастная пирамида имеет все стадии; smoke-bound без equilibrium claim;
  - все домохозяйства валидны; counters `birth_refused_economy` и
    `death_refused_economy` равны 0 или имеют typed policy outcome;
  - cross-seed: одинаковый seed идентичен; разные seed'ы в пределах bounds;
  - save/load и peak memory/tick-time в заявленном бюджете.
- **Естественность:** никаких forced births/deaths; policy stages с bounded
  budget; background society работает; хотя бы в одном household полный цикл
  произошёл в runtime.
- **Решение игрока:** переключение управляемого домохозяйства между поколениями.
- **Regression tests:** long-run bounded city; cross-seed; continuation;
  performance manifest; activity-level equivalence; cap-crossing variant только
  после TASK-108.
- **GUI-проверка:** city overview, population/age/family панели, наблюдение
  нескольких поколений через fast-forward.
- **Метрики:** population, households, birth/death rates, age pyramid, mean
  lifespan, partnerships, household budgets, tick time/memory/save size.

### 8.1 Контролируемая линия поколений

| Milestone | Controlled | Наблюдаемые | Старт | Переключение |
| --- | --- | --- | --- | --- |
| M1–M3 | созданный Adult A | домохозяйство A | authored | старт |
| M4 | A | A + партнёр B | carried M3 | решение о партнёрстве/переезде |
| M5 | A | ребёнок C | carried M4 | в Teen можно переключиться на C |
| M6 | A → C (Teen) | C от рождения до смерти | checkpoint рождения C | после смерти C estate |
| M7 | C → D | D | pre-death checkpoint C | выбор наследника |
| M8 | семья D и далее | несколько поколений | carried M7 | по смерти/решению игрока |

## 9. Декомпозиция задач

Таблица авторитетна для зависимостей. Граф в разделе 10 упрощён.

| ID | Название | Тип | Milestone | Зависит от | Existing coverage |
| --- | --- | --- | --- | --- | --- |
| TASK-118 | Программа фазы: Playable Life Cycle & Autonomous Society | program | — | — | — |
| TASK-119 | Playable Session Runtime & Scheduler Ownership | slice | M1 | 118 | TASK-049/082/091: GUI controls; delta = session owner, scheduler migration, time authority, non-destructive fast-forward |
| TASK-120 | Player Command Boundary & Presentation Shell | slice | M1 | 119 | TASK-082/090/091/093: HUD/queue/selection; delta = UiIntent, panels, lot-aware projection, save/load intents |
| TASK-121 | Character, Household & Starter Home Setup | slice | M1 | 119, 120 | demo_world/alpha fixture; delta = canonical creation, household selection, move-in |
| TASK-122 | Needs Foundation & Legacy Migration | slice | M1 | 119 | TASK-003/006/076: hunger/social/traits/emotions; delta = 6-need owner, polarity, migration, UI bars |
| TASK-123 | Affordance Catalog & Autonomous Object Use | slice | M1 | 122 | TASK-003/004/007/079: actions/content; delta = object catalog, affordance effects, slots, group session, starter home |
| TASK-124 | Daily Routine, Interruption & Recovery | slice | M1 | 123 | TASK-017/052: daily loop; delta = phase-driven weights, stuck detection, recovery |
| TASK-125 | Milestone M1: Playable Game Day | milestone | M1 | 120,121,122,123,124 | TASK-083 alpha day; delta = GUI session, 6 needs, player actions |
| TASK-126 | Work, Household Economy & Purchases | slice | M2 | 125 | TASK-018/027/033/039/077: schedules/wages/accounts; delta = career choice, expenses, purchases, debt policy, budget UI |
| TASK-127 | Milestone M2: Autonomous Week | milestone | M2 | 126,143 | TASK-083/084; delta = 7-day session, save continuation |
| TASK-128 | Society Activation & Activity-Level Semantics | slice | M3 | 127 | TASK-005/022/031/032/058/062/063/065-074; delta = default session activation, background social path, RNG/order contract, equivalence classes |
| TASK-129 | Milestone M3: Multi-Household Month | milestone | M3 | 128,143 | TASK-038/063; delta = 30-day focus-switch session |
| TASK-130 | Relationship Depth & Compatibility | slice | M4 | 125,134 | TASK-006/015/034/041; delta = romance dimensions, labels, compatibility, friend/rival arc |
| TASK-131 | Autonomous Partner Search & Courtship | slice | M4 | 128,130 | TASK-034/041/053; delta = cross-household meeting, romantic interactions, kinship guard |
| TASK-132 | Partnership Ledger, Cohabitation & Economy Merge | slice | M4 | 126,131 | TASK-035/042/055/059/060; delta = durable partnership, merge transfer, dissolution, destination policy |
| TASK-133 | Milestone M4: Natural Family Formation | milestone | M4 | 132,143 | TASK-043/055/058; delta = natural partnership → cohabitation in session |
| TASK-134 | Life Stages v2 & Capability Matrix | slice | M5/M6 | 125 | TASK-020/054; delta = Child/Teen, StageCapabilities, migration |
| TASK-135 | Parenting, Schooling, Genetics & Child Autonomy | slice | M5 | 134,132 | TASK-021/036/040/043/047; delta = caretaker, school, trait inheritance, orphan policy |
| TASK-136 | Natural Aging & Mortality | slice | M6 | 134,128 | TASK-057/080; delta = session mortality policy, age curve, golden baseline versioning |
| TASK-137 | Milestone M5: Birth & Child Development | milestone | M5 | 133,135,143 | TASK-043/047/080; delta = family birth → Adult in session |
| TASK-138 | Milestone M6: Full Life Cycle | milestone | M6 | 137,136,143 | TASK-023/038/045; delta = one Sim birth → natural death |
| TASK-139 | Inheritance & Estate Transfer | slice | M7 | 138,126 | TASK-019/030/037/044/056; delta = heir transfer, debt, household continuity |
| TASK-140 | Emancipation, Housing Stock & New Households | slice | M7 | 138,132 | TASK-035/042/055/056; delta = adult child leaving, housing stock, background household creation |
| TASK-141 | Milestone M7: Generation Handoff | milestone | M7 | 139,140,128,143 | TASK-043/044/080; delta = player-controlled generation switch |
| TASK-142 | Milestone M8: Multi-Generational Autonomous City | milestone | M8 | 141,128,143 (+108 для cap-crossing) | TASK-023/038/048/058/063/084/092; delta = playable session generations, activity equivalence, GUI |
| TASK-143 | Session Save/Load & Save Boundary | slice | M2/M3 | 125 | TASK-014/026/028/029/081/110; delta = session metadata, idle boundary, compacted guard |
| TASK-144 | Gameplay Telemetry & Metrics | slice | all | 125 | TASK-012/045/052/065-074; delta = unified schema, sensitivity, all lifecycle dimensions |
| TASK-145 | Balance & Naturalness Tuning | workstream | all | 144,129,138 | TASK-052; delta = multi-seed tuning with before/after, no forced events |
| TASK-146 | Cross-Seed & Long-Run Demographic Stability | workstream | post-M8 | 145,142 | TASK-038/045/052/063; delta = multi-seed decade stability of the playable city |

## 10. Граф зависимостей, критический путь, параллелизм

Упрощённый граф; таблица раздела 9 авторитетна.

```text
118 → 119 → 120 → 121
        │      └────────────────────────┐
        ├→ 122 → 123 → 124 ─────────────┤
        │                                ▼
        │                              125 (M1) ─┬→ 126 → 127 (M2) → 128 → 129 (M3)
        │                                 │       ├→ 130 (←134) → 131 ─┐
        │                                 │       │        └→ 132 ────┤
        │                                 ├→ 143 ─┴───────────────────┤
        │                                 ├→ 144 → 145               │
        │                                 └→ 134 ─┬→ 135 → 137 (M5) ─┤
        │                                         └→ 136 → 138 (M6) ─┘
        │                                                   ├→ 139 ─┐
        │                                                   └→ 140 ─┤
        │                                                           ▼
        │                                                     141 (M7) → 142 (M8) → 146
        └→ (presentation setup)
```

- **Критический путь:**
  `118 → 119 → 122 → 123 → 124 → 125 → 126 → 127 → 128 → 131 → 132 →
  133 → 135 → 137 → 138 → 140 → 141 → 142`.
- **Параллельно после M1:** TASK-126 (economy), TASK-130 (relationships),
  TASK-143 (save/load), TASK-144 (telemetry), TASK-134 (stages).
- **Параллельно после M4:** TASK-136 (mortality), TASK-139 (inheritance),
  TASK-140 (emancipation), TASK-145 (balance).
- **Сходящиеся точки:** TASK-131 (128+130), TASK-135 (134+132), TASK-137
  (133+135), TASK-138 (137+136), TASK-141 (139+140+128), TASK-142 (141+128).

## 11. Диагностика и балансировка

- TASK-144 собирает read-only метрики по schema раздела 6.5.
- TASK-145 меняет только константы/конфигурацию и документирует before/after по
  нескольким seed'ам. Если естественная цепочка не достигает результата, сначала
  устраняется первопричина, а не подгоняется показатель.
- TASK-146 проверяет многолетнюю устойчивость и cross-seed разброс после M8.
- Запрещено: искусственно менять состояние, принудительно вызывать события,
  подменять метрику константой, считать harness-прогон production-доказательством,
  переопределять acceptance milestone после наблюдения.

## 12. Существующие инженерные блокеры

- **TASK-107/TASK-108** (archival separation, ADR-001): остаются в roadmap. Они
  блокируют только cap-crossing расширения и долгосрочные прогоны, требующие
  пересечения lifetime-лимитов. M1–M7 от них не зависят. M8 зависит от
  ledger budget: если пред-регистрационный расчёт пересекает cap, M8 гейтится на
  TASK-108 (раздел 8, M8).
- **TASK-115** (GUI acceptance/performance budgets) и **TASK-117** (beta verdict):
  остаются отдельными направлениями. Milestones требуют GUI-проверки, но не
  подменяют beta acceptance и не объявляют beta PASS.
- Существующие инварианты, resource-ограничения и требования детерминизма не
  ослабляются.

## 13. Non-goals

- Полноценный 3D-движок, сложный CAS, строительный редактор, мод-инструментарий.
- Мультиплеер, мобильные платформы, облачные сохранения.
- Полная копия The Sims 3 или любых её ассетов.
- Production SLA и beta PASS в рамках этой фазы.
- Переписывание работающих доменных владельцев ради архитектурной чистоты.
- Удаление или ослабление существующих opt-in harness'ов; их судьба решается
  отдельно после стабилизации playable runtime.

## 14. Открытые продуктовые вопросы

Классификация: **Blocking** означает, что milestone не может быть принят без
решения или зафиксированного default; **Defaultable** означает, что срез
использует явный default до решения.

| # | Вопрос | Класс | Default до решения |
| --- | --- | --- | --- |
| 1 | Real-time масштаб дня (сейчас 24 ч real time на 1×) | Defaultable для simulation; Blocking для UX-полировки | ticks-based acceptance + fast-forward; mapping не меняется |
| 2 | Длительности стадий и жизнь | Blocking M6/M8 | compressed acceptance profile, versioned config |
| 3 | Мгновенное рождение или беременность; однополые пары; усыновление | Blocking M5 | существующий мгновенный `BirthRequest`; pregnancy отдельной задачей |
| 4 | Партнёрство vs брак; развод; несколько партнёров | Blocking M4/M5 | partnership + cohabitation без юридического брака |
| 5 | Набор потребностей и decay | Blocking M1 | 6 потребностей (Hunger, Social, Energy, Hygiene, Bladder, Fun), Comfort позже |
| 6 | Возраст смерти, отключаемость старения | Blocking M6 | возрастная кривая; отключение не поддерживается |
| 7 | Масштаб города (households/Sims) | Defaultable | 8 households / 40 Sims для M8; bounds расширяемы |
| 8 | Экономика: карьеры, зарплаты, аренда, долг | Blocking M2 | минимальные константы; минус → typed clamp без выселения |
| 9 | Сироты и опекунство | Blocking M5 | guardian = старший adult в household; если нет — typed aging-out |
| 10 | Совместимость save: additive vs migration | Технический вопрос, решается в TASK-122/134/143 | schema bump + миграция, если additive невозможен |
| 11 | Язык и визуальный стиль UI | Defaultable | существующие английские метки, placeholder-графика |
| 12 | Судьба opt-in harness'ов | Defaultable | сохранить |

## 15. Стратегия проверки

- **Unit:** needs decay/effects, affordance scoring, stage matrix, romance
  transitions, inheritance, routine decisions, RNG ordering.
- **Integration:** каждый milestone через `GameSession` в headless-режиме, плюс
  save/load continuation.
- **Determinism:** equal-seed `SemanticProjection`; cross-focus equivalence classes;
  fast-forward vs fixed-step equivalence.
- **Robustness:** negative matrix (capacity, stale, interrupted, orphan cleanup,
  no-mutation, corrupt save, presentation non-mutation, speed catch-up).
- **Naturalness:** setup audit, runtime provenance, negative controls.
- **Presentation:** projection/HUD tests + human GUI receipt per milestone.
- **Performance:** bounded manifest на M3/M6/M8; host-local characterization, not SLA.
- **Evidence:** версионированный manifest/report, точные команды, фактические
  результаты, unverified surfaces отдельно.

## 16. Риски

| Риск | Причина | Смягчение |
| --- | --- | --- |
| Декомпозиция слишком крупная для review | вертикальный срез затрагивает много слоёв | Scope Ledger, внутренние этапы, bounded slice |
| Двойная реализация потребностей/семьи | уже есть `hunger`/`social_need`, household policy | сначала миграция/делегирование, не второй владелец |
| Несогласованность Active/Near/Background | разные cadence, ленивые мотивы, общий RNG | policy cadence независим от уровня, E1/E2/E3, divergence report, negative control |
| Невозможность пройти M8 из-за caps | lifetime ledgers | ledger budget до прогона; cap-crossing → TASK-108 |
| GUI acceptance не подтверждён | нет наблюдателя/бюджетов/GPU | TASK-115 отдельно; receipt protocol; Blocked ≠ Pass |
| Баланс подогнан под тест | forced events | TASK-145 запрещает forced events; cross-seed |
| Потеря существующих контрактов | schema changes | additive serde/default или явная миграция; legacy fixtures |
| Слишком долгие real-time прогоны | 20 Hz × дни | fast-forward/checkpoint, compressed acceptance profile |
| Fast-forward теряет in-flight state | semantic jump | неразрушающий `advance_ticks` + equivalence test |
| Метрики-константы | report flags | derived flags, sensitivity tests, typed Unavailable |

## 17. Журнал ревью

Раунд 1 (2026-12-21): три независимых ревью (simulation architect, gameplay
systems designer, test engineer) — все **CHANGES REQUESTED**.
Раунд 2 (2026-12-21): повторное ревью того же документа тремя ревьюерами.
Подтверждённые существенные findings внесены; повторные findings раунда 2:

| Finding раунда 2 | Источник | Статус после этой версии |
| --- | --- | --- |
| Policy cadence различался по activity level и противоречил E1 | architect N1 | policy cadence одинаков для всех уровней (§5.9) |
| `advance_to_with_external` не является неразрушающим fast-forward | architect N2 | определён `advance_ticks` через `step_with_external`; semantic jump ограничен (§5.2, §6.3) |
| M8 не имеет ledger budget и независимости от ADR-001 | architect N3 | ledger budget обязателен; cap-crossing → TASK-108 (§8 M8, §12) |
| Persistence vs content executor | architect N4 | задокументированное legacy-исключение (§5.1) |
| Background movement при незагруженных регионах | architect N5 | topology-only transition или bounded transient lease (§5.9) |
| M8 vs TASK-146 владение equilibrium | architect N6 | equilibrium/cross-seed decade → TASK-146; M8 smoke-only (§8 M8) |
| Group activity не имеет владельца | architect N7 | `GroupAffordanceSession` в §5.4/TASK-123 |
| Setup audit допускал near-threshold/co-located setup | test N1 | margin, разные household/лоты, пустые ledgers, audit mutation test (§6.1) |
| Применимость матрицы и чувствительность флагов | test N2 | `Covered(test)`/`N/A(reason)`, injected-failure per flag (§6.7) |
| Канонизация projection неполна | test N3 | per-field таблица классов, non-empty suffix, corrupt-save negative (§6.2) |
| `ticks_per_step` не ограничен; receipt без checkpoint'ов | test N4 | bound + typed validation; receipt перечисляет checkpoints/events (§5.2, §6.4) |
| M4/M8 предикаты не измеримы | test N5 | top compatibility candidate с scores; economy refusal counters; bounds (§8 M4/M8) |
| Performance budget самоназначаемый | test N6 | approval до измерения или characterization-only; save bound (§6.6) |
| Scope Ledger без статуса | test N7 | колонка Status (§6.9) |
| Setup audit конфликтует с непрерывной линией M4–M8 | gameplay N1 | `carried` setup с provenance (§6.1, §8.1) |
| M6→M7 не замкнут по наследнику/estate | gameplay N2 | M7 стартует с pre-death checkpoint и владеет handoff (§8 M7) |
| M6 «от рождения» vs «C с Teen» | gameplay N3 | старт на рождении C, контроль A до Teen (§8 M6) |
| Agency не проверяется в M2/M3/M6/M8 | gameplay N4 | таблица решений §4.2 и критерии milestones |
| Starter home зависит от helper без зависимости | gameplay N5 | TASK-121 создаёт дом, TASK-123 размещает объекты (§5.4) |
| Развод/разрыв партнёрства без владельца | gameplay N6 | TASK-132 владеет dissolution (§5.6) |
| TASK-134 слишком широк для M2 | gameplay N7 | TASK-126 не зависит от 134; Teen-правила расширяются в 134 (§9) |
| Compacted continuation противоречит старому evidence | gameplay N8 | session path запрещает compacted; fixture/harness continuation остаётся (§5.10) |
| Социальная жизнь сведена к courtship | gameplay N9 | friend/rival arc в TASK-130 и групповая активность в TASK-123 |
| F14: ссылки на task-файлы и граф | test/gameplay | task-файлы создаются этой программой; таблица §9 авторитетна для графа |
| DailyPhase утверждение | test F14 | формулировка исправлена (§3.1/§3.3) |

Открытыми остаются только пункты, требующие продуктового решения владельца
(раздел 14) или выполнения дочерних задач. Документ подтверждается владельцем
через TASK-118.
