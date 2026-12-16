---
id: TASK-105
title: "Independent Post-remediation Technical Re-audit"
status: done
current_step: done
step_status: completed
updated: 2026-12-15
---

# TASK-105 — Independent re-audit report

## Baseline

HEAD `cdd9fc2ef3ba9444b28c0f3cdf6779f23664a767`; remediation uncommitted
(95 tracked files, +10460/−1164). rustc/cargo 1.94.0, macOS arm64/Rosetta.
Code and tests inspected directly; phase reports not trusted.

## Gates (this audit)

| Gate | Exit |
| --- | --- |
| `cargo fmt --all -- --check` | 0 |
| `cargo check --workspace --all-targets` | 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | 0 |

Focused suites exit 0: simulation 175, persistence 98, navigation 45,
presentation 32, autonomy 24, asset-adapter 6, world 9+19; app
`playable_save_load` 1+4, `cross_lot_navigation` 1, `remote_social` 10,
`birth_residual_risk` 3. Default headless exit 0: tick 1728015, replay hash
11301045718810304217, digest 14425636604230115527 (matches TASK-104 exactly).
Full 618-test workspace run and the long integrated test were not rerun here.

## Verdict matrix (101 entries)

**CLOSED 76 · PARTIAL 20 · STILL OPEN 5 · NEW DEFECT (as entry verdict) 0.**

Closed include: I-1, I-2 (fallback removed, typed `LegacyChecksumUnverified`),
I-3, I-5a, I-6, I-7, I-9, I-10, I-11, I-12 (policy A lease normalization),
I-14, I-15, I-16, I-17, I-18; M-P-01/02/03/05/06/07/08/10;
M-S-01/02/03/04/06/07b/07d/09/10/11/12/13/14/15/16;
M-N-01/02/03/04/08; M-W-01/03/04/05; M-A-01/02; M-PR-01..06; M-AA-01;
M-APP-01..05/07/08/09/10/11a/11b/12/13a..13d/14/15; REPO-02/06.

Non-CLOSED, with reason:

- **PARTIAL:** I-4 (estate stable-facts policy, validator weakened, N2);
  I-5b (bounded retry exists, but see N1); I-8 (cancelled/autonomous-birth
  pruning only; applied/lifecycle/work/estate/economy/genealogy remain hard
  lifetime caps, cap-crossing not demonstrated — TASK-104); I-13 (FixedUpdate/
  Virtual/cap implemented, GUI visual acceptance unverified); I-19 (app callers
  sync position; legacy API/headless demo do not, N4).
- **PARTIAL:** M-P-04 (64 MiB/regular-file bound; path-swap race documented),
  M-P-09 (no fixture checksum, N6), M-P-11 (FNV limit not documented; envelope
  metadata uncovered), M-P-12 (nested unknown fields still dropped);
  M-S-05 (policy builders still silently empty on non-canonical order,
  `policy.rs:207`), M-S-07a (one-tick stage-lag tolerance, `lifecycle.rs:446`),
  M-S-07c (expired emotions tolerated, `social.rs:210`), M-S-07e
  (allocator/balance checks rejected with rationale), M-S-08 (`Eq` kept on
  documented finiteness invariant); M-N-05 (standing Sims not reserved, by
  documented design); M-W-02 (owner tokens exist; legacy ownerless
  `release_interest` still used by macro paths).
- **PARTIAL:** M-APP-06a (`due_activities`/`background_events` still excluded
  from semantic equality), M-APP-06b (non-split runs still encode
  `continuation_equal = !exercised`, `demographic_characterization.rs:804`),
  M-APP-16 (wall-clock threshold remains, now labelled `host_wall_clock`).
- **STILL OPEN:** M-N-06/M-N-07 (legacy `MacroMovement`/`start_movement`
  unchanged, `macro_routes.rs:396,430`); REPO-01 (`.gitignore` added, but
  `.DS_Store`/`.idea/` still tracked), REPO-03 (Bevy `default-features=true`,
  `Cargo.toml:26`), REPO-04 (`PROJECT_MAP.md:65` false Git claim; roadmap
  TASK-001 still `in_progress`), REPO-05 (files grew: headless 2160 lines,
  demographic 1906).

## New findings

- **N1 · Medium (blocking) — Death permanently lost after transient block.**
  `schedule_death_retry` delays retries by 1–2 ticks (`population.rs:634,651`,
  max 3 attempts); after terminal failure, semantic dedupe returns
  `AlreadyFailed` forever (`population.rs:407,426`) and no API clears failed
  Deaths. A death blocked by active work lasting >3 ticks is therefore lost
  permanently, although population processing itself no longer halts.
- **N2 · Low — estate validator weakened.** `validate_estate_decisions`
  (`estate.rs:68`) no longer checks beneficiary household or, for
  `RetainEmptyHousehold`, active members/economy references; a tampered
  persisted decision passes validation.
- **N3 · Low — validator tolerances mask staleness.** Lifecycle stage may lag
  one tick (`lifecycle.rs:446`), expired-but-coherent emotions pass
  (`social.rs:210`), and work settlement may write a future-dated effective
  tick when the ledger marker is ahead of world time (`economy.rs:500`).
  Each is documented, but together they weaken persistence-boundary tamper
  detection.
- **N4 · Low — legacy macro API bypass.** `MacroMovement::advance` still only
  calls `set_sim_lot` (`macro_routes.rs:437`); new callers can bypass I-19
  fixes. The headless demo macro path (`headless.rs:212-227`) does not sync
  position.
- **N5 · Low — silent action truncation.** `enqueue_actions` drops excess
  actions without diagnostic (`actions.rs:22`); bounded and documented, but
  plan loss is invisible to callers.
- **N6 · Low — replay fixture has no checksum** (`save.rs:76`); integrity rests
  on semantic event checks only.

## Evidence integrity, persistence, boundedness, ownership

Negative controls run green (replay/world divergence; semantic divergence).
Checkpoint-only construction inspected (`integrated_alpha_day.rs:164,218,738`).
Note: canonical comparisons normalize runtime leases on both branches (I-12),
so equality does not prove lease parity — narrower than field names suggest.
Dependency direction unchanged, acyclic; no `unsafe` outside `forbid`.

## Residuals

I-8 caps; GUI acceptance; REPO-03/05; M-APP-16; full suite/long integrated
test not rerun here; power-loss/Windows/production scale unverified.

## Final verdict: CHANGES REQUESTED

Gates green; 15/20 important findings closed, including all former High
data-loss/evidence defects. Blocked only by **N1**: fix Death retry so a
transiently blocked death is not permanently deduped (retry until the block
clears with scaled backoff, or allow re-drive of failed Deaths). N2–N6 and
all PARTIAL/OPEN items are tracked residuals before TASK-095 can close.

## Delta verification — N1 fix (2026-12-15)

Independently verified in `population.rs`: `schedule_death_retry` (640-666)
retries only `Death`+`LifecycleRejected`, unbounded, backoff 1,2,4…64 ticks,
checked *before* failure-capacity disposition (569 vs 572), so transient
deaths are never overflow-dropped or entered in `failed`. Applied-capacity
fullness (558-561) re-queues the event pending instead of losing it.
Permanent codes stay terminal, so `AlreadyFailed` dedupe (408-430) remains
correct for them. Persistence: `retry_attempts` is serialized state (213),
pending `due_tick` persists with the event; snapshot roundtrip + legacy
default covered by tests (1393-1412); validator accepts any attempt ≥1
(1080-1088). Own runs: simulation population 30/30, simulation lib 176/176,
app mortality 1/1, generational 14/14, fmt/check/clippy exit 0.
**N1 is CLOSED.**

New residual **N7 (Low, non-blocking):** catch-all mappings
(`population.rs:969-982`) also route `SoleMemberEconomy` rejection,
`EconomyReferenceRequiresPolicy`, `InvalidDeathTick`, and lifecycle
`CapacityExceeded` into unbounded retry. Such deaths churn pending at ≤1
attempt/64 ticks forever — validator/save intact, `cancel_pending_event`
is the escape hatch — but never reach a terminal disposition. Track as
follow-up classification tightening.

**N4 re-check:** `MacroMovement::advance` now documents the lot-only legacy
contract (`macro_routes.rs:430-436`); production callers comply. Acceptable
as a tracked Low residual under M-N-06; the API footgun remains.

**Revised final verdict: APPROVED WITH RESIDUALS.** N1 closed; remaining
items are the tracked PARTIAL/OPEN entries and N2–N7 above. This supersedes
the CHANGES REQUESTED verdict above.

## Журнал этапов

| Этап | Готово | Состояние | Дата | Результат / основание |
| --- | --- | --- | --- | --- |
| spec | - [x] | completed | 2026-12-15 | Re-audit scope fixed by TASK-105. |
| impl | - [x] | completed | 2026-12-15 | Independent re-audit performed; no code changed. |
| test | - [x] | completed | 2026-12-15 | Gates exit 0; focused suites + default headless exit 0 (see above). |
| review | - [x] | completed | 2026-12-15 | Verdict CHANGES REQUESTED (N1 blocking); matrix 76/20/5. Delta re-audit: N1 CLOSED, revised verdict APPROVED WITH RESIDUALS. |
| quality | - [x] | completed | 2026-12-15 | Gates перевыполнены в delta re-audit: fmt/check/clippy exit 0. |
| docs | - [x] | completed | 2026-12-15 | Отчёт и delta-appendix записаны в task. |
| done | - [x] | completed | 2026-12-15 | Re-audit завершён: APPROVED WITH RESIDUALS (N1 CLOSED). |
