# PLATEAU Tiles Test

Testing framework for aligning flow outputs containing tile files, with truth outputs.

## Run

```sh
cargo run -p plateau-tiles-test
```

Run single test with

```
cargo run -p plateau-tiles-test -- <toml_path> [stages]
```

Stages:

- `r` - Run: Pack runtime zip (if not exists) and execute workflow
- `e` - Evaluate: Compare flow output with truth reference

## Directory structure

- `../data/testcases/{workflow-path}/{category}/` - Test-specific data (tracked in git, located in `testing/data/testcases/`)
  - `{workflow-path}` is relative to `runtime/examples/fixture/workflow/` (e.g., `data-convert/plateau4/02-tran-rwy-trk-squr-wwy`)
  - `profile.toml` - Test configuration (`workflow_path` is optional, auto-derived from directory structure)
  - `citymodel/udx/` - Test-specific GML files (filtered from source)
  - `citymodel/{codelists,schemas}` - Symlink to corresponding citymodel data
  - `truth/` - Reference truth output directory
- `../data/results/{workflow-path}/{desc}/` - Runtime outputs (gitignored, located in `testing/data/results/`)
  - `{zip_name}` - Packed citymodel zip (generated from artifacts + testcase)
  - `flow/` - Flow tile outputs
  - `truth_extracted/` - extracted truth
  - `flow_extracted/` - Flow tile outputs extracted for comparison
  - `runtime/` - Flow intermediate data

## Deliberate differences from the truths

Flow's 3D Tiles differ from the truths in ways that the comparison accounts for:

- `ranged_properties` (on `tests.json_attributes` and `tests.json_attributes_v2`): path of a
  `tileset.json` `properties` object in the compared document. Flow lists only the columns with a
  value range there, so the entries of the truth without `minimum` and `maximum` are not compared.
- `empty_strings_optional` (on `tests.json_attributes_v2`): Flow leaves a text column out of a tile
  when all of its values there are empty, so an empty string of a feature in the truth may be
  absent in Flow.

## Caveats

- `3d-tiles-tools` has several [problems](https://github.com/reearth/reearth-flow/pull/1841) especially when testing tiles containing multiple features.
- truth's MVT writer split features with `aggregate` type of geometry into multiple features. Use `GeometryRefiner` to merge them before export.
- ignore bool vs int difference: truth outputs integer but using native bool is possibly better
- ignore padded whitespace differences
