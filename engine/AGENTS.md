# AGENTS.md

DAG-based geospatial workflow execution engine. See [../AGENTS.md](../AGENTS.md) for monorepo-level guidance.

## Development Commands

```bash
# Install required tools
cargo install cargo-make
cargo install cargo-watch

# Build, lint, test
cargo make format
cargo make check
cargo make clippy
cargo make test

# Generate documentation
cargo make doc

# CLI commands
cargo run --package reearth-flow-cli -- run --workflow path/to/workflow.yml

# Action schema generation (run in order when adding/modifying actions)
cargo make schema-base        # generates actions.json + syncs i18n skeletons
cargo make schema-translated  # generates actions_{lang}.json + docs from i18n files
```

## Development Dependencies

- **Linux/Debian**: `apt-get install libxml2-dev pkg-config libproj-dev`
- **macOS**: `brew install libxml2 pkg-config proj`
- **Windows**: vcpkg with libxml2 and proj

PROJ library is required to build the engine (linked through `proj-sys`); it does the coordinate reprojection in actions such as Coordinate Frame Reprojector.

## Key Directories

- `runtime/runtime/` - Core execution engine, DAG construction, thread orchestration
- `runtime/types/` - Core data structures (Feature, Geometry, Workflow definitions)
- `runtime/action-*` - Action implementations (source, processor, sink, plateau-specific)
- `runtime/geometry/` - Comprehensive 2D/3D geometry operations
- `cli/` - Command-line interface
- `worker/` - Distributed execution worker component
- `testing/` - Workflow integration tests and tile output validation tests

## Action System

Actions are implemented using factory patterns with three traits:

- `SourceFactory` - Data ingestion (files, databases, synthetic data)
- `ProcessorFactory` - Data transformation (geometry ops, attribute manipulation)
- `SinkFactory` - Data export (various file formats, 3D tiles, vector tiles)

Each action defines input/output ports, JSON schema for validation, and parameter handling.

### Adding New Actions

Before creating or modifying any action, read and apply the [Action Standard](dev-docs/action-standard.md). It governs names, descriptions, parameters, ports, and tags — all of which are user-facing and must meet the standard before the schema is regenerated.

Use the `add-action` skill for a full step-by-step guide including i18n workflow.

## Key Constraints

- Workflow variables use `FLOW_VAR_*` prefix for environment injection
- `OTEL_COLLECTOR_ENDPOINT` opts the worker and CLI into OTel trace/metric export (OTLP/gRPC); unset by default, which fully disables OTel export with zero overhead — see the env var table in [worker/README.md](worker/README.md)

## Testing

Three test suites run via `cargo make test`:

```bash
cargo make test-rs    # Unit tests (workspace-wide, excludes workflow-tests)
cargo make test-qc    # Workflow integration tests (quality-check)
cargo make test-conv  # Tile output validation tests (3D Tiles, MVT, raster comparison)
```

- **Unit tests** — alongside implementation files, use `pretty_assertions`
- **`runtime/tests/`** — small integration tests with YAML workflow fixtures
- **`testing/workflow-tests/`** — end-to-end workflow tests. Test cases defined in `testing/data/testcases/` as `workflow_test.json`. `build.rs` auto-generates test functions from these files
- **`testing/plateau-tiles-test/`** — tile output comparison tests. Configured via `profile.toml`, compares flow output against truth data
- **`testing/data/fixtures/`** — shared PLATEAU CityGML test data used across test suites

To run a single workflow test:

```bash
cargo test -p workflow-tests test_quality_check_plateau4_02_bldg_t_bldg_02
```

## Code Quality

**Before completing any task, always run:**

```bash
cargo make format
cargo make clippy
cargo make test
```

Before opening or updating a PR, use the `engine-pr` skill: it covers the checks CI runs beyond these and merging main. Don't bump the engine version: the release workflow sets it.

## Documentation

- [Engine Architecture](dev-docs/architecture.md) - Runtime design, expression system, environment variables, debugging
- [Action Standard](dev-docs/action-standard.md) - Naming, description, parameter, and port conventions for authoring and reviewing actions
- [Geodetic Grids](runtime/geometry/grids/README.md) - Which geoid grids ship in the binary, how to change the set, and how to supply the rest
