---
id: TASK-080
title: "Aging and Everyday Story Continuation"
status: done
current_step: done
step_status: completed
updated: 2026-10-06
---

# Цель

Добавить в opt-in alpha-сценарий ограниченное продолжение повседневной истории через детерминированное взросление одного runtime-born Sim и один наблюдаемый household-level результат, сохраняя корректность lifecycle/genealogy и продолжения после checkpoint.

# Зависимости

TASK-079.

# Подтверждённое текущее поведение

- `crates/simulation/src/lifecycle.rs::LifeStagePolicy::stage_at` вычисляет `Newborn`, `Adult` или `Elder` из `birth_tick`, текущего `world.time.tick` и двух порогов. Значения по умолчанию: newborn — 7 дней, elder — 70 лет в ticks.
- `register_birth` добавляет Sim в `WorldState.sims`, создаёт `SimLifecycle` и `LifecycleEventKey::Birth`; одинаковое повторное применение рождения идемпотентно. `advance_lifecycle` пересчитывает сохранённую стадию активных Sim и пишет строковый `TraceEvent` при изменении стадии. Постоянной typed записи перехода стадии сейчас нет.
- `is_live_policy_eligible` сохраняет совместимость с Sim без lifecycle record; для записанных Sim допускает только живые стадии Adult/Elder. Это влияет на существующие autonomous policy consumers.
- `retire_sim` терминально помечает lifecycle record, сохраняет историческую запись, удаляет Sim и его активные position/movement/activity/lot/traits/emotions/work/social references. `plan_estate`/`apply_estate` в `crates/simulation/src/estate.rs` поддерживают ограниченные disposition для household assets и пустого household; последняя смерть при economy references отклоняется без отдельной policy.
- `GenealogyState` хранит bounded parent→child edges; валидатор принимает ссылки на активных и исторических Sim, поэтому удаление умершего Sim из active collection не должно удалять genealogy.
- Persistence snapshot включает lifecycle, genealogy, world и simulation context. Save/restore и compact/materialize уже сохраняют эти состояния; TASK-079 и `crates/app/src/integrated_society.rs` демонстрируют deterministic checkpoint continuation как pattern, но не доказывают сценарий пересечения aging boundary в этой задаче.
- Household membership находится в `Sim.household`; отдельного списка members нет. `household_members` выводит состав из активных Sim. Household transitions принадлежат Simulation; app alpha orchestration находится в `crates/app`. Находящиеся в репозитории app fixtures устанавливают короткий `newborn_ticks` для сценарного перехода.
- Проверены локальные crate/workspace manifests: Rust edition 2021, MSRV 1.94; simulation зависит от world и serde/runtime crates workspace. В ходе `spec` команды build/test не запускались.
- Runtime/GUI/production поведение не наблюдалось; выводы этого spec ограничены source, manifest и существующими tests/fixtures.

# Целевой контракт

- Включённый только для opt-in alpha сценария, ограниченный по числу участников и горизонту прогон детерминированно проводит runtime-born Sim через `Newborn → Adult` на явно заданном tick. Default runtime policy и общая mortality law не меняются.
- Переход стадии один раз представлен typed lifecycle/story provenance с tick и SimId; повторный проход на том же состоянии не создаёт дубликат. Существующая string trace может оставаться диагностическим сигналом, но не является единственным typed evidence.
- Household consequence ограничен одним взрослым участником: после Adult boundary он становится доступен существующей bounded household/social policy и участвует в одном детерминированном household-level outcome. Точный тип outcome требует продуктового выбора (см. открытый вопрос); до фиксации этого выбора scope не включает изменение членства/домашнего лота/экономического владения.
- Lifecycle active/historical state, существующая genealogy и derived household membership остаются согласованными. Терминальная смерть, удаление genealogy edge, наследование/перевод economy assets и изменение household membership не выводятся автоматически из aging.
- Сохранение checkpoint непосредственно перед boundary и продолжение после restore дают тот же typed event, household outcome и canonical state, что и uninterrupted run. Повторное применение или replay не дублирует event/outcome.
- Любые unsupported/deferred lifecycle пути явно отражены в alpha result, а не выдаются за проверенное поведение.

# Границы

В scope: alpha-only bounded fixture/orchestration и минимальные lifecycle/story contracts для typed provenance и идемпотентного boundary crossing, если существующих persistent типов недостаточно; тестирование этих контрактов на следующих этапах.

Вне scope: общая демография/population balancing, mortality scheduling/law, advanced genetics, массовые aging migrations, экономическое наследование, полная система household membership transition, GUI/player flow и production runtime.

Сохранить без изменений: legacy worlds без lifecycle records, default lifecycle policy, существующие birth/death semantics и serialized compatibility. Если потребуется изменение persisted shape, новые поля должны быть backward-compatible через serde defaults и покрыты save/restore/compaction tests; destructive migration не предполагается.

# Архитектурное решение для реализации

Оставить владельца возрастной стадии и persistent lifecycle state в `replatform-simulation::lifecycle`; app владеет opt-in story fixture/orchestration и report; persistence остаётся generic snapshot/restore владельцем. Не вводить новую crate/trait или вторую систему времени. Порог брать из существующего `LifeStagePolicy`, а сценарный manifest задаёт компактный deterministic горизонт и checkpoint boundary. Typed persistent event/provenance расширять только если app-only result не обеспечивает replay/idempotency после restore.

Async/concurrency: текущий сценарий последовательный, shared mutable canonical state; отдельный async/parallel execution не требуется. Lifecycle переход и household outcome должны применять изменения последовательно через owning Simulation API.

# Критерии приёмки

- Одинаковый seed/manifest даёт один Adult переход и один согласованный typed provenance на заранее объявленном tick; повторный прогон совпадает.
- Household consequence имеет bounded deterministic selection/outcome и проверяется вместе с lifecycle eligibility; никакой неявной смены Sim.household или economy ownership.
- Lifecycle и genealogy validators принимают итоговый state; ссылки на участника продолжают корректно разрешаться после перехода.
- Restore checkpoint до Adult boundary и продолжение дают тот же результат и не дублируют событие; если выбирается компактное сохранение для alpha path, materialize continuation также совпадает.
- Unsupported/deferred paths отражены в report; фактические test/build/runtime доказательства фиксируются только на соответствующих этапах.

# План проверки

- `test`: focused simulation lifecycle regression для exact boundary/idempotency/typed evidence; app integration regression для bounded household result и deterministic повторения; persistence save/restore и checkpoint continuation через boundary (compaction — если alpha path использует её).
- Сверить затронутые serde contracts и legacy payload defaults; проверять validators для lifecycle, genealogy, households и population в соответствующем path.
- Runtime GUI/production smoke не считается частью этой задачи и не будет заявляться на основании fixture или tests.

# Итог реализации

- Реализован opt-in сценарий в `crates/app/src/aging_story.rs`; regression tests находятся в `crates/app/src/test_modules/aging_story.rs`. В `replatform-simulation` владельцы lifecycle/household API не менялись.
- После runtime birth сценарий детерминированно проводит одного child через Adult boundary (в smoke `adult_tick=4`) и применяет выбранный вариант B: присоединяет взрослого к household его единственного генеалогического родителя через существующий Simulation API. Report содержит typed `AdultTransition` и `HouseholdJoined` evidence.
- Повторное продолжение из уже достигнутого boundary отклоняется до продвижения времени, lifecycle/household mutation и добавления report provenance. Pre-boundary checkpoint restore/replay остаётся равным непрерывному запуску.
- Persistence/serde schema и публичные simulation contracts не менялись; persistent provenance не добавлялась. Новый сценарий остаётся opt-in и не меняет default lifecycle policy. Новые crates/dependencies, unsafe, FFI и async/concurrency paths не вводились.
- Изменённые product files в candidate commit `9eabc347e976cb1cbecfb711f9f6e75a1d6fd994`: `crates/app/src/aging_story.rs`, `crates/app/src/test_modules/aging_story.rs`.
- Quality: fmt, all-target workspace check, full workspace Clippy `-D warnings`, serial full workspace tests, default headless и opt-in aging headless прошли. App suite 124/124 (559.78s), performance 9/9, simulation 131/131, остальные unit/integration/doc-test targets прошли. Default replay: tick 1728015, hash `2770317950806873674`, digest `628143981352285991`. Aging smoke: `HouseholdJoined`, repeat/continuation equal и lifecycle/genealogy/households validators valid. Точные команды зафиксированы в строке `quality` журнала.
- Review: два независимых reviewer/critic с взаимной критикой одобрили exact candidate без findings. Residual: lifecycle persistence validator не сверяет сохранённую stage с policy-derived stage/time для произвольного malformed snapshot; app report provenance не является durable cross-process identity.
- Не проверялись GUI/player flow, production runtime/deployment и production-scale behavior. Эти границы остаются за пределами подтверждённого alpha evidence.

# Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
|---|---|---|---|---|
| spec | - [x] | completed | 2026-10-06 | Проверены lifecycle/genealogy/household/persistence owners и alpha continuation pattern; зафиксированы bounds, compatibility, acceptance и verification plan. Выбор одного household-level outcome явно оставлен продуктовым вопросом; рекомендация A записана. |
| impl | - [x] | completed | 2026-10-06 | После post-boundary replay finding `continue_story` теперь отклоняет child, чья сохранённая lifecycle stage уже не `Newborn`, до продвижения времени, lifecycle mutation, household policy и report provenance. Так повторное применение не создаёт ложный AdultTransition или новый household outcome; ordinary runner по-прежнему продолжает только из pre-boundary checkpoint. `rustfmt --edition 2021 crates/app/src/aging_story.rs` и `git diff --check` прошли. Начатый `cargo check -p replatform-app --bin replatform-headless` ожидал build-directory lock и был прерван пользователем, поэтому его результат не засчитан; app compilation completed during the test command below. |
| test | - [x] | completed | 2026-10-06 | Добавлена post-boundary regression: первый проход возвращает HouseholdJoined и 2 provenance entries; повтор на завершенном state отклоняется с `aging story adult boundary was already applied`. `rustfmt --edition 2021 crates/app/src/test_modules/aging_story.rs` прошёл. Первый запуск focused команды не скомпилировался из-за ошибочного `.clone()` для non-Clone `SimulationContext`; test setup исправлен без product changes. Повтор `cargo test -p replatform-app --lib aging_story::tests:: -- --test-threads=1` — 6/6 passed. `cargo run -p replatform-app --bin replatform-headless -- --aging-story-alpha` — успешно: adult_tick=4, HouseholdJoined, repeat/continuation equal, lifecycle/genealogy/households validators true. `git diff --check` прошёл. GUI/production не проверены. Предыдущий review candidate invalidated этим impl и ожидает повторного review. |
| review | - [x] | completed | 2026-10-06 | Два независимых blind reviewer/critic (`gpt-6-luna high`) проверили commit `9eabc347e976cb1cbecfb711f9f6e75a1d6fd994` против parent `753082a0541d8627b1b31c36fc3ad341a8fa6a65`; exact diff SHA-256 `e247b4f63e931bf45810d206f3f56c17cd2ef768d08efd5d88c5f71aaf14ef6a` и оба file hashes сверены до/после; paths только `aging_story.rs` и `test_modules/aging_story.rs`. Оба дали APPROVED без findings; reciprocal critique сохранил общее согласие. Проверили, что guard останавливает post-boundary state до новой provenance/outcome, а pre-boundary snapshot restore/replay остаётся детерминированным. Residual: persistence validator допускает несогласованность сохранённой `stage` и policy-derived stage/time; `continue_story` отказал бы такому malformed-but-accepted состоянию, но helper private и runner создаёт/restore-ит согласованный checkpoint. App report provenance не является durable cross-process event identity; GUI/production и broader workspace quality не проверялись. Тесты/build в review не запускались; использовано test evidence 6/6 и opt-in headless `adult_tick=4`. |
| quality | - [x] | completed | 2026-10-06 | На unchanged source commit `9eabc347e976cb1cbecfb711f9f6e75a1d6fd994` прошли `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, serial `cargo test --workspace --quiet -- --test-threads=1`, default и TASK-080 opt-in headless runs, `git diff --check`. Workspace tests завершились без failures: app lib 124/124 (559.78s), performance 9/9, simulation 131/131, а также все остальные unit/integration/doc-test targets прошли. Default headless: tick 1728015, replay hash 2770317950806873674, digest 628143981352285991. Aging alpha: adult_tick=4, HouseholdJoined, repeated_equal/continuation_equal и lifecycle/genealogy/households validators true. Source paths остались чистыми; сохранены unrelated локальные harness изменения и untracked `.DS_Store`/`target`. GUI/production runtime не проверялись. Ожидается отдельный переход к `docs`. |
| docs | - [x] | completed | 2026-10-06 | В task зафиксированы фактическое поведение варианта B, изменённые product files, неизменность persistence/serde и default lifecycle contracts, полный quality evidence, review result, residual risks и unverified GUI/production surfaces. `docs/PROJECT_MAP.md` и roadmap синхронизированы. Product code не менялся на docs этапе. Ожидается отдельный переход к `done`. |
| done | - [x] | completed | 2026-10-06 | TASK-080 закрыта после выполнения всех workflow gates. Variant B, candidate-bound review, full quality и implementation/docs evidence зафиксированы; acceptance выполнены в пределах opt-in alpha scope. Residual: произвольный malformed snapshot может содержать несогласованную lifecycle stage/time; report provenance не является durable cross-process identity; GUI/player flow, production runtime/deployment и production-scale behavior не проверялись. |
