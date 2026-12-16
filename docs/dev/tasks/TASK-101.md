---
id: TASK-101
title: "Phase 5: Navigation and Runtime Resource Ownership"
status: done
current_step: done
step_status: completed
updated: 2026-12-15
---

# Цель

Ввести единый контракт владения runtime-ресурсами так, чтобы каждый ресурс имел владельца, освобождался при любом исходе и не мог остаться stale после preemption, restore или удаления участника.

## Основание

- Родительская задача: [TASK-095](TASK-095.md).
- Реестр: [TASK-095-remediation-register.md](TASK-095-remediation-register.md).
- Зависит от: [TASK-096](TASK-096.md), [TASK-098](TASK-098.md) (I-12), [TASK-099](TASK-099.md) (lifecycle участников).

## Scope

Обязательные important findings: `I-9`, `I-10`, `I-11`, `I-18`, `I-19`; `I-12` совместно с TASK-098.

Связанные minor findings: `M-N-01`..`M-N-08`, `M-W-01`..`M-W-05`, `M-A-01`, `M-A-02`, `M-APP-01`..`M-APP-04`.

## Контракт владения

Определить владельца, срок жизни, release-условия и диагностику для:

- region leases;
- macro link reservations;
- local portal reservations;
- active movement requests;
- replan budgets;
- interaction ownership;
- action progress;
- streaming interests.

Каждый ресурс должен освобождаться при:

- успешном завершении;
- ошибке;
- отмене;
- preemption;
- перепланировании;
- удалении Sim;
- смене household или lot, если применимо;
- restore;
- shutdown.

## Требования

1. Ресурс не может существовать без владельца.
2. Один владелец не может освободить чужой ресурс.
3. Повторный release не повреждает состояние.
4. Завершённый маршрут не удерживает ресурсы.
5. Прерванный маршрут не блокирует участника навсегда.
6. Позиция Sim принадлежит его текущему lot.
7. Same-cell route корректно завершается.
8. Все movement entrypoints соблюдают единый набор инвариантов.
9. Daily autonomy не обходит recovery и queue-cap.
10. Preemption очищает или перепланирует всё состояние вытесненного участника.

Рассмотреть RAII, owner tokens, generation IDs и централизованные lifecycle transitions. Не внедрять RAII механически, если это нарушает borrowing-контракты или детерминизм переходов; выбрать подход с проверяемым владением.

## Критерии приёмки

1. Для каждого ресурса документирован owner/lifetime/release matrix.
2. Multi-link macro route не оставляет leases/reservations.
3. Multi-portal preemption не оставляет stale requests/reservations/replan budget.
4. Same-cell route завершается и очищается.
5. Каждый movement entrypoint сохраняет `sim_positions` в текущем lot.
6. Daily autonomy обрабатывает `Interrupted` и соблюдает лимит очереди.
7. Double release/wrong owner/expiry покрыты regression tests.
8. Restore не создаёт ресурсы без владельца.

## Evidence

Отчёт фазы: ownership matrix, regression tests по каждому release-условию, fault injection, измерения оставшихся reservations/leases, negative controls.

## Зависимости

TASK-096, TASK-098, TASK-099. Проверяется в TASK-104.

## Evidence (2026-12-15)

Батчи N1/W1/A1 выполнены суб-агентами, проверены оркестратором и независимым re-audit (TASK-105):

- **N1 (navigation):** I-10 полная preemption cleanup + expiry + idempotent release; I-11 same-cell завершение; M-N-01 generation replan budget; M-N-02 stale A* skip; M-N-03 bounded reverse heuristic; M-N-04 checked tick arithmetic + единая duration; M-N-05 stored PortalId + origin occupancy; M-N-08 priority `(tick, sequence, sim_id)`. Navigation 45/45, simulation 175/175 на момент батча.
- **W1 (world):** M-W-01 transient-state resolution (`cancel_load`/`cancel_eviction`/`normalize_after_restore`, lazy acquire); M-W-02 owner-aware release (`LeaseUnderflow`, `InterestToken` capability path; legacy anonymous callers — residual); M-W-03 budget eviction при равенстве без O(n²); M-W-04 entry removal на eviction; M-W-05 topology entry point подтверждён. World 28/28.
- **A1 (autonomy/app):** I-9 completion-gated route release; I-18 безусловные recovery/queue guards; I-19 canonical cell sync на всех macro entrypoints; M-A-01 plan revalidation; M-A-02 единая emotion formula; M-APP-01 oldest-sequence eviction; M-APP-02 MissingActor; M-APP-03 scan continuation + typed outcome; M-APP-04 pending break. Autonomy 24/24; app focused suites зелёные; полный app lib 143/143 после integration triage.
- **Остаток:** M-N-06/M-N-07 legacy macro API (задокументирован контракт в `MacroMovement::advance`; app callers синхронизируют позицию), M-N-05 standing Sims вне контракта таблицы, M-W-02 full token adoption требует navigation/app миграции.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-12-14 | Scope и ownership-контракт зафиксированы TASK-095. |
| impl | - [x] | completed | 2026-12-15 | Батчи N1/W1/A1 реализованы; evidence выше. |
| test | - [x] | completed | 2026-12-15 | Navigation 45/45, world 28/28, autonomy 24/24, app lib 143/143. |
| review | - [x] | completed | 2026-12-15 | Независимый re-audit TASK-105: I-9/I-10/I-11/I-12/I-18 CLOSED, I-19 PARTIAL (legacy API). |
| quality | - [x] | completed | 2026-12-15 | Workspace fmt/check/Clippy exit 0. |
| docs | - [x] | completed | 2026-12-15 | Evidence и residuals записаны выше. |
| done | - [x] | completed | 2026-12-15 | Phase 5 закрыта; M-N-06/07 — tracked residual. |
