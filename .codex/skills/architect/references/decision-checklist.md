# Architecture decision checklist

Use only the sections relevant to the decision.

Every architecture recommendation must still identify ownership, contracts, consistency, delivery, operational consequences, and residual risk.

Do not turn the checklist into mandatory ceremony: a section may be marked not applicable when the decision genuinely does not affect that concern.

## Data ownership

* Authoritative table, store, service, or external system.
* Owning module/crate and operation.
* Source of truth versus derived state.
* Derived or cached copies and invalidation path.
* Ownership and lifecycle of in-memory state where relevant.
* Retention, append-only, and audit requirements.
* Personal or sensitive fields and who may access them.
* Recovery/reconstruction source if derived state is lost.

## Module and crate boundary

* Owning module/crate.
* Dependency direction.
* Public versus crate-private/module-private surface.
* Which types may cross the boundary.
* Whether the boundary requires a trait or a concrete dependency is sufficient.
* Whether generics solve a current problem or only introduce flexibility.
* Whether domain types are leaking persistence, transport, or runtime concerns.
* Whether the proposed shared abstraction has more than one real consumer.

## Contract boundary

* Callers and consumers.
* Input and output types.
* Transport DTOs versus domain types.
* Stable error variants/codes and failure mapping.
* Synchronous or asynchronous delivery.
* Serialized representation and `serde` compatibility where relevant.
* Versioning and compatibility window.
* Idempotency and duplicate-delivery semantics.
* Ordering guarantees.
* Missing, `null`, empty, zero, and default semantics where externally observable.

## Ownership and lifecycle

When relevant to the decision:

* Who owns each long-lived value.
* Where ownership is transferred.
* Where borrowing is sufficient.
* Whether cloning/allocation is introduced and why.
* Whether shared ownership is actually required.
* Lifecycle of shared resources.
* Shutdown and cleanup behavior.
* Whether `'static` is genuinely required.
* Whether `Send` and `Sync` requirements follow actual runtime usage.
* Whether `Rc`, `Arc`, interior mutability, or synchronization primitives are justified.

Do not introduce shared ownership merely to make dependency wiring easier.

## Consistency

* Local transaction boundary.
* Database constraints and indexes.
* Locking or optimistic concurrency strategy.
* Stable lock ordering where multiple resources can be locked.
* External side-effect gap.
* Retry, compensation, reconciliation, or outbox need.
* Behavior on partial execution.
* Behavior on repeated execution.
* Source of truth after ambiguous failure.
* Atomicity requirements for critical state.

## Async and concurrency

When asynchronous or concurrent execution is involved:

* Which operations actually need concurrency.
* Required ordering guarantees.
* Maximum concurrency.
* Backpressure strategy.
* Channel/queue bounds.
* Shared mutable state.
* Synchronization primitive and why it is appropriate.
* Critical-section duration.
* Whether any lock guard crosses `.await`.
* Blocking work inside async execution.
* Cancellation semantics.
* Timeout semantics.
* Spawned task ownership.
* Error propagation from background tasks.
* Graceful shutdown behavior.
* Behavior when one concurrent operation fails while others continue.

Do not treat async execution as automatically requiring parallelism.

Do not use detached tasks as an implicit side-effect mechanism.

## Persistence

* Persistence technology and owning abstraction.
* Transaction ownership.
* Query shape and expected cardinality.
* Database constraints protecting business invariants.
* Required indexes.
* N+1 or repeated-query risk.
* Pagination, cursor, batching, or streaming strategy for unbounded data.
* Row-to-domain mapping.
* Nullability semantics.
* Numeric and temporal conversion.
* Compile-time query/schema validation where supported.
* Migration compatibility.
* Recovery from partially applied data changes.

Do not weaken compile-time checked persistence merely to make an abstraction easier to implement.

## Migration and rollout

* Schema or storage change order.
* API/type compatibility preparation.
* Backfill and validation.
* Coexistence of old and new code.
* Consumer migration order.
* Feature flag or phased activation where appropriate.
* Rollback-safe steps.
* Irreversible steps.
* Forward-repair procedure.
* Point at which the old path can be safely removed.

For serialized contracts, explicitly consider compatibility with already deployed consumers.

## External integrations

* Trust boundary.
* Input validation.
* Connect/request/read timeout policy.
* Retry policy.
* Whether retries are actually safe.
* Idempotency mechanism.
* Response/body size bounds.
* Rate-limit behavior.
* Failure mapping.
* Cancellation behavior.
* Circuit-breaking behavior where justified.
* Behavior during dependency degradation or outage.
* Reconciliation after ambiguous external outcomes.

## Security and privacy

* Authentication and authorization decision point.
* Trusted source for identity and economic/security-sensitive values.
* Ownership/IDOR protection.
* Secret and personal-data handling.
* Administrative override and audit trail.
* Fail-open versus fail-closed choice.
* Validation of external destinations and SSRF-sensitive inputs.
* Sensitive data in logs/traces/errors.
* Whether internal implementation details can cross a public error boundary.

## Error model

* Recoverable versus programmer/invariant failures.
* Typed error boundary.
* Public error mapping.
* Preservation of error sources where operationally useful.
* Retryable versus terminal failures.
* Behavior for unexpected infrastructure errors.
* Whether any path can panic.
* Whether `unwrap()`/`expect()` relies on a documented invariant.
* Whether partial side effects can exist when an error is returned.

## Unsafe boundary

Only when `unsafe` exists or is proposed:

* Why safe Rust is insufficient.
* Minimal `unsafe` surface.
* Safety invariants.
* Ownership and aliasing assumptions.
* Lifetime assumptions.
* Initialization and validity assumptions.
* Thread-safety assumptions.
* External/FFI guarantees.
* Tests protecting the boundary.
* How future maintainers can verify the invariant.

Introducing `unsafe` solely to avoid ownership or lifetime design work is not an acceptable architecture reason.

## Operations

* Expected volume and latency.
* Query and index implications.
* Memory and allocation implications.
* Concurrency limits.
* Timeouts and retries.
* Backpressure.
* Logs, metrics, traces, alerts, and correlation identifiers.
* Manual support and recovery procedure.
* Background task/worker safety.
* Graceful shutdown.
* Behavior during dependency degradation.
* Resource exhaustion behavior.

## Performance

Use when performance materially influences the decision:

* Measured baseline.
* Required target.
* Actual bottleneck.
* Algorithmic complexity.
* Database/network round trips.
* Allocation and cloning.
* Lock contention.
* Serialization/deserialization cost.
* Concurrency opportunity and limits.
* Benchmark or profiling method.

Do not choose a more complex architecture based only on theoretical performance.

## Decision quality

* The selected option solves a current, concrete problem.
* Complexity is proportional to verified risk and expected scale.
* The simplest viable alternative was considered.
* Traits, generics, async, shared ownership, and concurrency have concrete reasons when introduced.
* Rejected options have concrete reasons.
* Assumptions are explicit and testable.
* Facts, assumptions, and unknowns are distinguishable.
* Revisit conditions are measurable.
* The decision can be validated after implementation.
* Residual risks have an owner or follow-up task.

## Final challenge

Before accepting the recommendation, ask:

* What concrete failure does this architecture prevent?
* Which invariant does it make easier to enforce?
* What new failure modes does it introduce?
* What complexity are we paying for?
* Can the same requirement be satisfied with a simpler ownership or dependency model?
* Are we introducing abstraction for a current consumer or a hypothetical future one?
* Are concurrency and async required by the problem or merely available in the language?
* Which assumptions would invalidate this decision?
* How will we know that the decision was correct after deployment?
