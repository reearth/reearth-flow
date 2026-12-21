---
name: server-pr
description: Get a server change ready for review and keep it green. Covers every check CI runs for the Go services under server/ (api, subscriber, websocket-go, RBAC policies, Postgres migrations) and how to run each locally, the generated files that must travel with a change, what cannot be verified before merge, and how to fill in the PR description. Use before opening or updating a PR that touches server/, or when server CI fails.
user-invocable: true
---

# Server PR checklist

The path filters in `.github/workflows/ci.yml` decide which workflows run. Check the workflow files if anything below looks out of date.

| You touched | Workflow | What it runs |
| --- | --- | --- |
| `server/api/**`, `server/db/**`, `engine/schema/**` | `ci_api.yml` | golangci-lint (new issues only), tests against Postgres and Mongo, sqlc drift, `atlas migrate validate` |
| `server/api/internal/rbac/**` (also runs `ci_api.yml`) | `ci_policies.yml` | `make gen-policies`, then `cerbos compile` |
| `server/subscriber/**`, `server/db/**` | `ci_subscriber.yml` | golangci-lint (whole module), tests against Postgres |
| `server/websocket-go/**` (not `server/db/ws-*`) | `ci_websocket_go.yml` | migration copy check, gofmt, vet, golangci-lint (whole module), race tests against Postgres, govulncheck |

Each workflow also runs when `ci.yml` or its own workflow file changes. api, subscriber and websocket-go also run when their `build_deploy_*.yml` changes, and api when `db_migrate.yml` does.

CI uses Go 1.26 and golangci-lint v2.15.0. Go 1.27 or newer works for everything here except `make gql` and the dataloader `go generate` (sections 2 and 3). No workflow runs the tests in `server/db/` itself: if you changed `server/db/*.go` or a migration, run them from `server/db` with `REEARTH_FLOW_DB_PG` set as for api (without it, the test skips and the run still says `ok`).

## 1. Run what CI runs

**api**, from `server/api`. Lint compares against your local `origin/main`, so fetch first:

```bash
git fetch origin main
golangci-lint run --timeout=10m --new-from-rev=origin/main
go test ./... -race -timeout 10m        # needs both databases, see below
make atlas-validate                     # needs Docker: Atlas replays migrations in a throwaway postgres:18
```

Then the sqlc drift check, from `server/api/internal/infrastructure/postgres`; the second command must print nothing:

```bash
go run github.com/sqlc-dev/sqlc/cmd/sqlc@v1.31.1 generate
git diff --stat gen/
```

The full test suite, e2e included, takes several minutes; run it in the background, or run only the packages you touched (`go test -race ./internal/usecase/interactor/...`) and let CI cover the rest. `make sqlc` calls a `sqlc` binary; the `go run` form pins v1.31.1, which matches the header of the generated files. `make lint` is not CI's lint: it runs `go fmt` (which rewrites files) and `go vet`, and always exits 0.

**Databases for api tests.** CI sets `REEARTH_FLOW_DB_PG=postgres://reearth:reearth@localhost:5432/postgres?sslmode=disable` and `REEARTH_FLOW_DB=mongodb://localhost`; set both. `make run-db-pg` and `make run-db` start them, but from a worktree they take over another checkout's containers (section 2). In a worktree, or if port 5432 or 27017 is taken, start the images CI uses on spare ports and point the variables there:

```bash
docker run -d --rm --name flow-<topic>-pg -e POSTGRES_USER=reearth -e POSTGRES_PASSWORD=reearth -p 55432:5432 postgres:18-alpine
docker run -d --rm --name flow-<topic>-mongo -p 57017:27017 mongo:7-jammy
```

Each Postgres test creates its own database, so one running Postgres can serve several worktrees. Stop the containers you started when you're done.

**subscriber**, from `server/subscriber`:

```bash
golangci-lint run --timeout=10m
REEARTH_FLOW_DB_PG=<as above> go test ./... -race -timeout 10m
go test ./internal/infrastructure/postgres/ -run TestStorage_Ping -v -count=1   # with the same variable; CI fails unless it prints --- PASS
```

CI lints the whole module, not only new issues. `make lint` adds `--fix` and rewrites files; `make test` adds `-short`, which CI doesn't use.

**websocket-go**, from `server/websocket-go`. The module is left out of the root `go.work`, so Go commands need `GOWORK=off` or fail with "directory prefix . does not contain modules listed in go.work".

```bash
make check-migrations
gofmt -l .                              # must print nothing
GOWORK=off go vet ./...
GOWORK=off golangci-lint run
REEARTH_FLOW_WS_TEST_PG='postgres://ws:ws@localhost:55433/ws?sslmode=disable' GOWORK=off go test ./... -race
GOWORK=off go run golang.org/x/vuln/cmd/govulncheck@latest ./...
```

CI's Postgres here is a separate `postgres:18-alpine` on port 5432 with user, password and database `ws`. Locally, start one on a spare port so it doesn't collide with the api database, and point the variable above at it:

```bash
docker run -d --rm --name flow-<topic>-ws-pg -e POSTGRES_USER=ws -e POSTGRES_PASSWORD=ws -e POSTGRES_DB=ws -p 55433:5432 postgres:18-alpine
```

Like the subscriber, CI then checks that `go test ./internal/pg/ -run TestTablesAreUnlogged -v -count=1` prints `--- PASS`. govulncheck fails CI only on called vulnerabilities in third-party modules; standard-library findings are warnings. Run locally, it exits non-zero on standard-library findings too, so read which module each finding is in.

**RBAC policies**, from `server/api`: `make gen-policies`. It writes `policies/*.yaml`, which are not tracked; delete them and don't commit them. CI then runs `cerbos compile ./policies` with Cerbos v0.40.0; without the `cerbos` binary, leave that step to CI.

## 2. Checks that fail for non-obvious reasons

- **e2e with only the Postgres variable.** Without `REEARTH_FLOW_DB`, e2e skips partway through a test and gomock reports about 30 failures unrelated to your change. Set both variables before reading any e2e failure.
- **`make gql` under Go 1.27 or newer** fails with "package ... ast without types", deletes `generated.go` and rewrites `models_gen.go`. Restore with `git checkout -- internal/adapter/gql/`, then run `GOTOOLCHAIN=go1.26.2 make gql` (`server/AGENTS.md`).
- **Docker compose collides across checkouts.** `server/api/docker-compose.yml` has no project name, so it is `api` in every checkout. `make run-db*` from a worktree takes over another checkout's containers. Reuse the databases already running, or use the throwaway containers above.
- **Engine schema changes run api CI.** `engine/schema/**` is in its path filter, so an engine PR can fail `TestBaseActionsAreTranslatedToJapanese` in `internal/app/`.
- **`go.work.sum` changes.** Running Go tools can rewrite the root `go.work.sum`. Leave it out of the commit unless you changed dependencies.
- **A PR with merge conflicts runs no CI at all.** GitHub can't build its merge commit, so required checks sit at "waiting for status to be reported". Check `gh pr view <n> --json mergeable` before debugging CI.

## 3. Changes that travel together

- **GraphQL schema** (`server/api/gql/*.graphql`): `GOTOOLCHAIN=go1.26.2 make gql` regenerates `generated.go` and `models_gen.go`, then `yarn gql` in `ui/` regenerates `ui/src/lib/gql/__gen__/`. CI checks neither, so run both and check `git status`. `make gql` doesn't regenerate the dataloader `*_gen.go` files: after changing `gqldataloader/dataloader.go`, run `GOTOOLCHAIN=go1.26.2 go generate ./internal/adapter/gql/gqldataloader`.
- **API Postgres schema** (`server/db/schema.hcl`): `make atlas-diff name=<change>` from `server/api` (needs Docker) writes a migration under `server/db/migrations/` and updates `atlas.sum`. Read the SQL: Atlas can emit a DROP before the ADD, so a renamed column loses its data. Where data must carry over, split the statement by hand, re-hash with `atlas migrate hash --env local` from `server/db`, then `make atlas-validate`.
- **Queries** (`internal/infrastructure/postgres/query/*.sql`): regenerate `gen/` with sqlc (section 1). sqlc reads the schema from `server/db/migrations`, so a migration that touches a queried table needs a regen too. New repositories follow `internal/infrastructure/postgres/README.md`.
- **websocket-go schema** (`server/db/ws-schema.hcl`): run `atlas migrate diff <name> --env ws` from `server/db` (needs Docker), then `make sync-migrations` in `server/websocket-go`. CI checks that the two copies match only when `server/websocket-go/**` changes, so a PR that forgets the sync runs no websocket CI at all. No CI job validates `ws-migrations/atlas.sum` either. After a websocket schema change, always run `atlas migrate validate --env ws` from `server/db` (needs Docker) and `make check-migrations` in `server/websocket-go`.
- **RBAC** (`internal/rbac/`): run `make gen-policies` to check it. Interactor tests allow everything by default; test a new `checkPermission` call with `policyChecker(role)` (`server/AGENTS.md`).
- **Swagger docs** (`internal/app/docs/`) are stale on main, so `make swagger` rewrites endpoints you didn't touch. Don't regenerate them. If you changed a REST endpoint, say so under Not checked.

Never hand-edit generated files (`generated.go`, `models_gen.go`, `gqldataloader/*_gen.go`, `postgres/gen/`, `atlas.sum`); `.claude/settings.json` denies agents edits to them.

## 4. What you can't verify before merge

- **Deploy order.** Generated queries name every column, so an API deployed before its migration fails on the missing column. A migration must be applied before the API that needs it deploys. The subscriber writes to the same tables with hand-written SQL, and its deploy never waits for a migration, so a change to a table it uses must stay backward compatible. On merge to main, `build_deploy_api.yml` runs `db_migrate.yml` before the nightly deploy only when the repository variable `DB_MIGRATE_ON_DEPLOY` is `true`; other environments migrate separately. Never run `db_migrate.yml` or `atlas migrate apply` against a shared database.
- **Real data.** Locally a migration only runs against an empty database.
- **GCP.** Batch, Pub/Sub, GCS and Cloud Scheduler behaviour is only exercised after deploy; tests use fakes.
- **No per-PR environment.** PR previews exist only for UI changes, and GraphQL subscriptions don't work there, so a job run can't be followed, and may not start at all. The Playwright suite runs nightly, not per PR.

## 5. Write the PR description

Fill in every section of `.github/pull_request_template.md`, following the comment under each heading. For server changes, also:

- **Title.** Conventional commits like recent PRs on main (`fix(server): ...`), with a lowercase subject.
- **What this changes.** Say whether it breaks API or schema compatibility, and name any migration that must run before the API deploys, so whoever deploys runs it first.
- **Evidence.** For behaviour no test covers, a request against a local server and its real response (a GraphQL query, a REST call, a Pub/Sub message handled by the subscriber). For a migration that carries data, how you checked the rows survive. Say which database variables were set for DB-backed tests.
- **Not checked.** Everything from section 4 that applies.
- **Sensitive areas.** Tick a box only for what you touched:
  - "DB schema or migrations (`server/db/`), or a data migration" for `server/db/` or `postgres/migration/`.
  - "Auth, RBAC or permissions, including a permission check in any file" for `internal/rbac/`, auth code, or adding or changing a `checkPermission` call in any file.
  - "GCP gateways (Batch, Pub/Sub, GCS, Scheduler), deploy or IAM config, or an env var that needs an infrastructure change" for the `gcpbatch`, `cloudrunworker`, `gcs` and `gcpscheduler` gateways, Pub/Sub handling, deploy config, or an env var that has to be set outside this repo.
  - "Contract between components: GraphQL schema, Pub/Sub messages, Redis keys, websocket protocol or workflow JSON" for the GraphQL schema, the job, log and diagnostic messages, Redis keys shared by the API and subscriber, and the websocket auth or document API.
  - "Secrets or credentials" for code that reads or stores them.
  - "CI, CODEOWNERS or top-level agent instructions" for anything under `.github/` or `.claude/`, or the root `AGENTS.md` or `CLAUDE.md`.

No AI attribution in the title or description.
