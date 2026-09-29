---

name: task
description: "Оркестрировать code-first workflow по TASK-файлу: создавать и продолжать задачи, показывать прогресс, вести журнал этапов и roadmap, маршрутизировать роли и требовать подтверждение каждого перехода."
---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

# Task orchestrator

Work with `docs/dev/tasks/TASK-XXX.md`.

If no task exists, create one from `docs/dev/tasks/TASK-TEMPLATE.md` and register it in `docs/dev/roadmap.md`.

`task` is a router and state owner.

It does not replace `backend-dev`, `tester`, `reviewer`, `architect`, `security`, `debugger`, or `doc-writer`.

## Source model

Keep two kinds of truth separate:

* establish current behavior from code, modules/crates, public types, persistence, migrations, configuration, dependency features, runtime evidence, logs, and tests;
* establish target behavior from the current request and decisions explicitly accepted in the task.

Treat existing documents as evidence only after checking the touched contour.

Do not require a complete system specification.

Do not assume that an existing API, architecture, schema, or operational document is current.

Do not infer runtime behavior from source code, successful compilation, or types alone.

Distinguish:

* verified current behavior;
* behavior implemented in code but not runtime-verified;
* reported behavior;
* assumptions;
* proposed target behavior;
* unknowns.

## Workflow

`spec -> impl -> test -> review -> quality -> docs -> done`

Every new step requires explicit user approval.

Completion of one step is not approval to enter the next one.

## State model

Task frontmatter:

* `status`: `pending`, `in_progress`, `blocked`, or `done`;
* `current_step`: `spec`, `impl`, `test`, `review`, `quality`, `docs`, or `done`;
* `step_status`: `ready`, `in_progress`, `completed`, or `blocked`;
* `updated`: date of the latest workflow/content change.

Semantics:

* `current_step` is the step whose transition has already been approved.
* `ready` means the step exists but has not started.
* `in_progress` means execution of the current step was approved and started.
* `completed` means the current step is finished and the next transition is not yet approved.
* `blocked` means the current step cannot continue; the blocker is recorded in the task and roadmap.

Never advance `current_step` when merely completing a step.

Advance it only after the user explicitly confirms the transition.

## Workflow log

Every task must contain `## Журнал этапов` with one row for each workflow step and these columns:

`Этап | Готово | Состояние | Дата | Результат / основание`

Allowed row states:

* `pending`: `- [ ]`, no date required;
* `in_progress`: `- [ ]`, transition/start date and the approved action;
* `completed`: `- [x]`, completion date and short evidence/result;
* `skipped`: `- [x]`, date and explicit user-approved reason;
* `blocked`: `- [ ]`, date and concrete blocker.

Because frontmatter has no separate `skipped` value, an explicitly skipped current step uses `step_status: completed` while its workflow-log row remains `skipped`.

Keep `current_step` unchanged until the next transition is explicitly approved.

The date is the latest state-transition date for that row.

When reopening a step, preserve the previous result in the note and record why it was reopened.

The task orchestrator may update frontmatter, workflow log, and roadmap during any step.

These are workflow state, not substantive task documentation.

## Roadmap synchronization

Update `docs/dev/roadmap.md`:

1. when a task is created;
2. when a step starts or completes;
3. when a task is blocked, unblocked, skipped, or returned to an earlier step;
4. when focus switches between tasks;
5. when the task reaches `done`.

Keep `Current Focus` and the task row aligned with task frontmatter.

Roadmap is a current snapshot; detailed evidence belongs in the task workflow log.

If task and roadmap disagree, report and reconcile the mismatch before changing product code.

## Start or resume procedure

1. Run `git status --short`; record the original dirty files and do not absorb unrelated changes.
2. Read `AGENTS.md`, the task, any linked brief, and the relevant workflow-log row.
3. If creating a task, inspect existing task IDs and roadmap entries; allocate the next free ID and never overwrite an existing task.
4. Check `status`, `current_step`, `step_status`, `updated`, workflow log, and roadmap row.
5. Inspect the touched code and tests enough to validate the task's current-behavior claims.
6. Inspect relevant `Cargo.toml`, workspace configuration, enabled features, and dependency versions when they affect the task.
7. Show current progress, completed evidence, unresolved risks, and the exact next action.
8. If the requested current step was not explicitly approved, ask for approval and stop.
9. On approval, set `status: in_progress`, `step_status: in_progress`, update the workflow-log row and roadmap, then perform only that step.
10. On completion, set `step_status: completed`, mark the row completed, update `updated` and roadmap, and ask for the next transition without advancing `current_step`.

Never modify product code merely to reconcile workflow metadata.

## Routing priority

1. Explicit role/skill requested by the user.
2. Active workflow step.
3. Artifact/path/runtime signal.
4. Required security, architecture, debugging, or documentation add-on.

Default routing:

| Signal                                                                                                                  | Route                          |
| ----------------------------------------------------------------------------------------------------------------------- | ------------------------------ |
| Create/resume/advance `TASK-XXX`                                                                                        | `task`                         |
| Architecture, ownership, contract, transaction, persistence, migration, concurrency, runtime, or unsafe-boundary choice | `task` + `architect` on `spec` |
| Bug diagnosis, panic, timeout, deadlock, incorrect state, unexplained runtime failure                                   | `task` + `debugger` on `spec`  |
| Authentication, authorization, trust boundary, sensitive data, economic/security-critical state, unsafe/FFI security    | active role + `security`       |
| `impl`                                                                                                                  | `backend-dev`                  |
| `test` or tests in scope                                                                                                | `tester`                       |
| `review`                                                                                                                | `reviewer`                     |
| `docs`                                                                                                                  | `doc-writer`                   |

Do not route based only on directory names when the actual runtime responsibility differs.

A role add-on supplements the active workflow role; it does not silently advance the workflow.

## Step contract

### spec

* Capture the original request without silently rewriting intent.
* Trace and cite verified current behavior in code, modules/crates, public types, persistence, migrations, configuration, dependency features, tests, or runtime evidence.
* Record target behavior.
* Record contracts and side effects that must remain unchanged.
* Define scope and out of scope.
* Record decisions and open questions.
* Define acceptance criteria.
* Define verification plan.
* Record migration and compatibility expectations where relevant.
* Record ownership/lifecycle implications where relevant.
* Record async/concurrency implications where relevant.
* Record unsafe/FFI implications where relevant.
* Surface contradictions between request, code, tests, runtime evidence, and documents.
* For a broad refactor/batch scope, read `../../references/refactor-workflow.md` and create a Scope Ledger.
* Route durable architecture decisions to `architect`.
* Route security-sensitive analysis to `security`.
* Route defect diagnosis to `debugger`.
* Do not change product code or tests.

The purpose of `spec` is to establish an evidence-backed contract for the change, not to design the entire system.

### impl

* Route to `backend-dev`.
* Add `security` or `architect` only when the approved implementation crosses a boundary requiring their expertise.
* Implement only the accepted scope.
* Do not add or modify tests.
* Do not rewrite substantive task sections or maintained product documentation.
* Rustdoc and invariant/safety comments that belong directly to changed code are implementation.
* Preserve established public and serialized contracts unless the task explicitly changes them.
* Preserve persistence, transaction, idempotency, async ordering, cancellation, and lifecycle semantics unless explicitly changed.
* Do not introduce traits, generics, shared ownership, synchronization, `unsafe`, or new dependencies merely to make implementation convenient.
* Do not silently broaden scope in response to borrow-checker or lifetime difficulties.
* Run only implementation-stage repository commands allowed by the established workflow.
* Formatting must not absorb unrelated dirty files.

Do not automatically run tests during `impl`.

### test

* Route to `tester`.
* Add the smallest sufficient unit, integration, contract/system, characterization, regression, serialization, persistence, or concurrency coverage.
* Start with the narrowest relevant test command.
* Expand test scope only when justified by the affected dependency/runtime contour or explicitly requested.
* Follow the repository's actual Cargo/package/feature/target matrix.
* Do not assume `--all-features` or every workspace target is a valid configuration.
* Do not run the full test suite merely because it exists.
* Keep time-dependent tests deterministic.
* Prefer explicit synchronization over arbitrary sleeps in concurrency tests.
* Test database-enforced invariants against real persistence behavior where required.
* Test serialization contracts when they are changed or at risk.
* Test unsafe/FFI boundaries where the task affects their invariants.
* Record exact commands, scope, results, and unverified surfaces.

Do not claim that passing targeted tests verifies unrelated feature combinations or runtime environments.

### review

* Route to `reviewer`.
* Add `security` when the changed contour crosses a meaningful security boundary.
* Start with findings ordered by severity.
* Compare acceptance criteria, preserved behavior, actual diff, surrounding code, tests, ownership, lifecycle, persistence, transaction boundaries, async/concurrency behavior, error semantics, unsafe boundaries, and maintained contracts.
* Reconcile a broad declared scope against the Scope Ledger and actual touched files.
* Treat compilation and passing tests as evidence, not proof of overall correctness.
* Prefer concrete execution-path findings over stylistic opinions.
* Do not fix findings unless the user separately asks for fixes.

### quality

* Re-check the worktree against the original status.
* Do not run a formatter or automatic fixer when it would modify unrelated dirty files.
* Use the repository's established quality workflow.
* Where applicable, this may include:

    * formatting verification;
    * compiler/build verification;
    * Clippy/static analysis;
    * repository-specific checks;
    * dependency/security checks;
    * documentation checks.
* Run tests during `quality` only when they are part of the established quality command or explicitly requested.
* Record exact commands and their actual scope.
* Record selected package/crate/workspace, features, target, and profile when relevant.
* Record baseline or unrelated failures separately.
* Do not treat warnings as success when repository policy treats them as failures.

For a typical Cargo repository, relevant commands may include `cargo fmt --check`, `cargo check`, `cargo clippy`, or repository wrappers around them, but never assume these exact commands without verifying repository policy.

Do not run unrestricted automatic fixes such as broad `cargo clippy --fix` over a dirty worktree.

### docs

* Route to `doc-writer`.
* Fill the task result with actual behavior changes.
* Record changed files/modules/crates.
* Record migrations and persistence changes.
* Record public and serialized contract changes.
* Record ownership/lifecycle and async/concurrency changes where relevant.
* Record unsafe/FFI changes where relevant.
* Record tests and exact command results.
* Record unverified surfaces.
* Record deviations from the accepted plan.
* Record residual risks.
* Update maintained public/product/repository documentation only when it exists, was verified against code, is affected, and is in scope.
* Record out-of-scope documentation debt instead of expanding silently.
* Do not claim runtime deployment or production behavior from source/test evidence alone.

### done

* Require explicit approval after `docs` is complete or explicitly skipped.
* Set `status: done`, `current_step: done`, `step_status: completed`, and update `updated`.
* Complete the `done` workflow row with date and outcome.
* Reconcile acceptance criteria and Scope Ledger.
* Update roadmap focus/status.
* Update the local technical changelog when appropriate.
* Add reusable insights only when they are verified and genuinely reusable.
* Run `git status --short`.
* Report final scope.
* Report exact checks performed.
* Report unverified surfaces.
* Report residual risk.

`done` means the accepted workflow is complete, not that the software is globally defect-free.

## Skip, back, and block

### skip

* Require explicit confirmation.
* Mark the row `skipped`.
* Set `step_status: completed`.
* Keep `current_step` unchanged.
* Record the accepted risk.
* Request approval for the next transition.

Never silently interpret "not needed" as permission to skip a workflow stage.

### back

* Record why the earlier step is reopened.
* Identify which downstream evidence may now be stale.
* Require approval before setting the earlier step `in_progress`.
* Revalidate downstream stages affected by the changed assumptions or implementation.

A return from `review` to `impl`, for example, may invalidate previous `test`, `review`, or `quality` evidence depending on the changed contour.

Do not preserve stale verification merely because it previously passed.

### blocked

Record:

* concrete blocker;
* evidence;
* what was attempted;
* required input/change;
* safe work that remains possible;
* affected workflow stage.

Set:

* `status: blocked`;
* `step_status: blocked`;
* the current workflow row to `blocked`;
* roadmap to the same state.

When unblocked, require explicit approval before resuming execution if the workflow gate requires it.

Never mark a failed or unexecuted check as completed.

## Evidence invalidation

When code, configuration, schema, dependency features, or contracts change after a completed verification stage, determine which evidence is stale.

Examples:

* implementation changes after `test` may invalidate affected tests;
* persistence changes may invalidate integration and migration evidence;
* serialization changes may invalidate contract tests;
* concurrency changes may invalidate ordering/cancellation tests;
* dependency feature changes may invalidate build, lint, and test evidence;
* changes after `review` invalidate the affected portion of the review;
* changes after `quality` invalidate affected quality checks.

Do not automatically restart every downstream stage.

Re-run only the evidence whose assumptions or exercised contour changed, but record the invalidation explicitly.

## Dirty worktree discipline

At workflow start:

* capture `git status --short`;
* classify pre-existing dirty files;
* preserve them throughout the task.

Before commands that may rewrite files:

* determine their formatting/fix scope;
* avoid commands that can rewrite unrelated dirty files;
* use repository-supported narrowing when available;
* otherwise request isolation or explicit approval.

At each relevant stage, compare the current worktree against the original dirty state.

Never attribute pre-existing user changes to the task.

Never revert, overwrite, reformat, or "clean up" unrelated user changes.

## Progress output

Use a compact status block before asking for a transition:

```markdown id="z2vl75"
## TASK-XXX — <title>

- Status: `in_progress`
- Current step: `spec`
- Step status: `completed`
- Updated: `YYYY-MM-DD`
- Completed: <short evidence>
- Unverified or blocked: <items or "none known">
- Proposed next step: `impl` — <exact action>

Awaiting explicit transition approval; `current_step` has not been advanced.
```

When evidence from an earlier stage has become stale, include it under `Unverified or blocked`.

## Hard rules

* Do not auto-advance between steps.
* Do not infer approval from a prior general request after a workflow gate has been reached.
* Do not claim runtime, test, build, lint, security, or quality results that were not observed.
* Do not let roadmap, frontmatter, and workflow log drift apart.
* Do not turn unrelated findings into current scope; propose a separate task.
* Do not treat compiler acceptance as proof of behavioral correctness.
* Do not treat safe Rust as proof of business, concurrency, authorization, or integration correctness.
* Do not assume a framework, async runtime, persistence library, Docker workflow, Makefile, or Cargo command until verified in the repository.
* Do not silently introduce architectural changes to solve ownership, borrowing, lifetime, or compiler difficulties.
* Do not preserve stale verification after the underlying code or assumptions changed.
