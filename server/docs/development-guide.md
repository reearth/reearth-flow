# Server Development Guide

## Core Technologies

- **Go 1.26** with GraphQL (gqlgen) for API development
- **PostgreSQL** for primary data storage (workflows, projects, jobs)
- **MongoDB** for account data only; the flow-owned Mongo code is being removed
- **Redis** for caching and real-time data
- **Google Cloud Platform** for batch job execution and storage
- **Auth0/Cognito** for authentication and authorization
- **Thrift** for internal service communication
- **Protocol Buffers** for CMS schema definitions

## Project Structure

```
server/
├── api/                          # Main GraphQL API server
│   ├── cmd/reearth-flow/         # Application entry point
│   ├── internal/
│   │   ├── adapter/              # External interfaces (GraphQL, gRPC)
│   │   │   └── gql/              # GraphQL resolvers and loaders
│   │   ├── app/                  # Application setup and config
│   │   ├── infrastructure/       # External dependencies
│   │   │   ├── auth/             # Auth0/Cognito integration
│   │   │   ├── postgres/         # PostgreSQL repositories
│   │   │   ├── mongo/            # MongoDB repositories (being removed)
│   │   │   ├── redis/            # Redis caching
│   │   │   └── fs/               # File storage
│   │   └── usecase/              # Business logic layer
│   │       ├── interactor/       # Use case implementations
│   │       ├── interfaces/       # Use case contracts
│   │       ├── repo/             # Repository interfaces
│   │       └── gateway/          # External service interfaces
│   ├── pkg/                      # Domain models and business entities
│   │   ├── project/              # Project domain
│   │   ├── job/                  # Job execution domain
│   │   ├── deployment/           # Deployment domain
│   │   ├── workflow/             # Workflow definition domain
│   │   └── schema/               # Action schema domain
│   └── gql/                      # GraphQL schema definitions
├── subscriber/                   # Log processing service
│   └── internal/                 # Pub/Sub event processing
└── websocket-go/                 # Real-time collaboration (Go)
    └── cmd/websocket/            # Y-WebSocket server entry point
```

## Adding New GraphQL Entities

1. **Define GraphQL schema** in `gql/{entity}.graphql`
2. **Create domain model** in `pkg/{entity}/`
3. **Define repository interface** in `internal/usecase/repo/`
4. **Implement repository** in `internal/infrastructure/postgres/`, following its README (schema, migration, sqlc queries, parity tests). Don't add a MongoDB implementation.
5. **Create use case** in `internal/usecase/interactor/`
6. **Implement resolvers** in `internal/adapter/gql/`
7. **Run `make gql`** to generate code

## Repository Pattern

All data access goes through repository interfaces:

```go
// Define interface
type ProjectRepo interface {
    FindByID(context.Context, ProjectID) (*Project, error)
    Save(context.Context, *Project) error
}

// Implement in infrastructure layer
type Project struct {
    c *pgxx.Client
}
```

## Error Handling

- Use domain-specific errors in `pkg/*/errors.go`
- Convert to GraphQL errors in adapter layer
- Include operation context for debugging
- Log errors with structured logging

## Testing Strategy

- **Unit tests**: Domain logic and use cases
- **Integration tests**: Repository implementations
- **E2E tests**: GraphQL API endpoints (`e2e/`)
- Use `internal/testutil/` for test helpers

## Modifying GraphQL Schema

1. Edit schema files in `gql/*.graphql`
2. Run `make gql` to regenerate resolvers
3. Implement resolver logic in `internal/adapter/gql/`
4. Update UI types with `yarn gql` in `ui/`

## Adding New Actions

When adding workflow actions:

1. Update action schemas in `pkg/schema/`
2. Coordinate with engine team for implementation
3. Update action registry and validation
4. Test with UI workflow editor

## Database Migrations

- Schema is defined in `server/db/schema.hcl`; migrations live in `server/db/migrations/`
- Generate a migration with `make atlas-diff name=<change>` and check it with `make atlas-validate` (from `server/api`)
- Deployed databases are migrated by the `db_migrate` workflow, not on server startup

## Running locally

The API needs Postgres for flow data and MongoDB for account data. A fresh local Postgres has no tables, so apply the schema once:

```bash
cd server/api
make run-db-pg   # Postgres
make run-db      # MongoDB

cd ../db
DATABASE_URL='postgres://reearth:reearth@localhost:5432/reearth-flow?sslmode=disable' atlas migrate apply --env deploy

cd ../api
REEARTH_FLOW_DB_DRIVER=postgres \
REEARTH_FLOW_DB_PG='postgres://reearth:reearth@localhost:5432/reearth-flow?sslmode=disable' \
make run-app
```

Run `atlas migrate apply` again after pulling new migrations.

## RBAC Policies

- Policy definitions in YAML format
- Generate with `make gen-policies`
- Implemented in `internal/rbac/`

## Environment Configuration

### Database

- `REEARTH_FLOW_DB_DRIVER` - `postgres` for the flow-owned repos, as every deployment uses. The code default is still `mongo` until the Mongo code is removed, so set this locally.
- `REEARTH_FLOW_DB` - MongoDB connection string, used for account data
- `REEARTH_FLOW_REDIS_URL` - Redis connection string
- `REEARTH_FLOW_DB_PG` - Postgres connection string (used by `DB_DRIVER=postgres` and/or `LIVE_BACKEND=postgres`)
- `REEARTH_FLOW_LIVE_BACKEND` - where job logs, user-facing logs, diagnostics and job-complete events are read from: `redis` (default, via `REEARTH_FLOW_REDIS_URL`) or `postgres` (the UNLOGGED `job_*` tables, via `REEARTH_FLOW_DB_PG`). Independent of `DB_DRIVER`; reuses its pool when both are `postgres`. Intended for dev/test environments without Redis — production stays on Redis. The subscriber must use the same backend (`REEARTH_FLOW_SUBSCRIBER_LIVE_BACKEND`, `REEARTH_FLOW_SUBSCRIBER_DB_PG`). Without Redis, the per-day API trigger limit (usage counter) is disabled, as before.

### Authentication

- `REEARTH_AUTH_ISS` - JWT issuer
- `REEARTH_AUTH_AUD` - JWT audience
- `REEARTH_AUTH_ALG` - JWT algorithm
- Auth0/Cognito provider-specific variables

### Google Cloud Platform

- `GOOGLE_APPLICATION_CREDENTIALS` - GCP service account key
- `REEARTH_GCP_PROJECT` - GCP project ID
- `REEARTH_GCP_REGION` - Batch job region
- `REEARTH_GCS_BUCKET` - Cloud Storage bucket

### Application

- `REEARTH_PORT` - HTTP server port
- `REEARTH_HOST` - Server hostname
- `REEARTH_DEV` - Development mode flag
