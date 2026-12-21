# CityGML schema validation

Tooling that validates the writer's output against the vendored OGC CityGML 2.0 and 3.0 schemas, offline.

The schemas live in `runtime/citygml/schemas/`, embedded into the engine by `reearth-flow-citygml`'s `build.rs` and listed in its `MANIFEST.tsv`. The catalog here points `xmllint` at that same copy. The writer reads the schemas' content rules at runtime through `reearth_flow_citygml::schema`, so there is no generated table to regenerate.

`libxml2` speaks HTTP but not TLS, and `schemas.opengis.net` is HTTPS-only, so
`xmllint` cannot fetch the schemas at run time. Committing the closure is the only way
to validate, and it also keeps CI off the network.

- `citygml-2.0.xsd` imports every module the writer can emit, so one `--schema`
  argument covers any document it produces. `citygml-3.0.xsd` does the same for
  CityGML 3.0 core and its modules.
- `catalog.xml` maps the OGC, W3C and OASIS URLs onto the schemas. Prefixes are
  relative to the catalog, so the tree works from any checkout.
- `known-invalid.txt` lists cases that do not validate yet.
- `known-dangling.txt` lists cases whose golden keeps a local reference to a
  `gml:id` it does not contain. The check itself is the `citygml_references`
  test in `testing/workflow-tests`, run by `cargo make test-qc`, not this gate.
- A case that writes an ADE holds its own `validation.xsd` beside its golden,
  importing the same modules plus the ADE's XSD by relative path, and the gate
  uses it in place of whichever driver below it would otherwise pick.

The gate picks one driver per case: the case's own `validation.xsd` if it ships one,
else `citygml-3.0.xsd` when the document declares the 3.0 core namespace
(`xmlns:core="http://www.opengis.net/citygml/3.0"`), else `citygml-2.0.xsd`.

Run with `cargo make check-citygml-schema`.
