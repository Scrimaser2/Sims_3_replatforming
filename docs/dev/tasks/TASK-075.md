---
id: TASK-075
title: "Alpha Neighborhood Fixture and Spatial Placement"
status: done
current_step: done
step_status: completed
updated: 2026-10-02
---

# Цель

Создать bounded, авторски заданный neighborhood fixture для alpha: 10 стабильных Sims в 2–4 households, residential homes, минимум один public lot, районную topology и согласованные стартовые позиции. Это отдельный игровой fixture; milestone/demographic characterization остаются своими bounded workloads.

# Зависимости

TASK-074.

# Scope

- Один versioned fixture manifest с seed и bounded household/lot layout; alpha population — ровно 10 Sims и 2–4 households. Изменение существующего `DistrictMilestoneManifest` и его 500-Sim default не входит в scope.
- `replatform-world` остаётся владельцем `DistrictLayout`, regions, lots, buildings, zones, objects и topology. `replatform-simulation` остаётся владельцем Sim identity/household, Sim-to-lot assignment и `WorldState::sim_positions`; app fixture builder связывает эти данные и проверяет согласованность.
- Минимум один residential lot с building/home для каждого household и один distinct public lot; district region membership и lot references должны быть каноничными. Объекты размещаются только если выбранные начальные alpha routines требуют их capability; не добавлять невостребованный интерьер или графические данные.
- Каждому стартовому Sim назначаются существующий household, home lot и позиция в пределах согласованной world location. Cell positions являются частью canonical world state, уникальными для одновременно размещённых Sims и не синтезируются diagnostics/policy-кодом.
- Явная deterministic residency setup для region(s), требуемых стартовым playable workload; ownership transitions остаётся у `StreamingState` API. Число регионов, бюджет и точная топология должны быть минимальны для выбранного fixture и проверяемы без production-scale claims.
- Сохранение fixture через существующие persistence boundaries: обычный save/restore обязан сохранить district, world positions, household homes/lot assignments и streaming state. Compacted snapshot сейчас содержит district/world/context, но не `StreamingState`; acceptance для него — сохранить canonical topology и placement и документировать/проверить восстановление residency по текущему контракту, не требовать byte-for-byte совпадения residency.
- Replay digest сравнивает canonical gameplay state и topology/placement; runtime-only residency/counters не включаются без отдельного решения о replay contract.

# Acceptance

- Valid manifest детерминированно строит ровно 10 Sims, 2–4 households, отдельные residential homes, минимум один public lot и согласованную district topology; invalid shape/reference/capacity отклоняется typed error без частичного результата.
- Для каждого активного Sim существует canonical household, home/assigned lot и стартовая CellId, принадлежащая его зданию по fixture-local cell membership rule; один Sim не может оказаться на чужом lot или на отсутствующей/unloaded world location. Правило membership должно быть представимо текущим `HouseLayout` графом (portal endpoints/object cells) либо явно зафиксировать минимальное additive расширение world contract в impl.
- Повторное построение одного manifest даёт равные canonical `WorldState`, `SimulationContext` и `DistrictLayout`, а одинаковый bounded replay — одинаковый digest. Изменение seed/layout изменяет соответствующие canonical fixture inputs, не ломая инварианты.
- Save/restore сохраняет fixture canonical state, positions, district и runtime streaming leases; compact/materialize сохраняет canonical state/topology/placement и проходит явную residency reconstruction policy.
- Acceptance не заявляет GUI rendering, movement across lots, production world scale, balance или качество игрового дизайна.

# Out of scope

Финальная графика, редактор района, procedural generation, production-scale population, production placement policy, GUI rendering/controls, autonomous routing и movement между lots, изменение default demographic/milestone workloads и production-wide runtime claims.

## Проверенное текущее поведение

- TASK-074 закрыта и по source trace установила: `build_milestone_fixture` назначает всем Sims `context.sim_lots` и household homes, но не инициализирует `world.sim_positions`; его bounded runner не подключает Movement phase/system. Это evidence только для milestone fixture, не всех production callers.
- `crates/app/src/milestone.rs::build_milestone_fixture` строит 1 region, 2 lots, одну Residential zone, без buildings/public places/objects; использует streaming budget 1 и загружает один region. `DistrictMilestoneManifest::default()` задаёт 500 Sims/100 households, поэтому переиспользование или изменение этого default изменило бы другой characterization contract.
- `crates/world/src/lib.rs` владеет typed district topology (`DistrictLayout`, `RegionSnapshot`, `Lot`, `Building`, `Zone`, `WorldLocation`, `StreamingState`); текущий `Lot` может ссылаться на building/public place, а `Building` владеет `HouseLayout` с portal/object cells.
- `crates/simulation/src/types.rs` владеет `WorldState::sim_positions` и `SimulationContext::{sim_lots, household_homes}`. `simulation::movement::set_sim_position` принимает CellId и проверяет Sim identity, но не валидирует district membership; fixture-level consistency validation нужна выше этого primitive.
- Persistence `SavePayload` содержит optional district и streaming; save validation проверяет district/streaming lease references. Compacted snapshot содержит district, world positions и lot/home context, но materialized runtime не восстанавливает `StreamingState` (None). Это существующая разница представлений, не доказательство, что compact path должен сохранять runtime residency.
- В TASK-074 worktree уже был dirty: app demographic/relationship файлы, PROJECT_MAP/roadmap, TASK-074..085 untracked и `target/`; изменения сохранены. Task spec не меняет product code/tests.

## Целевой контракт и решения

- Новая alpha fixture живёт в своём owning app module/fixture boundary и имеет собственную versioned manifest/default; она не меняет existing demographic workload, production placement writers, persistence schema/version или world/simulation public contracts без отдельного обоснования.
- Fixture builder возвращает целостный snapshot только после проверки cross-owner ссылок. Его позиции являются обычным `WorldState` state и должны идти через существующие save/replay paths, а не храниться отдельной декоративной таблицей.
- У каждого household есть ровно один выбранный home lot; household members начинаются на этом home lot. Public lot distinct от residential homes и получает явную ZoneKind::Public / PublicPlace identity согласно выбранной минимальной topology.
- World geometry сейчас не имеет явной универсальной модели lot-cell bounds/ranges. Fixture-local cell membership можно выразить через текущие `HouseLayout` portal endpoints и object cells; если этого недостаточно для выбранного seed layout, impl должен сначала сузить layout либо обосновать additive world contract. Не придумывать глобальную grid/routing abstraction. Acceptance проверяет именно явную локальную связь.
- Streaming residency — runtime state с lease semantics. Save/restore может сохранить его; compaction/materialization вправе реконструировать residency согласно существующему compact contract. Replay digest не должен случайно зависеть от lease counters/last-interest metadata.
- Пользовательская постановка говорит о «2–4 households» и объектах, но не задаёт точный household split, public-lot purpose или список объектов. Spec фиксирует диапазон, homes и один public lot; конкретное 10-Sim распределение и capability objects оставить manifest-level authoring decision в impl. Интерьерные objects добавлять только под принятую routine/capability потребность.

## Критерии текущего spec

- Source owners и несовпадение save vs compact residency зафиксированы.
- Заданы scope, preserved contracts, acceptance, deterministic/replay и persistence expectations.
- Cell ownership/bounds contract и минимальный authoring layout отмечены как design input для impl, а не замаскированы утверждением, что текущий API их уже проверяет.
- Product code, tests и runtime characterization на spec не менялись/не запускались.

## План проверки

- Impl после отдельного явного перехода: реализовать fixture-local manifest/builder/validator; не менять существующий milestone defaults, policy/movement writers, persistence schema или unrelated gameplay systems.
- Test после отдельного явного перехода: invalid manifest/topology, ровно 10 Sims и household membership, homes/public distinction, position-to-location consistency, deterministic construction/digest, save/restore и compact/materialize continuation с отдельно проверенной residency reconstruction.
- Review/quality/docs/done — только после следующих отдельных переходов. Runtime GUI/player behavior и production scale останутся unverified, если отдельные задачи не предоставят такую evidence.

## Вывод spec

TASK-075 определена как самостоятельная bounded playable-alpha fixture после TASK-074: авторская world topology плюс штатные simulation positions, соединённые проверяемым app-level builder. Существующий milestone workload и его defaults не подходят как alpha neighborhood без изменения чужого контракта. Canonical placement должен переживать save/restore и compaction/materialization; runtime region leases следуют различающемуся текущему persistence contract. Product code/tests/runtime не менялись и не запускались. Следующий переход к `impl` требует отдельного явного подтверждения.

## Итог реализации

- Добавлен `crates/app/src/alpha_neighborhood.rs` с versioned manifest, default seed `42`, 10 Sims и настраиваемыми 2–4 households. Household sizes распределяются детерминированно и максимально равномерно.
- Builder создаёт один loaded region, отдельный residential lot/building на household, distinct public lot с public-place identity, зоны, canonical house cell graphs и уникальные стартовые positions в штатном `WorldState`. `SimulationContext` хранит household homes, Sim lot assignments, traits, Active activity и bounded population policy.
- Cross-owner validator проверяет population shape, home/Sim/lot согласованность, lot/region/zone/building references, принадлежность стартовой cell своему building, уникальность позиций, public-lot наличие и loaded residency.
- Добавлен `alpha_neighborhood_replay_digest`, использующий штатный `ReplayDigest` по world/context/district; streaming leases исключены как runtime residency metadata. Добавлен `reconstruct_alpha_neighborhood_streaming` для deterministic residency reconstruction по регионам Sim lots после compact materialization.
- Публичные app exports добавлены в `crates/app/src/lib.rs`. Existing milestone/default demographic workloads, persistence schema, world/simulation crates и tests не изменялись.
- Проверки реализации: `rustfmt --edition 2021 crates/app/src/alpha_neighborhood.rs`; `cargo fmt --all -- --check` — passed; `cargo check -p replatform-app --all-targets` — passed. На первом compile обнаружились и были исправлены неправильный crate import и необоснованный `Clone` derive; тесты не запускались.

До отдельного `test` suite behavioral evidence отсутствовало; текущие focused regressions закрывают bounded fixture/persistence acceptance. Full workspace quality, independent review и GUI/player behavior остаются не заявленными.

## Итог тестирования

- Добавлен отдельный `crates/app/src/test_modules/alpha_neighborhood.rs` с семью focused regressions; product implementation в `test` не менялась.
- Проверены 2/3/4-household manifests, stable construction/world/context/district/streaming, repeated replay digest, seed sensitivity, lease-metadata independence, invalid schema/counts, household/lot/position mismatch rejection, save encode/decode/restore с точным сохранением topology/positions/leases, compact/materialize с точным сохранением canonical placement и восстановлением residency, а также отказ при недостаточном region budget.
- `cargo fmt --all -- --check` — passed.
- `cargo test -p replatform-app alpha_neighborhood_tests --lib -- --test-threads=1` — passed, 7/7; app lib 93 filtered.
- Первый focused прогон прошёл 6/7: дополнительное сравнение replay digest across compaction оказалось строже подтверждённого compact contract, который очищает transient continuation state. Сравнение удалено; required canonical placement/topology/save/restore/residency assertions оставлены. Повторный прогон прошёл 7/7.

На момент завершения первого focused test этапа quality/review ещё ожидали отдельных переходов; последующие результаты и корректировки отражены ниже в журнале этапов.

## Итог повторного review

Два независимых `gpt-6-luna high` субагента выполнили слепые первые проходы по одному кандидату; каждый проверил свой итоговый file-hash lock. Затем Reviewer и Critic изучили finding друг друга, оспорили обоснование и независимо повторно проверили хеши. Перед root adjudication все шесть выбранных file hashes и HEAD `323f07945a3da7bc286ffd79273d54a1e428b9d3` совпали. Aggregate manifest checksum не удалось воспроизвести из доступной сериализации; индивидуальные file hashes были authoritative lock. Код на этапе review не менялся.

- Общий finding: `validate_alpha_neighborhood` не проверяет, что `Building.id` совпадает с ключом `district.buildings`. Изменение только embedded ID проходит текущие topology checks, поскольку cell ownership и lot→building validation используют map key, а не `Building.id`. Это допускает противоречивую embedded/map identity в публично валидируемой fixture topology.
- Reviewer поддержал finding и отдельно отметил, что отсутствие обратной проверки orphan building (строение, на которое не ссылается lot) также допускает лишнюю topology entry; добавить regression на orphan building вместе с ключом/embedded-ID mismatch.
- Critic согласился: аналогичные key/embedded-ID checks уже есть у RegionSnapshot и Lot, а Building остаётся без такой проверки. Предыдущая region/lot consistency finding закрыта corrective impl и test.
- Root adjudication: **CHANGES REQUESTED**. Минимальная коррекция — сравнить каждый `Building.id` с ключом карты; также проверять, что каждое здание имеет reciprocal `Lot.building_id` link согласно одному-building-per-household contract. Добавить focused negative regressions на оба invalid cases. Replay initial-state digest objection из прежнего review не возобновлялся: TASK-075 не задаёт event-driven replay workload.

Хэши непосредственно перед root adjudication: `alpha_neighborhood.rs` `bc7f3a11d7e2977cff0c89bf17989b6262611f077c4947cd3cf670aeeadbc8d6`; `lib.rs` `13f58764f08409fcaebb7ccbbc6ab311f51611e60a8c62c1ca8b2cc3a996f326`; `test_modules/alpha_neighborhood.rs` `35637b290a323113531556b2611381b113a8104b98183086b13cdc475acc0755`; TASK file `09ead01e74afa9dfa27c2cab7c71af2c3ce414c3461b3cf9266c02c58f88c974`; roadmap `ba73d7a6ea79ccdb7e729ab80b225c2d55d9a6767ce6f8e3d2079947dd0e4254`; PROJECT_MAP `c1e4ae3ae41a32be76f2edb1c1741941d6c46e066baed5c70a3bd8bd626c3fc1`.

Repeat review completed with changes requested. Review made no code/test edits. Return to `impl` requires a separate explicit user transition; `quality` remains pending.


## Итог repeat review после corrective test

Кандидат был заблокирован на base HEAD `323f07945a3da7bc286ffd79273d54a1e428b9d3`; все шесть индивидуальных file hashes совпали при старте и перед root adjudication. Два независимых агента `gpt-6-luna high` выполнили blind first pass, затем проверили выводы друг друга. Агенты согласились с household-home finding; review не менял код и не запускал тесты.

- **P2 — household/home topology допускает незамкнутые и shared homes** (`crates/app/src/alpha_neighborhood.rs:263-269, 367-378`). Валидатор проверяет только длину `household_homes`, а membership/home/lot consistency — только для household IDs, встретившихся у Sims. Поэтому корректная по длине home map с ghost keys может пройти, если объявленный household пуст; также household records могут оставаться без Sims. Кроме того, два household могут ссылаться на один home lot, если их Sim lot assignments и позиции согласованы с одним зданием, хотя TASK-075 требует home для каждого household и `separate residential homes`.
- Требуемая коррекция: ключи `household_homes` должны точно совпадать с declared household IDs; каждый declared household должен иметь хотя бы одного Sim; home lot IDs должны быть уникальными между households. Добавить regressions на missing/ghost home key, empty household и shared home lot.
- Reviewer и Critic согласились с незамкнутой household-home mapping и distinct-home gap. Это нарушает acceptance, где назначены 2–4 households и отдельные residential homes для них. Root verdict: **CHANGES REQUESTED**.
- Полные workspace quality, GUI/player behavior и production-scale behavior не проверялись; focused tests ранее прошли 10/10, однако они не покрывают перечисленные household/home mutations.

Candidate hashes перед adjudication: `alpha_neighborhood.rs` `9858844c1a9c3ee03197e49d4820e2fa6c314b0627e954da2fc7795478d8b56d`; `lib.rs` `13f58764f08409fcaebb7ccbbc6ab311f51611e60a8c62c1ca8b2cc3a996f326`; `test_modules/alpha_neighborhood.rs` `72db414ea293ecabf4e6f9ba489e1d48181b5382c6c17184244242749a44d3c6`; TASK file `6522c119b7edd1a0cadd001f1e22297b7ca127950d8f1e5ce973c7df68b8b3f9`; roadmap `46b1a8930dcbfc17023a56a52d399ed4c88a27d1dfd32d7bfc92c60a10a732de`; PROJECT_MAP `b9c6397a3779c62949169fe0a3de76a1ee7541f4a3bac7ddf20a609e4c47cfb3`.

Repeat review completed with changes requested. Corrective `impl` and test require a separate explicit transition.


## Итог repeat review после household-home correction

Свежая пара независимых `gpt-6-luna high` агентов выполнила blind first passes, используя только task contract без прежних review-history sections. Затем оба агента cross-critiqued выводы друг друга. Перед root adjudication base HEAD и все шесть индивидуальных file hashes совпали; тесты на review этапе не запускались и код не менялся.

- **P2 — zone embedded identity не проверяется** (`crates/app/src/alpha_neighborhood.rs:375-386`). Lot разрешает `zone_id` через `district.zones`, после чего валидатор проверяет только `zone.kind`, но не `zone.id == zone_id`. Если изменить только embedded `Zone.id`, canonical map/reference topology расходится, но validator принимает fixture. Reviewer и Critic подтвердили finding. Требуется сверить ключ map/embedded `Zone.id` и добавить negative regression.
- Household-home mapping closure, непустое membership, distinct home lots, duplicate household identity и предыдущие region/building topology checks оценены как закрытые текущим candidate; тесты по этим сценариям ранее прошли focused 14/14, но рецензенты их не перезапускали.
- Replay digest concern был спорным: Reviewer отозвал его после cross-critique, так как contract не определяет event sequence/horizon, а helper даёт стабильный digest canonical initial fixture state. Root не считает это blocker в текущем scope; event-driven replay behavior не подтвержден и не заявляется.
- Critic сообщил, что `Loaded` region с нулевой lease проходит проверку. Reviewer подтвердил mutation, но отметил, что zero-lease `Loaded` разрешён streaming API и узкое acceptance проверяет текущее loaded state; lease-protected eviction policy остаётся residual/runtime question и не поднимается в finding без более узкого contract.
- Root verdict: **CHANGES REQUESTED** по zone key/embedded-ID mismatch. Full workspace quality, GUI/player behavior и production-scale behavior остаются unverified.

Candidate hashes непосредственно перед adjudication: `alpha_neighborhood.rs` `55db628a82b8cba757371d5c84b24ab11908312c0ff04e709f66299daff7111b`; `lib.rs` `13f58764f08409fcaebb7ccbbc6ab311f51611e60a8c62c1ca8b2cc3a996f326`; `test_modules/alpha_neighborhood.rs` `73221847dc0576cbfa9613fc2113adba07b059160bf3287fa74e952428d3e086`; TASK file `5eb687ca91d4ffe5ece89d74a43942645bd74dd57ef9928416bb1104ec93e24d`; roadmap `aedd2b52c7cf27d88e3567bde8857011c053b294375b1a05c1dd70d13c86ada6`; PROJECT_MAP `c72d7452c3b64d363ca9589a2e9d670c81c736fdbf3544d9432379b155f625c6`.

Repeat review completed with changes requested. Return to `impl` requires an explicit transition.

## Corrective impl после review

- После review возврата в `impl` добавлены обратные проверки: ключ region map совпадает с `RegionSnapshot.id`; region lot refs отсортированы строго возрастающе и не повторяются; каждый ref существует в `district.lots` и его `Lot.region_id` совпадает с region; embedded `Lot.id` совпадает с ключом `district.lots`. Существующая обратная lot→region membership проверка сохранена.
- Test-файлы в corrective `impl` не менялись. Предыдущие 7/7 focused tests относятся к candidate до corrective implementation и недостаточны для закрытия finding; требуется отдельный `test` переход с regression для orphan LotId, неверного embedded region identity, дублированных/несортированных membership refs и сохранения valid builder topology.
- На завершении corrective `impl` прошли `rustfmt --edition 2021 crates/app/src/alpha_neighborhood.rs`, `cargo fmt --all -- --check`, `cargo check -p replatform-app --all-targets` и `git diff --check`; behavioral regression ещё не запускались до отдельного `test` перехода. Результат повторных regressions зафиксирован ниже.
- Предыдущий review verdict помечен stale для изменённого validator contour; после test требуется отдельный repeat `review`. Workspace quality, GUI/player behavior и production-scale claims не установлены.

## Итог документации

- TASK-075 реализует отдельный app-owned, schema-versioned alpha neighborhood fixture: manifest по умолчанию использует seed `42`, 10 Sims и 3 households; допустимы 2–4 households. Builder строит residential home/building для каждого household, отдельный public lot, district/region topology, household/lot assignments и уникальные canonical стартовые позиции в обычном `WorldState`.
- Validator проверяет population/home closure и household membership, map key/embedded identity и взаимные ссылки region/lot/zone/building, road/macro-link/object-location topology, уникальность object IDs/позиций и требуемую residency. Ошибочная конфигурация возвращает typed error, а не частичный fixture. Replay helper использует canonical world/context/district state; streaming lease metadata исключена. После compact materialization отдельный helper детерминированно восстанавливает residency в рамках переданного budget.
- Сохранены существующие default demographic/milestone workloads и persistence schema; изменения затронули только app fixture и связанные regression tests. GUI/rendering, movement/routing, production placement и production-scale runtime behavior не входят в acceptance.
- `crates/app/src/test_modules/alpha_neighborhood.rs` покрывает valid 2/3/4-household layouts и deterministic construction/digest; ошибки manifest, household/home membership, duplicate identities и topology references; save/restore; compact/materialize placement и residency reconstruction/budget. Последний зарегистрированный focused suite: 19/19. Полный `cargo test --workspace` на финальном test candidate завершился с exit 0: app lib 112/112 за 495.50 s, performance 9/9, simulation 131/131 и остальные unit/integration/doc targets прошли.
- Quality на этом же test candidate: `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `git diff --check` — успешно. Исправления quality не вносили; product implementation после corrective review не менялся.
- Два независимых `gpt-6-luna high` reviewer/critic выполнили blind passes и cross-critique по corrective fixture candidate; duplicate `WorldState.objects` identity fix одобрен. Отдельный тестовый diff, сокращающий повторные characterization profiles, также получил две независимые `APPROVED` оценки после cross-critique. История промежуточных `CHANGES REQUESTED` и corrective rounds сохранена выше, а не представлена как одобрение ранних кандидатов.
- Characterization suite работает на bounded 500-Sim/100-household workload и проверяет report invariants/repeatability; три прежде повторявших полный набор теста сокращены с 216 до 72 `run_profile` вариантов, сохраняя полный 9-profile matrix в одном тесте. Время полного workspace suite (app lib 495.50 s) — наблюдение о suite, не измерение игрового кадра/шага. Scheduler fast-forward проверен по коду; дорогой actor-target диагностический scan остаётся только структурной гипотезой без профиля.
- Не проверялись GUI/player behavior, rendering, production population/placement, обычный runtime frame/tick performance, профилирование по размеру популяции, concurrent access и deployment behavior. Эти данные нельзя выводить из успешных unit/workspace tests или длительности characterization suite.

## Workflow

| Этап | Состояние |
|---|---|
| spec | completed |
| impl | completed |
| test | completed |
| review | completed (`APPROVED`) |
| quality | completed |
| docs | completed |
| done | completed |

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
|---|---|---|---|---|
| spec | - [x] | completed | 2026-10-01 | Source trace закрепил world/simulation/persistence owners, milestone mismatch, save vs compact residency contract, bounded acceptance и verification plan. Product code/tests/runtime не менялись/не запускались; следующий переход отдельно не подтверждён. |
| impl | - [x] | completed | 2026-10-02 | Corrective implementation after `CHANGES REQUESTED`: `validate_alpha_neighborhood` now rejects duplicate/unresolved macro-link identities, missing endpoint lots/regions or reciprocal endpoint-region memberships, duplicate road-segment IDs and unknown road endpoints, and object locations with unknown object/region/lot or inconsistent building/cell links. Existing validation remains in place. `rustfmt --edition 2021 crates/app/src/alpha_neighborhood.rs`, `cargo check -p replatform-app --all-targets`, and `git diff --check` passed. Tests were not changed or run; focused negative regressions are proposed for the next explicit `test` stage. |
| test | - [x] | completed | 2026-10-01 | Добавлен negative regression на `Zone.id`/map-key mismatch. `cargo test -p replatform-app alpha_neighborhood_tests --lib -- --test-threads=1` passed 15/15 (93 filtered); `cargo fmt --all -- --check` и `git diff --check` passed. Следующий переход отдельно не подтверждён. |
| review | - [x] | completed | 2026-10-02 | Два независимых `gpt-6-luna high` агента проверили весь commit `0bbffda15cae3e9d96779cb415e8719a5a821d4e` от parent `323f07945a3da7bc286ffd79273d54a1e428b9d3` вслепую, затем cross-critique. Оба подтвердили P2: `validate_alpha_neighborhood` пропускает dangling/несогласованные ссылки `macro_link_ids`/`macro_links`, `road_segments` и `object_locations`; malformed topology может пройти как valid. Replay digest finding снят: replay workload/event horizon не определён; test-count finding снят: поздний журнал фиксирует 15/15. Код не менялся, тесты не запускались; `git diff --check` кандидата у critic прошёл. Verdict `CHANGES REQUESTED`; переход к corrective impl требует отдельного подтверждения. |
| impl-repeat-2 | - [x] | completed | 2026-10-02 | Пользователь явно подтвердил `impl` для P2 проверки macro-links, road segments и object locations. Реализация ограничена production validator; app all-targets check и diff check прошли. Test files не менялись; следующий отдельный переход — `test`. |
| test-repeat-1 | - [x] | completed | 2026-10-02 | Добавлены regressions на dangling/missing macro-link IDs, endpoints, link region и reciprocity; dangling/duplicate road-segment endpoints/IDs; valid object location и mismatch object/region/lot/building/cell. `cargo fmt --all -- --check` и `cargo test -p replatform-app alpha_neighborhood --lib -- --test-threads=1` прошли; 18/18, 93 filtered. Непроверенные workspace/runtime surfaces сохранены как residual scope. Следующий переход — `review`, только после отдельного подтверждения. |
| review-repeat-2 | - [x] | completed | 2026-10-02 | Два независимых `gpt-6-luna high` reviewers проверили commit `828b5cbfba2b323d659e5809dc34f90b32089d06` от parent `0bbffda15cae3e9d96779cb415e8719a5a821d4e`, затем взаимно проверили отчёты. Подтверждён P2: BTreeSet membership check допускает duplicate `WorldState.objects` ObjectId; persistence save validation отклоняет тот же payload (`duplicate ObjectId`), значит alpha validator принимает невалидный canonical state. Root verdict `CHANGES REQUESTED`; нужен duplicate-ID check и regression. MacroLink third-region semantics оставлены как open contract ambiguity. Process caveat: reviewers сообщили, что просмотренный diff вывел TASK-075 sections дальше разрешённого contract excerpt; до cross-critique они не видели отчёты друг друга. Код/тесты на review не менялись/не запускались. |
| impl-repeat-3 | - [x] | completed | 2026-10-02 | `validate_alpha_neighborhood` теперь сравнивает число уникальных `WorldState.objects` ObjectId с длиной списка и возвращает `InvalidState` при дублях, до проверки object-location ссылок. `rustfmt --edition 2021 crates/app/src/alpha_neighborhood.rs`, `cargo check -p replatform-app --all-targets` и `git diff --check` прошли. Тесты не менялись и не запускались; следующий отдельный переход — `test`. |
| test-repeat-2 | - [x] | completed | 2026-10-02 | Добавлена `neighborhood_validator_rejects_duplicate_world_object_ids_with_locations`: валидная object-location fixture получает вторую запись с тем же ObjectId и должна вернуть `InvalidState`. `cargo fmt --all -- --check` и `cargo test -p replatform-app alpha_neighborhood --lib -- --test-threads=1` прошли; 19/19 (93 filtered). Production code не менялся на test этапе. Следующий переход — `review`, только после отдельного подтверждения. |
| review-repeat-3 | - [x] | completed | 2026-10-02 | Два независимых `gpt-6-luna high` reviewers проверили commit `bd31f2f967e1e8133817cb8fc8ce5667e14e070f` от parent `828b5cbfba2b323d659e5809dc34f90b32089d06` вслепую по code/test diff, затем cross-critique. Оба согласились, что global duplicate `ObjectId` check соответствует persistence invariant; regression с location покрывает дефект. Critic предложил дополнительный P3 тест для unreferenced duplicate; root adjudication: это не actionable gap, т.к. implementation сравнивает всю длину `world.objects`, вне зависимости от locations. Verdict `APPROVED`. Во время review код не менялся и тесты не запускались; предыдущий test stage прошёл 19/19. Residual: отдельный regression для duplicate ID без object location отсутствует. |
| test-performance-followup | - [x] | completed | 2026-10-02 | Пользователь запросил проверить медленный test и возможную причину в engine. В трёх прежних full-default characterization tests суммарно выполнялось 216 `run_profile` вариантов (3 seeds × 3 horizons × 6 variants; repeatability test вызывал полный matrix дважды). `demographic_characterization_preserves_diagnostic_repeatability` и `demographic_selection_diagnostics_are_bounded_and_repeatable_per_profile` теперь используют один seed, один 10-year horizon и 2 checkpoints; полный 9-profile matrix test сохранён. Две точечные проверки прошли: repeatability — 1/1 за 22.16 s, diagnostics — 1/1 за 11.06 s; `cargo fmt --all -- --check` прошёл. Осталось 72 `run_profile` варианта вместо 216 в этих трёх тестах. Срез scheduler показал semantic fast-forward одним переходом; структурно дорогой путь здесь в app-level characterization (без профилирования его доля не измерена): expanded full-population reachability просматривает actor×target пары и запускается на каждом checkpoint. Engine/runtime code не менялся. Полная workspace suite на изменённом кандидате завершилась позже; результат зафиксирован в `test-full-workspace-followup`. Review одобрен обоими независимыми агентами (см. `review-test-performance`). |
| test-full-workspace-followup | - [x] | completed | 2026-10-02 | По явному запросу пользователя выполнен `cargo test --workspace`; команда завершилась с exit code 0 после обновления двух characterization tests. App lib: 112/112 passed, 495.50 s; performance binary: 9/9; simulation: 131/131; все оставшиеся unit/integration/doc-test targets завершились успешно. Полная workspace test evidence подтверждена; review текущего test diff одобрен обоими независимыми агентами; отдельный quality transition ещё не запрашивался. |
| review-test-performance | - [x] | completed | 2026-10-02 | Два независимых `gpt-6-luna high` reviewer/critic завершили blind first pass по test candidate SHA-256 `b7d1157c2f2c0423f55f83fcc5bf89d6ebeed2a589f635b99e9109cf3047a9c9` относительно base `bd31f2f967e1e8133817cb8fc8ce5667e14e070f`, затем взаимно проверили выводы. Оба verdict `APPROVED`, actionable findings нет. Cross-critique подтвердил, что подробные diagnostics assertions теперь покрывают один профиль вместо девяти; это non-blocking, т.к. отдельный full matrix test сохраняет все 9 profiles, report repeatability, continuation и invariant assertions. Root-cause caveat: source показывает quadratic actor/target reachability scans в app characterization и semantic fast-forward в scheduler, но без profiler evidence нельзя утверждать, что reachability доминирует по времени. `cargo test --workspace` после diff прошёл, 112 app lib tests за 495.50 s и все другие targets успешно. |
| quality-attempt-before-test-optimization | - [ ] | blocked | 2026-10-02 | Пользователь явно подтвердил переход `quality` после одобренного review commit `bd31f2f967e1e8133817cb8fc8ce5667e14e070f`. `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` и `git diff --check` прошли. `cargo test --workspace --quiet` не завершился: три demographic characterization tests превысили 60 секунд параллельно. Два последовательных прогона `cargo test --workspace -- --test-threads=1` оба дошли до `demographic_characterization_preserves_diagnostic_repeatability` и не вывели результат; первый был прерван после более шести минут, повторный — после более 16 минут (оба exit 130, без assertion failure). Корректно адресованный отдельный `cargo test -p replatform-app --lib demographic_characterization_tests::demographic_characterization_preserves_diagnostic_repeatability -- --exact --nocapture` запустил один тест, но результата не было более девяти минут; прогон прерван (exit 130, без assertion failure). Этот quality attempt остановился на полном test suite; после оптимизации тестов полный suite прошёл (см. test-full-workspace-followup). Остальные quality checks нужно повторить после отдельного перехода quality, поскольку test file изменён. Product/test files не менялись. |
| review-history-3 | - [x] | completed | 2026-10-01 | Household-home corrective candidate имел recorded focused 14/14; repeat review подтвердил zone key/embedded-ID gap. Code unchanged during review. |
| review-history-2 | - [x] | completed | 2026-10-01 | Два независимых `gpt-6-luna high` blind reviews и взаимный cross-critique подтвердили отсутствие проверки `Building.id` против map key и допуск orphan building. `CHANGES REQUESTED`; code не менялся, corrective impl ждёт отдельного перехода. |
| quality | - [x] | completed | 2026-10-02 | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` и `git diff --check` прошли. Полный `cargo test --workspace` уже выполнен на том же test candidate после последнего изменения тестов: exit 0, app lib 112/112 за 495.50 s, performance 9/9, simulation 131/131 и остальные test/doc targets успешны. Изменений product code после review нет; тестовый diff cross-reviewed и одобрен. Следующий этап — `docs`, только после отдельного подтверждения. |
| docs | - [x] | completed | 2026-10-02 | Сверены TASK-075 acceptance, app fixture/validator, final alpha regressions, persistence/compaction boundaries, quality commands и независимые review verdicts. Итоговый scope/evidence и runtime/performance residuals добавлены в этот task; roadmap и PROJECT_MAP синхронизированы. GUI, ordinary runtime profiling и production-scale behavior явно оставлены unverified. Следующий переход — `done`, только по отдельному подтверждению. |
| done | - [x] | completed | 2026-10-02 | Пользователь подтвердил `done`; acceptance, tests, review, quality, документация и residual boundaries сверены и зафиксированы. TASK-075 закрыта; GUI/player experience, production-scale behavior и ordinary runtime performance остаются unverified/out of scope. |
