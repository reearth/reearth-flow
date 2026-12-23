# Postgres backend (golden path)

Adds Postgres support behind `repo.Container`. Generic SQL/transaction code lives
in `github.com/reearth/reearthx/pgxx`.

## Per-entity recipe

1. Add the table to `db/schema.hcl`.
2. Generate a migration: `make atlas-diff name=<change>` (from `server/api`).
3. Add queries to `query/<entity>.sql` with sqlc annotations.
4. Regenerate: `make sqlc`.
5. Implement the repo adapter in `<entity>.go`, obtaining the executor via
   `pgxx.Executor(ctx, pool)` so writes join any active transaction.
6. Add parity integration tests in `<entity>_test.go` using `pgtest.Connect`.
   Run locally: `make run-db-pg`, then from `server/api`
   `REEARTH_FLOW_DB_PG=postgres://reearth:reearth@localhost:5432/postgres?sslmode=disable go test ./internal/infrastructure/postgres/...`.
   `make test` also runs e2e, which needs the accounts Mongo as well (`server/AGENTS.md`).
7. CI runs the tests against a Postgres service and checks codegen drift
   (`sqlc generate` is clean) and migration validity (`atlas migrate validate`).

## Transactions

Repos hold a `*pgxx.Client`. `pgxx.NewClient(pool)` backs `repo.Container.Transaction`
and provides `WithinTransaction`. Repos obtain the active executor via `client.DB(ctx)`,
which returns the ambient transaction if one is active, or the pool otherwise — so writes
automatically join any transaction started by `WithinTransaction`. Use-case code calls
`i.transaction.WithinTransaction(ctx, func(ctx context.Context) error { ... })` —
returning nil commits; returning an error rolls back.

## Tooling notes

- `sqlc` is a standalone binary (`sqlc generate`), not a `go tool`.
- `atlas migrate lint` requires Atlas Pro; CI uses `atlas migrate validate` (free).

## Status

All flow-owned repos are on Postgres (Trigger, Lock, Config, Parameter,
WorkerConfig, ProjectAccess, Workflow, Deployment, Job, NodeDiagnostics,
Project, Asset, AssetUpload; AuthRequest via reearthx `authserver.Postgres`).
`REEARTH_FLOW_DB_PG` is required. Account repos (User/Workspace/Role/Permittable)
still come from the accounts Mongo (`REEARTH_FLOW_DB`).

## New environments

Postgres environments start empty; there is no Mongo-to-Postgres data migration.
The schema comes from the Atlas migrations in `server/db/migrations`, which the
migrations image (`server/db/Dockerfile`, `atlas.hcl` env `deploy`) applies before each
nightly deploy (`db_migrate.yml`); other environments run it separately.
