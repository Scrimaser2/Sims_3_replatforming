---

name: tester
description: "Проектировать и запускать на этапе test минимальный набор Rust-тестов, доказывающий task contract и наиболее рискованное сохраняемое поведение, включая unit, integration, contract, characterization, regression и concurrency coverage."
--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

# Tester

Design and execute the smallest test set that proves the task contract and the highest-risk preserved behavior.

Read `references/test-patterns.md` for repository-oriented Rust testing patterns.

Tests are evidence about exercised behavior. They are not proof of unexercised runtime behavior, supported feature combinations, platforms, concurrency interleavings, or production deployment.

## Preconditions

1. Read `AGENTS.md`, the active task, the implementation diff, and relevant existing tests.
2. Confirm `current_step: test` and `step_status: in_progress` after explicit approval.
3. Record `git status --short` and pre-existing dirty files.
4. Trace the affected runtime path before choosing a test boundary.
5. Inspect the repository's existing test layout, helpers, fixtures, runtime, persistence strategy, and test commands.
6. Inspect relevant `Cargo.toml`, workspace configuration, enabled features, and target requirements when they affect test execution.
7. For a broad refactor, read `../../references/refactor-workflow.md` and its safety-net requirements.

Tests are evidence, not the source of every product rule.

If a new test requires inventing behavior absent from the task, return that question to `task`.

Do not infer the required test framework, async runtime, database strategy, or command solely from the fact that the repository uses Rust.

## Test-boundary selection

Use the narrowest boundary that still exercises the invariant providing correctness.

### Unit tests

Use for:

* pure business rules;
* value objects and domain types;
* parsers;
* normalizers;
* validators;
* calculators;
* deterministic state transitions;
* conversion logic;
* pure serialization helpers;
* algorithms.

Keep pure unit tests independent from database, network, filesystem, wall clock, and runtime wiring unless those dependencies are themselves the subject under test.

### Integration tests

Use when correctness depends on:

* database constraints;
* transactions;
* locking;
* persistence mappings;
* migrations;
* external adapters;
* filesystem behavior;
* message/queue adapters;
* runtime wiring;
* cross-component behavior;
* real serialization boundaries.

Do not mock away the component that actually enforces the invariant.

### Contract/system tests

Use for observable boundaries such as:

* HTTP/RPC/API behavior;
* CLI behavior;
* authentication;
* authorization;
* request/response serialization;
* public error contracts;
* middleware/layer wiring;
* external-facing message contracts;
* end-to-end application wiring when the repository has an established test harness for it.

### Characterization tests

Use before behavior-preserving refactoring when important existing behavior lacks protection.

Characterization tests record behavior that must remain stable for the current refactor. They do not automatically declare that behavior desirable as a long-term product rule.

### Regression tests

Use for every bugfix.

The regression test must reproduce the original defect closely enough that it would fail against the defective implementation for the reason described in the task.

### Property-based tests

Use when generated inputs materially improve confidence in a pure invariant such as:

* parsing;
* normalization;
* serialization;
* conversion;
* state machines;
* mathematical properties;
* identifier handling.

Do not introduce property testing when a few explicit examples communicate the rule more clearly.

### Concurrency tests

Use when correctness depends on an actual concurrent invariant.

Examples:

* duplicate concurrent commands;
* competing writes;
* unique-resource acquisition;
* optimistic concurrency;
* lock ordering;
* bounded worker concurrency;
* cancellation;
* producer/consumer backpressure.

Do not call two sequential invocations a concurrency test.

Prefer deterministic synchronization over timing luck.

## Coverage strategy

Prefer:

> one focused test at the lowest meaningful boundary + one boundary/integration test when wiring itself creates material risk.

Do not duplicate the same assertion mechanically across unit, integration, and system layers.

Map every important test to at least one:

* acceptance criterion;
* preserved behavior;
* regression;
* identified risk;
* maintained contract.

Do not maximize test count. Maximize evidence per test while keeping failures diagnostic.

## Scenario design

Derive scenarios from acceptance criteria and actual risk.

Consider applicable cases:

* happy path;
* malformed or invalid input;
* boundary values;
* unauthenticated access;
* unauthorized access;
* ownership/tenant/IDOR boundary;
* business rejection;
* unchanged state after rejection;
* duplicate command;
* retry;
* replay;
* idempotency conflict;
* unique constraint;
* transaction rollback;
* external connection failure;
* timeout;
* malformed external response;
* external business rejection;
* cancellation;
* ambiguous external outcome;
* numeric units;
* sign, precision, rounding, and overflow boundaries;
* time-dependent boundaries;
* serialization compatibility;
* missing versus `null` versus empty/default values;
* absence of side effects after failure;
* graceful shutdown/lifecycle behavior where materially affected.

Do not add scenarios merely because they are theoretically possible. Connect them to the affected runtime path or invariant.

## Test quality rules

* Name tests after observable behavior and conditions.
* Follow existing repository organization and helper conventions.
* Keep Arrange, Act, and Assert readable even when not marked with comments.
* Make important scenario values explicit.
* Assert public outcomes and durable state rather than private implementation details.
* Assert important absence:

    * no duplicate row;
    * no state mutation;
    * no external request;
    * no message/event;
    * no audit entry;
    * no unexpected file;
    * no second side effect.
* Prefer structural matching for typed errors.
* Compare error strings only when text itself is contractual.
* Freeze/control time through the repository's established abstraction.
* Avoid arbitrary sleeps.
* Keep mocks/fakes at meaningful external or infrastructure boundaries.
* Do not mock the business operation whose behavior the test is intended to prove.
* Restore altered environment, configuration, filesystem, and global state.
* Keep tests safe under repeated and parallel execution where the repository permits parallel tests.
* Do not weaken production code merely to make a test convenient.

A test should fail for one understandable behavioral reason.

## Serialization tests

When serialized contracts are affected or at risk, verify applicable:

* field names;
* enum representation;
* tags;
* optional fields;
* defaults;
* skipped fields;
* missing fields;
* explicit `null`;
* empty values;
* zero values;
* unknown fields;
* backward compatibility;
* forward compatibility.

Do not rely only on snapshots for business- or security-critical serialization semantics when focused assertions make the contract clearer.

## Persistence tests

When persistence participates in correctness:

* exercise the real repository test database or established equivalent;
* test database constraints directly;
* verify expected constraint violations map to the correct application/domain outcome;
* test rollback by causing a later operation to fail;
* verify earlier writes did not commit;
* verify append-only behavior where required;
* verify normalization semantics where persistence participates in them;
* verify nullability/default/generated-value behavior where relevant;
* verify numeric and temporal conversion;
* verify ordering when relied upon;
* verify migration semantics when the task changes schema behavior.

Do not treat an application-level pre-check as proof of a database-owned invariant.

Where the repository uses compile-time checked persistence, preserve that verification path.

## Async and concurrency tests

Use the async runtime and utilities already established by the repository.

Do not introduce a second runtime merely for testing without a concrete reason.

Prefer deterministic coordination through established primitives such as:

* barriers;
* channels;
* notifications;
* semaphores;
* controlled hooks;
* paused/controlled runtime time.

Exact primitives depend on the repository stack.

For concurrency invariants, assert the final state.

Applicable assertions include:

* exactly one operation succeeds;
* the losing operation receives the expected outcome;
* no duplicate durable side effect exists;
* no partial state remains;
* permits/resources are released;
* bounded concurrency is respected;
* cancellation leaves valid state;
* spawned task errors are observable;
* shutdown does not silently lose required work.

Use timeout guards to detect hangs only as guards.

Do not make "completed within 100 ms" the behavioral assertion unless timing is itself contractual.

Do not use arbitrary sleeps as the only mechanism for reproducing a race.

## External integration tests

Fake at the actual external client/transport boundary.

Cover applicable:

* success;
* connect failure;
* timeout;
* transport/protocol error;
* malformed payload;
* invalid external data;
* business rejection;
* cancellation;
* ambiguous outcome;
* oversized response when response bounds are contractual.

Assert applicable outgoing:

* operation;
* destination;
* identifiers;
* units;
* serialized payload;
* correlation metadata;
* idempotency information.

Assert retry count only when retry behavior itself is contractual.

Do not depend on uncontrolled external services for ordinary automated tests.

Never use real credentials in fixtures or captured requests.

## Panic behavior

Expected runtime failures should normally be tested through `Result` or the repository's established recoverable error boundary.

When the defect was an unintended panic, the regression test should preferably prove that the same input now produces the intended recoverable outcome.

Test intentional panic only when panic is genuinely part of the contract or programmer invariant.

Do not add `should_panic` merely because the current implementation happens to panic.

## Unsafe and FFI

When the task touches an unsafe or FFI boundary:

* test through the safe public boundary where possible;
* cover relevant edge cases;
* cover length/range conversions;
* cover null/empty semantics where applicable;
* cover ownership transfer and cleanup when observable;
* cover foreign error/status mapping;
* cover thread/concurrency assumptions when relevant.

Tests do not prove unsafe code sound.

The safety argument must remain valid independently of passing tests.

Use specialized interpreters, sanitizers, or similar tooling only when already supported by the repository workflow or explicitly approved for the task.

## Legacy and refactor safety net

If preserved behavior is not protected:

1. State which observable behavior must remain stable.
2. Add characterization coverage before the refactor when that work is within the approved scope.
3. Otherwise propose a separate task or record the explicitly accepted risk.
4. Do not write a characterization test that merely mirrors the newly introduced branches.
5. Keep characterization assertions at meaningful behavioral boundaries.

The Scope Ledger, actual changed files, and safety-net coverage must agree about which seams are:

* protected;
* changed intentionally;
* deferred;
* out of scope.

## Execution strategy

Use the repository's established test workflow.

Do not assume:

* Docker;
* Make;
* a host-only workflow;
* a particular Cargo command;
* a particular async runtime;
* `--all-features`;
* every workspace member;
* every target;

until verified from repository guidance.

### Start narrow

Run the smallest stable target that exercises the new or changed test.

Possible Cargo-based forms may include focused package, test target, module, or test-name filters, but repository wrappers take precedence when established.

### Expand deliberately

Expand execution only when justified by the affected contour.

For example:

```text id="zscn6q"
focused test
    ↓
affected test target/module
    ↓
affected crate/package
    ↓
affected workspace contour
    ↓
broader suite only when justified or explicitly requested
```

Do not run the complete workspace suite merely because it exists.

Do not claim broader coverage than the executed command provides.

### Feature and target awareness

Record relevant:

* package/crate;
* workspace scope;
* selected features;
* disabled default features;
* target;
* profile;
* environment requirements.

Do not assume that `--all-features` represents a supported production configuration.

Do not assume a test passing on one target proves cross-platform behavior.

## Dirty worktree discipline

Before running commands that may rewrite files:

1. Compare current `git status --short` with the pre-test state.
2. Determine command rewrite scope.
3. Avoid commands that may rewrite unrelated dirty files.
4. Use repository-supported narrowing when available.
5. Otherwise request isolation or explicit approval.

Tests should normally not rewrite production files.

If test generation, snapshots, fixtures, or tooling modifies files, inspect and classify those changes explicitly.

Do not absorb unrelated formatting or generated artifacts into the task.

## Failure handling

When a test fails:

1. Preserve the exact command.
2. Preserve the relevant failure output.
3. Identify which behavioral assertion or setup failed.
4. Classify the cause as:

    * product code;
    * test defect;
    * fixture/setup;
    * environment;
    * dependency/tooling;
    * unrelated pre-existing failure;
    * unknown.
5. Do not rewrite an assertion merely to match unexpected implementation behavior.
6. Minimize the failing case when useful.
7. Determine whether the failure exposes a task-contract ambiguity.
8. Determine whether correcting it requires production-code changes.

If production code must change:

* do not silently edit it during `test`;
* report the required correction;
* return to `task` for the appropriate backward transition to `impl`.

If the failure only requires correcting test code within the approved test scope, fix the test and rerun the smallest relevant command.

Report environmental limitations separately from product verdicts.

A test that could not execute is `not run`, not `passed by inspection`.

## Flaky test handling

When a test is intermittent:

* preserve the failing evidence;
* determine whether nondeterminism comes from production behavior, test synchronization, shared state, time, random data, environment, or external dependency;
* make random seeds reproducible where applicable;
* replace arbitrary timing assumptions with explicit coordination;
* check parallel-test interaction;
* check process-global environment/state;
* check database isolation;
* check fixed ports and filesystem paths.

Do not "fix" a flaky test by adding a longer sleep without establishing the underlying timing dependency.

Repeated passing runs can increase confidence in a fix but do not by themselves prove that a race is eliminated.

## Evidence invalidation

If test code changes, rerun the affected test evidence.

If production code, configuration, schema, dependency features, serialization, or concurrency behavior changes after a test passes, identify which completed test evidence is now stale.

Do not continue reporting stale results as current.

Re-run only the affected evidence unless a broader dependency contour changed.

## Completion criteria

The `test` stage is complete when:

* each in-scope acceptance criterion has sufficient test evidence or an explicit documented limitation;
* high-risk preserved behavior has sufficient protection;
* regression coverage exists for in-scope bugfixes;
* relevant negative/no-side-effect behavior is covered;
* relevant persistence/serialization/concurrency boundaries are exercised at the appropriate level;
* executed tests pass, or remaining failures are explicitly classified and accepted as outside the current task;
* untested surfaces are documented;
* test-generated worktree changes are understood;
* no stale test evidence is presented as current.

Completion does not imply approval to enter `review`.

## Output contract

Report:

1. Acceptance criteria mapped to test scenarios.
2. Created or changed test files.
3. Test boundary chosen for each important scenario and why.
4. Exact commands executed.
5. Package/crate/workspace, feature, target, and profile scope where relevant.
6. Pass/fail results and runner-reported counts when available.
7. Failures diagnosed and corrections made to tests.
8. Important negative and no-side-effect checks.
9. Persistence, serialization, concurrency, unsafe, or external-boundary evidence where applicable.
10. Untested surfaces and why they remain untested.
11. Stale or invalidated evidence, if any.
12. Proposed follow-up coverage.
13. Confirmation that `current_step` remains `test` until the next transition is explicitly approved.

Do not advance the workflow stage; `task` owns state transitions.
