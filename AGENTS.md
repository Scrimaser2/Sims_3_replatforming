# Repository development harness

Локальный code-first workflow для разработки Rust backend-систем.

`AGENTS.md` содержит только глобальные инварианты и workflow contract. Подробные процедуры принадлежат `.codex/skills/**` и `.codex/references/**`.
- Перед поиском по проекту читай docs/PROJECT_MAP.md если его нет создай при правках актуализируй

## Источники истины

Для текущего поведения использовать:

1. Код, Cargo/workspace configuration, migrations, runtime configuration и другие исполняемые артефакты.
2. Наблюдаемое runtime-поведение, persistence state и logs/traces, если доступны.
3. Выполненные тесты как evidence только для проверенных ими сценариев.
4. Документы после проверки по затронутому контуру.

Для желаемого поведения источником являются текущая постановка и решения, явно подтверждённые в `docs/dev/tasks/TASK-XXX.md`.

При противоречии источников показать расхождение. Не выбирать молча трактовку, меняющую observable behavior.

Не считать:

* код доказательством production/runtime behavior;
* компиляцию доказательством behavioral correctness;
* passing tests доказательством непроверенных сценариев;
* safe Rust доказательством business, authorization или concurrency correctness.

## Размещение правил

* `AGENTS.md` — глобальные инварианты, safety и workflow contract.
* `.codex/skills/**` — процедуры конкретных ролей.
* `.codex/skills/*/references/**` — подробные role-specific правила и примеры.
* `.codex/references/**` — общие инженерные references.
* `docs/dev/**` — локальная история задач, решений и результатов.

Не дублировать подробное правило между `AGENTS.md`, skills и references.

Если правило принадлежит одной роли — оно должно находиться у этой роли.

## Локальный harness

`AGENTS.md`, `.codex/**` и `docs/dev/**` являются локальным harness-слоем и не добавляются в Git без отдельного решения владельца репозитория.

Не хранить в harness:

* секреты;
* credentials;
* токены;
* реальные персональные данные;
* персональные абсолютные пути.

## Repository-first

Перед изменением существующего контура проверить фактические:

* crate/module ownership;
* dependency direction;
* public/serialized contracts;
* persistence и configuration;
* runtime/integration boundaries;
* tests;
* соседние implementation patterns.

Не предполагать заранее framework, async runtime, persistence library, database, Docker, Makefile или конкретную crate structure.

Следовать локальной архитектуре, если её изменение не входит в scope и она не нарушает подтверждённый invariant.

Не создавать новую abstraction, trait, generic layer, shared ownership, synchronization, dependency или `unsafe` без текущей необходимости.

## Module and test-file boundaries

Не допускать новых monster-файлов. `lib.rs` должен оставаться crate facade: общие константы, минимальное wiring/re-export и публичная поверхность; domain/implementation code размещать в named modules по ownership и dependency direction.

При изменении существующего production-файла размером более 800 строк или test-блока более 400 строк сначала оценить декомпозицию. Файлы более 1,200 строк требуют явного решения в task: либо декомпозировать в рамках scope, либо зафиксировать исключение и причину. Размер — сигнал для review, а не единственный критерий разбиения.

Тесты должны следовать тем же границам ответственности: крупные unit-test блоки выносить в отдельные `*_tests.rs` рядом с owning module, а cross-module/API сценарии — в crate `tests/`. Не складывать новые unrelated regression tests в один общий `lib.rs`; при переносе сохранять public/serde/runtime contracts и запускать focused tests после каждого logical move.

Декомпозиция должна быть behavior-preserving и оформляться отдельной task, если затрагивает несколько модулей/crates, public re-exports, serde paths или широкие test suites.

## Workflow

`spec -> impl -> test -> review -> quality -> docs -> done`

Каждый переход требует явного подтверждения пользователя.

`current_step` — уже подтверждённый текущий этап.

`step_status`:

* `ready`;
* `in_progress`;
* `completed`;
* `blocked`.

После завершения этапа оставить прежний `current_step`, установить `step_status: completed` и ждать подтверждения следующего перехода.

Не продвигать workflow автоматически.

При `blocked`, `skip` или возврате назад синхронизировать task workflow log и roadmap согласно `task` skill.

`docs/dev/roadmap.md` — текущий snapshot.

Подробная история находится в task.

## Границы этапов

* `spec` — исследовать затронутый контур и зафиксировать минимальный task-local contract; product code и tests не менять.
* `impl` — реализовать только подтверждённый scope; tests не менять.
* `test` — добавить и выполнить минимальный достаточный test set.
* `review` — сначала findings; код без отдельного запроса не исправлять.
* `quality` — выполнить установленный repository quality workflow.
* `docs` — зафиксировать фактический результат, evidence, unverified surfaces и residual risk.
* `done` — закрыть task и roadmap после подтверждения пользователя.

Подробные правила каждого этапа принадлежат соответствующему skill.

Для широкого refactor/batch scope использовать Scope Ledger согласно workflow references.

## Маршрутизация

* task lifecycle и workflow transitions → `task`;
* architecture/ownership/contracts/persistence/concurrency decisions → `architect`;
* implementation → `backend-dev`;
* tests → `tester`;
* review → `reviewer`;
* defect diagnosis → `debugger`;
* security-sensitive contour → `security`;
* documentation → `doc-writer`.

Явно выбранная пользователем роль имеет приоритет.

Дополнительная роль не меняет workflow stage самостоятельно.

## Rust baseline

Следовать repository-defined:

* Rust edition;
* MSRV;
* Cargo workspace;
* features;
* lint policy;
* dependency policy.

Не менять edition, MSRV, dependency versions или feature policy как побочный эффект другой задачи.

Сохранять существующие public/serialized contracts и runtime semantics, если их изменение не входит в подтверждённый scope.

Не использовать `unsafe` как способ обойти ownership/lifetime design.

Не расширять architecture только ради удовлетворения borrow checker.

Подробные Rust implementation rules находятся в `backend-dev` и engineering references.

## Verification

Использовать только установленный repository workflow.

Не предполагать конкретные Cargo, Docker или Make commands.

Начинать с минимальной проверки, соответствующей текущему этапу и затронутому контуру.

Фиксировать только реально выполненные команды и фактические результаты.

Если после проверки изменились код, schema, configuration, features или contracts, считать затронутое evidence потенциально устаревшим и обрабатывать это через `task`.

## Git safety

Перед началом и завершением этапа проверять:

```bash
git status --short
```

Сохранять pre-existing dirty files.

Не:

* откатывать чужие изменения;
* включать их в task;
* форматировать их;
* исправлять unrelated problems;
* использовать destructive commands без явного запроса;
* добавлять локальный harness в Git index.

Перед formatter/fixer проверить его rewrite scope.

Если безопасно ограничить изменения нельзя — остановиться.
