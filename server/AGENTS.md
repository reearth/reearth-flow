# AGENTS.md

Go-based GraphQL API backend for the geospatial workflow platform. See [../AGENTS.md](../AGENTS.md) for monorepo-level guidance.

## Development Commands

```bash
cd server/api/

# Development
make run-app          # Start API server
make run-db-pg        # Start Postgres via Docker Compose
make run-db           # Start the accounts MongoDB via Docker Compose
make build            # Build the application

# Code Quality
make lint             # Runs go fmt (rewrites files) and go vet, not golangci-lint; always exits 0, so read its output
make test             # Run all tests with race detection, e2e included
make e2e              # Run end-to-end tests (need both databases, see below)

# Code Generation
make gql              # Generate GraphQL resolvers and types
make gen-policies     # Generate RBAC policies
make proto            # Generate gRPC code from protobuf
make sqlc             # Generate Postgres query bindings
make atlas-diff name=<change>  # Generate a Postgres migration from db/schema.hcl
```

- CI lints with `golangci-lint run --new-from-rev=origin/main` (version pinned in `.github/workflows/ci_api.yml`); run that locally to match it.
- Under Go 1.27, `make gql` fails and deletes `generated.go` and `models_gen.go`. Restore them with `git checkout` and run `GOTOOLCHAIN=go1.26.12 make gql`.
- Database-backed tests, e2e included (also run by `make test`), need both databases running (`make run-db-pg`, `make run-db`) and two variables the Makefile doesn't set: `REEARTH_FLOW_DB_PG=postgres://reearth:reearth@localhost:5432/postgres?sslmode=disable` and `REEARTH_FLOW_DB=mongodb://localhost` (the values CI uses). Without them those tests skip, and e2e reports failures whatever your change. Each Postgres test gets its own database with the migrations applied.
- To run the API locally, follow "Running locally" in [docs/development-guide.md](docs/development-guide.md): a fresh Postgres needs its schema applied once.

## Key Directories

- `api/cmd/reearth-flow/` - Application entry point
- `api/internal/adapter/gql/` - GraphQL resolvers and loaders
- `api/internal/usecase/interactor/` - Use case implementations
- `api/internal/infrastructure/postgres/` - PostgreSQL repositories (sqlc); its README has the recipe for adding one
- `api/pkg/` - Domain models (project, job, workflow, deployment, schema)
- `api/gql/` - GraphQL schema definitions (`.graphql` files)
- `subscriber/` - Pub/Sub log processing service
- `websocket-go/` - Real-time collaboration server (Go, Y-WebSocket)

## Architecture

Follows **Clean Architecture** with **DDD** patterns:

1. **Domain** (`pkg/`) - Pure business entities, no external dependencies
2. **Use Case** (`internal/usecase/`) - Business rules, repository/gateway interfaces
3. **Infrastructure** (`internal/infrastructure/`) - PostgreSQL, Redis, GCP implementations (MongoDB only for accounts)
4. **Adapter** (`internal/adapter/`) - GraphQL API, DataLoader for N+1 optimization

## Key Constraints

- Server API must be running **before** starting WebSocket server
- Run `make gql` after any `.graphql` schema changes
- Run `make gen-policies` after RBAC policy changes
- New repositories go in Postgres: follow `api/internal/infrastructure/postgres/README.md`. MongoDB holds only the accounts database

## Unit Tests

All Go unit tests must call `t.Parallel()` at the top of every test function **and** inside every `t.Run` subtest.

Avoid table-driven tests by default. Write straightforward tests (use `t.Run` subtests to group related scenarios if needed):

```go
func TestSomething(t *testing.T) {
	t.Parallel()

	got, err := Something("a")
	assert.NoError(t, err)
	assert.Equal(t, "A", got)
}
```

Use a **table-driven** test only when the test involves multiple initializations (e.g. many input/fixture setups exercising the same logic):

```go
func TestSomething_Inputs(t *testing.T) {
	t.Parallel()

	tests := []struct {
		name    string
		input   string
		want    string
		wantErr bool
	}{
		{name: "valid input", input: "a", want: "A"},
		{name: "empty input", input: "", wantErr: true},
	}

	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			t.Parallel()

			got, err := Something(tc.input)
			if tc.wantErr {
				assert.Error(t, err)
				return
			}
			assert.NoError(t, err)
			assert.Equal(t, tc.want, got)
		})
	}
}
```

- Do not share mutable state between parallel tests or subtests; build fixtures inside each one
- Interactor tests use an allow-all permission checker by default, so they can't catch a permission check the policy denies. Test a new `checkPermission` call with `policyChecker(role)` from `internal/usecase/interactor/utils_test.go`, which applies the real policy.

## Code Quality

**Before completing any task, always run:**

```bash
make lint
make test
make gql              # If schema changed
golangci-lint run --new-from-rev=origin/main
```

Before opening or updating a PR, use the `server-pr` skill: it covers every check CI runs for each service, generated files that must ship together, and deploy order.

## Documentation

- [Server Architecture](docs/architecture.md) - Architecture patterns, GraphQL design, real-time collaboration, job execution
- [Development Guide](docs/development-guide.md) - Common workflows, environment variables, adding entities
