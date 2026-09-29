---

name: security
description: "Проводить scoped security-аудит Rust backend-кода и runtime-границ с фокусом на trust boundaries, authorization, untrusted input, data consistency, concurrency, unsafe/FFI, external integrations, secrets и residual risk."
-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

# Security

Perform a scoped, evidence-based security review of the task or affected runtime path.

During `spec` and `review`, do not modify code unless the user separately asks for remediation.

Read `the backend conventions` for repository-wide data, integration, logging, concurrency, and runtime rules.

Apply repository-specific administrative or UI security guidance only when such a surface actually exists.

Security review follows verified code and runtime boundaries. Do not assume a specific web framework, async runtime, persistence library, deployment model, or authentication mechanism before inspecting the repository.

## Scope and threat model

Start by stating:

* protected assets;
* entry points;
* trust boundaries;
* which component verifies each security-relevant claim;
* plausible attacker capabilities;
* security invariants;
* acceptable failure policy;
* excluded surfaces;
* unavailable evidence.

Protected assets may include:

* authentication/session material;
* identity bindings;
* authorization state;
* personal or confidential data;
* business-critical state;
* balances, quotas, inventory, or other economic state;
* administrative capabilities;
* secrets and credentials;
* cryptographic keys;
* filesystem or object-storage data;
* internal network access;
* database integrity;
* message/queue integrity;
* service availability.

Entry points may include:

* HTTP/API;
* RPC;
* WebSocket or streaming transport;
* CLI;
* message consumer;
* scheduled/background task;
* callback/webhook;
* external response;
* administrative surface;
* import;
* file upload;
* filesystem input;
* environment/configuration;
* FFI boundary;
* plugin/extension mechanism.

Do not expand a task review into a generic system audit.

Do not claim the whole system is secure from a scoped review.

## Evidence rules

Separate:

* verified behavior;
* reported behavior;
* assumptions;
* hypotheses;
* unknowns.

A security finding requires a realistic path from attacker-controlled or insufficiently trusted input to a violated security invariant.

Do not report a theoretical weakness merely because a dangerous primitive exists.

Do not treat compilation, memory safety of safe Rust, or passing tests as proof of application security.

Safe Rust prevents important classes of memory-safety defects. It does not automatically provide:

* authorization;
* input trust;
* correct cryptography;
* race-free business invariants;
* safe resource limits;
* idempotency;
* privacy;
* secure configuration;
* correct FFI;
* safe external integration behavior.

## Trust tracing

For every security-relevant value, trace:

```text
source
  -> parsing / deserialization
  -> transport validation
  -> server-side verification
  -> authorization / business decision
  -> state transition
  -> persistence / external side effect
  -> logs / traces / response
```

Classify each value as:

* server-owned truth;
* verified external claim;
* authenticated but unverified claim;
* untrusted input;
* configuration-derived value;
* derived value whose source, units, or transformation must be verified.

A value does not become trusted merely because:

* it was successfully deserialized;
* it is represented by a Rust type;
* it came from an authenticated client;
* it was signed by a client-controlled key;
* it was stored in the database after an earlier request;
* it came from another internal service without an established trust contract.

## Mandatory security surfaces

Apply only the surfaces relevant to the reviewed path.

### Authentication and sessions

* Authentication material comes from the intended trusted source.
* Token/session validation verifies the required signature or server-side state.
* Algorithm selection cannot be influenced unsafely by untrusted input.
* Expiration is enforced.
* Revocation semantics are correct where required.
* Audience, issuer, subject, nonce, and equivalent claims are verified where applicable.
* Session rotation/invalidation semantics are defined.
* Authentication failures do not unnecessarily disclose account existence or token details.
* Authentication state cannot leak between requests/tasks through shared process state.

### Authorization and ownership

* Every protected operation performs authorization at execution time.
* Resource ownership or explicit permission is verified server-side.
* IDs from routes, payloads, query parameters, messages, or administrative actions cannot bypass scope.
* Authorization is not based solely on UI visibility or transport routing.
* Client-provided role, ownership, tenant, group, or permission attributes are treated as claims.
* Administrative overrides are narrow and auditable.
* Multi-tenant boundaries are represented in queries, cache keys, and authorization checks where applicable.
* Cached authorization results cannot cross identity or permission boundaries incorrectly.

### Input and deserialization

* External data is treated as untrusted before verification.
* Input is deserialized into explicit bounded types where practical.
* `serde_json::Value`, arbitrary maps, or equivalent dynamic structures do not bypass validation.
* `serde` defaults do not accidentally turn missing security-sensitive fields into permissive values.
* Unknown fields are handled according to the actual security requirements.
* Enum/tag representations cannot select unintended privileged behavior.
* Numeric conversions preserve range, sign, precision, and units.
* Integer narrowing or `as` casts cannot convert attacker-controlled values into unsafe or privileged values.
* Collection sizes and nesting depth are bounded where attacker-controlled payload size can cause resource exhaustion.
* Parsing does not perform uncontrolled allocation based solely on attacker-provided lengths.
* Malformed input cannot reach unjustified panic paths.

A successfully deserialized value is structurally valid, not automatically trusted.

### Injection and interpreter boundaries

Where applicable:

* SQL values use parameter binding.
* Dynamic identifiers such as sort columns or table/field selectors are allowlisted.
* Shell/process execution does not concatenate untrusted input into command strings.
* Process arguments are passed structurally where possible.
* File paths are normalized and constrained to the intended root.
* Archive extraction cannot escape the target directory.
* Redirect destinations are constrained.
* Template/raw HTML output is escaped or sanitized according to context.
* Log values cannot create misleading or dangerous structured-log output.
* Regex or parser usage cannot be driven into unreasonable resource consumption by attacker-controlled input where relevant.

### Filesystem and file handling

Where files are involved:

* filenames are not trusted as storage paths;
* path traversal is prevented;
* symlink behavior is understood;
* file type decisions do not rely only on extension;
* file size is bounded;
* archive expansion is bounded;
* decompression bombs are considered where relevant;
* temporary files have safe ownership and permissions;
* sensitive files are not placed in publicly reachable locations;
* overwrite behavior is explicit;
* race-sensitive filesystem operations use appropriate atomic primitives where required;
* cleanup behavior is defined.

### SSRF and outbound destinations

* User-controlled URLs cannot reach arbitrary internal or external destinations without explicit validation.
* Scheme is constrained.
* Host/destination policy is explicit.
* Redirect behavior cannot bypass destination validation.
* DNS resolution/rebinding implications are considered where the threat model requires them.
* Cloud metadata/internal infrastructure addresses are protected where applicable.
* Credentials are not forwarded to attacker-controlled destinations.
* Response size is bounded.

### Business-critical and economic state

When the reviewed path affects balances, payments, credits, quotas, inventory, limits, eligibility, or equivalent state:

* amounts and limits are server-owned;
* units are explicit;
* precision and rounding are explicit;
* sign and overflow behavior are safe;
* minimum/maximum bounds are enforced;
* state transitions are atomic where required;
* authoritative state is read inside the correct consistency boundary;
* ledger/history is append-only where required;
* duplicate execution cannot duplicate effects;
* external success/local failure has recovery semantics;
* local success/external failure has recovery semantics;
* ambiguous outcomes have reconciliation semantics;
* audit records identify the operation without exposing sensitive payloads.

Do not apply economic controls mechanically to paths that have no economic state.

### Data, races, and partial failure

* Important uniqueness/state invariants are protected by the authoritative storage layer.
* Preliminary reads are not mistaken for race protection.
* Transactions cover the actual invariant.
* Locks cover the actual conflicting resources.
* Lock ordering avoids preventable deadlocks.
* Optimistic concurrency checks cannot be bypassed.
* Retry/replay behavior is deterministic.
* Partial local effects are rolled back or explicitly recoverable.
* Ambiguous outcomes have a source of truth.
* Message redelivery cannot duplicate protected effects.
* Out-of-order delivery cannot bypass a required state transition.

### Idempotency and replay

For replay-sensitive operations:

* operation/idempotency keys have sufficient scope;
* keys cannot collide across actors or operations incorrectly;
* the relevant payload semantics are bound to the key;
* identical replay behaves deterministically;
* conflicting replay is rejected;
* in-progress behavior is safe;
* failed operations cannot be mistaken for completed operations;
* retention/expiration of idempotency state matches the threat model;
* attackers cannot use idempotency storage for unbounded resource consumption without appropriate limits.

### Async and concurrency security

Where asynchronous/concurrent execution exists:

* concurrency is bounded;
* attacker-controlled work cannot spawn unlimited tasks;
* queues/channels cannot grow without bound unintentionally;
* backpressure exists;
* semaphores/permits cannot be exhausted permanently through failure paths;
* locks cannot be held indefinitely across external IO;
* synchronous blocking work cannot exhaust async executor threads;
* cancellation cannot bypass required cleanup or security state transitions;
* detached tasks cannot perform unaudited privileged work after the request lifecycle ends;
* shutdown does not leave protected state in an invalid partial transition;
* retries cannot amplify an outage into resource exhaustion;
* per-client and global resource limits are appropriate to the exposed operation.

Treat resource exhaustion and availability as security concerns when an attacker can intentionally trigger them.

### External dependencies

* TLS configuration matches the intended trust model.
* Certificate verification is not disabled without an explicitly accepted reason.
* Credentials are configured outside source code.
* Secrets are not embedded in URLs unnecessarily.
* Timeouts are explicit.
* Retries are bounded.
* Retried methods are safe or protected by idempotency.
* External payloads are validated before affecting trusted state.
* Transport errors, malformed responses, and business rejections are distinguished.
* Authentication/authorization/security-sensitive decisions fail closed when trust cannot be established.
* External response/body size is bounded where relevant.
* Redirect behavior is understood.
* Remote success followed by local failure has recovery semantics.

### Cryptography

When cryptography is part of the path:

* use established cryptographic libraries rather than custom algorithms;
* algorithms and parameters match the protocol/security requirement;
* random values use a cryptographically secure source when unpredictability is required;
* keys are generated, stored, rotated, and scoped appropriately;
* secret comparisons use appropriate constant-time mechanisms where timing leakage matters;
* nonces/IVs are generated and reused according to algorithm requirements;
* password storage uses an appropriate password-hashing construction;
* encryption provides authentication where integrity is required;
* signature verification covers exactly the intended message;
* key identifiers or algorithm choices cannot downgrade verification unsafely.

Do not infer cryptographic correctness from a familiar algorithm name alone.

### Secrets and configuration

* Secrets are not committed to source code.
* Secrets are not embedded in logs, panic messages, task files, test fixtures, or generated artifacts.
* Environment/configuration defaults are safe.
* Missing security-critical configuration fails appropriately.
* Development defaults cannot silently activate in production.
* Configuration values affecting trust boundaries are validated.
* Secret-bearing types do not accidentally derive or expose verbose `Debug` output where that would leak values.
* Configuration reload does not create inconsistent authorization/security state where applicable.

### Privacy and logging

* Personal/confidential data is minimized.
* Logs contain only the data needed for diagnosis/audit.
* Secrets and authentication material never appear in logs/traces.
* Error chains are sanitized at public boundaries.
* Structured fields have stable meaning.
* High-cardinality or attacker-controlled fields cannot create uncontrolled telemetry cost where relevant.
* Audit records contain actor, action, target, reason, and outcome at appropriate granularity.
* Bulk export/search/list paths enforce authorization and data minimization.
* Retention requirements are respected where defined.

### Panic and denial of service

Inspect attacker-reachable:

* `unwrap()`;
* `expect()`;
* `panic!()`;
* indexing;
* integer arithmetic;
* recursion;
* parsing;
* allocation;
* decompression;
* regex processing;
* collection growth.

Determine whether malformed or oversized input can:

* crash a worker/process;
* abort the process depending on panic strategy;
* poison shared state where relevant;
* exhaust memory;
* exhaust CPU;
* exhaust threads/tasks;
* exhaust database connections;
* exhaust file descriptors;
* create unbounded logs.

Do not report every `unwrap()` as a vulnerability. Establish attacker reachability and impact.

## Unsafe Rust and FFI

Any security-relevant path crossing `unsafe` or FFI requires explicit review.

Identify:

* why safe Rust is insufficient;
* unsafe surface;
* safety invariant;
* ownership assumptions;
* aliasing assumptions;
* lifetime assumptions;
* initialization/validity assumptions;
* alignment/layout assumptions;
* pointer provenance/validity where relevant;
* thread-safety assumptions;
* integer/length conversions crossing the boundary;
* FFI ownership transfer;
* allocation/deallocation ownership;
* callback lifetime;
* foreign exception/error/status behavior.

Check for:

* use-after-free;
* double free;
* invalid pointer dereference;
* out-of-bounds access;
* invalid aliasing;
* uninitialized memory;
* invalid enum/discriminant/state construction;
* incorrect layout assumptions;
* unsound `Send`/`Sync`;
* lifetime extension;
* foreign buffer length mismatch;
* allocator mismatch.

A plausible memory-safety violation reachable by untrusted input is normally `critical`.

Do not treat `unsafe` itself as a vulnerability.

Do not recommend replacing a reviewed unsafe implementation with another unsafe abstraction without showing why the safety invariant improves.

## Dependency and supply-chain surface

When dependencies change or materially participate in the reviewed path:

* verify the actual dependency version;
* verify enabled features;
* inspect whether default features activate unnecessary attack surface;
* verify source/registry/git dependency origin according to repository policy;
* check whether a new crate introduces native/FFI/build-script behavior;
* inspect build scripts where they materially affect trust;
* identify abandoned/unmaintained or known-vulnerable dependencies using the repository's approved security tooling when available;
* check duplicate cryptographic/network/TLS stacks where they create inconsistent security configuration;
* avoid adding a dependency for functionality safely available in the existing stack without a concrete benefit.

Do not claim a dependency is vulnerable solely because it is old.

Do not perform dependency upgrades during review unless remediation is separately approved.

## Attack scenarios

Model only scenarios applicable to the reviewed surface.

Examples:

* substitute another resource/user/tenant identifier;
* modify a server-owned amount, role, option, limit, or security attribute;
* repeat or concurrently submit the same command;
* replay a signed request;
* exploit missing authorization on a direct endpoint;
* force failure between local transaction and external side effect;
* submit oversized or deeply nested input;
* force unbounded task/channel/collection growth;
* cause blocking work to exhaust executor threads;
* exploit path traversal or unsafe file handling;
* redirect an outbound request toward internal infrastructure;
* inject a command/query/path fragment;
* trigger an attacker-reachable panic;
* exploit stale cached authorization state;
* trigger an unsafe/FFI invariant violation;
* inject sensitive data into errors, logs, or traces.

For each applicable scenario, identify:

* attacker-controlled input;
* trust boundary crossed;
* prevention;
* detection;
* impact if prevention fails;
* remaining failure mode.

## Finding standard

A security finding must establish:

1. Protected asset or invariant.
2. Attacker capability or insufficiently trusted source.
3. Concrete path to the affected operation.
4. Missing or defective security control.
5. Realistic impact.
6. Evidence from code, configuration, contract, or runtime behavior.

If one of these is missing, report an open question or residual risk rather than a proven vulnerability.

Avoid security theater: a control is useful only if it prevents, detects, limits, or enables recovery from a realistic failure mode.

## Finding format and severity

Each finding contains:

* severity;
* affected asset and trust boundary;
* realistic exploitation/failure scenario;
* file and tight line range;
* concrete evidence;
* impact;
* required remediation;
* missing regression/security tests;
* residual risk after remediation.

Severity:

* `critical` — realistic remote or low-privilege path to arbitrary code execution, memory corruption with meaningful exploitability, authentication/authorization bypass with severe impact, major secret compromise, irreversible critical-data corruption, or equivalent catastrophic impact.
* `important` — realistic authorization gap, protected-data exposure, replay/race causing meaningful state corruption, exploitable resource exhaustion, significant integrity failure, or unsafe trust-boundary behavior.
* `minor` — defense-in-depth weakness, limited information disclosure, narrow hardening issue, or low-impact security maintainability problem.

Severity follows exploitability and impact, not the category name.

Separate temporary risk reduction from the target fix.

Never present:

* client-side validation;
* UI visibility;
* preliminary database lookup;
* authentication without authorization;
* Rust type safety alone;

as a complete security control when the invariant requires more.

## Remediation principles

Recommend the minimum correction at the layer that owns the violated security invariant.

Prefer:

* server-side verification;
* typed and bounded input;
* storage-enforced invariants;
* explicit authorization;
* bounded concurrency and resource usage;
* safe Rust;
* established cryptographic primitives;
* explicit timeout/retry/idempotency semantics;
* narrow trust boundaries;
* least privilege;
* auditable state transitions.

Do not redesign unrelated architecture as part of a scoped security finding.

Route durable module/crate, persistence, concurrency, unsafe, or external-boundary changes to `architect`.

Return unresolved product policy to `task`.

## Output contract

Start with findings ordered by severity.

Then report:

1. Scope and threat model.
2. Verified trust and data flow.
3. Applicable attack scenarios.
4. Controls already effective.
5. Open questions and unavailable evidence.
6. Residual risk and recommended follow-up tests.
7. Verdict for the reviewed scope only.

If no finding is proven, state that explicitly.

Never omit unverified surfaces merely because no vulnerability was proven.

Do not claim the whole application or system is secure from a scoped review.
