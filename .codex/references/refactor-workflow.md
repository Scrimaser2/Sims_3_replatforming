# Code-first refactor workflow

Use this reference for behavior-preserving refactoring, cleanup, dependency replacement, and broad batch tasks in Rust codebases. A refactor changes structure; any intended behavior change must be named separately in the task.

This workflow supplements the repository's general engineering conventions. Repository-local rules and verified current behavior take precedence over this reference.

## Entry contract

Before implementation, record:

* the concrete problem: duplication, coupling, unsafe dependency, unclear ownership, unreadable flow, performance issue, obsolete path, unnecessary allocation, or concurrency complexity;
* the measurable desired result;
* observable behavior and contracts that must remain stable;
* the exact module, crate, seam, or bounded file set;
* current tests and runtime evidence;
* migration, deployment, compatibility, and rollback constraints;
* known exclusions and adjacent problems.

Avoid goals such as "improve quality", "make more idiomatic", or "clean up Rust" without a checkable outcome.

Do not treat fewer lines, fewer clones, fewer allocations, more traits, or more generic code as improvements by themselves. They require a concrete correctness, maintainability, or measured performance reason.

## Safety net

1. Locate existing unit, integration, contract/system, and runtime evidence.
2. Map preserved behaviors to concrete tests.
3. Add characterization tests before structural change when the approved scope includes them.
4. If the safety net remains insufficient, split a preparatory task or record the explicitly accepted risk.
5. A passing new test is not proof of preservation if it only describes the rewritten implementation.

Characterization coverage should protect:

* public inputs and outputs;
* serialized request and response shapes;
* error variants and public error codes;
* database effects;
* events and messages;
* background task behavior;
* external payloads;
* ordering guarantees where observable;
* retry and idempotency behavior;
* important absence of side effects.

When serialization is part of the contract, explicitly protect relevant `serde` behavior, including field names, enum representation, optional fields, defaults, and distinctions between missing, `null`, empty, and zero values.

## Scope Ledger

For scope such as `module/**`, `src/domain/**`, `src/services/**`, "all usages", a crate, or a whole runtime contour, add this table to the task:

| Seam or file       | Status            | Evidence / reason                     |
| ------------------ | ----------------- | ------------------------------------- |
| `path/to/seam`     | `covered`         | Changed and verified in this task     |
| `path/to/other`    | `already covered` | Already satisfies the target rule     |
| `path/to/deferred` | `deferred`        | Separate task and reason              |
| `path/to/excluded` | `out of batch`    | Does not belong to the target contour |

No declared in-scope seam may remain unclassified.

Search results alone are not a ledger. Inspect enough surrounding code, types, call sites, tests, configuration, and persistence behavior to classify each result.

For cross-crate or public API refactors, include downstream consumers that are part of the declared scope rather than assuming successful compilation proves behavioral compatibility.

## Design before movement

* Identify the current owner of data and business invariants.
* Identify ownership and lifetime boundaries relevant to the refactor.
* Choose the target dependency direction before moving modules or extracting traits.
* State which public and internal contracts stay stable.
* Identify transaction and external side-effect boundaries.
* Identify async, synchronization, and cancellation boundaries where applicable.
* Decide how old and new structures coexist during incremental delivery.
* Prefer an existing repository pattern over a new local framework or abstraction.
* Determine whether a trait is actually required at the boundary before introducing one.
* Determine whether generic code provides a current benefit over a concrete implementation.
* Identify serialization and persistence representations that must remain stable.

For concurrency-sensitive code, explicitly identify:

* which state is shared;
* who owns it;
* whether it crosses threads/tasks;
* synchronization primitives involved;
* lock ordering;
* whether guards can cross `.await`;
* task ownership and shutdown behavior.

## Implementation strategy

* Make small, reversible changes that keep the application buildable and runnable.
* Separate mechanical movement from semantic edits when practical.
* Preserve public error codes, serialized payloads, events, messages, background work, and side effects unless explicitly changed.
* Keep transaction scope, lock order, idempotency semantics, and externally observable ordering stable.
* Update one owning call path at a time and remove obsolete paths once no consumer remains.
* Prefer reducing branches, parameters, duplicate concepts, and ambiguous ownership over introducing another abstraction.
* Extract only behavior with a clear name, responsibility, and current consumer.
* Do not create a trait solely to mirror one concrete implementation without a boundary need.
* Do not introduce generic parameters solely to make code appear reusable.
* Do not turn incidental naming or formatting cleanup into batch scope.

### Ownership and borrowing

* Do not use `.clone()` as the default escape hatch when ownership becomes inconvenient during refactoring.
* Understand why ownership changed before introducing cloning, `Arc`, interior mutability, or additional allocations.
* Preserve borrowing where ownership transfer is unnecessary.
* Prefer clear ownership over complicated lifetime relationships introduced only to avoid inexpensive, non-critical copies.
* Do not introduce `Rc`, `Arc`, `Mutex`, `RwLock`, atomics, or interior mutability merely to make moved code compile.
* Treat new shared ownership as an architectural change and verify its lifecycle and concurrency semantics.
* Do not broaden lifetimes or add `'static` bounds mechanically to satisfy compiler errors.
* `Send`, `Sync`, and `'static` requirements should reflect actual runtime ownership.

### Error handling

* Preserve the semantic distinction between existing error cases.
* Do not replace recoverable `Result` paths with panics.
* Do not introduce `unwrap()` or `expect()` merely because the old control flow made an invariant implicit.
* When changing error types, verify public error mapping and preservation of diagnostic sources.
* Do not leak infrastructure errors through public boundaries as a side effect of simplifying error propagation.

### Async and concurrency

* Preserve meaningful ordering of asynchronous operations.
* Do not move `.await` across state mutations, transaction boundaries, locks, or external side effects without verifying the semantic effect.
* Do not hold synchronous lock guards across `.await`.
* Do not accidentally increase a critical section while extracting or consolidating code.
* Do not replace sequential execution with concurrent execution solely because operations can be joined or spawned.
* If concurrency changes intentionally, define ordering, bounds, backpressure, cancellation, and failure semantics separately from the refactor.
* Do not introduce detached `spawn` calls to simplify control flow.
* Preserve ownership and error handling of background tasks.
* Check cancellation behavior when reorganizing futures or `select`-like control flow.
* Avoid converting bounded concurrency into unbounded concurrency during structural simplification.

### Unsafe code

* Do not introduce `unsafe` to work around ownership or lifetime difficulties created by the refactor.
* Existing `unsafe` boundaries require explicit preservation of their documented safety invariants.
* Moving or changing code around `unsafe` requires focused review of assumptions about aliasing, lifetime, initialization, thread safety, layout, and pointer validity.
* A refactor that changes an `unsafe` invariant requires dedicated tests and should not be treated as purely mechanical.

## Behavioral traps

Check explicitly for accidental changes to:

* validation order and error precedence;
* `Option` and `Result` semantics;
* missing, `null`, empty, zero, and boundary-value semantics;
* enum representation and exhaustiveness;
* serialized field names and `serde` defaults;
* numeric conversion, overflow, underflow, rounding, and unit semantics;
* ownership and object lifecycle;
* transaction timing and lock coverage;
* lock ordering and critical-section duration;
* event or message dispatch timing;
* background task creation and completion semantics;
* external payload fields, units, timeouts, and retry behavior;
* eager/batched loading and query count;
* clock and timezone behavior;
* logging/tracing identifiers and error mapping;
* authorization and ownership checks;
* cancellation behavior;
* concurrency limits and backpressure;
* task shutdown behavior;
* shared mutable state;
* allocation and cloning in hot paths;
* blocking work inside async execution.

Compilation success is necessary but not sufficient evidence that these behaviors were preserved.

## Persistence traps

When persistence code is touched, additionally verify:

* query semantics;
* transaction ownership;
* isolation and locking assumptions;
* constraint handling;
* nullability;
* ordering;
* pagination or cursor behavior;
* row-to-domain mapping;
* numeric and temporal conversions;
* generated identifiers;
* database defaults;
* migration compatibility.

If the repository uses compile-time checked SQL or equivalent query validation, preserve that safety mechanism unless the task explicitly justifies removing it.

Do not replace compile-time checked queries with dynamic SQL merely to make an abstraction easier to implement.

Do not introduce a second persistence framework or ORM as part of a behavior-preserving refactor.

## Dependency replacement

For dependency replacement or removal:

1. Inventory every in-scope use.
2. Identify behavior currently supplied by the dependency.
3. Separate relied-upon behavior from incidental implementation details.
4. Define the replacement contract.
5. Characterize edge cases before replacing the implementation.
6. Migrate consumers incrementally where practical.
7. Verify that no unintended old consumer remains.
8. Remove the dependency only after the Scope Ledger and dependency graph show no required use.

Explicitly inspect:

* feature flags;
* optional dependencies;
* build dependencies;
* dev dependencies;
* transitive assumptions;
* enabled crate features;
* platform-specific code;
* serialization formats;
* error conversions;
* async runtime integration.

Do not assume equivalent APIs imply equivalent semantics.

## Verification

* Run focused characterization and regression tests using the repository's established commands.
* Compare before and after behavior at the boundary, not only function- or type-level tests.
* Review the full diff for contract movement, deleted guards, new defaults, changed ownership, additional clones, and synchronization changes.
* Reconcile the declared scope, Scope Ledger, search inventory, dependency graph, and actual changed files.
* Verify serialized contracts when affected.
* Verify persistence/query behavior when affected.
* Verify async ordering, cancellation, and task lifecycle when affected.
* Run project quality commands only in their approved workflow stage.
* Record unverified surfaces and accepted risk instead of claiming equivalence.

Where they are part of the repository workflow, verification normally includes:

* `cargo fmt --check`;
* `cargo clippy` with the repository's configured targets, features, and warning policy;
* targeted `cargo test`;
* broader workspace tests when required by the declared scope.

Do not blindly run `--all-features` or every workspace target when the repository does not support that combination. Follow the actual feature matrix and CI configuration.

For performance-motivated refactors, compare measured before/after behavior using the established benchmark or profiling method. A cleaner-looking implementation is not evidence of improved performance.

## Review verdict

A refactor is not complete when:

* a declared seam is unclassified;
* preserved behavior lacks evidence and the risk was not accepted;
* old and new sources of truth remain active unintentionally;
* an abstraction adds indirection without a current need;
* a trait or generic abstraction exists without a concrete boundary or consumer;
* new cloning, allocation, shared ownership, or synchronization was introduced without understanding its consequences;
* async ordering or cancellation semantics changed accidentally;
* detached/background tasks lack lifecycle ownership;
* a lock is held across `.await` without an explicit and justified concurrency model;
* `unsafe` was introduced to bypass an ownership or lifetime problem;
* public serialization changed accidentally;
* persistence safety or compile-time query validation was weakened without justification;
* product behavior changed without task approval;
* deployment or data migration cannot be performed safely;
* compilation is the only evidence offered for behavioral preservation.
