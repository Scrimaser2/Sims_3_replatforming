# Review checklist

Use this checklist selectively. Start with the surfaces touched by the task and expand only when the runtime path crosses another boundary.

## Contract and scope

- Does the diff implement every acceptance criterion?
- Is preserved behavior named and actually preserved?
- Does every changed file belong to the task or an explicit prerequisite?
- Does the task result describe the real diff rather than the intended plan?
- For batch work, is every in-scope seam classified in the Scope Ledger?

## PHP and framework

- Strict types on new files; explicit parameter and return types.
- Constructor dependencies are explicit and appropriately immutable.
- Controllers contain no business branching or persistence orchestration.
- DTOs isolate request, event, queue, and external payloads.
- Raw request arrays do not reach ORM mass assignment; sensitive `$fillable` changes are justified.
- `The project's configuration abstraction is used outside configuration files.
- Business time uses the project's supported time abstraction.
- Logging uses `LoggerInterface` and structured, safe context.
- No request-specific state survives in static or singleton services.
- Public PHPDoc explains responsibility or invariant in Russian.
- Comments explain why, not what.

## Database and consistency

- Transaction starts before the first write participating in the invariant.
- Reads used to decide a write are protected where necessary.
- Lock acquisition order cannot create an avoidable deadlock cycle.
- Unique constraints match application normalization and nullable semantics.
- Expected constraint conflicts are handled, not exposed as generic failures.
- Ledger and event histories remain append-only.
- Migration indexes match queries, filters, joins, and order clauses.
- Rollback behavior follows current project migration conventions.

## API and integration

- Validation, status codes, response schema, and error codes remain coherent.
- Internal exceptions are not leaked to clients.
- External payload mapping validates required fields and units.
- Raw SQL identifiers or fragments are constant/allowlisted and values are parameterized.
- User-controlled URLs, file paths, sort columns, HTML, and redirects are constrained at the server boundary.
- Timeouts and retries are explicit and safe for the operation.
- Correlation and idempotency identifiers survive retries.
- A remote success followed by a local failure has a documented recovery path.

## Security and privacy

- Authorization is checked at execution time, not only at UI visibility.
- Resource ownership is checked for every identifier supplied by a client.
- Client identity attributes are treated as claims until verified server-side.
- Economic options and limits come from server-owned configuration or data.
- Secrets, tokens, phones, and personal identifiers are absent or minimized in logs.
- Admin mutations record an actor and target without exposing excess data.

## Performance and runtime

- Relations are eager-loaded where iteration requires them.
- Collections and exports are bounded or streamed.
- New cache keys include all dimensions that affect the result.
- Long-lived workers do not retain stale request or tenant state.
- External calls are not repeated inside loops without an explicit design.
- Failure logs contain stable identifiers needed for investigation.

## Tests and evidence

- Original bug is demonstrably reproduced by a regression test.
- Negative outcomes assert unchanged state and absent side effects.
- Database invariants are tested against the real database.
- Time-dependent behavior is deterministic.
- Mocks stop at real boundaries.
- The reported commands match available Makefile targets and Docker workflow.
- Unrun checks are stated as residual risk rather than implied success.
