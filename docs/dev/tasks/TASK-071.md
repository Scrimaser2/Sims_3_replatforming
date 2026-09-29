---
id: TASK-071
title: "Production Positive-Cohort Characterization"
status: done
current_step: done
step_status: completed
updated: 2026-09-29
---

# Цель

Установить, может ли обычный bounded demographic characterization породить и проследить положительную runtime causal chain через relationship completion, family policy и owner-applied outcome, а также runtime-born participation и последующий BirthRequest, если эти звенья возникают в пределах текущей модели.

# Основание и зависимости

TASK-068 оставила production characterization causal bottleneck `Unresolved` и generational continuation `Deferred`: обычный smoke прошёл 9 профилей с repeat/continuation equality и нулём invariant violations, но не наблюдал positive interactions или runtime-born cohort. TASK-070 отдельно подтвердил эти projection/owner paths на deterministic fixture. Fixture evidence не является доказательством частоты или причинности в обычном workload. TASK-065..070 закрыты; текущий шаг продолжает диагностическую цепочку без предположения о требуемом gameplay change.

# Проверенное текущее поведение

- `run_demographic_characterization_with_diagnostics` выполняет каждый seed × horizon трижды: обычный профиль, повтор для равенства и split continuation для сравнения результата.
- `run_profile` строит milestone workload, включает автономные Birth/Mortality/Relationship/Household stages, устанавливает Sims в Adult и на каждом checkpoint запускает bounded relationship policy (`max_candidates=8`, `max_pairs_per_step=2`) с последующей family policy.
- Per-profile funnel связывает positive transition, family decision и population outcome по interaction/pair/tick и фиксирует runtime-born participation. Обычный default manifest содержит 3 seed, 3 horizon, 500 Sims, 100 households и 10 checkpoints.
- Headless `--demographic-characterization` запускает именно этот обычный путь. Отдельный `--demographic-positive-cohort` принадлежит fixture TASK-070 и должен оставаться отдельным evidence source.
- Ранее записанные TASK-068/TASK-070 quality runs сообщают нулевые positive interactions и runtime-born participants в обычных 9 профилях при `repeated_equal=true`, `continuation_equal=true`, `invariants=0`. В рамках этого spec runtime-команда повторно не запускалась; утверждение о наблюдаемом smoke — историческое task evidence.
- На старте текущего этапа worktree уже содержал dirty product/test artifacts и локальный harness (`git status --short`); они сохранены и не считаются TASK-071 изменениями/evidence.

# Целевой контракт

- Диагностировать обычный bounded workload на той же deterministic manifest и точно локализовать первое отсутствующее causal звено по уже имеющимся selection/dispatch/funnel/outcome observations.
- Если обычный workload формирует положительную цепочку, подтвердить каждую связь по canonical IDs/events, pair, tick/checkpoint и owner outcome; cohort counts не смешивать с repeated candidate visits или fixture observations.
- Если положительная цепочка не возникает, результат должен оставить bottleneck `Unresolved` либо сузить его только до наблюдаемого звена; нулевой результат не должен превращаться в вывод о дефекте или требование менять gameplay policy.
- Любое диагностическое расширение — additive и opt-in; сравнение должно сохранять отдельные default runtime, ordinary characterization и TASK-070 fixture outputs.
- Не менять policy/eligibility, canonical simulation owners, persistence/save schema, default runtime semantics и TASK-070 fixture contract без отдельного принятого scope.

# Scope

- In scope: code-first анализ ordinary profile execution, bounded candidate/dispatch limits и existing funnel evidence; при необходимости — additive opt-in diagnostics для различения причины нулевой цепочки; deterministic comparison ordinary profile vs fixture.
- Out of scope: tuning/изменение social или family policy, расширение production workload по умолчанию, заявка production causality по fixture, persistence изменения, GUI, broad refactor и demographic realism/equilibrium.

# Критерии приемки

- Отчёт показывает точные ordinary workload параметры и первое причинное звено, которое отсутствует либо наблюдается, не подменяя ноль положительной fixture.
- Positive links (если возникают) подтверждены canonical identity/time/event owners; если positive cohort не возникает, causal conclusion остаётся явно ограниченным и не спекулирует о причине вне собранных данных.
- Повторный запуск и split continuation детерминированы; default headless и ordinary/fixture output boundaries сохранены.
- Любые новые diagnostics имеют focused regressions для наблюдаемой ветви и не меняют serialization/persistence contracts.
- Task result фиксирует exact commands/results и residual unverified surfaces; source/runtime claims не выводятся из одной компиляции.

# План проверки

- На последующих явно разрешённых этапах повторить обычный `--demographic-characterization` и TASK-070 fixture отдельно; сравнить per-profile selection, dispatch, funnel, owner outcome и deterministic repeat/continuation.
- Если scope потребует code changes, сначала установить минимальный diagnostic contract, затем отдельно пройти impl/test/review/quality/docs по workflow gates.
- На spec новых тестов, runtime smoke и product code changes не выполнялось.

# Решения и открытые вопросы

- Предположение для этой спецификации: запрос `task-071 spec` означает следующий шаг после закрытой TASK-070 — выяснить отсутствие positive cohort в ordinary workload. Если нужен иной предмет TASK-071, scope следует скорректировать до impl.
- Пока не установлено, возникает ли positive cohort при допустимом обычном manifest за пределами исторического default matrix; расширение workload либо изменение bounded candidate policy требует отдельного решения на spec/impl границе.

# Вывод spec

Spec фиксирует диагностическую задачу, не product fix: отделить ordinary workload evidence от TASK-070 positive fixture и выяснить, где bounded runtime funnel прекращает давать causal observations. Исторические runs показывают ноль положительных наблюдений, но не локализуют причину за пределами уже собранных counters. Worktree dirty до начала; существующие изменения не приписаны TASK-071. Product code и tests не менялись. Spec завершён; следующий переход к `impl` требует отдельного явного подтверждения.

# Итог TASK-071

TASK-071 добавила bounded per-profile selection/funnel diagnostics и финализацию отчёта, которая применяет BirthRequest/participant projection до вычисления `first_missing_causal_stage`. Regression покрывает positive BirthRequest projection при заполненных предыдущих стадиях. Policy, default runtime semantics и persistence schema не менялись; обычный characterization и TASK-070 fixture остаются разными evidence sources.

Обычный default manifest (3 seeds × 3 horizons; profile setup 500 Sims, 100 households, 10 checkpoints) повторно выполнился детерминированно: 9 profiles, repeated/continuation equality true, 0 invariants. Ни один profile не сформировал positive interaction; итоговый `first_missing_causal_stage=local_pair`, `actors_with_target=0`, runtime-born policy participants и subsequent births — 0. Это ограничивает вывод данным bounded workload: результат не доказывает production-wide причинность, gameplay-дефект или требование менять policy.

Отдельный `--demographic-positive-cohort` fixture прошёл owner-applied household join, runtime-born child adulthood, downstream interaction и последующий BirthRequest (`repeated_equal=true`). Fixture подтверждает эту bounded path, но не частоту и не causality в ordinary workload.

Quality evidence (2026-09-29): `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --quiet`, `git diff --check` прошли. Default headless smoke завершился на Tick `1728015`, replay hash `4934821821064291360`, digest `628143981352285991`. Полный workspace test/doc-test suite завершился без failures; focused TASK-071 funnel regression включена в workspace tests. Независимый review: два агента `gpt-6-luna/high`, оба APPROVE без findings после взаимной критики.

Остаточные границы: production-scale frequency/causality, workload за пределами default matrix, GUI, concurrency и demographic realism/equilibrium не проверялись. Worktree содержал существующие dirty/untracked файлы; их сохранение и наличие не является частью quality acceptance. Следующий workflow transition — `done`, только после явного подтверждения пользователя.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-09-29 | Source/code-path audit ordinary characterization, bounded relationship selection, family funnel and TASK-070 fixture boundary completed. Historical 9-profile evidence is reported as prior task evidence, not rerun. Scope is diagnostic; no product code/tests/runtime changed. Next transition requires explicit approval. |
| impl | - [x] | completed | 2026-09-29 | По подтверждённому возврату в impl report finalization выделена в `finalize_profile_report`: `apply_birth_funnel_projection` сначала заполняет финальные BirthRequest/participant counters, затем `first_missing_causal_stage` пересчитывается по итоговому `report.funnel`. Это закрывает stale marker assembly-order finding без изменения owner semantics, persistence, policy или CLI contract. `cargo fmt --all -- --check`, `cargo check -p replatform-app --bin replatform-headless`, `git diff --check` прошли. Тесты не изменялись и не запускались; требуется report-level regression для положительного birth projection при ненулевых предыдущих стадиях. Предыдущие test/review evidence stale из-за source change; ожидается явный переход к повторному `test`. |
| test | - [x] | completed | 2026-09-29 | Report-level regression добавлена в существующий BirthRequest projection scenario: она задаёт ненулевые earlier-stage counters, проходит через `finalize_profile_report` с owner-applied BirthRequest projection и проверяет финальный `cross_stage_cohort_link_unverified`; повторная projection с duplicate event сохраняет уникальные результаты. `cargo fmt --all -- --check` и `cargo test -p replatform-app demographic_funnel --lib -- --test-threads=1` прошли: 14/14 (72 filtered), без warning после удаления неиспользуемого import. Ordinary CLI `cargo run -q -p replatform-app --bin replatform-headless -- --demographic-characterization`: 9 profiles, repeated/continuation true, 0 invariants; все профили остаются `local_pair`, runtime-born/subsequent-birth counts 0. Отдельный `--demographic-positive-cohort`: bounded fixture chain, applied join, adult runtime-born participant, subsequent BirthRequest, `repeated_equal=true`. `git diff --check` прошёл. Полный workspace suite и default headless не запускались; persistence/default runtime не менялись. Новая evidence закрывает stale report-marker regression; ожидается явный переход к повторному `review`. |
| review | - [x] | completed | 2026-09-29 | Два независимых агента `gpt-6-luna/high` проверили один candidate binding, каждый до инспекции и перед verdict; оба выдали APPROVE без findings. Оба подтвердили, что `finalize_profile_report` сначала применяет birth projection, затем пересчитывает `first_missing_causal_stage`, а report-level regression воспроизводит ранее найденный stale-marker сценарий. После взаимного обмена отчётами critic согласился с reviewer; дополнительных замечаний нет. Review read-only: тесты не запускались, файлы не менялись. Ограничение: вывод относится к зафиксированному candidate binding и TASK-071 scope; полный workspace/default runtime evidence остаётся вне этой review проверки. Следующий переход к `quality` требует явного подтверждения. |
| quality | - [x] | completed | 2026-09-29 | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --quiet` и `git diff --check` прошли. Полный workspace test/doc-test наборы завершились без failures; TASK-071 funnel regression входит в прошедший app suite. Default headless smoke прошёл: Tick `1728015`, replay hash `4934821821064291360`, digest `628143981352285991`. Ordinary `--demographic-characterization` завершился с `profiles=9`, repeated/continuation equality true, invariants `0`; positive interactions, runtime-born participants и subsequent births остались `0`, first missing causal stage `local_pair`. Отдельный `--demographic-positive-cohort` bounded fixture подтвердил applied household join, runtime-born child adult transition, downstream interaction, subsequent BirthRequest и `repeated_equal=true`; fixture остаётся отдельным от ordinary evidence. `git status --short` показывает ранее существовавшие/локальные dirty и untracked artifacts; quality их не очищал и не включает в scope. Production-scale demographics, GUI, concurrency и любые выводы за пределами заданных bounded workloads не проверялись. Следующий переход к `docs` требует явного подтверждения. |
| docs | - [x] | completed | 2026-09-29 | Итог TASK-071, exact quality evidence, обычный bounded результат, отдельное значение TASK-070 fixture, review verdict и residual non-claims внесены в task. PROJECT_MAP и roadmap snapshot синхронизированы; код/тесты не менялись на docs-этапе. Следующий этап `done` требует явного подтверждения. |
| done | - [x] | completed | 2026-09-29 | Пользователь явно подтвердил `done`. Все этапы spec/impl/test/review/quality/docs завершены; bounded ordinary characterization, separate positive fixture, report-level regression, review verdict, quality evidence и residual non-claims записаны в этой задаче. Task закрыта. |
