---
id: TASK-087
title: "Beta Product Contract and Exit Criteria"
status: in_progress
current_step: test
step_status: completed
updated: 2026-10-11
---

# Цель

Согласовать небольшой, проверяемый контракт beta до добавления нового gameplay scope.

## Основание

`PROJECT_PLAN.md` задаёт общий замысел симуляции района; TASK-085 является ограниченным alpha package gate. В текущем roadmap beta acceptance contract не зафиксирован. Поэтому размеры мира, аудитория, платформы и степень управления ниже являются решениями для явного выбора, а не установленными фактами.

## Целевой результат

Единый beta brief задаёт целевого игрока, платформы, стартовый игровой цикл, содержание мира, автономный режим, поддерживаемые действия игрока, требования к сохранениям, допустимые ограничения и beta exit criteria.

## Обязательные решения spec

- Платформы и минимальная поддерживаемая среда.
- Наблюдательский, приоритетный или прямой стиль управления; можно выбрать сочетание с чёткой границей.
- Минимальный игровой цикл и доступный контент.
- Продолжительность автономного acceptance-прогона, workload/seeds и заранее заданные пороги.
- Beta blocker, допустимые known issues и способ собирать отчёт о проблеме.
- Какие alpha residuals являются beta blockers, включая GUI и save/load.

## Утверждённый beta-контракт

### Решения владельца продукта

- **Платформа:** beta для Mac с Apple Silicon. Минимальная версия macOS и минимальная конфигурация памяти пока не определены.
- **Управление:** игрок управляет одним или несколькими своими персонажами; остальные Sims автономно живут своей жизнью.
- **Продуктовый ориентир:** классический The Sims 3. Это ориентир по ощущению life-sim и управлению персонажами, а не обязательство повторить весь объём или набор функций The Sims 3.
- **Alpha residuals:** ответ «да» на вопрос о блокерах трактуется как beta-blocker для всех перечисленных пунктов TASK-086: доступный игроку GUI save/load, индивидуальная визуальная различимость Sims, чистый first-run запуск вне checkout и сохранённая GUI-запись/артефакт acceptance-прогона. Последний пункт — требование к доказательству acceptance, а не игровая функция.

### Workload: вариант B выбран владельцем продукта (2026-10-11)

Основной acceptance workload:

- 10 Sims, 30 игровых дней, обычная скорость.
- Игрок управляет сначала одним Sim, затем группой; прочие Sims продолжают автономную жизнь.
- 5 фиксированных seed; checkpoints в начале и на днях 1, 7 и 30.
- Save/load continuation на дне 7 с равным продолжением обеих ветвей.
- Каждый запуск привязан к версии сценария, build digest, seed и конфигурации платформы. Отчёт сравнивается по канонизированным стабильным данным; transient differences перечисляются заранее.

Короткий вариант A (10 Sims / 3 дня / 3 seeds) остаётся быстрым smoke, не заменяет beta acceptance. Расширенный вариант C (10 Sims / 90 дней / 5 seeds) не входит в обязательный beta exit gate. TASK-084 workload 100 Sims / 365 дней остаётся отдельным semantic engineering gate и не заменяет GUI/gameplay acceptance обычной скорости.

### Beta exit criteria

1. **First run:** релизный пакет запускается вне checkout на поддерживаемом Apple Silicon Mac три раза подряд без ручных действий разработчика. Evidence: модель/ОС, digest пакета, видеозапись GUI-сценария.
2. **Основной игровой цикл:** пользователь через GUI может выбрать управляемого Sim, выдать, отменить и завершить доступное действие, увидеть игровой результат и переключить активного персонажа. Полный набор beta-действий перечисляется в beta content manifest до начала acceptance.
3. **Читаемость Sims:** каждый из 10 Sims workload отдельно выбирается в UI, однозначно связывается с карточкой/state и различим в world view среди других видимых Sims по понятному игроку cue (внешность, маркер или выбранное состояние/подсветка). Видео должно показать для каждого stable ID соответствующую карточку и его единственное однозначно различимое представление в мире; одного присутствия модели/маркера недостаточно.
4. **Автономность/стабильность:** на каждом из 5 seeds за 30 игровых дней — 0 аварий, 0 потерь/порчи сохранений, 0 нарушений runtime invariants; отчёт показывает по каждому Sim завершённые автономные действия и applied effects. Повторный запуск с тем же seed даёт равный канонизированный отчёт. Порог достаточной игровой активности остаётся открытым критерием TASK-088 и должен быть утверждён до запуска workload B.
5. **Save/load:** player-visible GUI flow на release build сохраняет прогресс на дне 7, полностью завершает приложение, после повторного запуска загружает сохранение через GUI и показывает восстановленное состояние. Пошаговая видеозапись подтверждает путь игрока. Для каждого из 5 seeds checkpoint дня 7 загружается, stable state совпадает с сохранённым, а исходная и загруженная ветви дают эквивалентный результат после одинаковых 23 игровых дней. Любые исключённые transient fields задокументированы до прогона. TASK-093 владеет GUI acceptance, TASK-088 — seed continuation/state comparison.
6. **Дефекты:** перед beta нет открытых P0/P1. P2/P3 перечислены с owner и workaround либо явным принятием риска владельцем продукта.
7. **Performance:** перед performance acceptance зафиксировать численные p95 frame-time и peak-memory бюджеты на минимальной целевой конфигурации; затем каждый бюджет должен пройти на том же release build и workload B. Пока цифры и минимальная конфигурация не установлены, release performance gate остаётся deferred и TASK-094 не может закрыть beta acceptance.
8. **Issue report/privacy:** на release candidate выполнить обязательный локальный collector; до создания bundle он показывает полный состав файлов/метаданных и позволяет исключить save и logs; save включается только после отдельного явного действия. Проверить обязательные metadata-поля (build version/digest, Mac model, macOS, seed/day, repro steps); относящиеся logs входят по умолчанию, но могут быть исключены. Итоговый manifest подтверждает включение логов, opt-in включение save и выбранные исключения. TASK-094 обязана включить этот check в свой release acceptance/evidence plan и собрать evidence; отсутствие collector receipt блокирует итоговый beta PASS.

Точный minimum macOS/RAM и численные performance бюджеты отложены до profile/build matrix на Mac M1 (первый целевой Apple Silicon профиль согласно `PROJECT_PLAN.md`). Причина: TASK-086 проверяла GUI на M1 Pro/macOS 26.3.1, но не измеряла frame-time/память и не устанавливала нижнюю границу ОС/памяти. TASK-092 должна определить budgets до финального pass/fail прогона, TASK-094 — зафиксировать минимальную конфигурацию и подтвердить release-сценарий на ней. Профилирование даёт basis для бюджета; численные лимиты утверждаются до финального acceptance прогона и не подгоняются после его результата.

### Blockers и отчёты: предложения приняты как контракт

- **P0 blocker:** потеря/порча сохранения, невосстановимый прогресс, повреждение данных или воспроизводимый crash при обычном игровом цикле.
- **P1 blocker:** нельзя пройти или продолжить обязательный игровой цикл; выбранный Sim/его действие неуправляемы; автономные Sims систематически не продвигают состояние; first-run или GUI save/load не работает на поддерживаемой конфигурации.
- **P2:** заметное нарушение качества с работающим обходным путём; допустимо только с опубликованным workaround и владельцем исправления.
- **P3:** косметическая/редкая проблема без влияния на сохранность или завершение цикла; допускается в известном списке проблем.
- **Путь отчёта:** обязательный документированный локальный сборщик; внутриигровая команда «Сообщить о проблеме» может быть добавлена как удобная точка входа. Бандл содержит версию и digest сборки, модель Mac, версию macOS, seed, игровой день, шаги воспроизведения и относящиеся к нему логи; сохранение прикладывается только по явному действию пользователя. Перед сбором показать состав бандла и дать исключить сохранение/логи.

### Отложенные решения и владельцы

1. Минимальная macOS и RAM: зафиксировать в TASK-094 по build/clean-run matrix. Численные p95 frame-time/peak-memory пороги: TASK-092 определяет и утверждает до финального workload run, TASK-094 подтверждает на release candidate. До этого бета не может получить итоговый `PASS`.
2. Точный beta content/action manifest: определить в TASK-093 до GUI acceptance; обязательные системные блокеры (save/load, индивидуальная читаемость Sims, автономная жизнь прочих Sims, clean first run) уже заданы этим контрактом.
3. TASK-088 использует workload B и перечисленные checkpoints/continuation; TASK-092 закрывает long-run stability/balance и performance budget evidence; TASK-093 проверяет GUI readability/content manifest; TASK-094 — clean package, first-run, issue-report path, минимальную платформу и итоговый candidate gate.

## Acceptance criteria

1. Ответственный за продукт подтверждает решения из списка выше.
2. Каждый beta exit criterion измерим, воспроизводим и имеет назначенный evidence source.
3. Для каждой deferred capability указано, почему она не блокирует beta.
4. Task breakdown зависимостей обновлён до начала реализации.

### Матрица acceptance и evidence

| Критерий | Минимальное evidence | Владелец evidence |
| --- | --- | --- |
| First run | Release manifest/digest, устройство и macOS, три чистых запуска вне checkout, GUI-видеозапись | TASK-094 |
| Core gameplay loop | Зафиксированный action/content manifest и GUI-прохождение действий с результатом и переключением управляемого Sim | TASK-093 |
| Читаемость Sims | Для каждого из 10 stable IDs: UI selection/card mapping и запись видимого world-view cue, однозначно отличающего выбранного Sim от других Sims в сцене | TASK-093 |
| Автономность/стабильность | 5 seed reports с causal chain per Sim, counts completed actions/applied effects, crashes и invariant violations; повторяемость отчётов | TASK-088 |
| Save/load | GUI-видеозапись: сохранить day-7 state, завершить и заново запустить release app, загрузить state через UI; для каждого seed — snapshot, stable-state comparison и равное 23-дневное продолжение; transient exclusions зафиксированы заранее | TASK-093 (GUI), TASK-088 (continuation) |
| Defects | Beta known-issues report с severity/owner/workaround; P0/P1 open count = 0 | TASK-094 |
| Issue report/privacy | Выполненный release collector, предпросмотр состава, bundle manifest с обязательными полями и подтверждёнными opt-in save / исключениями save/logs | TASK-094 |
| Performance | На минимальной конфигурации release build/workload B: измеренные p95 frame-time и peak memory против утверждённых до финального прогона budgets | TASK-092 (budget/evidence), TASK-094 (release gate) |

### Pre-run lock и deferred evidence

- TASK-088 обязан закрепить пять seed IDs, canonicalization rules, save/load stable-field set и autonomy activity threshold до первого workload B запуска; запрещено выбирать/менять пороги после просмотра результатов.
- TASK-093 обязан зафиксировать полный action/content manifest до GUI acceptance. Пока он не готов, criterion 2 не имеет закрытого test set.
- TASK-094 обязан установить minimum macOS/RAM и перед beta acceptance зафиксировать release artifact, first-run и GUI save/load. Его acceptance/evidence plan обязан включить issue-report/privacy criterion; release run сверяет collector bundle manifest с обязательными полями, opt-in save и выбором исключить save/logs. Без этого evidence итоговый beta PASS запрещён. TASK-086 не доказывает minimum OS/RAM или frame-time/memory budgets: он охватывал M1 Pro/macOS 26.3.1 без таких измерений.
- Эти deferred inputs не блокируют подготовительные characterization/design tasks, но блокируют фактический workload B pass и итоговый beta PASS до фиксации.

## Previous test evidence (candidate before corrective impl)

2026-10-11: static document contract check — 8 assertions passed on the prior candidate, before review corrections. It checked active workflow state, selected workload, evidence rows, pre-run threshold/canonicalization ownership, GUI manifest ownership, platform/release-gate ownership, deferred performance fail-closed behavior, and task/roadmap state agreement. This receipt is historical and does not validate the current corrective contract; rerun an updated static check only after explicit transition to `test`.

Exact command:

```sh
python3 -c 'from pathlib import Path; r=Path("docs/dev"); a=(r/"tasks/TASK-087.md").read_text(); b=(r/"roadmap.md").read_text(); c=(r/"tasks/TASK-088.md").read_text(); d=(r/"tasks/TASK-093.md").read_text(); e=(r/"tasks/TASK-094.md").read_text(); assert "current_step: test\nstep_status: completed" in a; assert "10 Sims, 30 игровых дней, обычная скорость" in a and "5 фиксированных seed" in a; assert all(x in a for x in ["| First run |","| Core gameplay loop |","| Читаемость Sims |","| Автономность/стабильность |","| Save/load |","| Defects |","| Performance |"]); assert "TASK-088 обязан закрепить пять seed IDs" in a and "Thresholds и workload утверждены до выполнения characterization" in c; assert "TASK-093 обязан зафиксировать полный action/content manifest" in a and "beta core loop проходим" in d; assert "TASK-094 обязан установить minimum macOS/RAM" in a and "Чистая установка и запуск пройдены" in e; assert "TASK-094 не может закрыть beta acceptance" in a; assert "| [TASK-087](tasks/TASK-087.md) | Beta Product Contract and Exit Criteria | in_progress | test / completed |" in b; print("PASS: 8 contract/dependency checks")'
```

Result: `PASS: 8 contract/dependency checks`. This is contract/document validation only; it does not exercise game runtime, GUI, save/load, or beta workload behavior. Those require the owned TASK-088/093/094 acceptance runs.

## Corrective test evidence

2026-10-11: static document contract/dependency check — 10 assertions passed against the corrective contract. It verifies stage/roadmap agreement, dependency task links, selected workload, all eight exit criteria/evidence rows, GUI save/load, per-Sim visual identity, issue-report/privacy handling and ownership, deferred performance fail-closed behavior, and separation of historical evidence from the current candidate. This does not exercise game runtime, GUI, persistence, save/load behavior, or workload B.

Exact command (run from repository root):

```sh
python3 - <<'PY'
from pathlib import Path
root = Path('docs/dev')
task = (root / 'tasks/TASK-087.md').read_text()
roadmap = (root / 'roadmap.md').read_text()
t088 = (root / 'tasks/TASK-088.md').read_text()
t093 = (root / 'tasks/TASK-093.md').read_text()
t094 = (root / 'tasks/TASK-094.md').read_text()
assert 'current_step: test' in task and any(f'step_status: {state}' in task for state in ('in_progress', 'completed')) and any(f'| in_progress | test / {state} |' in roadmap for state in ('in_progress', 'completed'))
assert all((root / f'tasks/TASK-{n}.md').is_file() for n in ('088', '093', '094')) and 'после решения TASK-087' in t088 and 'TASK-087' in t093 and 'acceptance определяются только TASK-087' in t094
assert '10 Sims, 30 игровых дней, обычная скорость' in task and '5 фиксированных seed' in task and 'одинаковых 23 игровых дней' in task
assert all(key in task for key in ('| First run |', '| Core gameplay loop |', '| Читаемость Sims |', '| Автономность/стабильность |', '| Save/load |', '| Defects |', '| Issue report/privacy |', '| Performance |'))
assert 'player-visible GUI flow' in task and 'полностью завершает приложение' in task and 'загружает сохранение через GUI' in task and 'TASK-093 (GUI), TASK-088 (continuation)' in task
assert 'различим в world view' in task and 'для каждого stable ID' in task and 'однозначно отличающего выбранного Sim' in task
assert 'локальный collector' in task and 'позволяет исключить save и logs' in task and 'save включается только после отдельного явного действия' in task and 'относящиеся logs входят по умолчанию, но могут быть исключены' in task
assert 'TASK-094 обязана включить этот check' in task and 'отсутствие collector receipt блокирует итоговый beta PASS' in task and '| Issue report/privacy |' in task
assert 'release performance gate остаётся deferred и TASK-094 не может закрыть beta acceptance' in task and 'TASK-092 (budget/evidence), TASK-094 (release gate)' in task
assert 'Previous test evidence (candidate before corrective impl)' in task and 'does not validate the current corrective contract' in task
print('PASS: 10 corrective contract/dependency assertions')
PY
```

Result: `PASS: 10 corrective contract/dependency assertions`.
## Scope / ограничения

Эта задача утверждает контракт и границы, не реализует игру и не выбирает механику молча. При отсутствии ответа на продуктовые решения фиксируются открытые вопросы, а переход к зависимым implementation tasks не начинается.

## Previous review findings (candidate `9bda2a476dec4add019a0f49a6b73c10acc8a808`)

Candidate: `9bda2a476dec4add019a0f49a6b73c10acc8a808` (`docs(task): define beta contract and exit criteria`). Два независимых `gpt-6-luna high` review были проведены вслепую до обмена отчётами; каждый рецензент затем отдельно проверил findings другого. Все три finding подтверждены при взаимной критике.

1. **P1 — GUI save/load blocker не связан с явным GUI acceptance evidence.** TASK-087:38 и :75 называют доступный игроку GUI save/load beta blocker. Критерий :58 и matrix :93 проверяют snapshot, сравнение stable state и продолжение ветвей под TASK-088, но не требуют пройти сохранение/загрузку через GUI. Criterion :55 упоминает продолжение после перезапуска, однако matrix row :90 GUI save/load не фиксирует. Поэтому headless/internal restore evidence может пройти при всё ещё недоступном игроку save/load UI, отмеченном в TASK-086:39,:64. Требуемое исправление: явный player-visible GUI save/load шаг и соответствующее evidence/owner.
2. **P1 — blocker визуальной различимости Sims не измерен.** TASK-087:38 объявляет индивидуальную визуальную различимость beta blocker. Criterion :56 и matrix :91 проверяют выбор stable IDs и сопоставление карточек с world representations, но не проверяют, способен ли игрок различить каждого Sim в world view. TASK-086:52,:64 фиксирует 10 строк, но лишь 3 различимые позиции маркеров и неподтверждённую визуальную разделимость. Требуемое исправление: явная проверка различимости каждого stable ID в сцене и видео, по заранее определённому визуальному cue.
3. **P2 — обязательный issue-report/privacy flow не имеет release exit check.** TASK-087:70 задаёт local collector, обязательные поля бандла и раскрытие состава с исключением save/logs; :76 и :101 назначают путь TASK-094. Однако exit criteria/matrix TASK-087:54–60,:89–95 не требуют пройти collector и проверить поля/согласие/исключение; TASK-094:28–31 тоже не закрепляет эти checks. Требуемое исправление: измеримый TASK-094 acceptance/evidence row либо явное снятие требования с beta gate.

**Вердикт прежнего кандидата: CHANGES REQUESTED.** Независимые выводы и перекрёстная критика совпали по трём findings; контраргументы не сняли разрывы. Review ограничен контрактом и документацией. Runtime, GUI, persistence/save-load и workload B не проверялись; тесты не запускались. Reviewer B дополнительно сообщил об успешном `git diff --check`; это единственная выполненная ими проверка.

## Corrective impl

По явному переходу владельца `review -> impl` от 2026-10-11 beta acceptance/evidence исправлены в рамках исходного document-only scope: GUI save/load привязан к player-visible save, cold relaunch и UI load; каждый Sim обязан иметь различимый in-world cue для своего stable ID; обязательная проверка local issue collector/privacy добавлена в exit criteria и evidence matrix с владельцем TASK-094. Сохранены исходные findings как review evidence. Product code/tests не менялись. Предыдущий static contract check и review относятся к прежнему кандидату и не подтверждают эти corrective edits; следующая требуемая стадия — `test` после отдельного подтверждения.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-10-09 | Подготовлены области обязательных beta-решений и критерий измеримости; конкретные продуктовые значения требуют подтверждения владельца до `impl`. |
| impl | - [x] | completed | 2026-10-11 | В corrective document-only impl исправлены три contract/evidence gap: player-visible GUI save/quit/relaunch/load; различимый world-view cue для каждого из 10 stable IDs; обязательный локальный issue collector/privacy check, который TASK-094 должен включить в release plan, иначе beta PASS запрещён. Предыдущий test/review evidence привязан к старому кандидату и не переносится. Gameplay code/tests не менялись. Следующий этап — `test` только после явного подтверждения. |
| test | - [x] | completed | 2026-10-11 | Static contract/dependency check выполнен для corrective candidate: 10 assertions passed. Он покрывает stage/roadmap sync, workload, 8 exit/evidence rows, GUI save/load, визуальную идентификацию 10 Sims, issue-report/privacy ownership и fail-closed performance. Только документное evidence; GUI/runtime/save-load/workload не запускались. Точная команда и вывод записаны в `Corrective test evidence`. |
| review | - [ ] | pending | | Предыдущий candidate `9bda2a476dec4add019a0f49a6b73c10acc8a808` получил CHANGES REQUESTED после двух независимых `gpt-6-luna high` review и взаимной критики; findings сохранены выше. Новый corrective candidate требует свежего review после завершённого test и явного перехода. |
| quality | - [ ] | pending | | |
| docs | - [ ] | pending | | |
| done | - [ ] | pending | | |
