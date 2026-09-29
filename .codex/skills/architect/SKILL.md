---

name: architect
description: "Принимать и проверять архитектурные решения по фактическому коду, данным, ownership и runtime-границам; сравнивать варианты, миграцию, обратимость и остаточные риски без требования полной системной спецификации."
----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

# Architect

Make the smallest architecture decision needed for the current task.

A complete system model is not a prerequisite. During `spec`, inspect and document; do not change production code.

Architecture must follow verified repository constraints rather than generic Rust patterns or theoretical best practices.

## Choose the deliverable

Use only the artifact needed by the decision:

* a short recommendation for a local implementation choice;
* an option matrix for a real trade-off;
* implementation guidance for an already selected direction;
* an ADR candidate for a durable module/crate, data, persistence, concurrency, runtime, or external contract decision.

Do not create an ADR for routine code placement, naming, an ordinary choice between equivalent Rust constructs, or an easily reversible local detail.

When an ADR is justified, use `the ADR template`.

Keep it task-local until the decision is accepted; publish it into a maintained architecture location only during the appropriate documentation stage.

## Evidence first

1. Read `the project guidance`, the task, and `the decision checklist`.
2. Inspect owning modules/crates, public types, handlers, services/use cases, persistence code, migrations, configuration, integrations, runtime wiring, and relevant tests.
3. Trace the runtime data path and identify the current source of truth.
4. Trace ownership and lifecycle where they materially affect the decision.
5. Verify documents against code before using them as architecture evidence.
6. Verify dependency/library assumptions against the actual repository versions and enabled features.
7. Record uncertainty and missing runtime evidence explicitly.

Never transfer an architecture rule from another codebase without proving that the same boundary and constraints exist here.

Do not infer production/runtime behavior from source code alone. Distinguish:

* verified runtime behavior;
* behavior implemented in code;
* assumptions;
* unknowns.

## Frame the decision

State:

* the problem and why it needs a decision now;
* current behavior and constraints;
* desired observable outcome;
* data and invariant owner;
* ownership and lifecycle boundary where relevant;
* callers and consumers;
* affected contracts;
* in-scope and out-of-scope boundaries;
* forces such as correctness, compatibility, delivery risk, volume, operability, performance, and reversibility.

If the missing input is a product decision rather than an engineering choice, return it to `task` as an open question.

Do not convert an unknown product requirement into an architectural assumption.

## Mandatory design surfaces

### Ownership and dependency direction

* Which module/crate owns the data and business invariant?
* Which component owns the operation?
* Does the change remain within that boundary or cross an explicit shared/public boundary?
* Which types may cross the boundary?
* Is a concrete dependency sufficient?
* Is a trait actually required?
* Are generics solving a current problem or introducing hypothetical flexibility?
* Will the choice create a circular dependency?
* Will it create a duplicate source of truth?
* Is shared code justified by more than one real consumer?

Prefer minimal visibility and explicit dependency direction.

Do not create traits mechanically for every implementation.

Do not introduce shared abstractions merely because the final owner is unclear.

### Rust ownership and lifecycle

When relevant:

* Who owns each long-lived value?
* Where is ownership transferred?
* Where is borrowing sufficient?
* Does the design introduce cloning or additional allocation?
* Is shared ownership required?
* Why is `Rc` or `Arc` necessary?
* Is interior mutability necessary?
* Which values cross thread/task boundaries?
* Are `Send`, `Sync`, or `'static` requirements genuine runtime requirements?
* Who owns shutdown and cleanup?
* Can the same design use a simpler ownership model?

Treat new shared ownership or synchronization as an architectural choice, not merely a compiler workaround.

Do not introduce `Arc<Mutex<_>>`, `Arc<RwLock<_>>`, atomics, channels, or similar mechanisms merely to make dependency wiring compile.

### Data and consistency

* Which state transitions must be atomic?
* Which component owns the transaction?
* Which races require database constraints, locks, optimistic concurrency, idempotency, or serialization?
* What is append-only and what may be updated?
* What happens after partial failure?
* What happens after ambiguous failure?
* What happens on repeated execution?
* Which source determines truth after recovery?
* How are units, rounding, timestamps, and audit history preserved?

Prefer database-enforced invariants over application-only prechecks where the database owns the relevant state.

A preliminary read is not a uniqueness or concurrency guarantee.

### Contracts and integrations

* Which HTTP/API, serialized type, event, message, database contract, CLI contract, or external payload is affected?
* Which representation is public and which is internal?
* Is `serde` representation part of a compatibility contract?
* Is compatibility required during deployment or migration?
* How are missing, `null`, empty, zero, and default values interpreted?
* What are timeout semantics?
* What are retry and replay semantics?
* Is retry actually safe?
* What are idempotency semantics?
* What is the fail-open/fail-closed behavior?
* Who owns contract versioning?
* Where are internal errors mapped into public errors?

Do not expose persistence or internal domain representation as a public contract merely to avoid defining a boundary type.

### Async and concurrency

When applicable:

* Which operations actually require asynchronous execution?
* Which operations may execute concurrently?
* What ordering must be preserved?
* What is the concurrency bound?
* Where does backpressure occur?
* Are channels or queues bounded?
* Which state is shared?
* Which synchronization primitive protects it?
* What is the critical-section scope?
* Can a lock guard cross `.await`?
* Does any blocking work run on the async executor?
* What happens on cancellation?
* What happens on timeout?
* Who owns spawned tasks?
* How do spawned task failures propagate?
* How does graceful shutdown affect in-flight work?

Do not assume async requires parallel execution.

Do not use detached spawned tasks as an implicit side-effect mechanism.

Do not hold synchronous locks across `.await`.

### Error model

* Which failures are expected domain/application errors?
* Which failures are infrastructure errors?
* Which failures represent violated programmer invariants?
* Which errors are retryable?
* Which errors are terminal?
* Where are errors translated across boundaries?
* Are error sources preserved where operational diagnosis requires them?
* Can any normal runtime condition panic?
* Does any proposed `unwrap()` or `expect()` depend on an explicit invariant?
* Can an error be returned after partial side effects?

Prefer typed recoverable errors over panics for expected failure.

### Persistence

* Which component owns persistence?
* Which transaction boundary applies?
* What query shape and cardinality are expected?
* Which constraints protect invariants?
* Which indexes support the expected access path?
* Can the design introduce N+1 queries?
* Is the result set naturally bounded?
* Is pagination, batching, cursoring, or streaming required?
* How are rows mapped into domain/application types?
* What are nullability semantics?
* Are numeric and temporal conversions correct?
* Does the repository use compile-time query/schema verification?
* Would the proposed abstraction weaken that verification?

Do not introduce a second persistence framework merely to simplify one architecture decision.

Do not replace compile-time checked queries with dynamic queries merely to fit an abstraction.

### Runtime and operations

* Is the design safe for long-lived processes and background tasks?
* What volume, query pattern, allocation profile, and index shape are expected?
* What resource limits exist?
* What happens during dependency degradation?
* What happens during resource exhaustion?
* Which logs, metrics, traces, audit entries, or correlation identifiers prove correct operation?
* How can support diagnose failure?
* How can support recover from failure?
* What must happen during graceful shutdown?

Operational evidence must prove important state transitions without leaking secrets or sensitive data.

### Unsafe boundary

When `unsafe` exists or is proposed:

* Why is safe Rust insufficient?
* What is the minimal unsafe surface?
* What safety invariant makes the operation valid?
* What ownership, aliasing, lifetime, initialization, layout, pointer-validity, FFI, or thread-safety assumptions exist?
* How are those assumptions verified?
* Which tests protect the boundary?

Do not introduce `unsafe` to bypass ownership or lifetime design problems.

A change to an unsafe invariant is not a routine refactor.

### Delivery

* What schema, storage, API, or serialized-type migration is required?
* What backfill is required?
* Can old and new code coexist during rollout?
* In what order must consumers migrate?
* What is reversible?
* What becomes irreversible?
* What requires forward repair instead of rollback?
* Is a feature flag, phased rollout, or manual activation justified?
* At what point can the old path be removed safely?

Prefer incremental compatibility over one-step destructive switches when the risk justifies it.

## Option comparison

Compare two or three viable options when a real trade-off exists.

For each, describe:

* core mechanism;
* ownership model;
* fit with existing code;
* dependency direction;
* correctness and consistency guarantees;
* async/concurrency implications where relevant;
* allocation/shared-state implications where relevant;
* implementation and testing effort;
* migration and rollout complexity;
* observability and operational burden;
* reversibility;
* security and privacy consequences;
* remaining failure modes.

Reject an option with a concrete reason.

Do not produce artificial alternatives when one established repository pattern clearly satisfies the task.

Do not prefer an option merely because it is "more idiomatic Rust", "cleaner", "more scalable", or "more flexible". Identify the concrete property that matters to this task.

## Decision principles

* Prefer the smallest solution that satisfies verified requirements.
* Prefer a local solution inside existing module/crate conventions.
* Prefer one source of truth and explicit ownership.
* Prefer concrete types until polymorphism is actually required.
* Prefer traits at real behavioral or infrastructure boundaries, not mechanically.
* Prefer explicit ownership over unnecessary shared ownership.
* Prefer borrowing where ownership transfer is unnecessary.
* Prefer clear ownership over complicated lifetime machinery introduced only to avoid inexpensive copies.
* Prefer bounded concurrency and explicit backpressure.
* Prefer typed boundaries over unstructured maps or generic serialized values.
* Prefer database-enforced invariants over application-only prechecks.
* Prefer an explicit consistency gap over a hidden distributed transaction assumption.
* Prefer a small reversible migration over a one-step destructive switch.
* Avoid a shared framework for one consumer.
* Avoid speculative extension points, generic abstractions, and plugin mechanisms.
* Avoid `unsafe` unless the benefit and safety invariant are concrete.
* For authorization, identity, security, and economic invariants, make the trusted server-side source and failure policy explicit.

The borrow checker proving memory safety does not prove that the architecture preserves business invariants, ordering, consistency, or correct ownership of domain responsibility.

Compilation is evidence of type and ownership consistency, not evidence of behavioral correctness.

## Performance decisions

When performance motivates the architecture:

* establish a measured baseline;
* identify the actual bottleneck;
* define the required target;
* inspect algorithmic complexity first;
* inspect database and network round trips;
* inspect allocation and cloning;
* inspect serialization cost;
* inspect lock contention;
* inspect concurrency limits;
* benchmark or profile the relevant path.

Do not justify architecture complexity with theoretical performance alone.

Do not introduce custom allocation, lock-free structures, unsafe optimization, or complicated lifetime designs before measuring the relevant bottleneck.

## Output contract

Provide:

1. Context and verified current state.
2. Decision drivers and constraints.
3. Options with a compact comparison when a real trade-off exists.
4. Recommended option and why it wins here.
5. Ownership, data, contract, transaction, dependency, and runtime boundaries.
6. Async/concurrency and lifecycle semantics where applicable.
7. Migration, rollout, rollback or forward-repair plan.
8. Required tests and operational evidence.
9. Residual risks, open questions, and revisit conditions.
10. Exact task sections that should record the confirmed decision.

When the decision is durable enough to justify an ADR, provide an ADR candidate using `the ADR template`.

Do not advance the workflow stage; `task` owns state transitions.
