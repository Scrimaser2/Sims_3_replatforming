# Review checklist

Use this checklist selectively.

Start with the surfaces touched by the task and expand only when the runtime path crosses another boundary.

Review the actual diff and verified behavior, not the intended implementation plan.

## Contract and scope

* Does the diff implement every acceptance criterion?
* Is preserved behavior named and actually preserved?
* Does every changed file belong to the task or an explicit prerequisite?
* Does the task result describe the real diff rather than the intended plan?
* Are unrelated refactors, formatting, dependency updates, or cleanup absent?
* For batch work, is every in-scope seam classified in the Scope Ledger?
* Are public/internal contracts changed only where explicitly approved?
* Are assumptions and unverified behavior reported rather than presented as facts?

## Rust and ownership

* Does the code follow the repository's Rust edition, MSRV, module structure, and established conventions?
* Are public surfaces no wider than necessary?
* Is ownership clear and aligned with actual lifecycle?
* Is borrowing used where ownership transfer is unnecessary?
* Are new `.clone()` calls justified rather than borrow-checker escape hatches?
* Are new allocations reasonable for the affected path?
* Are `Rc`, `Arc`, `Mutex`, `RwLock`, atomics, or interior mutability justified by real ownership/concurrency requirements?
* Were `'static`, `Send`, or `Sync` bounds added only where runtime ownership requires them?
* Are traits introduced only at meaningful boundaries?
* Are generics solving a current problem rather than adding speculative flexibility?
* Are enums used coherently for closed domain state where applicable?
* Are exhaustive state transitions preserved?
* Are dense iterator/combinator chains still readable?
* Is dead code, debug output, temporary instrumentation, and commented-out implementation absent?

## Errors and panics

* Are recoverable failures represented through the established `Result`/error model?
* Are domain, validation, persistence, transport, and infrastructure failures distinguished where needed?
* Are errors mapped explicitly at public boundaries?
* Are useful error sources preserved internally?
* Are internal errors prevented from leaking through public APIs?
* Were new `unwrap()`, `expect()`, `panic!()`, or unreachable assumptions introduced?
* Does every justified `expect()`/panic rely on a real invariant?
* Can malformed external input reach a panic path?
* Can numeric conversion, indexing, overflow, or invalid state cause an unintended panic?
* Can an error be returned after partial side effects without recovery semantics?

## Typed and serialized boundaries

* Are external inputs parsed/deserialized into explicit types?
* Is transport validation performed at the boundary?
* Are business invariants enforced by the owning operation/domain?
* Are untyped maps or `serde_json::Value` prevented from leaking inward when the shape is known?
* Are transport, domain, and persistence representations separated where their semantics differ?
* Are public field names and enum representations stable?
* Are `serde` rename/tag/default/skip rules intentional?
* Are missing, `null`, empty, zero, and default semantics preserved?
* Are client-provided identifiers, ownership claims, roles, amounts, or security-sensitive values verified server-side?

## Database and consistency

* Does the transaction begin before the first write participating in the invariant?
* Is one component clearly responsible for the transaction boundary?
* Are transactions kept as short as correctness permits?
* Are reads used to decide a write protected where necessary?
* Does lock acquisition order avoid preventable deadlock cycles?
* Do database constraints protect uniqueness and other database-owned invariants?
* Do constraint semantics match application normalization and nullability?
* Are expected constraint conflicts mapped to the correct domain outcome?
* Do append-only histories remain append-only?
* Do indexes match actual lookup, filter, join, uniqueness, and ordering paths?
* Are N+1 and repeated-query patterns avoided?
* Are unbounded reads paginated, batched, cursored, or streamed?
* Are row-to-domain mappings semantically correct?
* Are numeric, temporal, nullability, and generated-value conversions correct?
* Is compile-time query/schema validation preserved where the repository uses it?
* Does migration behavior follow the repository's deployment and recovery conventions?
* Is partial migration/deployment compatibility understood?

## Idempotency

Where retry or replay is possible:

* Is the operation key stable?
* Is it bound to the correct actor/scope and payload semantics?
* Does identical replay return the intended result?
* Is conflicting replay rejected correctly?
* Is in-progress behavior defined?
* Is failure/retry behavior defined?
* Can partial execution incorrectly appear completed?
* Can concurrent identical operations violate the invariant?

## Async and concurrency

Where asynchronous or concurrent code is touched:

* Is `async` actually required?
* Is operation ordering preserved where observable?
* Is blocking work kept off async executor threads?
* Are synchronous lock guards kept out of `.await` boundaries?
* Are other locks held across `.await` only with explicit justification?
* Are critical sections minimal?
* Is concurrency bounded?
* Are channels/queues bounded or explicitly justified otherwise?
* Is backpressure preserved?
* Are spawned tasks owned?
* Are task errors observed and handled?
* Are business-critical side effects free from detached fire-and-forget execution?
* Are cancellation semantics safe?
* Can cancellation happen after partial mutation?
* Are timeout boundaries coherent?
* Can retries amplify concurrent load?
* Is graceful shutdown safe for in-flight work?
* Can lock ordering, starvation, or resource contention create a new failure mode?

## External integrations

* Are transport failures, invalid responses, and business rejections distinguished?
* Are external payloads validated before becoming trusted state?
* Are required fields, units, and identifiers mapped correctly?
* Are connect/request/read timeouts explicit according to the established client policy?
* Are retries safe for the operation?
* Is idempotency used where retries can duplicate effects?
* Are correlation/idempotency identifiers preserved?
* Are uncontrolled response/body sizes bounded where necessary?
* Are user-controlled URLs and destinations validated against SSRF or equivalent trust-boundary risks?
* Does remote success followed by local failure have a defined recovery or reconciliation path?
* Are cancellation and ambiguous external outcomes handled correctly?

## Security and privacy

* Is authorization checked at execution time rather than only through UI or routing visibility?
* Is resource ownership checked for client-supplied identifiers?
* Are client identity attributes treated as claims until verified by a trusted server-side source?
* Do security- or economic-sensitive options and limits come from trusted state?
* Are secrets, credentials, tokens, authorization headers, cookies, and unnecessary sensitive identifiers absent from logs/traces/errors?
* Are administrative mutations attributable when auditability is required?
* Are user-controlled paths, redirects, sort/query fragments, or other interpreter-sensitive values constrained?
* Are internal implementation details absent from public errors?
* Is fail-open/fail-closed behavior appropriate for the affected trust boundary?

## Unsafe and FFI

Where `unsafe` or FFI is touched:

* Is `unsafe` actually necessary?
* Is the unsafe surface minimal?
* Is the safety invariant explicit?
* Does each non-obvious unsafe block have the required `// SAFETY:` reasoning?
* Are ownership and aliasing assumptions valid?
* Are lifetime assumptions valid?
* Are initialization, alignment, layout, and pointer-validity assumptions valid?
* Are thread-safety assumptions valid?
* Is FFI ownership transfer explicit?
* Is allocation/deallocation ownership correct?
* Are callback lifetimes valid?
* Is foreign error/status handling correct?
* Did the change preserve existing safety invariants?

`unsafe` must not be used merely to bypass ownership or lifetime design problems.

## Performance and runtime

* Are collections and result sets bounded or streamed?
* Are database, cache, or external calls avoided inside loops when batching is available?
* Is concurrency bounded according to expected load?
* Is backpressure present where producers can outrun consumers?
* Are new clones or allocations significant on a hot/repeated path?
* Can new shared ownership retain data longer than intended?
* Can caches retain stale or unbounded state?
* Can lock contention materially affect the path?
* Are timeout and retry combinations capable of load amplification?
* Are resource exhaustion and dependency degradation handled predictably?
* Are logs/traces bounded and structured?
* Do failure logs contain stable identifiers needed for investigation without leaking sensitive data?
* Is graceful shutdown compatible with in-flight transactions, requests, tasks, or consumers?

For performance-motivated changes:

* Was a baseline measured?
* Was the actual bottleneck identified?
* Does the evidence support the optimization?
* Was algorithmic complexity and IO shape considered before micro-optimization?

## Documentation and comments

* Do public APIs have meaningful Rustdoc where the contract is not self-evident?
* Does documentation explain invariants, errors, panics, safety, or lifecycle where relevant?
* Are `# Errors`, `# Panics`, and `# Safety` sections used according to repository conventions?
* Do comments explain why rather than narrating obvious code?
* Are documented behavior and implementation consistent?
* Are runtime claims supported by runtime evidence rather than inferred from code?
* Are maintained contract documents updated only when the task actually changes their surface?

## Tests and evidence

* Is the original bug demonstrably reproduced by a regression test when this is a bug fix?
* Do tests verify observable behavior rather than implementation details?
* Do negative outcomes assert unchanged state and absent side effects where relevant?
* Are database invariants tested against the real persistence behavior where necessary?
* Is time-dependent behavior deterministic?
* Are concurrency tests synchronized deterministically rather than relying on arbitrary sleeps where practical?
* Do mocks/fakes stop at meaningful boundaries?
* Are serialization contracts tested when changed or at risk?
* Are migration/persistence paths tested when affected?
* Are unsafe boundaries covered by focused tests where applicable?
* Do reported commands exactly match commands actually executed?
* Are package/crate/workspace, feature, target, and profile scopes reported where relevant?
* Do verification commands follow the repository-defined workflow rather than assumed Docker/Make/Cargo conventions?
* Are unrun checks stated as residual risk rather than implied success?
* Is compilation correctly treated as build/type evidence rather than proof of behavioral correctness?

## Final review challenge

Before approving, ask:

* What invariant does this change rely on?
* Where is that invariant enforced?
* What happens under concurrent execution?
* What happens after partial failure?
* What happens on retry or replay?
* What happens on cancellation?
* What happens when an external dependency succeeds but the local operation fails?
* What happens at boundary values?
* What happens during shutdown?
* Did the implementation introduce shared ownership, allocation, synchronization, or abstraction that the task did not require?
* Is there a simpler implementation with the same verified guarantees?
* What important behavior remains unverified?
