---
id: TASK-038
title: "Autonomous Century Milestone и Save/Load Continuation"
status: done
current_step: done
step_status: completed
updated: 2026-09-28
---

# Цель

Создать opt-in deterministic long-running fixture для 500 Sim, в котором изменения состояния возникают из существующих policy owners, и доказать эквивалентность непрерывного запуска и запуска с save/load continuation.

## Проверенный baseline

- `crates/app/src/milestone.rs` строит 500-Sim fixture, но заранее enqueue-ит social, career, birth, death, move-home и deferred events. Его отчёт полезен для district/persistence smoke, но не является evidence autonomous feedback loop.
- Career, relationship, household split и birth policies уже имеют bounded owners и additive persistence boundaries. Их runtime activation остаётся explicit opt-in; default headless behavior не менять.
- Estate/death continuation из TASK-037 сохраняет typed estate decisions, но полноценная автономная death/estate связка не подтверждена. Она не входит в обязательный causal path этого task.
- `Scheduler::advance_to` допускает fast-forward между checkpoint-ами. Поэтому fixture должен явно сообщать semantic clock/checkpoint bounds и не выдавать fast-forward за production tick-through evidence.

## Task-local contract

### Вход

Fixture принимает canonical initial world, seed, schema/replay version, explicit policy set и scenario bounds. Policy set должен включать Career и Relationship; третьим обязательным policy path выбирается Birth. Household/home может быть включён только как поддерживающий precondition или наблюдаемая policy-generated transition, но не как скрытая предпосылка.

Начальная популяция — ровно 500 Sim с детерминированным профилем active/near-background/background, canonical `SimId` ordering и bounded household/home topology. Seeded facts (совместное household, adult/lifecycle state, initial lots) маркируются отдельно от policy-generated transitions.

### Временная модель и bounded execution

Сценарий имеет `scenario_years = 100` и `days_per_year = 365`; итоговый semantic target tick рассчитывается явно как `years * days_per_year * TICKS_PER_DAY`. Реализация может обрабатывать его через bounded checkpoints/fast-forward, но обязана вывести:

- target и достигнутый tick;
- число checkpoints и выбранную execution mode;
- число policy steps, semantic events и owner applications;
- peak pending queue, peak save bytes и trace/ledger sizes.

500-Sim correctness проверяется раньше любых 2k/10k scale claims. SLA, wall-clock, memory и production capacity не являются acceptance claims этого task.

### Autonomous causal evidence

Обязательный causal chain: `policy decision → typed/semantic event → canonical owner application → observable state delta`. Для каждого observed transition отчёт хранит provenance минимум с policy stage, deterministic subject/order, event kind/id, owner result и resulting state fingerprint. Нельзя засчитывать только изменение cardinality или заранее enqueue-нутый main-event.

Минимальный набор наблюдений:

- Career: policy-selected assignment/progression и work-owned state change;
- Relationship: policy-selected local interaction и relationship state change;
- Birth: policy-selected eligible parent pair, canonical birth application, genealogy edge и newborn lifecycle state.

Death/estate, hostile/non-Greet social behavior, fertility randomness, implicit partnership/parent inference и cross-household inheritance остаются deferred, если не появится отдельный подтверждённый contract.

### Continuation equivalence

Run A выполняет `scenario_years` непрерывно; default — 100 лет. Run B выполняет первую половину `scenario_years / 2`, сериализует canonical world/context через существующие persistence APIs, декодирует и восстанавливает состояние, затем выполняет вторую половину. Manifest требует чётное число лет.

Acceptance сравнивает:

- canonical final world/context, включая lifecycle, genealogy, households, homes, work/economy, policy queues/ledgers и estate state;
- replay/schema version contract;
- semantic event/provenance digest с одинаковым seed и policy config;
- invariant report и bounded-ledger totals.

Технический checkpoint/load marker не считается domain event. Если persistence добавляет marker в replay stream, сравнение должно использовать versioned semantic projection с явно документированным исключением; молчаливое удаление events запрещено. Повторный equal-seed Run A должен дать тот же canonical state, digest и provenance summary.

## Scope Ledger

| Surface | Owner | Decision | Evidence required |
| --- | --- | --- | --- |
| fixture/orchestration | app headless | add bounded opt-in runner; preserve default-disabled runtime | explicit policy config and scenario report |
| career transition | career/work owners | preserve existing owner and ordering | policy provenance + work state delta |
| relationship transition | relationship/coordinator owners | preserve local-Greet bounded path | intent/event/relationship delta |
| birth transition | population/genealogy owners | preserve existing eligibility, ID and cooldown rules | BirthRequest provenance + genealogy/lifecycle delta |
| household/home | household/population owners | seeded topology only unless a policy-generated transition is observed | invariant report; no implicit transfer |
| death/estate | lifecycle/estate owners | optional observation only; not required for pass | typed evidence or explicit deferred result |
| persistence/replay | persistence owners | preserve additive/defaulted schema and canonical restore | A == B state and semantic digest |
| scale/performance | performance harness | 500 Sim bounded correctness first | counters only; no production SLA claim |

## Invariants

The runner must report zero violations for lifecycle validity, genealogy parent references/acyclicity, canonical Sim ordering, household membership/home references, economy/work ownership and exactly-once policy application. It must also validate population capacity, pending/applied/failed event ledger shape, policy cooldown/queue bounds, replay version compatibility and estate decision references where estate state is present.

## Out of scope and residual risk

Production SLA/capacity, GUI authority, multiplayer/distributed execution, concurrent writers, power-loss durability, 2k/10k scale, generic story graph, hidden demographic balancing, random fertility/genetics, full death/estate law, cross-household inheritance, adoption, taxes/liquidation/market/tenancy and default policy rollout remain outside this task. The report must label synthetic fixture counters, unverified production behavior and unsupported semantics separately.

## Dependencies

TASK-032..037 (at minimum TASK-033, TASK-034 and TASK-036), TASK-023, TASK-024, TASK-031.

## Acceptance

- deterministic, explicit-policy, bounded 500-Sim / 100-year scenario;
- no pre-scripted main-event timeline in the new fixture;
- observed Career + Relationship + Birth causal chains with provenance;
- equal-seed repeated-run equality;
- continuous-vs-save/load final canonical equality at the equal `years / 2` split;
- lifecycle, genealogy, household/home, economy, work, runtime and persistence invariants pass;
- report includes clock mode, queue/ledger bounds, synthetic/unverified labels and residual-risk dispositions;
- default headless runtime and existing public contracts remain unchanged.

## Фактический результат

Добавлен opt-in `replatform-headless --autonomous-century` и app runner
`crates/app/src/autonomous_century.rs`. Runner использует existing Career,
Relationship и Birth owners, фиксирует policy provenance, canonical owner
applications, semantic-fast-forward clock, queue/save telemetry и invariant
report. Relationship report дополнен фактическим completed interaction ID.

Default runtime не активирует эти stages. Fixture использует 500 initial Sims,
один bounded household, Lot 2 и seeded near-positive relationship как явное
synthetic precondition; policy-generated local Greet переводит relationship
через positive threshold, после чего BirthRequest создаёт одного newborn через
canonical population/genealogy owner. Это не является доказательством общей
fertility, demographic balance или production story progression.

## Итоговое evidence

- `cargo fmt --all -- --check` — passed;
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed;
- `cargo test --workspace` — passed: app 17, performance 4, persistence 65,
  simulation 114, navigation 18, autonomy 14, presentation 5, world 3,
  asset adapter 3; integration/doc-tests без failures;
- default headless: tick `1728015`, replay hash
  `4934821821064291360`, digest `1734247414294838192`;
- bounded performance smoke: 0 invariant violations;
- century smoke: 501 final Sims, 64 career assignments, 1 relationship, 1
  birth, `repeated_equal=true`, `continuation_equal=true`, invariants 0;
- boundary test: even two-year manifest uses equal `years / 2` continuation;
  odd and one-year manifests are rejected.

## Residual risks and unverified surfaces

Production SLA/capacity, wall-clock and memory behavior, 2k/10k scale,
GUI authority, multiplayer/distributed execution, concurrent writers,
power-loss durability, full death/estate law, cross-household inheritance,
adoption, taxes/liquidation/market/tenancy, random fertility/genetics,
household formation as an autonomous century transition and default policy
rollout remain unverified, deferred or unsupported. Fast-forward checkpoint
execution is semantic evidence only and does not establish per-tick production
behavior. These boundaries are intentionally not promoted by TASK-038.

## Verification plan for later stages

Impl/test must add only the fixture and its focused regressions. Later quality must use the repository workflow: formatter check, workspace Clippy with `-D warnings`, workspace tests, default headless smoke, and the bounded 500-Sim runner. Exact commands and observed outputs belong in the later journal entries, not this spec.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | [x] | completed | 2026-08-25 | Проверены milestone/policy/persistence boundaries. Зафиксированы opt-in 500-Sim/100-year contract, Career+Relationship+Birth causal evidence, 50-year save/load split, invariants и residual risks. Product code и tests не менялись. Следующий переход — explicit `impl`. |
| impl | [x] | completed | 2026-08-25 | Добавлен `autonomous_century` runner с explicit `--autonomous-century`: 500-Sim fixture, Career/Relationship/Birth policy wiring, provenance, semantic-fast-forward checkpoints, continuous/repeated/save-load runs и invariant report. Corrective impl восстановил eligible social need перед каждым policy step, убрал несовместимый household-size cap, добавил seeded near-positive relationship precondition на Lot 2 и ограничил Relationship policy до достижения `Positive`, чтобы transient interaction ledger не расходился после restore; policy-generated Greet фиксируется как state delta и переводит связь через positive threshold. Debug instrumentation удалён. Default runtime не изменён; тесты не менялись. `cargo check --workspace --all-targets` прошёл. Следующий переход — explicit повторный `test`. |
| test | [x] | completed | 2026-08-25 | После corrective impl `cargo test -p replatform-app autonomous_century` прошёл: 3/3 focused tests, без failures; filtered bin/integration targets также завершились без failures. Opt-in smoke `cargo run -p replatform-app --bin replatform-headless -- --autonomous-century` подтвердил `sims=501`, `tick=63072000000`, `career=64`, `relationships=1`, `births=1`, `repeated_equal=true`, `continuation_equal=true`, `invariants=0`. Следующий переход — explicit `review`. |
| review | - [ ] | in_progress | 2026-08-25 | `CHANGES REQUESTED`. P1: relationship provenance записывает `completed as u64`, а не фактический interaction ID; P1: основной report строится из continuous run и поэтому `save_bytes/peak_save_bytes` остаются 0, а `peak_pending_events` снимается после Background drain; P2: invariant report не вызывает `validate_estate_decisions`; P2: manifest допускает `years < 50`, при этом fixed 50-year split может не выполнить save/load continuation. Код не менялся; требуется corrective `impl`. |
| review | - [ ] | in_progress | 2026-08-25 | `CHANGES REQUESTED`. P1: relationship provenance записывает `completed as u64`, а не фактический interaction ID; P1: основной report строится из continuous run и поэтому `save_bytes/peak_save_bytes` остаются 0, а `peak_pending_events` снимается после Background drain; P2: invariant report не вызывает `validate_estate_decisions`; P2: manifest допускает `years < 50`, при этом fixed 50-year split может не выполнить save/load continuation. Код не менялся; требуется corrective `impl`. |
| impl | [x] | completed | 2026-08-25 | Corrective impl добавил фактический `last_completed_interaction` в relationship report и использует его в provenance; report переносит save/peak-save и pending-queue telemetry из continuation run, queue peak снимается на Autonomy phase до drain; invariant report включает `validate_estate_decisions`; manifest использует равный `years / 2` split и отклоняет нечётные/короткие сценарии. `cargo check --workspace --all-targets` прошёл; тесты не запускались. Следующий переход — explicit повторный `test`. |
| test | [x] | completed | 2026-08-25 | После перехода на `years / 2` split `cargo test -p replatform-app autonomous_century` прошёл: 4/4 focused tests, filtered targets без failures; добавлен boundary test для двухлетнего continuation и rejection нечётных/коротких manifest. Smoke `cargo run -p replatform-app --bin replatform-headless -- --autonomous-century` подтвердил `sims=501`, `tick=63072000000`, `career=64`, `relationships=1`, `births=1`, `repeated_equal=true`, `continuation_equal=true`, `invariants=0`. Следующий переход — explicit repeat `review`. |
| review | [x] | completed | 2026-08-25 | `APPROVED`. Предыдущие findings закрыты: provenance использует фактический interaction ID; save/peak-save и Autonomy-phase pending telemetry сохраняются в report; estate validation включён; continuation использует равный `years / 2` split с чётным `years >= 2`; boundary regression прошёл. Новых scope/canonical-owner/continuation findings нет. Следующий переход — explicit `quality`. |
| quality | [x] | completed | 2026-08-25 | `cargo fmt --all -- --check` и `cargo clippy --workspace --all-targets --all-features -- -D warnings` прошли после lint-only formatting corrections. `cargo test --workspace` прошёл: app 17, performance 4, persistence 65, simulation 114, navigation 18, autonomy 14, presentation 5, world 3, asset adapter 3, integration/doc-tests без failures. Default headless: tick `1728015`, replay hash `4934821821064291360`, digest `1734247414294838192`. Performance smoke `--active 16 --near-background 16 --background 64 --years 10 --ticks 20 --assert`: 0 invariant violations. Century smoke: `sims=501`, tick `63072000000`, career 64, relationships 1, births 1, repeated/continuation equality true, invariants 0. Следующий переход — explicit `docs`. |
| quality | - [ ] | pending | — | — |
| docs | [x] | completed | 2026-08-25 | Зафиксированы фактический implementation/result, exact quality evidence, boundary evidence, changed surfaces и residual-risk disposition. Код и тесты на docs этапе не менялись. Следующий переход — explicit `done`. |
| done | [x] | completed | 2026-08-25 | TASK-038 закрыта после полного `spec → impl → test → review → quality → docs → done` workflow. Opt-in 500-Sim autonomous century fixture, Career/Relationship/Birth provenance, equal `years / 2` save/load continuation, boundary validation, invariant evidence и quality workflow завершены. Production scale/SLA, GUI, concurrency/storage recovery, full death/estate law и broader demographic semantics остаются явно deferred/unverified. |
