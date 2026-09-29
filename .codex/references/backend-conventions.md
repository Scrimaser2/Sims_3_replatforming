# Backend engineering conventions

Use this shared reference when implementation, review, architecture, or testing needs details beyond the repository-local agent instructions. It is an operational handbook, not proof of current behavior: verify material assumptions against sibling code, migrations, configuration, dependency versions, and tests before applying them.

## Contents

1. Source and scope discipline
2. Architecture and ownership
3. Rust and code style
4. Typed boundaries and data contracts
5. Explicit dependencies, time, logging, and async runtime
6. Database, transactions, concurrency, and idempotency
7. API and external integrations
8. Testing boundaries
9. Performance and operability
10. Documentation and comments
11. Pre-handoff checklist

## 1. Source and scope discipline

* Read the current task-local contract before changing code.
* Establish current behavior from code, migrations, routes, configuration, runtime evidence, and tests. Treat unverified documents as context, not automatic truth.
* Inspect sibling files in the same module or crate before choosing structure, naming, validation, error, persistence, or testing patterns.
* Preserve behavior explicitly listed as required unless the task changes it.
* Keep feature work, behavior-preserving refactoring, dependency upgrades, and unrelated cleanup separate.
* Do not add a dependency, top-level module, crate, cross-module abstraction, procedural macro, or generalized framework without explicit scope and a current consumer.
* Prefer the smallest coherent change that satisfies the accepted criteria and remains easy to review and roll back.
* Do not introduce abstractions merely because Rust makes them possible. A trait, generic parameter, macro, or additional crate must solve a concrete current problem.

## 2. Architecture and ownership

When a module layer exists, prefer feature-oriented modules with genuinely cross-cutting code isolated under an explicitly shared/core area.

Typical responsibilities:

| Layer                | Responsibility                                                                                                                               |
| -------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| Handler / Controller | Accept a typed boundary, invoke one operation, map the response. No business decisions.                                                      |
| Use case / Action    | Coordinate one business operation and normally own its mutation/transaction boundary.                                                        |
| Service              | Reusable domain or integration logic with explicit inputs and outputs.                                                                       |
| Repository           | Query and persistence composition where it reduces persistence concerns leaking into domain/application logic. No hidden business decisions. |
| Entity / Model       | Persistence or domain representation depending on the established local architecture.                                                        |
| DTO / Data           | Typed request, response, configuration, event, and internal transfer boundaries.                                                             |

Rules:

* Preserve the established dependency direction of the repository instead of introducing a new architectural style locally.
* Do not import another module's internal implementation merely for convenience.
* Prefer an existing public contract, a minimal new contract with a real consumer, or an event/message for an actual side effect.
* Shared code must have a real cross-module reason.
* Keep core state mutation synchronous and explicit when it must be atomic.
* Use events, queues, or background tasks for side effects, retries, or work that may happen after commit.
* Events must not hide the primary business mutation.
* State who owns the data, invariant, contract, transaction boundary, and retry semantics.
* Traits are useful at genuine behavioral or infrastructure boundaries. Do not create a trait mechanically for every implementation.
* Do not introduce generic type parameters where a concrete type is sufficient.
* New registries, factories, engines, provider layers, plugin systems, macros, or framework-like abstractions require a concrete current use case, an owner, and a simpler alternative considered first.

## 3. Rust and code style

* Follow the Rust edition and MSRV declared by the repository.
* Run `rustfmt` rather than manually approximating formatting.
* Treat `clippy` warnings according to the repository's established policy.
* Prefer explicit domain types over primitive obsession when values have different semantics.
* Use newtypes where they prevent meaningful classes of mistakes, not mechanically for every field.
* Prefer enums for closed state spaces and state transitions.
* Avoid stringly typed state when the set of valid values is known.
* Prefer exhaustive `match` for meaningful domain state.
* Use guard clauses and early returns where they make the success path easier to scan.
* Keep functions focused and cohesive; split them when they perform distinct operations, not merely because they exceed an arbitrary line count.
* Avoid dense iterator chains when explicit intermediate values make business logic easier to understand.
* Prefer iterator-based transformations when they are simpler and equally readable.
* Avoid unnecessary `.clone()`. Understand ownership first; clone only when duplication is semantically or operationally justified.
* Do not contort code merely to eliminate every clone if the resulting lifetime/borrowing complexity is worse than the cost being avoided.
* Prefer borrowing (`&T`, `&str`, slices) when ownership transfer is unnecessary.
* Accept owned values when ownership is genuinely required or materially simplifies the boundary.
* Avoid unnecessary allocation in hot or repeated paths.
* Do not introduce `Rc`, `Arc`, `Mutex`, `RwLock`, atomics, interior mutability, or shared ownership without a concrete ownership/concurrency reason.
* `unsafe` requires an explicit justification, documented invariants, a minimal surface, and focused tests.
* Do not use `unsafe` merely to bypass borrow-checker design problems.
* Avoid `unwrap()` and `expect()` in production paths unless failure is provably impossible by a local invariant and that invariant is obvious or documented.
* Panics are for violated programmer invariants or unrecoverable process-level conditions, not normal business or external errors.
* Prefer `Result` and typed errors for recoverable failures.
* Preserve error sources when wrapping errors where diagnostic causality matters.
* Do not expose infrastructure errors directly as public API errors.
* Use `?` when it preserves clarity; explicit mapping is preferable when crossing an error boundary.
* Keep visibility minimal: prefer private/module-private items unless a wider public API is required.
* Avoid wildcard imports outside established/prelude-style contexts.
* Remove dead code, unused imports, debug output, temporary instrumentation, and commented-out implementations from the final diff.

Naming:

* Types and traits use `UpperCamelCase`.
* Functions, methods, modules, variables, and fields use `snake_case`.
* Constants use `SCREAMING_SNAKE_CASE`.
* Names describe domain meaning rather than implementation mechanics.
* Avoid vague names such as `process`, `manager`, `helper`, or `data` when a concrete operation or concept is known.

Documentation:

* Public APIs that are not self-evident receive meaningful `///` documentation.
* Documentation explains intent, constraints, invariants, side effects, error semantics, or safety requirements rather than repeating the signature.
* Non-obvious private logic receives a short comment when needed.
* Comments explain why, not what syntactically obvious code does.
* `unsafe` blocks must document the safety invariant with a `// SAFETY:` explanation.

## 4. Typed boundaries and data contracts

* Deserialize external input into explicit request types.
* Use the repository's established `serde` conventions where serialization/deserialization is required.
* Do not propagate untyped `serde_json::Value`, arbitrary maps, or raw request payloads deep into application/domain logic when the shape is known.
* Validate external data at the boundary.
* After boundary validation, application/domain code should operate on types representing accepted states where practical.
* Separate transport DTOs from domain types when transport concerns would otherwise leak into the domain.
* Do not reuse persistence records as API contracts merely to avoid defining a response type.
* Public serialized field names and enum representations are contracts; do not change them accidentally during refactoring.
* Use `#[serde(rename = ...)]`, tagging strategies, defaults, and optional fields deliberately.
* Distinguish "missing", `null`, empty, and default values when they have different business semantics.
* Avoid exposing internal identifiers, state, or error details merely because they are present on an internal struct.
* Parse identifiers and constrained values into their semantic types as early as practical.
* Prefer constructors or parsing implementations that enforce invariants rather than allowing invalid domain objects to circulate.

## 5. Explicit dependencies, time, logging, and async runtime

* Prefer explicit dependency injection through constructors/functions/application state.
* Do not hide important dependencies behind globals or implicit singleton access.
* Request actor, request metadata, current time, configuration, database access, and external IO must not appear as hidden dependencies deep in business logic.
* Use an explicit clock/time abstraction where deterministic business time is required.
* Capture one timestamp when an operation requires all mutations/events to share identical time.
* Store timestamps according to the repository's established timezone policy; prefer UTC for persisted machine time unless the domain requires otherwise.
* Business-day calculations must explicitly define the relevant timezone.
* Prefer structured logging/tracing.
* Reuse the repository's established `tracing` spans and request correlation context where present.
* Use low-cardinality event/span names and bounded structured fields.
* Never log credentials, authorization headers, cookies, raw tokens, secrets, or unbounded external payloads.
* Preserve request/correlation identifiers across async and external boundaries where required.

Async rules:

* Do not mark code `async` unless it actually participates in asynchronous work or must satisfy an async contract.
* Never block the async executor with blocking filesystem, CPU-heavy, synchronous network, or other blocking operations.
* Use the runtime's blocking facilities for unavoidable blocking work.
* Do not hold a synchronous mutex guard across `.await`.
* Avoid holding any lock across `.await` unless the lock and invariant explicitly require it and contention implications are understood.
* Keep critical sections small.
* Avoid spawning detached tasks for business-critical work without defined ownership, error handling, shutdown, and retry semantics.
* Every spawned long-lived/background task needs lifecycle ownership.
* Propagate cancellation where abandoning work is valid.
* Define behavior for cancellation during mutations and external calls.
* Use bounded channels and bounded concurrency unless an unbounded structure is explicitly justified.
* Do not assume async means parallel. Introduce concurrency only when ordering and resource limits are understood.
* `Send + Sync + 'static` constraints must follow actual runtime ownership requirements rather than being added mechanically.
* Do not place request-scoped mutable state in global/static storage.

## 6. Database, transactions, concurrency, and idempotency

* Define one owner for the transaction boundary of a business operation.
* Keep transactions as short as correctness permits.
* Do not keep a database transaction open across a slow external network call unless explicitly justified by the required consistency model.
* Lock rows in a stable order when concurrent mutations can touch the same aggregates.
* A preliminary `SELECT` is not a uniqueness guarantee.
* Protect unique business invariants with database constraints and handle constraint violations as expected races where applicable.
* Use transactions for related mutations that must succeed or fail together.
* Dispatch non-critical side effects after successful commit where possible.
* Add indexes for changed filter, sort, join, uniqueness, and lookup paths based on expected query shape.
* Prevent N+1 query patterns.
* Avoid accidentally loading unbounded result sets into memory.
* Prefer explicit pagination, batching, cursors, or streaming where data volume is not naturally bounded.
* Migrations must preserve existing data, constraints, defaults, nullability, and rollback expectations unless the task intentionally changes them.
* Destructive or large migrations require an explicit migration and rollback/forward-recovery strategy.
* Ledger/event-history tables intended as append-only must be corrected with compensating records rather than history mutation.
* Economy, balance, accounting, inventory, quota, and withdrawal-like operations must be atomic and auditable.

Database library rules:

* Follow the established persistence library and local query patterns.
* Do not introduce a second ORM/query framework for convenience.
* With compile-time checked SQL where available, preserve that verification rather than bypassing it with dynamic SQL without reason.
* Map database rows into explicit persistence/domain types deliberately.
* Treat nullable database columns as domain-meaningful optionality, not merely as `Option<T>` that gets blindly propagated everywhere.

Idempotency:

* Bind a stable operation key to the relevant actor/scope and payload semantics.
* Define identical replay behavior.
* Define conflicting replay behavior.
* Define in-progress behavior.
* Define failure and retry behavior.
* Do not treat "request received before" as sufficient idempotency when the original operation may still be running or may have failed between side effects.
* External retries must be safe under the same operation semantics.

## 7. API and external integrations

* Preserve established HTTP status codes, machine-readable error codes, response schemas, event payloads, and side effects unless the accepted task changes them.
* Verify maintained API specifications against implementation instead of treating either side as automatic truth.
* Validation failures must be stable enough for clients to identify fields and machine-readable causes.
* Do not expose internal errors, SQL, stack traces, filesystem paths, secrets, or unnecessary identity information in public responses.
* Map internal typed errors to transport errors at the boundary.
* External clients require explicit connect/request/read timeouts appropriate to the client/library.
* Define retry policy explicitly.
* Retry only idempotent operations or operations protected by an idempotency mechanism.
* Bound response/body sizes where an external system can return uncontrolled data.
* Validate external content before converting it into trusted domain state.
* Treat external data as untrusted even when the provider is normally trusted.
* Define fail-open versus fail-closed behavior for critical dependencies.
* Security-, authorization-, economy-, and balance-critical decisions default to preserving the safer established behavior.
* SSRF-sensitive URLs and destinations require server-side validation/allowlisting.
* Never trust a client-provided destination implicitly.
* Preserve cancellation and timeout semantics through outbound calls where practical.

## 8. Testing boundaries

* Follow the repository's established test placement and naming conventions.
* Unit tests cover pure rules, parsers, calculators, selectors, state transitions, and validators without external infrastructure.
* Integration tests cover database behavior, migrations, constraints, transactions, repositories, external adapters, and cross-component wiring.
* API/feature tests cover transport contracts, validation, authentication, authorization, status codes, response schemas, and observable side effects.
* Bug fixes require a regression test that fails for the original defect and passes after the fix.
* Behavior-preserving refactors require an existing safety net or characterization tests before structural changes.
* Test observable behavior rather than private call order or implementation details.
* Cover happy path, validation, authentication, authorization, domain errors, infrastructure errors, and absence of forbidden side effects as applicable.
* Time-dependent tests use an explicit/fake clock when the codebase provides one.
* Do not make tests depend on wall-clock timing when deterministic synchronization is possible.
* Avoid arbitrary `sleep()` as synchronization.
* Concurrency tests should coordinate through explicit barriers/channels/notifications where possible.
* Test database constraints when they are part of the correctness model rather than mocking them away.
* Do not weaken or delete existing tests without explicit approval and a documented replacement.
* Keep test fixtures minimal and semantically meaningful.

Property-based testing:

* Consider property-based tests for parsers, serialization, state machines, mathematical invariants, normalization, and other input-heavy pure logic.
* Do not introduce property testing mechanically where a few explicit examples communicate the behavior better.

## 9. Performance and operability

* Inspect query count and data volume for list endpoints, repeated loops, scheduled/background work, and batch operations.
* Paginate or stream unbounded collections.
* Avoid repeated database, cache, or external-service round trips inside loops when a batch operation exists.
* Use bounded concurrency for parallel IO.
* Consider backpressure explicitly for producers/consumers.
* Cache only with explicit ownership, invalidation, staleness, and failure semantics.
* Profile before optimizing CPU or memory paths.
* Do not introduce lifetime complexity, unsafe code, custom allocators, lock-free structures, or hand-written micro-optimizations based only on intuition.
* Optimize algorithmic complexity and IO shape before micro-optimizing syntax.
* Avoid unnecessary allocation and cloning in measured hot paths.
* Add observability for critical state transitions and integration failures without duplicating audit ledgers or leaking sensitive information.
* Operational commands must be safe to repeat where practical.
* Clearly separate read-only inspection from mutation.
* Graceful shutdown must account for in-flight requests, transactions, workers, spawned tasks, and message consumers where applicable.

## 10. Documentation and comments

* Preserve the repository's established documentation language and terminology.
* Preserve exact code identifiers where precision requires them.
* Distinguish:

    * verified current behavior;
    * accepted target behavior;
    * assumptions;
    * unknowns.
* Do not claim runtime or production behavior from source code alone.
* Say "implemented in code" when deployment/runtime activation was not verified.
* Public behavior changes require synchronization of maintained public documentation when in scope.
* Operational flows, permissions, configuration, migrations, and failure/recovery procedures require synchronization of maintained operational documentation when applicable.
* Documentation debt outside scope belongs in the task/report; do not expand implementation scope silently.

## 11. Pre-handoff checklist

* Scope matches the accepted task and contains no unrelated cleanup.
* Current behavior and preserved contracts are evidenced.
* Module ownership and boundaries are explicit.
* Public types and serialization contracts remain compatible unless intentionally changed.
* Ownership, borrowing, cloning, and allocation choices are reasonable for the path.
* No unjustified `unsafe`, `unwrap`, `expect`, global mutable state, or synchronization primitives were introduced.
* Async code contains no accidental blocking or unjustified lock-across-await behavior.
* Spawned/background tasks have ownership, error handling, cancellation, and shutdown semantics.
* Transaction, locking, constraint, concurrency, idempotency, and external-failure semantics are defined where relevant.
* N+1, query count, indexes, batching, pagination, concurrency limits, and cache invalidation were considered.
* External calls have explicit timeout and retry semantics.
* Changed public APIs and non-obvious invariants are documented meaningfully.
* Targeted tests, formatting, linting, and repository quality commands were run through the established workflow.
* `rustfmt` passes.
* `clippy` passes according to repository policy.
* Tests pass for the affected scope.
* Unverified surfaces and residual risks are reported explicitly.
