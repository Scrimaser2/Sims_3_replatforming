# Rust test patterns

Follow the repository's existing test layout, helpers, runtime, persistence strategy, and conventions first.

These patterns provide decision guidance, not a replacement test framework.

Prefer the smallest test boundary that can prove the required behavior.

## Choose the test boundary

Use the narrowest boundary that still exercises the invariant being tested.

Typical categories:

* unit tests for pure rules, parsers, calculators, state transitions, normalization, and deterministic transformations;
* integration tests for persistence, transactions, migrations, external adapters, runtime wiring, and cross-component behavior;
* contract/system tests for public transport behavior, serialization, authentication, authorization, and observable side effects;
* characterization tests for behavior that must be preserved during refactoring;
* regression tests for a specific defect;
* property-based tests when many generated inputs materially improve confidence in a pure invariant.

Do not move a test to a narrower boundary when doing so would mock away the behavior that actually provides correctness.

Do not use a full application/runtime test when a pure deterministic test proves the same invariant.

## Arrange with explicit data

* Override defaults that matter to the scenario.
* Name distinct users, actors, operations, records, balances, timestamps, identifiers, and expected values through variables.
* Keep unrelated fixture data minimal.
* Prefer existing repository builders, fixtures, factories, test helpers, and test-support modules when they already express the domain clearly.
* Construct domain values through their real validated constructors when the test is not specifically exercising invalid construction.
* Make boundary values visible in the test rather than hiding them behind generic fixture defaults.
* Avoid shared mutable fixture state between tests unless the repository's test infrastructure explicitly guarantees isolation.

A test should make the important preconditions understandable without requiring the reader to inspect a large generic fixture.

## Assert observable outcomes

Prefer assertions against behavior visible at the tested boundary.

Examples:

* transport/API: status, stable error code, relevant payload fields, headers, and serialized representation when contractual;
* domain/application: returned value, error variant, state transition, emitted command/event, and absence of forbidden effects;
* database: durable row values, unique row counts, append-only records, ordering where contractual, and unchanged state after failure;
* external integration: outgoing operation, identifiers, units, headers/metadata, idempotency information, and mapped result;
* background work: durable enqueue/message state or owned task outcome according to the established architecture;
* authorization: both permitted and rejected direct execution;
* filesystem: resulting path/content/metadata and absence of unintended files where relevant.

Do not assert private function call order merely because the implementation currently uses that order.

Do not make internal struct layout part of the test contract unless that layout is itself a maintained contract.

## Result and error assertions

* Assert meaningful error variants or stable public error representations.
* Prefer structural matching over string comparison for internal typed errors.
* Compare error text only when the text itself is a maintained contract.
* Verify that rejected operations leave protected state unchanged.
* Verify absence of side effects when rejection is part of the invariant.
* Preserve the distinction between validation, domain, persistence, transport, and infrastructure failures when the application contract does.

Do not weaken an assertion to `is_err()` when the exact error class or variant is important.

## Table-driven and parameterized cases

Use table-driven cases, helper loops, macros, or the repository's established parameterized-test mechanism for the same rule over meaningful boundary values.

Examples:

* minimum, maximum, below-minimum, and above-maximum values;
* zero and sign boundaries;
* supported and unsupported state transitions;
* accepted and rejected external error mappings;
* roles or permissions with distinct outcomes;
* serialization variants;
* numeric conversion boundaries.

Keep each case explicit enough that a failure identifies the scenario.

Do not hide materially different setup, execution paths, or expected side effects inside one oversized parameterized test.

Separate cases when their behavior differs conceptually rather than only by input value.

## Time

* Prefer an explicit/fake project `Clock` or the repository's established time abstraction.
* Capture deterministic timestamps in test setup.
* Assert exact boundaries such as just before, at, and just after expiry.
* Make timezone assumptions explicit.
* Avoid assumptions about the machine timezone.
* Avoid wall-clock sleeps for business-time behavior.
* Do not rely on tests completing within an arbitrary number of milliseconds unless timing itself is the property under test.

When testing timeout behavior, prefer controlled time/runtime mechanisms provided by the established async stack where available.

## Serialization contracts

When `serde` or another serialization boundary is part of the behavior:

* assert public field names;
* assert enum representation/tagging;
* assert optional-field behavior;
* assert defaults;
* distinguish missing, `null`, empty, zero, and default values when semantically different;
* test unknown-field behavior when relevant;
* test round-trip behavior only when round-trip compatibility is actually required;
* test backward/forward compatibility when the task changes a maintained serialized contract.

Do not use snapshot tests as the only protection for security- or business-critical serialized semantics when focused structural assertions would make the invariant clearer.

## Database invariants

When the database participates in correctness:

* test constraints against the real test database or the repository's established equivalent;
* verify unique constraints through conflicting writes rather than only application prechecks;
* confirm normalization semantics, including case, whitespace, and nullable fields where relevant;
* assert the domain/application outcome produced from an expected constraint violation;
* verify transaction rollback by forcing a later operation to fail and asserting earlier writes did not commit;
* verify append-only behavior where history/ledger semantics require it;
* verify ordering when the application relies on deterministic ordering;
* verify generated/default values when they affect domain behavior;
* verify numeric and timestamp conversion where relevant;
* verify migration behavior when the task changes schema semantics.

Do not mock away a database constraint that is part of the actual correctness model.

Do not assume an application-level uniqueness check proves concurrent uniqueness.

## Concurrency

Concurrency tests must target a concrete concurrency invariant.

Examples:

* two operations competing for the same unique resource;
* duplicate idempotent commands;
* lock ordering;
* optimistic concurrency conflict;
* bounded worker/task concurrency;
* producer/consumer backpressure;
* cancellation during a state transition.

Prefer deterministic coordination through:

* barriers;
* channels;
* notifications;
* semaphores;
* controlled test hooks;
* runtime test utilities;

rather than arbitrary `sleep()` calls.

Assert the final invariant, not merely that both tasks completed.

Where applicable, assert:

* exactly one winner;
* deterministic loser/error behavior;
* no duplicate durable side effect;
* no partial state;
* no deadlock within the controlled test protocol;
* permits/resources are released;
* cancellation leaves valid state.

Do not add flaky probabilistic race tests as the only evidence for a concurrency fix.

## Async tests

* Use the async runtime already established by the repository.
* Do not introduce another runtime only for tests without a concrete need.
* Await owned work rather than relying on detached tasks completing "soon enough".
* Keep timeout-based failure guards separate from business assertions.
* Prefer controlled runtime time when the runtime supports it and the tested behavior depends on timers.
* Verify cancellation semantics when cancellation is part of the contract.
* Verify spawned-task errors when task ownership is part of the behavior.
* Do not hide blocking production behavior by running the entire test on additional blocking threads unless blocking is intentionally part of the design.

A test passing under an async runtime does not prove that production concurrency bounds or shutdown behavior are correct unless those properties are actually exercised.

## External clients

Fake or mock at the actual external boundary, not inside the business operation.

Cover applicable cases:

* success;
* connection failure;
* timeout;
* transport/protocol error;
* malformed payload;
* unsupported or invalid data;
* business rejection;
* cancellation;
* ambiguous outcome;
* oversized response where bounded input is part of the contract.

Assert:

* outgoing operation;
* destination where contractual;
* identifiers;
* units;
* serialized payload;
* authentication/correlation metadata where safe;
* idempotency data;
* retry behavior when retry semantics are contractual.

Assert retry count only when the number or policy of retries is part of the required behavior.

Do not expose real credentials or depend on uncontrolled external services in ordinary automated tests.

## Filesystem tests

When filesystem behavior is involved:

* use isolated temporary directories through the repository's established mechanism;
* avoid fixed global paths;
* make file ownership and cleanup deterministic;
* cover path traversal rejection where untrusted paths exist;
* cover overwrite behavior;
* cover missing files and permission/error paths when relevant;
* verify symlink behavior when it affects the security model;
* keep fixture files minimal.

Do not let tests write into developer or repository state outside their isolated test area.

## Panic tests

Test panic behavior only when panic is part of the intentional contract or when protecting against a previously attacker/user-reachable panic.

For normal recoverable failure:

* assert the returned `Result`;
* do not convert the test into a panic expectation.

When a panic is an intentional invariant:

* make the invariant explicit;
* keep the test focused;
* avoid coupling to exact panic text unless the text itself is contractual.

A regression for an unintended panic should normally prove that the same input now returns the correct recoverable outcome.

## Unsafe and FFI tests

When the task touches `unsafe` or FFI:

* test the safe public boundary around the unsafe implementation;
* cover documented safety-relevant edge cases;
* test length and boundary conversions;
* test null/empty behavior where applicable;
* test ownership transfer and cleanup when observable;
* test foreign error/status mapping;
* test concurrency/thread assumptions where the boundary permits concurrent use.

Use specialized interpreter or sanitizer tooling only when it is already available/approved in the repository workflow or explicitly required by the task.

Passing tests do not prove unsafe code sound.

Tests provide evidence for exercised invariants; the safety argument must still be valid independently.

## Property-based testing

Consider property-based testing for:

* parsers;
* normalization;
* serialization/deserialization;
* mathematical transformations;
* state machines;
* identifier handling;
* pure validation rules;
* round-trip properties;
* boundary-heavy conversion logic.

A property must describe a meaningful invariant.

Examples:

* normalization is idempotent;
* decode(encode(x)) preserves supported values;
* a balance-preserving transformation never creates value;
* parsing arbitrary input never panics;
* valid state transitions preserve required invariants.

Keep generated input bounded enough for the test to remain operationally useful.

When a generated counterexample reveals a defect, preserve a minimal explicit regression case when it materially improves future readability.

Do not introduce property testing where several explicit examples communicate the rule more clearly.

## Regression tests

A useful regression test has a clear link to the defect:

1. Arrange the smallest state that triggered the defect.
2. Execute the real boundary or owning operation.
3. Assert the incorrect outcome cannot occur.
4. Assert the intended outcome.
5. Assert no compensating or unrelated side effect hides the defect.

The test should fail against the defective implementation for the reason described in the task.

Do not create a regression test that passes on the defective implementation because it mocks away the failing layer.

For concurrency defects, reproduce the conflicting operations deterministically where practical.

For serialization defects, preserve the exact relevant contract shape.

For persistence defects, exercise the real persistence invariant where feasible.

## Characterization tests

Use characterization tests before behavior-preserving refactoring when existing behavior is insufficiently protected.

Characterization tests should capture externally meaningful behavior, not accidental implementation details.

Protect relevant:

* inputs and outputs;
* error semantics;
* serialized contracts;
* persistence effects;
* event/message behavior;
* ordering;
* idempotency;
* absence of side effects.

Label behavior that is intentionally preserved even if it is not the desired long-term design.

Do not silently convert a characterization test into approval of the behavior as a product requirement.

## Test isolation

* Tests must not depend on execution order unless the repository explicitly defines such ordering.
* Tests must not share mutable global state unintentionally.
* Restore environment/configuration changes.
* Isolate database state according to the repository's established strategy.
* Isolate filesystem state.
* Avoid fixed network ports where parallel execution can conflict.
* Keep random behavior deterministic when reproducibility matters.
* Use explicit seeds when random generation is part of the test and failures must be reproducible.
* Be aware of parallel test execution when modifying process-global environment or state.

A test that passes alone but races with another test is still defective.

## Test helpers

Create a helper when it:

* removes repeated incidental setup;
* expresses a meaningful domain concept;
* makes assertions clearer;
* preserves important scenario differences.

Do not create a helper that hides:

* the value responsible for the boundary condition;
* which actor owns a resource;
* which operation is being executed;
* which side effect is expected;
* why the scenario differs from another test.

Prefer small composable builders/helpers over one universal fixture object with dozens of defaults.

## Command reporting

Record:

* exact command;
* package/crate/workspace scope;
* selected features;
* target/profile when relevant;
* focused test/filter;
* pass/fail result;
* runner-reported counts when available;
* ignored/skipped tests when relevant;
* important environment limitations.

Use the repository's established test commands.

For Cargo repositories, possible commands may include targeted `cargo test` invocations or repository wrappers, but do not assume a particular command or feature matrix until verified.

Do not claim:

* full workspace coverage from one crate test;
* all-feature coverage unless that supported feature combination was actually run;
* cross-platform coverage from one target;
* runtime verification from static inspection;
* a passing test when the command could not execute.

If a command cannot run because the environment or dependency is unavailable, report it as not run.

## Final test challenge

Before considering the test stage sufficient, ask:

* Which invariant does each important test prove?
* Is the real correctness boundary exercised?
* Could the defective implementation still pass this test?
* Are negative paths and absence of side effects covered?
* Are boundary values explicit?
* Is time deterministic?
* Is concurrency deterministic where relevant?
* Are public serialized contracts protected?
* Are database constraints exercised where they provide correctness?
* Are external failure modes represented at the correct boundary?
* Are tests isolated and reproducible?
* Which important surface remains unverified?
