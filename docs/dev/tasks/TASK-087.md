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
2. **Основной игровой цикл:** пользователь может выбрать управляемого Sim, выдать, отменить и завершить доступное действие, увидеть игровой результат, переключить активного персонажа и продолжить игру после перезапуска. Полный набор beta-действий перечисляется в beta content manifest до начала acceptance.
3. **Читаемость Sims:** все 10 Sims workload отдельно выбираются в UI и однозначно связываются с карточкой/состоянием; проверяются полный список и представление каждого Sim в мире. Evidence — пошаговая GUI-видеозапись и контрольный список ID.
4. **Автономность/стабильность:** на каждом из 5 seeds за 30 игровых дней — 0 аварий, 0 потерь/порчи сохранений, 0 нарушений runtime invariants; отчёт показывает по каждому Sim завершённые автономные действия и applied effects. Повторный запуск с тем же seed даёт равный канонизированный отчёт. Порог достаточной игровой активности остаётся открытым критерием TASK-088 и должен быть утверждён до запуска workload B.
5. **Save/load:** на каждом seed checkpoint дня 7 загружается, stable state совпадает с сохранённым, а исходная и загруженная ветви дают эквивалентный результат после одинаковых 23 игровых дней. Любые исключённые transient fields задокументированы до прогона.
6. **Дефекты:** перед beta нет открытых P0/P1. P2/P3 перечислены с owner и workaround либо явным принятием риска владельцем продукта.
7. **Performance:** перед performance acceptance зафиксировать численные p95 frame-time и peak-memory бюджеты на минимальной целевой конфигурации; затем каждый бюджет должен пройти на том же release build и workload B. Пока цифры и минимальная конфигурация не установлены, release performance gate остаётся deferred и TASK-094 не может закрыть beta acceptance.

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
| Читаемость Sims | Контрольный список 10 stable IDs, соответствие UI карточкам и игровым представлениям, GUI-видеозапись | TASK-093 |
| Автономность/стабильность | 5 seed reports с causal chain per Sim, counts completed actions/applied effects, crashes и invariant violations; повторяемость отчётов | TASK-088 |
| Save/load | Для каждого seed — day-7 snapshot, stable-state comparison и равное 23-дневное продолжение обеих ветвей; transient exclusions зафиксированы заранее | TASK-088 |
| Defects | Beta known-issues report с severity/owner/workaround; P0/P1 open count = 0 | TASK-094 |
| Performance | На минимальной конфигурации release build/workload B: измеренные p95 frame-time и peak memory против утверждённых до финального прогона budgets | TASK-092 (budget/evidence), TASK-094 (release gate) |

### Pre-run lock и deferred evidence

- TASK-088 обязан закрепить пять seed IDs, canonicalization rules, save/load stable-field set и autonomy activity threshold до первого workload B запуска; запрещено выбирать/менять пороги после просмотра результатов.
- TASK-093 обязан зафиксировать полный action/content manifest до GUI acceptance. Пока он не готов, criterion 2 не имеет закрытого test set.
- TASK-094 обязан установить minimum macOS/RAM и перед beta acceptance зафиксировать release artifact, first-run и issue-report evidence. TASK-086 не доказывает minimum OS/RAM или frame-time/memory budgets: он охватывал M1 Pro/macOS 26.3.1 без таких измерений.
- Эти deferred inputs не блокируют подготовительные characterization/design tasks, но блокируют фактический workload B pass и итоговый beta PASS до фиксации.

## Test evidence

2026-10-11: static document contract check — 8 assertions passed. It checks active workflow state, selected workload, one evidence row per exit criterion, pre-run threshold/canonicalization ownership, GUI manifest ownership, platform/release-gate ownership, deferred performance fail-closed behavior, and task/roadmap state agreement.

Exact command:

```sh
python3 -c 'from pathlib import Path; r=Path("docs/dev"); a=(r/"tasks/TASK-087.md").read_text(); b=(r/"roadmap.md").read_text(); c=(r/"tasks/TASK-088.md").read_text(); d=(r/"tasks/TASK-093.md").read_text(); e=(r/"tasks/TASK-094.md").read_text(); assert "current_step: test\nstep_status: completed" in a; assert "10 Sims, 30 игровых дней, обычная скорость" in a and "5 фиксированных seed" in a; assert all(x in a for x in ["| First run |","| Core gameplay loop |","| Читаемость Sims |","| Автономность/стабильность |","| Save/load |","| Defects |","| Performance |"]); assert "TASK-088 обязан закрепить пять seed IDs" in a and "Thresholds и workload утверждены до выполнения characterization" in c; assert "TASK-093 обязан зафиксировать полный action/content manifest" in a and "beta core loop проходим" in d; assert "TASK-094 обязан установить minimum macOS/RAM" in a and "Чистая установка и запуск пройдены" in e; assert "TASK-094 не может закрыть beta acceptance" in a; assert "| [TASK-087](tasks/TASK-087.md) | Beta Product Contract and Exit Criteria | in_progress | test / completed |" in b; print("PASS: 8 contract/dependency checks")'
```

Result: `PASS: 8 contract/dependency checks`. This is contract/document validation only; it does not exercise game runtime, GUI, save/load, or beta workload behavior. Those require the owned TASK-088/093/094 acceptance runs.

## Scope / ограничения

Эта задача утверждает контракт и границы, не реализует игру и не выбирает механику молча. При отсутствии ответа на продуктовые решения фиксируются открытые вопросы, а переход к зависимым implementation tasks не начинается.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-10-09 | Подготовлены области обязательных beta-решений и критерий измеримости; конкретные продуктовые значения требуют подтверждения владельца до `impl`. |
| impl | - [x] | completed | 2026-10-11 | Зафиксирован beta baseline: вариант B (10 Sims/30 дней/5 seeds/обычная скорость), воспроизводимые checkpoints/save-load continuation, GUI first-run/readability gates, zero crash/data loss/invariant gate и P0–P3/reporting policy. Отчёт должен показывать автономные actions/effects по каждому Sim; порог достаточной игровой активности фиксируется TASK-088 до workload run. Minimum OS/RAM и численные performance budgets отложены на профилирование Mac M1; TASK-092 владеет порогом/evidence, TASK-094 — минимальной конфигурацией и release acceptance. Gameplay code/tests не менялись. |
| test | - [x] | completed | 2026-10-11 | Static contract/dependency check: точная команда и 8/8 assertions записаны в `Test evidence`. Evidence rows покрывают 7/7 exit criteria; TASK-088/093/094 имеют owners для deferred seed/threshold/canonicalization, content manifest и minimum platform/performance/release checks. Это документный contract evidence, не runtime/GUI/save-load verification. |
| review | - [ ] | pending | | |
| quality | - [ ] | pending | | |
| docs | - [ ] | pending | | |
| done | - [ ] | pending | | |
