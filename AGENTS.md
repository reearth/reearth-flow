# AGENTS.md

Re:Earth Flow is a monorepo containing a geospatial workflow platform with three components:

- **Engine** (`engine/`) - Rust-based DAG workflow execution engine — See [engine/AGENTS.md](engine/AGENTS.md)
- **Server** (`server/`) - Go-based GraphQL API backend — See [server/CLAUDE.md](server/CLAUDE.md)
- **UI** (`ui/`) - React/TypeScript visual workflow builder — See [ui/AGENTS.md](ui/AGENTS.md)

## Key Constraints

- All workflow IDs (workflow, graph, node, edge) must use **valid UUID format**
- Server API must be running **before** starting WebSocket server
- Services must start in order: Postgres and MongoDB (accounts) → Server API → WebSocket → UI

## Git Workflow

- Follow conventional commit format: `feat:`, `fix:`, `chore:`, etc.
- Do not include AI agent attribution in commit messages
- `main` is the production branch; use feature branches for development
- PR descriptions describe the finished change: what it does, what a reviewer should check, what breaks. Leave out how it was developed or discovered.
- PR descriptions use the sections of `.github/pull_request_template.md`. Under Evidence, show how you know the change works: a test that fails on main and passes on the branch, or the relevant lines of real output copied as-is, not summarised. Don't repeat CI results. Under Not checked, list what you did not verify.

## Code Comments

- At most two sentences per comment.
- A comment helps a reader understand the code. Don't restate the code, narrate history ("previously", PR numbers), or argue for a design.
- Never excuse questionable behaviour (a swallowed error, a race, a test that accepts too much). If it's intended, state the contract plainly; if it's a defect, say so.

## Documentation

- [Architecture & Data Flow](docs/architecture.md)
- [Development Guidelines](docs/development-guidelines.md)
