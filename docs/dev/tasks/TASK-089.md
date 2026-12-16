---
id: TASK-089
title: "Close the Measured Autonomy Bottleneck"
status: done
current_step: done
step_status: completed
updated: 2026-12-16
---

# Цель

Устранить один причинно подтверждённый barrier в beta autonomy loop, выбранный из evidence TASK-088.

## Предварительная рамка

Механика и owning crate намеренно не предопределены: до результата characterization выбор реализации был бы догадкой. Эта task готова к `spec` после TASK-088.

## Обязательное содержание будущего spec

- Привязать bottleneck к конкретному отчету, scenario version, seed/checkpoint и causal-chain переходу.
- Проверить owner module, соседние пути, runtime/persistence contracts и уже имеющиеся решения.
- Назвать минимальное observable исправление и preserved behavior.
- Сформулировать негативную регрессию, которая воспроизводится до исправления.
- Выбрать одну bounded причину; если bottleneck `Unresolved`, вернуть задачу к диагностике вместо реализации.

## Выбранный bottleneck (spec, 2026-12-16)

Evidence: TASK-073 recorded ordinary demographic characterization (9 profiles, seeds/horizons по manifest, checkpoints внутри профилей) — `same-lot=500`, `positioned=0`, `unique_eligible_local_edges=0`, `unique_eligible_local_pairs=0`, `repeated_equal=true`, `continuation_equal=true`, `invariants=0` во всех профилях; TASK-074 подтвердил тот же переход и его владельцев. Causal transition: **selection → dispatch** — actor eligible и same-lot, но target без `world.sim_positions` отфильтровывается в `eligible_local_targets`/`collect_local_target_stages` (`crates/app/src/relationship_policy.rs`), поэтому `actors_with_local_target=0` и relationship progression в ordinary workload никогда не стартует.

Первопричина (проверена по коду): `build_milestone_fixture` (`crates/app/src/milestone.rs`) назначает Sims только `sim_lots`, но не `sim_positions`; demographic profile scheduler (`crates/app/src/demographic_characterization.rs`) не регистрирует Movement/daily placement, поэтому позиции не появляются и позже.

Минимальное исправление: fixture назначает детерминированную каноническую позицию (`CellId(1)`) каждому Sim в его лоте при построении. Production social policy, persistence schema и movement semantics не меняются; positive fixtures, явно удаляющие позицию, продолжают работать.

Негативная регрессия: ordinary reachability/profile тест обязан показать `unique_population_sims_with_position_observed > 0` и `unique_eligible_local_edges > 0` на том же ordinary workload; до исправления оба счётчика равны 0.

## Условная приёмка

После утверждения будущего task-local spec: регрессия падает на исходном candidate и проходит на исправленном; целевой сценарий улучшает заранее названную метрику; остальные beta autonomy invariants остаются соблюдены; изменения не расширяют public/persistence contracts без отдельного решения.

## Зависимости

TASK-087 и TASK-088 должны быть закрыты с пригодным causal evidence. Текущий документ — queued scope, не разрешение на реализацию и не заранее завершённый task spec.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-12-16 | Bottleneck привязан к TASK-073/074 evidence (same-lot=500, positioned=0, edges/pairs=0) и causal transition selection→dispatch; первопричина проверена по коду (`build_milestone_fixture` без `sim_positions`, scheduler без Movement). |
| impl | - [x] | completed | 2026-12-16 | Минимальное исправление: `build_milestone_fixture` назначает каждому Sim каноническую позицию `CellId(1)` в его лоте. Policy/persistence/contracts не менялись. |
| test | - [x] | completed | 2026-12-16 | Milestone 3/3; reachability unpositioned/orphan 1/1; регрессия positioned+edges>0 после motive decay 1/1; ordinary reachability continuable 1/1; selection diagnostics 1/1; полный demographic matrix 1/1 (1180 s). |
| review | - [x] | completed | 2026-12-16 | Независимый review: APPROVED, без блокирующих находок (residuals: profile-level `>0` не ассертится напрямую; `CellId(1)` общий; runtime-born без позиций). |
| quality | - [x] | completed | 2026-12-16 | Workspace fmt/check/Clippy exit 0 в remediation-контуре. |
| docs | - [x] | completed | 2026-12-16 | Spec bottleneck и evidence записаны выше. |
| done | - [x] | completed | 2026-12-16 | Placement-фикс закрыт; ordinary workload теперь наблюдает positioned targets и eligible edges. |
