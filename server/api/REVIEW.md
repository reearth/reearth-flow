# Flow server API review checks

These checks apply to changes under `server/api/`, on top of the conventions in `server/AGENTS.md`.

## Evidence

- Cite `file:line` for every claim about behaviour. Read the callee, SQL query or policy rule; don't infer from its name.
- State the trigger and the result: which caller, input or failure leads to which wrong outcome.
- Before reporting a missing check or a missing retry, look for it in the caller, the interactor and the repository.

## Treat as Important

- A caller can read or change another workspace's data, or do something their role doesn't allow.
- A job is lost, run twice, stuck unfinished, or changed after it finished.
- A plan limit can be bypassed, or a run that never started still uses up the plan.
- A migration breaks the API revision that is still running, or loses data.
- A secret, token or signed URL reaches a log or an error message.
- A GraphQL, REST or gRPC change breaks an existing client.

## Authorization

- Every new or changed interactor method checks permission before it returns data or has a side effect. Resolvers and handlers don't replace that check. Share tokens, trigger tokens and system callers such as job reconciliation are the exceptions, and need their own proof of access.
- The workspace passed to `checkPermission` comes from the stored entity, not from the caller's input, whenever the entity already exists. A call with no workspace must be justified by the method having none to check.
- The resource and action pair has its own rule in `internal/rbac/definitions.go`. `ActionAny` is not a wildcard: an action without a rule is denied for everyone.
- Loosening a check is called out in the PR description. Compare the roles allowed on every route to the same operation (GraphQL, REST trigger, internal gRPC).
- Batch fetches authorize each item by its own workspace, with `authorizeFetchByWorkspace` or an equivalent, never by the first item's workspace.
- Methods that replace a project's workflow refuse a locked project, and check the lock after the permission.
- Project data that non-members can reach goes through `viewableProject`. Private variables of a public or shared project never carry their value (`WithoutPrivateValues`).
- Public routes meant for one Google caller (Cloud Scheduler, Pub/Sub push) authenticate with `serviceAccountAuth`, and refuse everything when no account is configured.
- A new entry in `anonymousMethods` (`internal/app/grpc.go`) exposes only public data.
- Permission verdicts are memoized per request only. Flag any that outlive the request, and any memoized error.
- New permission checks are tested with `policyChecker(role)`, for an allowed role and a denied one. The default mock allows everything.

## Jobs and triggers

- Code that moves an existing job to a new status uses `SaveIfNotTerminal` and handles `saved == false`. A plain `Save` there can overwrite a result written by another instance.
- Finishing side effects (webhook, artifacts, diagnostics, completion event) run for one winner or are idempotent. In-process job locks don't cover other API instances.
- The completion event is deleted only after its diagnostics are stored.
- Pub/Sub push handlers acknowledge messages that can never succeed, return non-2xx for work that should be retried, and tolerate redelivery.
- A submission error means "did not run" only if it wraps `gateway.ErrJobNotSubmitted` (Batch) or `gateway.ErrRunNotStarted` (Cloud Run). After any other error the job may be running, so don't retry, refund or report it as never started.
- Every path that starts a run goes through the matching `planLimits.ensureCanRun…` call, saves with the returned admission, and settles or refunds it on failure. Preview-schema probes are exempt.
- `SaveIfRunningBelow`, and so a debug run's `jobAdmission.save`, is not called inside a transaction.
- Work that must outlive the request doesn't use the request's context, and has its own timeout.

## Postgres

- Migrations work with the previous API revision, because they can be applied before the new one is deployed. Flag drops, renames, and `NOT NULL` columns without a default. Removing a column takes a later release. sqlc queries name every column, so the PR description says when a migration must run before the API deploys.
- A schema change includes `server/db/schema.hcl`, the migration, `atlas.sum` and the regenerated `gen/`. An applied migration is never edited.
- A new `jobs` column is added to both `UpsertJob` and `SaveJobIfNotTerminal`, to `jobColumns` in table order, and to `jobToParams` and `jobFromRow`.
- Changes to tables the subscriber writes (`node_diagnostics`, `job_logs`, `job_user_facing_logs`, `job_diagnostics`, `job_complete_events`) match its handwritten SQL in `server/subscriber/internal/infrastructure/postgres/`.
- Repositories get their executor from `client.DB(ctx)`, so writes join the caller's transaction.
- New list and search queries are scoped to a workspace or project, bounded, and backed by an index. Check that work queues can't be blocked by old rows that never finish.
- Slow external calls (Batch, Cloud Run, GCS, webhooks) stay outside transactions.
- The Postgres and in-memory repositories behave the same. Shared behaviour belongs in a contract test in `internal/testutil/repotest`, run against both.

## GraphQL, REST and gRPC

- Field resolvers on list items load related data through `dataloaders(ctx)`.
- `FindByIDs` may drop missing ids and shorten its result. Realign it with `alignToRequestedIDs` before a dataloader or any positional code uses it.
- Errors a client must tell apart have a code in `internal/adapter/gql/errorcode.go`. Existing codes don't change. If the internal API can return the error too, `internal/adapter/internalapi/errors.go` maps it.
- Unknown errors don't expose database or infrastructure details to REST or gRPC callers.
- Invalid ids in a filter return an error. Dropping them silently widens the results.
- Removing or renaming a field, enum value or argument, or making an input required, updates the UI in the same PR and doesn't break UI sessions already open.
- REST handler changes keep the Swagger annotations in line with the statuses actually returned. Don't ask for `internal/app/docs/` to be regenerated: it is stale on main.
- A change to `gql/*.graphql` includes the regenerated Go code and `ui/src/lib/gql/__gen__/`; a change to `gqldataloader/dataloader.go` includes its `*_gen.go` files. CI doesn't check either for drift.
- An action already in `baseActions` is taken out of the palette with `paletteHidden`. Removing it from `baseActions` stops existing workflows from loading its details.
- Subscription goroutines unsubscribe on every exit, and select on `ctx.Done()` when they send as well as when they receive.

## Input and secrets

- Values placed in a Batch command line go through `shellQuote`, variable names and values included.
- User input used in a storage path can't escape its prefix.
- Flag new places where the server requests a URL supplied by a caller without restricting its target.
- Secrets and tokens are compared with `subtle.ConstantTimeCompare`.
- Engine or user text that is stored or sent in a webhook has a length limit, and no NUL characters if it goes to Postgres.
- Request bodies and uploads are limited before they are read into memory.

## Tests

- A bug fix has a test that fails without it.
- Job, trigger and notification changes test the failure paths: duplicate delivery, two concurrent writers, a cancelled context, and a lost response from Batch or Cloud Run.
- The in-memory repository can return the same pointer it stores. Copy expected values before the call, or the assertion compares an object with itself.
- Tests that call `t.Parallel()` don't change package globals or shared configuration.
