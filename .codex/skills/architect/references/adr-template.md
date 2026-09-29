# ADR template

Use this template only for a durable architectural decision that affects module or crate boundaries, data ownership, public/internal contracts, consistency, concurrency, persistence, runtime behavior, or rollout.

Do not create an ADR for ordinary implementation details, local refactoring choices, naming, formatting, or decisions that are cheap and safe to reverse.

Replace all guidance text with verified task content.

```markdown
# ADR-XXX: <decision title>

- Status: proposed | accepted | superseded | deprecated
- Date: YYYY-MM-DD
- Task: TASK-XXX
- Decision owners: <roles or team, no personal data required>

## Context

Describe:

- the verified current state;
- the concrete problem;
- existing module/crate and ownership boundaries;
- relevant technical and business constraints;
- why a durable architectural decision is needed now.

Clearly distinguish verified facts from assumptions and unknowns.

## Decision drivers

- Correctness and security constraints.
- Compatibility and delivery constraints.
- Data ownership and consistency requirements.
- Ownership, lifetime, and concurrency requirements where relevant.
- Async/runtime constraints where relevant.
- Persistence and transaction requirements.
- Public API and serialization compatibility.
- Expected scale and operational needs.
- Performance requirements supported by evidence where relevant.
- Reversibility, migration, and rollback constraints.
- Maintenance and complexity cost.

## Considered options

### Option A — <name>

- Mechanism:
- Ownership and boundaries:
- Benefits:
- Costs and risks:
- Compatibility impact:
- Operational impact:
- Migration and rollback:

### Option B — <name>

- Mechanism:
- Ownership and boundaries:
- Benefits:
- Costs and risks:
- Compatibility impact:
- Operational impact:
- Migration and rollback:

## Decision

State the selected option.

Explain the concrete reason it best fits the verified constraints and why the meaningful alternatives were rejected.

Do not justify the decision with generic claims such as "cleaner", "more idiomatic", "more scalable", or "better architecture" without identifying the specific property that improves and why it matters.

## Boundaries and invariants

- Data owner and source of truth:
- Contract owner and consumers:
- Module/crate dependency direction:
- Ownership and lifecycle boundary:
- Transaction and concurrency boundary:
- Async/task ownership and cancellation boundary:
- Retry, replay, and idempotency:
- Authorization and trust boundary:
- Serialization and compatibility invariants:
- Persistence invariants:
- Error boundary and public error semantics:

Where applicable, also state:

- shared mutable state and synchronization strategy;
- lock ordering and critical-section assumptions;
- whether state may cross threads/tasks;
- required `Send`, `Sync`, or `'static` properties;
- ordering guarantees;
- backpressure and concurrency limits;
- timeout behavior;
- failure recovery semantics;
- safety invariants around any `unsafe` code.

## Consequences

### Positive

- <consequence>

### Negative

- <accepted cost or limitation>

### Neutral

- <operational, organizational, or implementation consequence>

Include concrete consequences rather than repeating the selected design.

Examples of relevant consequences may include:

- additional allocation or cloning;
- increased compile-time complexity;
- stricter ownership boundaries;
- additional synchronization;
- reduced runtime coupling;
- additional database round trips;
- compatibility constraints;
- operational complexity;
- reduced reversibility.

## Migration and rollout

1. <schema, API, type, or compatibility preparation>
2. <implementation rollout>
3. <backfill, migration, or activation>
4. <consumer migration>
5. <old path removal>

State how old and new implementations coexist during incremental rollout when applicable.

Rollback or forward-repair procedure:

<procedure>

Irreversible points:

- <point or "none">

For persistence changes, explicitly describe schema/data compatibility.

For public API or serialization changes, explicitly describe compatibility with existing consumers.

## Validation

### Automated

- Unit tests:
- Integration tests:
- Contract/system tests:
- Serialization compatibility tests:
- Concurrency tests where applicable:
- Migration/persistence tests where applicable:

### Static and build-time

- Compiler guarantees relied upon:
- Lint/static analysis:
- Compile-time query or schema validation where applicable:

### Runtime

- Runtime or operational evidence:
- Monitoring:
- Metrics/logging/tracing:
- Reconciliation or consistency checks:

For performance-driven decisions, include measured baseline and target rather than relying on theoretical improvement.

## Residual risks and open questions

- <risk or unknown>
  - Impact:
  - Owner/follow-up:
  - Revisit condition:

Record uncertainty explicitly rather than converting assumptions into architectural facts.

## References

- TASK-XXX
- Related ADRs
- Relevant repository paths
- Maintained API/schema/contract documents
- Benchmarks or runtime evidence where applicable
```

## ADR lifecycle

* `proposed` — analysis exists, but the decision is not approved.
* `accepted` — the responsible user or team approved the decision.
* `superseded` — a newer ADR replaces it; link both directions.
* `deprecated` — the decision no longer applies and has no direct replacement.

Do not mark an ADR `accepted` based only on implementation being present. Acceptance and implementation status are separate facts.

An implemented `proposed` ADR remains `proposed` until the responsible decision owner approves it.

## ADR discipline

Create an ADR when the decision is expensive to reverse or materially affects:

* module or crate boundaries;
* dependency direction;
* data ownership or source of truth;
* public or cross-module contracts;
* persistence model;
* consistency or transaction semantics;
* concurrency model;
* async/task lifecycle;
* external integration boundaries;
* security or trust boundaries;
* serialization compatibility;
* rollout or migration strategy;
* introduction of `unsafe` with architectural consequences.

Do not create an ADR merely for:

* local implementation details;
* naming;
* formatting;
* straightforward bug fixes;
* ordinary dependency updates;
* mechanical refactoring;
* choosing between equivalent local Rust constructs;
* introducing a private helper;
* decisions that can be changed locally without affecting consumers or architectural invariants.

The existence of an ADR must reduce future uncertainty. If recording the decision provides no meaningful context to a future maintainer, an ADR is probably unnecessary.
