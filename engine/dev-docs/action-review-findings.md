# Action Review Findings

Quality review of the base actions against [action-standard.md](action-standard.md).

> **Resuming this work? Start at [HANDOVER](#handover--state-of-the-audit-as-of-2026-08-21) at
> the bottom of this file.** It carries the current palette state, the 3 actions still awaiting
> an audit with preliminary findings for each, and the cross-cutting issues that should shape
> whatever order they are tackled in. The sections above it are older per-batch residue.

**How to use:**

- Fill each action with either `ActionName — OK` or the checklist format from §8 of the standard
- Improvement PRs should reference this file and delete completed sections as fixes land
- File is deleted when all sections are cleared

**Global fix (applies to all base actions):**

- `ports` — all ports currently named `default` must be assessed and renamed (§4.2); not called out per-action below. Check the Rust implementation to confirm semantics before renaming: if the port carries the primary feature stream rename to `features`; if it is a catch-all for unmatched features consider `unfiltered` instead. Make the change in Rust, then regenerate the schema (`cargo make schema-base`). Do not treat this as a mechanical find-replace.

---

## Deferred: Extended action documentation (not yet started)

While applying the standard, descriptions and parameter descriptions are being made concise per §2 and §3.3 (1–2 sentences, no reference dumps). This is correct, but some actions carried genuinely useful **reference-level** detail in their descriptions that concise text cannot hold — e.g. the Shapefile/CSV `encoding` params previously enumerated ~20 supported encodings with examples and priority order. That depth is trimmed during the audit and currently survives only in git history and source.

There is no home for this today:

- The schema `description` is the only user-facing text, and the UI renders it as **plain text** (no markdown) — long structured content renders poorly there anyway.
- The mdbook `docs/mdbook/src/action.md` is **generated** from the schema (`cargo run -- doc-action`), so it cannot hold anything the schema does not.
- Hand-written guides in `engine/docs/` (e.g. `czml-timeseries.md`) can hold arbitrary depth but are **orphaned** — not in mdbook `SUMMARY.md`, not linked from any action, not surfaced in the app.

**Task (needs planning before implementation):**

1. Decide the home + format for per-action extended docs (candidate: `engine/docs/actions/<action>.md`; wire into mdbook `SUMMARY.md` and/or extend `doc-action` to emit a "See also" link; consider a UI affordance linking action → doc).
2. Fold the existing orphan (`czml-timeseries.md`) into that convention.
3. Recover the reference detail trimmed during the audit (pull from git history of the touched factory files) and migrate it into the new docs.

Until this is planned, concise wins (Option A) — do not re-inflate descriptions to preserve reference material.

---

## Input — deferred items only (batch resolved in PR)

The Input batch (10 actions) was resolved per the standard. Deferred items remain, split out by decision:

```
GeoPackage Reader
  params:  includeMetadata, attributeFilter, batchSize, spatialFilter — these four
             params are accepted but never read (stored with `_` prefixes, no effect).
             They should be REMOVED (drops 10→6 params, clears the >8 flag). Removal is
             deferred to the `feat/engine-geopackage-reader-new-geometry` branch, which
             is actively editing the same file — folding the removal there avoids a
             conflicting structural change. The Input PR applied only the safe findings
             (schema description, titles/descriptions + enum docs for the working params,
             tags). Once removed, re-check ordering (natural order becomes dataset →
             inline → readMode → layerName → tileFormat → force2D).
  desc/enum: tile reading is currently stubbed out — the dispatch in geopackage.rs
             (`match params.read_mode`) routes `Tiles` and `All` to `read_features`
             with a `// Temporarily disabled tile processing` comment; `read_tiles` /
             `read_layer_tiles` exist but are never called, so `tileFormat` has no
             runtime effect. As a result these texts describe non-functional behavior:
             the action description ("supporting vector features, tiles, and metadata"),
             the `Tiles` variant ("Reads raster tiles."), the `All` variant ("Reads both
             vector features and raster tiles."), and the `tileFormat` param ("Image
             format to decode when reading raster tiles."). Deferred to the same
             `feat/engine-geopackage-reader-new-geometry` branch: either re-enable tile
             reading (making the text accurate) or, if tiles stay out, correct these
             descriptions. `features`, `metadataOnly`, `layerName`, and `force2D` are
             accurate.
```

---

## Feature · File · Transform — deferred items only (batch resolved in PR)

The Feature (1) · File (2) · Transform (4) batch was resolved per the standard. One item
found while auditing it is deferred:

```
XML Fragmenter
  i18n:    the parameter schema is a root-level `oneOf` (source variants), and the i18n
             overlay only reaches root `properties`, `definitions[*].properties`, and
             `definitions[*].oneOf` enum variants (`cli/src/utils.rs::apply_parameter_i18n`).
             So this action's per-parameter titles/descriptions, and the variant labels
             "XML File"/"XML Text", can never be translated — they stay English in all
             languages. Fixing this needs either i18n support for root-level oneOf
             variants or a flat param struct with a plain `source` enum. Not urgent: the
             root title/description do translate, and the English text is accurate.
  RESOLVED 2026-11-27: now a flat struct with a `source` unit enum, translated. The saved
             form is unchanged (`source` sat beside the other fields under the tagged enum
             too), so existing workflows load as before.
```

---

## Geometry A — deferred items only (batch resolved in PR)

The Geometry A batch (12 actions) was resolved per the standard. Items found while
auditing it that belong elsewhere are deferred:

```
Geometry Part Extractor
  params:  GeometryPartType keeps its single `surface` variant, with a TODO, on the
             same reasoning as Bufferer below (§3.4, "variants planned but not yet
             implemented"). `edge` and `vertex` variants — emitting each edge or
             vertex as its own feature — fit the three ports this action already
             declares, and no other action covers them: Boundary Extractor returns
             the boundary as one geometry on the same feature, and Coordinate
             Extractor writes vertices into attributes. Removing the parameter was
             considered and rejected: it would have foreclosed that space and
             pushed us toward a separate action per part type.
  ports:    `extracted` / `remaining` / `untouched` are distinct and correct, and
             match the reference implementation. `remaining` is the original
             feature with its extracted parts removed; `untouched` is a feature the
             action did not modify. No change needed.

Bufferer
  outcome: RE-CHECKED against the new-geometry build and EXPOSED (2026-08-27). The §8 pass
             found no correctness defect. `distance` sign semantics match; `interpolationAngle`
             reaches the areal joins as well as the caps and discs, and its clamp to
             [1.8, 45] degrees is exactly what the text claims; `features` and `rejected` are
             both emitted and every feature is accounted for; a geometry that buffers to
             nothing leaves on `features` with no geometry, which is the §4.3 no-op. ja is
             fully translated against the current English and no language asserted behaviour
             the action never had. Two items were fixed in the same PR: `interpolationAngle`
             was required and is now optional (§3.2 — it has a working default, and PostGIS
             `ST_Buffer` and JTS `Geometry.buffer` both default their arc resolution;
             plateau6/02-bldg passes `interpolationAngle: 0`, an author writing "don't care"),
             and the dead `GeometryProcessorError::Bufferer` variant was removed.
           The two earlier findings here are RESOLVED, both by #2370 rather than by this pass:
             the type-coverage `impl:` finding (see the warning under the bucket table) and
             "interpolationAngle is applied to points and curves but not polygons", which the
             new `offset_shapes` contradicts. Neither text is kept — the legacy build they
             describe is on its way out with the migration.
  params:  DEFERRED. BufferType keeps its single `area2d` variant, per §3.4's "variants
             planned but not yet implemented", with a TODO in bufferer.rs. A `solid` type
             needs a solid-buffering algorithm and an edge-resolution control that
             reearth-flow-geometry does not have. Confirmed still the right call on the
             re-check. Trigger: revisit when solid buffering lands in the geometry crate.
           Note for whoever picks that up: the shipped build never reads `buffer_type` at all
             — the new-geometry `process` branches on nothing, since there is one variant.
             That is a migration artifact and §"How to use" says to leave it, but a second
             variant has to add the branch, not just the enum case.

Image Rasterizer
  ports:   the `features` output carries two unrelated things: the features that
             arrived on `texture-coordinates`, re-emitted unchanged, or — when
             none did — a single synthetic feature holding a `png_image` path
             attribute. A rasterizer should emit the raster on a port of its own,
             separate from any pass-through stream. Nothing in-repo consumes our
             `features` output.
             Splitting it is a design change, and it is entangled with the
             save-path issue below, so both belong in one follow-up.
  impl:    save_image_with_path_option() falls back to std::env::var("HOME")
             instead of executor_cache_subdir.

  ui:      the OnOverlap variants render as "option 1/2/…" in the UI even now
             that every variant carries a `/// # Title`. The UI's
             consolidateOneOfToEnum (patchSchemaTypes.ts) bails out when any
             oneOf variant is an object type (`max`, `min` carry an expression),
             handing the schema to RJSF, which ignores the titles. Fixing it is
             a UI-side change: handle object-type oneOf variants using their
             `title` as the selector label.

CityGML Attribute Inserter (PLATEAU, outside the base set)
  ports:   input port `textureBounds` is camelCase (§4.1) and should become
             `texture-bounds`. Image Rasterizer's matching output port was
             renamed in this batch; the edge now joins two differently-named
             ports until the PLATEAU action is reviewed.
```

---

## Geometry B — deferred items only (batch resolved in PR)

The Geometry B (11) batch was resolved per the standard. Items deferred out of it:

```
Horizontal Reprojector / Vertical Reprojector
  removal: both are superseded by `Coordinate Frame Reprojector`. Each already has a
             `#[cfg(feature = "new-geometry")] process` that errors with "use Coordinate
             Frame Reprojector instead", above a `TODO(new-geometry)` to delete the action.
             They were audited anyway rather than deferred, because the replacement is
             gated out of the default build: `geometry.rs` gates the module and
             `geometry/mapping.rs` gates the factory registration behind `new-geometry`,
             so `Coordinate Frame Reprojector` is absent from the generated `actions.json`
             and cannot be added to `server/api/internal/app/base_actions.go`. Until
             new-geometry becomes the default build these two ARE the shipped reprojection
             actions. Removal task, to land with that flip: delete both files, drop them
             from `base_actions.go`, add `Coordinate Frame Reprojector` there, and migrate
             the 29 (horizontal) + 20 (vertical) fixture files that reference them.

Coordinate Frame Reprojector
  params:  `epsgCode` is required only when `destinationFrame` is `crs`, which the schema
             cannot express as written — it is declared `Option<u16>` and validated in
             `build`. Folding it into a tagged enum on `destinationFrame`, the way
             `BasePoint` already is in the same file, would make it structurally required.
           `basePointSource` is titled "Base Point" and the nested `BasePoint::Value`
             field `basePoint` is also titled "Base Point", so the UI shows the same
             label twice.
  name:    Notion FLOW-DEV-182 says "Reprojector will be added instead", but the action is
             named "Coordinate Frame Reprojector". Settle which name ships.
  note:    not audited here — it is not in the base action set and does not appear in the
             generated schema. Audit it when it is ungated.

Geometry Validator
  params:  the param struct differs per build. `validationTypes` is
             `#[cfg(not(feature = "new-geometry"))]`, while `disabledOptionalChecks`,
             `planarityThreshold`, `duplicateTolerance` and `degenerateThresholds` are
             `allow(dead_code)` in the default build and only read under `new-geometry`.
             Because `schema-base` generates from the default build, today's `actions.json`
             advertises all five and four of them do nothing. Removing the four would break
             the migrated world, so they were documented rather than removed. Revisit when
             new-geometry becomes the default: `validationTypes` disappears then, and the
             per-variant titles added to `ValidationType` in this batch go with it.

Polygon Normal Extractor
  impl:    CityGML features with more than one polygon are rejected ("not supported yet")
             rather than measured, though the `FlowGeometry3D::MultiPolygon` branch already
             handles the multi-polygon case with `_{index}` attribute suffixes. Marked with
             a TODO in the code.
  scope:   Notion FLOW-DEV-182 has this "On hold" because "PlanarityFilter implicitly does
             the same thing". Only partly true: `PlanarityFilter` writes
             `surfaceNormalX/Y/Z` + `pointOnSurfaceX/Y/Z`, and has no equivalent for
             `slope`, `azimuth` (conventioned 0 deg = South to match SunPositionCalculator)
             or `signedArea2D`. It is also a filter, not an extractor. Merging the two is
             not the free win the note implies.

Refiner
  impl:    `refine_geometry` only descends into a top-level `GeometryCollection` and only
             collects `Multi*` members, so a plain MultiPolygon input refines to nothing and
             now passes through unchanged. CityGML refinement is unimplemented and also
             passes through (TODO in code). A full implementation — homogeneous aggregate to
             multi, single-member aggregate to its part, hole-less donut to polygon,
             single-segment path to segment, and merging consecutive line segments — is a
             separate task.

Design pass (2026-08-03) — items raised by a usability review of the whole batch, deferred
here because each is larger than a metadata fix:

Refiner vs Geometry Splitter
  design:  their descriptions are not distinguishable by a user — both take a container and
             emit its members on `features` — and Refiner has no workflow using it. It should
             fold into Geometry Splitter. NOT done here: legacy Splitter handles MultiPolygon
             and MultiLineString but falls through GeometryCollection to pass-through, which is
             the only case Refiner actually implements, so folding means ADDING collection
             support to the legacy path — new capability the new-geometry world discards
             anyway, since its generic `Split` op already covers collections, meshes and point
             clouds. Do this at the new-geometry flip: delete refiner.rs, drop it from
             geometry/mapping.rs and from base_actions.go.

Polygon Normal Extractor
  design:  the only Extractor with no output-naming parameter. It writes six fixed attribute
             names (normalX/Y/Z, signedArea2D, slope, azimuth), so a user cannot avoid
             collisions or ask for just one property, and the azimuth convention (0 deg =
             South) is invisible from the schema. For a multi-polygon it also smears results
             across numbered suffixes (normalX_0, normalX_1, …) rather than emitting one
             feature per polygon, which is what the data model wants. Entangled with the
             action's unresolved On-hold status, so it belongs in one follow-up.

Geometry Validator
  design:  the two parameter models are opposites. `validationTypes` is opt-IN (list the checks
             you want, tolerance inline); the new-geometry set is opt-OUT (all checks run,
             `disabledOptionalChecks` removes some, tolerances are separate params). The
             opt-out model is the right one — it matches the OGC model, where validity is a
             property of the geometry and a separate detail call reports which rule failed, not
             a menu chosen up front. Converging costs something real though: 26 Validator nodes
             in this repo each run exactly ONE check, so `failed` currently means "failed that
             check". Under the new model `failed` means "failed anything" and each of those
             nodes needs a downstream filter on `validationResult.checks`, changing which port
             a feature leaves by. Cost this before the flip, and check whether FlowExpr can
             even address a nested attribute like `validationResult.checks.selfIntersection`.

Geometry Validator
  ui:      hits the same `consolidateOneOfToEnum` bug written up under Image Rasterizer in
             the Geometry A section above — `ValidationType` mixes one unit variant
             (`duplicatePoints`) with three that carry a tolerance, so RJSF labels them
             all "option 1/2/…" despite every variant now carrying a `/// # Title`. One
             UI-side fix covers both actions.
```

---

## Re-verification of already-audited base actions (in progress)

Prompted by PR #2365: `GeoPackage Reader` had been audited in #2280 (Input batch), yet
shipped a documented tile-reading feature that had been disabled since #1460 ten months
earlier, plus four parameters that were never read. #2280 is also the PR that added the
ACCURACY-BEFORE-STYLE clause to the standard — the rule was written in the commit that
failed to apply it.

This section records a systematic re-check of the **72** base actions audited by prior
batches (82 in `base_actions.go`, minus the 4 verified in #2365 and the 6 promoted by
#2356 that still await a first pass).

**Method.** Detectors were derived from the specific defects #2280 missed, and calibrated
against the pre-#2365 `geopackage.rs` — all 9 calibration checks reproduce the known
defects. Detector output is a set of *leads*; every entry below was confirmed by reading
the code path.

### Clean classes (no findings across the 72)

- **Dead parameters** — zero. Every schema parameter resolves to a Rust field that is read
  and applied. This is the class that produced GeoPackage's four; #2365 removed the last
  instances (`glTF.triangulate`, `OBJ.includeNormals`). Verified with `#[serde(rename)]`
  and `#[serde(flatten)]` resolution, so `geometryPartType`→`part_type`,
  `force2D`→`force_2d` and CSV Reader's flattened `offset`/`headerRows`/`geometry` were all
  checked rather than skipped.
- **Enum variants with identical match-arm bodies** — zero. This is the exact shape of the
  `Tiles`/`All` bug (separate arms, duplicated bodies, both calling `read_features`).
  GeoPackage was the only instance.
- **Unreachable code behind `#[allow(dead_code)]`** — one site remains
  (`attribute/null_attribute_mapper.rs:202`); not yet assessed.

### Confirmed findings

```
Horizontal Reprojector / Vertical Reprojector          <-- most severe
  desc:    Both actions cannot run in the shipped build. Their
             `#[cfg(feature = "new-geometry")] process` returns Err unconditionally
             ("use Coordinate Frame Reprojector instead" —
             `horizontal_reprojector.rs:419-430`, `vertical_reprojector.rs:116-127`),
             and new-geometry is the DEFAULT feature of the cli and worker since #2343.
             Both are still `true` in `base_actions.go:52,61`, so two user-visible base
             actions fail on every feature — while carrying fully-audited, polished
             parameter descriptions for behaviour that never executes. This is the
             GeoPackage pattern at maximum severity.
  scope:   This was known and deliberately deferred during Geometry B, on the grounds
             that the replacement was gated out of the shipped build and so could not be
             named in `base_actions.go`. **That precondition has expired** — `Coordinate
             Frame Reprojector` is now present in `actions.json` (verified). Nothing
             re-triggered the deferred work when the blocker cleared, which is the
             process failure worth fixing as much as the code.
  fix:     Delete both actions, swap `Coordinate Frame Reprojector` into
             `base_actions.go`, migrate fixtures. Interim mitigation if the deletion is
             not immediate: remove both from `base_actions.go` so the palette stops
             offering actions that always fail.

Image Rasterizer
  params:  `saveTo` — description says "When omitted, the image is written to the cache
             directory". It is written to `$HOME/.cache/reearth-flow-generated-images`
             via a raw `std::env::var("HOME")` with a `"."` fallback
             (`geometry/image_rasterizer.rs:250-255`), bypassing `executor_cache_subdir`
             which every other accumulating action uses (cf. `dissolver.rs`,
             `area_on_area_overlayer.rs`). In a worker container with no `HOME` the image
             lands in the process's current working directory. The description makes an
             arbitrary location sound managed. Fix the code, not the text — this is the
             long-deferred `save_image_with_path_option` item, now user-visible.

Ray Intersector
  params:  `geomId` — description promises "every intersection carries a `geom_id`
             attribute naming the geometry it hit". The attribute written is `geomId`
             (`geometry/ray_intersector.rs:504`), camelCase, consistent with its sibling
             `distanceToIntersection` at :496. The code is right and the description names
             an attribute that does not exist; anyone reading `geom_id` downstream gets
             nothing. Fix the description.
```

### Verified accurate (spot-checked, no action needed)

- ~~`Area Calculator.areaType`~~ — **deleted 2026-08-27. The parameter no longer exists**:
  #2385 removed it from both builds, so the line described a knob the user cannot set, while
  reading as coverage. It never was coverage — a spot-check is not a review — and the action's
  own §8 pass is in its addendum at the bottom of this file. Kept as a stub rather than removed
  silently, because "a note written before a port describes the implementation the port
  replaced" is the trap §7.2 records, and this is its second instance.
- `Feature Counter.countStart` — "Value assigned to the first feature" is true;
  `fetch_add` returns the pre-increment value seeded from `start`.
- `XML Validator.{attribute,inputType,validationType}` — all three applied
  (`xml/validator.rs:280,405,409`).
- `CityGML Reader.flatten` — applied at `file/reader/citygml.rs:58`.
- `CSV Reader.{offset,headerRows,geometry}` — applied via the flattened
  `csv::CsvReaderParam` passed whole to the shared reader (`file/csv.rs:157`).
- `Attribute Manager` / `Feature Joiner` shared match arms — `Method::Create | Method::Convert`
  shares only the schema-inference arm (`attribute/manager.rs:105`) and diverges at
  `:320`/`:324`; a detector false positive, not a defect.

### Control sample — 10 actions no detector flagged, read by hand

`Feature Merger` · `Feature Sorter` · `Bulk Attribute Renamer` · `Attribute Mapper` ·
`Feature Type Filter` · `List Exploder` · `File Property Extractor` · `Bounds Extractor` ·
`Two Dimension Forcer` · `GeoJSON Writer`

**Zero findings.** Every declared port is emitted on a real path, and every parameter is
applied. Two cases that looked like the GeoPackage forwarding signature resolved clean:
`Bulk Attribute Renamer.textToFind` has a single read but is compiled into the `regex`
field the processor uses (`bulk_renamer.rs:68-84`), and `selectedAttributes` is read in the
rename path at `:186`.

This corroborates the detectors' clean classes: the structural defects really are absent
from the audited set, rather than merely invisible to grep.

### Verdict

**Prior batches do not need wholesale redoing.** The structural failure modes that produced
GeoPackage's four dead parameters and its unreachable tile chain are absent across all 72
audited actions, and a hand-read control sample agrees.

**But the accuracy class is not clean:** 4 of the 72 carry documentation that misstates
behaviour, and one case is severe enough to be a release blocker (both reprojectors always
fail). The pattern is not sloppiness spread evenly — it is concentrated in actions whose
behaviour changed *after* they were audited.

That points at the real systemic gap, which is a process one rather than a review-quality
one: **a deferred finding whose precondition later expires has nothing watching it.** The
reprojectors were correctly identified during Geometry B and correctly deferred, because
`Coordinate Frame Reprojector` was gated out of the shipped build at the time. When that
gate lifted, nothing re-opened the item. Fixing individual descriptions does not address
this; the deferred-items sections in this file need an owner and a re-check trigger.

### Outside the 72: vendor-name leaks in two Batch C actions

Found while checking the §2 rule against the code. Both actions are currently non-functional
in the shipped build, so nothing is reaching users today — but these must be fixed before
either is repaired or promoted.

```
Neighbor Finder
  desc:    `mergeStrategy`'s `repeatBase` variant has a `///` doc comment naming the
             commercial product the action was ported from (`neighbor_finder.rs:143`).
             Doc comments compile into the schema, so the name is present in
             `actions.json` today — this is the only action in the whole schema that
             leaks it. Rewrite to describe the behaviour directly (§2).

Center Point Replacer
  params:  Writes an output attribute literally named `fme_rejection_code` onto every
             rejected feature (`center_point_replacer.rs:152`, asserted in tests at
             :785, :823, :842), plus a `//` comment at :339. This is worse than a
             documentation leak: the vendor name ends up in the user's *data*, where it
             becomes a compatibility surface someone may write a downstream filter
             against. Rename to something ours — e.g. `rejectionCode`, matching the
             camelCase convention the codebase uses for written attributes
             (cf. `geomId`, `distanceToIntersection`) — and update the three tests.
```

### Still to verify

Behavioural claims not yet traced to a code path (6): `Attribute Aggregator.calculationValue`
precedence · `Statistics Calculator.groupBy` single-group · `Image Rasterizer.onOverlap`
arrival-order default · `JSON Writer.converter` omitted-case ·
`Directory Decompressor.findDeepestSingleFolder` · `Cesium 3D Tiles Writer.targetTileSize`
merge behaviour.

`Shapefile Reader.encoding` case-insensitivity is **verified accurate** — `Encoding::from_name`
upper-cases before matching the UTF-8 and UTF-16 labels, and `encoding_rs::Encoding::for_label`
is ASCII-case-insensitive by specification for everything else.

Stated-default mismatches to adjudicate (3, all likely wording rather than defect):
`Footprint Replacer.projectionPlane` · `Geometry Validator.degenerateThresholds` ·
`Horizontal Reprojector.sourceEpsgCode`.

Plus: the one remaining `#[allow(dead_code)]` site, and the §4.3 inverse (features consumed
and silently discarded with no port) which has no syntactic signature and needs reading the
accumulate/emit path of the ~20 actions declaring a non-`features` port.

---

## HANDOVER — state of the audit as of 2026-08-21

Work paused here ahead of FOSS4G. This section is the resumption point: what is done, what is
not, and every preliminary finding gathered but not acted on. Read this before restarting.

### Where the palette stands

`server/api/internal/app/base_actions.go` exposes **117** actions: **92** under this standard and
25 `PLATEAU4.*`/`PLATEAU6.*` actions exposed in #2470, which belong to PLATEAU Flow and sit outside
this audit's settled scope. Recounted after this PR with `grep -c 'true,'
base_actions.go`, cross-checked per section comment (Input 13, Output 14, Geometry 29, Attribute
13, Feature / Flow 16, Utility 7, PLATEAU 25), with no duplicate keys. The table had said 80 since
#2437 (Spatial Filter), down from 105 before that; #2470 (+27: CityGML 2 and 3 Reader plus the 25
PLATEAU actions) and #2471 (+2: Feature Writer, Geometry Filter) changed the file without updating
it, so the 80 and the pending 5 below were stale until that correction. #2562 then added the
JP Mesh Code Extractor (+1), #2577 added Extruder (+1), the CityGML Writer audit added the
CityGML Writer (+1), the CZML audit added the CZML Reader and CZML Writer (+2), #2872 added the
CityGML 3 Writer (+1), and this PR adds the JP Mesh Code Replacer (+1) and the redesigned
JP Standard Grid Accumulator (+1). For the actions under
this standard the gate is now strict: an action is listed only if it **runs in the shipped build** (§7.1) **and** has passed an
engine-side review. Nothing below is a deletion — every hidden action still executes in a
workflow that names it, so no existing workflow broke.

| Bucket | Count | Trigger to re-expose |
|---|---|---|
| Exposed and audited | 92 | — |
| Exposed, PLATEAU (outside this audit's settled scope) | 25 | n/a |
| Does not run in the shipped build | 14 (stale upper bound, see below) | Its new-geometry port landing (Notion FLOW-DEV-182) |
| **Pending audit** | **3** | An engine-side §8 pass — the list below |
| Flagged for removal | 2 | None; they owe an engine-side deletion |
| Retired on design grounds | 2 | A scope decision, see below |

**`Extruder`'s port landed in #2553 (merged 2026-10-15), it went to pending audit per §7.2, and
it has now been audited and exposed**, outcome in the addendum at the bottom of this file. It was
the Elevation Extractor case: before #2553 its only `process` was legacy-only, so it failed on
every feature and had never been reviewed, and #2553 recorded the move nowhere, so it sat in no
list at all. The "does not run" figure drops by one for it, from 16 to 15, but that figure is
the ledger's own arithmetic and has never been reconciled against the code; see "Deferred:
reconcile the does-not-run bucket" after the Extruder addendum.

**The 14 is an upper bound, not a count.** Decrementing it is what records a departure, and three
actions left the bucket without one: `CityGML Writer` (#2355), `CZML Reader` (#2468) and
`CZML Writer` (#2444) all had their ports merge unrecorded, and each was audited afterwards
against a figure nobody moved. So the 14 still counts them, and the true figure is 11 — assuming
no fourth port has done the same, which is exactly what the deferred reconciliation exists to
settle. Do not read the 14 as arithmetic that balances until that item is done.

**`Bufferer` was re-checked and is now exposed.** It was the one action sitting between buckets:
its new-geometry port landed in #2370, and it had been reviewed in the Geometry A batch (#2317),
so §7.2 handed it a decision rather than an audit. The §8 re-check was run against the
new-geometry build and found no correctness defect; its outcome is in the Geometry A section
below, along with the one item that stays deferred.

**The `impl:` finding that appeared to block it never described the shipped build**, and this is
worth keeping as a warning rather than deleting. That finding — only points, curves and single
polygons buffered, every other type emitted **unbuffered** — was written against the legacy
implementation, and #2370 did not port that implementation, it replaced it. The trap is that the
finding's text survived the port, so it reads as live. Anyone re-reading a finding written
before an action's geometry port should confirm which implementation it describes before
treating it as a blocker.

**`CSV Reader`'s port landed in #2405, and it has now been audited and exposed** — outcome in
the addendum at the bottom of this file. It was triaged as Bufferer's case (reviewed in the Input
batch #2280, so a decision rather than an audit), and that triage was overturned before any work
started: #2280 merged 2026-07-23, which is *earlier than every Changelog entry in the standard
except its own*. §7 did not exist, §8 had no `impl:` line, and §4.3 and §6 have both been
corrected since. A review that predates that much of the standard supplies almost no coverage, so
it was audited in full. **The general rule: date the prior review against the Changelog before
calling anything a re-check** — Bufferer's review (#2317, 2026-07-31) postdates most of those
entries and CSV Reader's does not, which is what separates the two cases.

**`Area Calculator`'s port landed in #2385 (merged 2026-08-27), it went to pending audit per
§7.2, and it has now been audited and exposed** — outcome in the addendum at the bottom of this
file. It was the Elevation Extractor case, not Bufferer's: the only prior note on it was a
spot-check of `areaType`, a parameter #2385 deleted, and a spot-check is not a review. Its audit
is also why §2 now covers diagnostic registry text, so it is the first action whose review had to
read a surface outside `actions.json`.

`Coordinate Frame Reprojector` and `Dissolver` were audited after the rest of this section was
written and are **exposed**; their outcomes are at the bottom. Both were picked because they had
new-geometry support and were assumed to be near-compliant. That held for the reprojector, which
postdates the standard, and did not for Dissolver, whose action long predates it — only its
geometry port is recent. Worth remembering when guessing which of the remaining 8 are cheap.

### What "audited" now means — read §"How to use" and §8 first

The standard was materially rescoped on 2026-08-21 (see its Changelog). The verify-against-
implementation duty used to be worded as a precondition for *editing* a title or description,
which exempted anything that already read well. It now attaches to the action itself, and §8
gained an `impl:` line — the one checklist line that cannot be answered from `actions.json`.

This matters for planning: **a schema-level scan cannot triage this work.** In Batch 1 the one
action a mechanical scan marked `OK` (`Attribute Table Extractor`) turned out to have an
entirely undocumented configuration surface and a parameter name that actively misled. Any
estimate of "these just need superficial fixes" is unearned until the code is read.

---

### Pending audit — 3 actions, with preliminary findings

Findings below came from a schema scan plus partial code reading. **They are leads, not verdicts** —
none has had the full `impl:` trace except where stated. Grouped as they were batched; the
grouping is a suggestion, not a constraint.

#### Newly eligible — its port landed (0 remaining)

**`Bufferer`'s port also landed (#2370, 2026-08-25) and it is NOT in this list**, because the
two cases differ and the difference is the whole point of §7.2's rule. An action never reviewed
lands in this list; Bufferer *was* reviewed, in the Geometry A batch (#2317), so its port landing
handed it to a decision instead — taken in #2422, and recorded under the bucket table. Do not
assume a port landing means "needs an audit"; check the review state first.

Note which way that test cuts: a spot-check is not a review. `Area Calculator` had one line
verified in the re-verification pass below, which is why its port landing put it in this list
rather than in Bufferer's — the audit it then owed is the addendum at the bottom of this file.

`Elevation Extractor`, `Area Calculator`, `Spatial Filter` and `Extruder` were all in this list
and are now audited and exposed; `HTTP Caller` left it on its own PR track. See their addenda below. This
sub-list is now empty — the next action to join it will be whichever geometry port merges next.

`CityGML Writer`, `CZML Reader` and `CZML Writer` never appeared in this list even though they
belonged in it: their ports (#2355, #2468, #2444) merged without recording the move, so they were
found by going back through the merged ports rather than by reading this file. That is the failure
§7.2 describes, and with `Elevation Extractor` and `Extruder` before them it has now happened to
five actions across five port PRs. When checking what is pending, read the merged geometry ports
as well as this list.

#### Group E — Root-level `oneOf` restructuring (2 remaining, plus 1 already-audited)

`Feature Writer` and `Geometry Filter` have been audited and exposed — outcome in the addendum
at the bottom of this file. That PR also fixed the i18n tooling, which changes what the
remaining two owe: see cross-cutting finding 9.

```
Feature Reader · JSON Fragmenter
  params:  The whole parameter block is a root-level `oneOf`, which §3.4 prohibits because
             apply_parameter_i18n cannot reach the variants — its definitions traversal is
             scoped inside `definitions`, so a root `oneOf` is never visited. The block's own
             title/description DO translate via the "" key, so the action looks localised
             while the mode labels the user picks between stay English permanently.
  fix:     Restructuring, not re-wording (§3.4 names the idiom: a #[serde(tag = "type")] enum
             as a property VALUE, not as the whole block). As of 2026-09-11 that idiom
             genuinely translates; before then it did not (cross-cutting finding 9).
  note:    JSON Fragmenter also carries the §4.3 missing-attribute defect — cross-cutting
             finding 1, asserted as intended by test_missing_attribute_rejected.

XML Fragmenter  — ALREADY AUDITED, still non-compliant
  params:  Same root-level `oneOf`. It was audited and its oneOf was deliberately extended
             before §3.4 existed. Owed a re-check per the Changelog rule, not a new finding.
  RESOLVED 2026-11-27: restructured to a flat struct with a `source` unit enum, without
             a schema break — the stored parameters keep the same shape.
```

This group is schema-breaking by nature and wants its own PR.

#### Group F — Known-heavy (1)

`HTTP Caller` was audited and **exposed** on its own PR track (2026-08-27): egress control
added (scheme restriction; private, loopback and link-local blocking at the URL, DNS and
redirect level; `FLOW_RUNTIME_HTTP_ALLOW_PRIVATE_NETWORK` opt-out for self-hosters), surface
trimmed under the amended §3.5 (observability and WebDAV verbs removed, fixed response
attribute names), response file writes sandboxed, and the correctness defects from the
scoping pass fixed.

```
Attribute Duplicate Filter
  desc:    "Remove Duplicate Features Based on Attribute Values" — Title Case, no period.
             Param block has no root description.
  bug:     Known key-collision defect, plus keep-first semantics to settle and a `duplicate`
             port to consider. Adding that port is a data-loss change (§4.3).
```

---

### Cross-cutting findings — read these before planning any batch

**1. The §4.3 missing-attribute defect is systemic, not isolated.** The standard's §4.3 was
corrected on 2026-08-20: a missing attribute is normally a no-op that must pass through, not a
failure. Confirmed instances so far:

- `Date Time Converter` — **fixed** in this PR.
- `Attribute File Path Info Extractor` — moot, retired.
- `JSON Fragmenter` — **not fixed.** Routes a missing attribute to `rejected`, and this is
  asserted as intended in a test named `test_missing_attribute_rejected`. It sits in Group E.
- `Line On Line Overlayer` — **fixed** in the overlay batch, and it was the worst form of the
  defect: a grouping attribute absent from a source line did not route the feature anywhere, it
  returned `Err` from `finish` and **failed the whole run**. `process` had already grouped that
  same feature without the attribute, so the two halves disagreed.

Three instances across three different batches means the remaining 22 should be assumed to
contain more. The reliable tell is a `rejected`/`failed` branch guarded by an attribute lookup
returning `None`. Note that fixing it is a routing change: those ports are unwired in most
workflows, so features currently vanishing there will start flowing onward.

**2. §6 tag debt in the already-audited set.** §6 was rewritten on 2026-08-21 (tags cut *across*
categories; zero tags is now explicitly valid). Consequences not yet applied:

- Genuine omissions, proven by a tagged sibling doing the same work: `Two Dimension Forcer`
  has no tags while `Three Dimension Forcer` has `3d`; `Feature Filter` has none while every
  other `Filter` action is tagged and `Input Router`/`Output Router` both carry `routing`.
- Category-restating tags, now findings under the new wording: `Directory Decompressor` and
  `File Property Extractor` both carry `file` while sitting in category `File`.
- Correctly zero, needing no change: `Noop Processor`, `Noop Sink`.
- Undecided, and deliberately not guessed: `Attribute Manager`, `Attribute Flattener`,
  `Bulk Attribute Renamer`, `Feature Joiner`, `Feature Merger`, `Feature Sorter`,
  `Geometry Extractor`, `Geometry Remover`, `Geometry Splitter`, `Bounds Extractor`. Each needs
  the code read to judge whether an orthogonal axis exists.

**3. Open question — `Feature` versus `Input` for mid-flow readers.** DEFERRED, deliberately
(2026-08-21, Batch 7). Trigger to reopen: a decision on whether §5's `Feature` row keeps "and
CityGML reading". Until then new actions of this shape stay `Feature`, which is what §5 says
today — `Feature CityGML 3 Reader` and `Feature GeoJSON Writer` were both audited under that
reading and left as `Feature`. Deciding it inside a batch would half-apply it, because it also
covers `Feature CityGML Reader`, `Feature CityGML 2 Reader`, `Feature Reader` and
`Feature Writer`, which no single batch owns. Unresolved, and it
implicates a merged change. `Feature CityGML Reader`, `Feature CityGML 2 Reader`,
`Feature CityGML 3 Reader` and `Feature Reader` are all **processors** (features in, features
out) that read a path taken from the incoming feature. They are not graph sources. §5 assigns
"CityGML reading" to `Feature`, yet the first two are categorised `Input`:

| Action | Category today | Set by |
|---|---|---|
| Feature CityGML Reader | `Input` | #2114, which predates the standard |
| Feature CityGML 2 Reader | `Input` | #2365 — changed to match the sibling, not to match §5 |
| Feature CityGML 3 Reader | `Feature` | original |
| Feature Reader | `Feature` | original |

The #2365 change was made for the wrong reason: matching a sibling rather than checking §5,
which points the other way. Both directions are defensible — `Feature` follows §5 as written and
reflects what these actions are; `Input` follows where a user looks for "the thing that reads
CityGML" and would mean §5's `Feature` row should drop "and CityGML reading". Needs a decision,
not a unilateral fix. Same class: `Feature Writer` / `Feature GeoJSON Writer` are processors
categorised `Feature` while every true sink uses `Output`.

**4. Off-taxonomy categories on hidden actions.** `OBJ Writer` has `['File','3D']` and
`Python Script Processor` has `['Script','Python']`. Neither is in the §5 taxonomy nor the UI's
category filter, so both would land in a phantom palette group if exposed. Fix before exposing,
not after.

**5. Vendor-name leak still shipping.** `neighbor_finder.rs:143` names a commercial product in a
`///` doc comment, which compiles into `actions.json` (§2). `center_point_replacer.rs:152`
emits an output attribute named `fme_rejection_code`, referenced by 3 tests — that one is a
schema-visible rename. Both actions are currently hidden (neither runs), so this is not live
user-facing text today, but it must be fixed before either is re-exposed.

**9. The prescribed fix for a root-level `oneOf` did not work, and 13 actions were affected.**
FIXED 2026-09-11, in the Feature Writer / Geometry Filter PR. §3.4 told authors to move a mode
enum into `definitions` as a tagged enum used as a property value, and said the variants would
then translate. They did not. Both halves of the i18n pass — `collect_enum_definitions` when
scaffolding and `apply_parameter_i18n` when applying — identified a variant by a **top-level
`enum` key** on the variant object, which `schemars` emits only for a variant carrying no
fields. So a variant with sub-parameters, which is the only reason to use the idiom at all, was
invisible to both.

The tell that this went unnoticed for so long: the *fix* and the *defect* look identical from
the schema. `Coordinate Frame Reprojector` was restructured into this shape during its own audit
and recorded as resolved, while its `crs` variant and all three `BasePoint` variants shipped
untranslated — `BasePoint` had no entry in `ja.json` at all. Nothing failed; the keys simply
never existed.

`enum_variant_key` now recognises all three shapes `schemars` produces (field-less, internally
tagged, externally tagged), and `PropertyI18n` gained a nested `properties` map so a variant's
own fields translate rather than only its label. Re-scaffolding surfaced **88 previously
unreachable strings across 13 actions**:

| Action | New keys | Exposed today |
|---|---|---|
| HTTP Caller | 34 | yes |
| Rotator 3D | 12 | no |
| Coordinate Frame Reprojector | 6 | yes |
| Null Attribute Mapper | 7 | yes |
| Coordinate Extractor | 7 | no |
| Footprint Replacer | 5 | yes |
| Feature Writer | 4 | yes (this PR) |
| Geometry Filter | 3 | yes (this PR) |
| CSV Reader · CSV Writer · Date Time Converter · Geometry Validator · Image Rasterizer | 2 each | mostly yes |

The keys are seeded with English, which is what they effectively were before. **Only Feature
Writer's and Geometry Filter's were translated in that PR.** The other 86 strings are owed a
Japanese pass — `HTTP Caller` first, since it is exposed and has by far the most.

**Trigger:** none pending; this is ready for whoever takes the next i18n pass.

**10. No action denies unknown parameter keys, so a mistyped or leftover key is silently
ignored.** `deny_unknown_fields` appears nowhere in the workspace. A `with:` block naming a
parameter the struct does not have parses cleanly and the value is dropped, so a typo and a
stale key from a schema change both look like working configuration. Found while migrating
`Feature Writer`, where a `converter` left at its old top-level position after the parameter
block was restructured is accepted and ignored rather than reported — the one failure mode a
shape change most needs to be loud about. Pinned by a test
(`a_converter_left_at_the_old_position_is_silently_ignored`) so the behaviour is at least
recorded.

Deliberately NOT fixed for `Feature Writer` alone: turning it on for one action out of ~100 is
the lone-correct-reader problem from finding 7, and it is a behaviour change that could fail
workflows nobody in this repo can see. It wants a workspace-wide decision, and it pairs
naturally with the CI ratchets below.

**Trigger:** a decision on whether unknown parameter keys should be an error, a warning, or
stay silent.

**6. Proposed CI ratchets, none implemented.** All are cheap and deterministic:
- Fail when a parameter leaf in `actions.json` declares neither `type` nor `enum` nor `const`.
  Such a leaf has no widget for the UI to render. Would have caught the two `serde_json::Value`
  parameters described in the addendum below, which shipped past two separate audit passes.
- Fail when a `baseActions` key does not exist in `actions.json`, or names a `builtin: false`
  action. Nothing guards this today; the 105 names were verified by hand.
- Fail when a parameter in `actions.json` lacks a `description`. Would have caught all four
  dead GeoPackage Reader parameters in 2025. Start description-only — a `title` rule needs the
  Group B/C/D cleanup above to land first.
- Fail when an action runs in the shipped build (§7.1) but appears in neither `baseActions` nor
  this file's pending-audit list. That is the §7.2 bucket drift a merged geometry port creates,
  and it is the one of the three that needs a machine-readable pending list before it can be
  written — the list here is prose. Until then the rule is a human step, stated in §7.2.

**7. The readers' file path renders last, on 6 of 9.** `schemars` appends `#[serde(flatten)]`
properties *after* the struct's own, so a reader that flattens `FileReaderCommonParam` first and
declares format options after it emits `dataset`/`inline` at the END of the schema. §3.5 wants
required and commonly-adjusted parameters first, and the file path is the one parameter every
reader needs. Confirmed order today:

| Reader | Schema order |
|---|---|
| Shapefile Reader | `encoding, force2D, allowEmptyPath, dataset, inline` |
| CZML Reader | `force2D, skipDocumentPacket, timeSampling, dataset, inline` |
| GeoPackage Reader | `readMode, layerName, force2D, dataset, inline` |
| OBJ Reader | `parseMaterials, materialFile, triangulate, mergeGroups, includeTexcoords, dataset, inline` |
| glTF Reader | `mergeMeshes, includeNodes, featureClassAttribute, featureGranularity, dataset, inline` |
| CSV Reader | `format, encoding, dataset, inline, offset, headerRows, geometry` |

`CityGML Reader`, `GeoJSON Reader` and `JSON Reader` are correct only incidentally — they
declare nothing but flattened params, so there is nothing for schemars to put in front.

**Fix:** declare `dataset`/`inline` on each reader's own param struct instead of flattening, and
build `FileReaderCommonParam` in `build`. Deliberately NOT fixed for `Shapefile Reader` alone —
a lone correct reader is worse than six consistent ones, and §6's "check the siblings" reasoning
applies to ordering too. **Trigger:** a PR that takes all six together.

**8. `inline` cannot work on any binary-format reader.** `FileReaderCommonParam::compile`
evaluates `inline` to a `String` and wraps it with `Bytes::from`, so the parameter can only ever
carry UTF-8 text. `Shapefile Reader` rejects anything that is not a ZIP archive
(`archive::is_zip`, then `ShapefileError::DirectBytesNotSupported`), so no value a user can write
will read. The same reasoning covers `GeoPackage Reader` (SQLite), `glTF Reader` (`.glb`) and
`OBJ Reader`'s material sidecars. This is the §"How to use" dead-parameter class: the UI offers a
control the code cannot honour.

**Fix:** drop `inline` from the readers whose formats are binary, which means splitting
`FileReaderCommonParam` into a text-capable and a path-only form. Same trigger as finding 7 and
best done in the same PR, since both change the same structs.

---

### Deferred: Shapefile Writer output naming (its own PR — Kyle, 2026-08-25)

```
Shapefile Writer
  impl:    `output` does not name the output file. It is `create_dir_all`'d as a DIRECTORY
             (pipeline.rs:43-47) and each file set inside it is named after the `groupBy` key
             (`key.to_string()`, pipeline.rs:69). With no `groupBy` the key is
             `AttributeValue::Null`, whose `Display` is the literal `"null"`
             (common/src/attribute.rs:247). So `output: roads.shp` writes a directory named
             `roads.shp` containing `null.shp`, `null.shx`, `null.dbf` and `null.cpg`, and there
             is no way to name the file at all without grouping. All five PLATEAU4 08-dem nodes
             pass a `.shp` filename and get exactly this.
  scope:   NOT a port regression — legacy `shapefile/pipeline.rs:72-73` is identical, so this
             predates new-geometry. The port carried it forward faithfully.
  tests:   The new-geometry writer has NO workflow coverage. All eight `08-dem` test cases are
             `"skipNewGeometry": true`, so nothing has run this path end-to-end. Any fix must
             land that coverage with it, or it is unverified twice over.
  fix:     Give the writer a real naming scheme — `output`'s stem names the file set, `groupBy`
             appends a suffix — and migrate the 08-dem fixtures. Behaviour-changing and
             user-visible, so it wants its own PR with the fixtures regenerated deliberately.
  interim: This PR documents what the code does today rather than what the parameter name
             suggests, so the surface stops lying while the fix is pending. Re-word both
             `output` and `groupBy` again when the scheme changes.
  desc:    Also undocumented, and left so: the writer silently drops point clouds, CSG trees,
             all but the first kind of a mixed collection, and array/map/byte attribute values,
             each with a warning (see `shapefile_next.rs`'s module doc). Worth surfacing once
             the naming is settled, since both touch the same text.
```

**Trigger:** none pending — this is ready to start whenever it is picked up.

---

### Batch 1 outcome — the only batch completed under the revised standard

Audited and **kept exposed**:

- `Attribute Range Mapper` — well designed; changes were documentation only. Now documents the
  `to == from` exact-match branch, the string/bool coercion, and that `defaultValue` also
  applies when the attribute is absent or non-numeric. Gained the `mapping` tag its three
  siblings carry.
- `Date Time Converter` — well designed. Gained 4 parameter titles, 12 enum variant titles and a
  root description; enum values corrected from `unix_s`/`unix_ms` to `unixS`/`unixMs` (§3.4);
  §4.3 fixed so a feature lacking the attribute passes through on `features`. That fix also
  required correcting `infer_output_schema`, which promised the output attribute was `always`
  present on `features` — now `maybe`. Regression test
  `missing_attribute_passes_through_on_features` added; this behaviour had no coverage.
- `Attribute Table Extractor` — sound concept, and the only one of the five with real production
  use (PLATEAU6 01-bldg). `inline` is now typed, so `ExtractRule` finally generates into the
  schema with titles and `required`. `jsonPath`/`attribute` renamed to
  `sourcePath`/`destinationPath`: the old name promised JSONPath but the implementation is a
  space-separated key chain, so `$.a.b` failed silently. Renaming rather than implementing
  JSONPath was deliberate — the destination path needs *write* semantics, which JSONPath has
  none of; `$` appears as a literal key in real CityGML tables; multi-match semantics would
  have to be invented; and feature attributes are an `IndexMap`, so JSONPath would mean
  serialising every feature per rule. Space separation is correct here because the keys are XML
  QNames, which cannot contain whitespace but do contain colons. All 106 rules in the PLATEAU6
  config migrated.

**Retired, not audited:**

- `Attribute File Path Info Extractor` — an exact duplicate of `File Property Extractor`: same
  five output attributes (`fileType`, `fileSize`, `fileAtime`, `fileMtime`, `fileCtime`), same
  `"File"`/`"Directory"` values, same single path-attribute parameter. `File Property Extractor`
  is the better one — documented description covering all five outputs and the recursive
  directory-size behaviour, plus tags. Zero usage anywhere made retiring free. It also had
  inverted §4.3 ports (absent attribute → `rejected`; nonexistent path → silent pass-through)
  and five entirely undocumented output attributes, none of which now need fixing.
- `Attribute Bulk Array Joiner` — needs a scope decision before it is worth documenting. Joins
  every array attribute with a hard-coded `,` (no separator parameter, while `List Concatenator`
  has one); `ignoreAttributes` is opt-out only, so joining one attribute means enumerating every
  other array attribute on the feature; `_ => {}` silently drops non-scalar elements, so an
  array of two maps becomes `""`; and a single-element array containing a map is *unwrapped*
  rather than joined, making it two operations under one name. The `FlattenerFactory` error
  variant it still uses suggests it was built as an `Attribute Flattener` sibling for collapsing
  CityGML multi-valued attributes before writing to a flat format. If that is the intent, it
  should say so and probably be named for it. Zero usage anywhere.

---

### Addendum — the untyped value parameters, a re-check finding

Reported by Kyle 2026-08-27 against `Attribute Range Mapper`, which **this audit had already
passed** (Batch 1, #2394, recorded as "changes were documentation only"). A schema sweep of all
166 actions found the defect in exactly two, both exposed, both previously audited:

```
Attribute Range Mapper · Null Attribute Mapper
  schema:  Four parameters were `serde_json::Value`, whose honest schema is "any JSON value" —
             so schemars emitted a leaf with a title and description and NO type, and the UI has
             no widget to render it. `rangeTable[].outputValue` and `mappings[].replacement` are
             REQUIRED, so those were unfillable required fields.
  why it was missed:  §8's `impl:` line makes you trace the code, and the code was fine — the
             field really did accept any JSON type and the conversion really worked. The text was
             accurate too. The defect existed only in the SHAPE OF THE GENERATED SCHEMA as a UI
             consumes it, which no checklist line looks at. Careful descriptions were written
             over a field that could not be filled in. Hence the new CI ratchet above.
  fix:     Closed types, but a DIFFERENT shape per action, because their choice spaces differ.
             `MappedValue` (Attribute Range Mapper) is an **untagged** enum, so it generates
             `anyOf` of three typed, titled scalar branches — the UI gets a labelled selector and
             real widgets, and the YAML stays terse: `outputValue: "#f7f5a9"` is unchanged, so the
             existing fixture needed no migration. `NullReplacement` (Null Attribute Mapper) is a
             **tagged** enum, because it must offer `Remove` alongside the three value types.
  fix:     An untagged `NullReplacement` with a unit `Remove` variant — which serde represents as
             `null` — was considered and REJECTED: the UI's `simplifyAnyOf`
             (`patchSchemaTypes.ts`) strips `type: "null"` branches out of an `anyOf`, so the
             Remove option would be unreachable in the editor. Worth remembering before reaching
             for null-as-a-value anywhere in a parameter schema.
  impl:    `Option<Value>` carried OPPOSITE meanings for `None` in Null Attribute Mapper —
             on a mapping it REMOVED the attribute, on `defaultReplacement` it left the attribute
             UNCHANGED. Same type, inverted semantics, both invisible in the schema. `replacement`
             is now required, so deleting an attribute is stated (`{type: remove}`) rather than
             implied by omitting a field. `defaultReplacement` stays optional, where omitting it
             means "leave unchanged" as before.
  impl:    Closing the type deleted three near-identical `serde_json::from_value` blocks whose
             `warn!` fallbacks silently dropped the output attribute. Those runtime failure paths
             existed only because the type was open.
  tests:   Range Mapper's tests called a helper that REIMPLEMENTED the classification rather
             than the processor's own code, and the copy had already DRIFTED — it omitted the
             boolean coercion that `process` performs, so the documented "booleans count as 1 and
             0" behaviour was never exercised. The logic is now one `mapped_value` method that
             both `process` and the tests call, and the boolean case has a test.
  prior art: Checked the 26 reference workspaces behind the PLATEAU conversions. The equivalent
             null-mapping component is used 6 times (5 in QC02 Building, 1 in Viz01 Building), so
             that operation is real; the range-mapping equivalent is used nowhere, even there.
             Neither of ours is used in any of our workflows, so the renames carry no migration
             cost. The reference product's own parameter widget design could not be read: the
             extracted workspace JSON truncates each component's embedded parameter payload, and
             the help-text tooling covers only user-defined components.
  ⚠️ method: The first "zero usage" sweep was WRONG. It covered `runtime/examples` and `testing/`
             and missed `runtime/tests/fixture/`, where `attribute/range_mapper.yaml` drives a
             depth-to-colour ramp with seven bare-string values. A tagged enum broke it, which is
             what surfaced the untagged option and produced a better design. **Sweep
             `runtime/tests/fixture/` too — three fixture roots, not two.**
```

**⚠️ Systemic i18n gap found while doing this, NOT introduced by it.** A tagged enum with OBJECT
variants — the idiom §3.4 recommends — **cannot be translated at all**. `apply_parameter_i18n`
(`cli/src/utils.rs:157-173`) matches an enum variant by a top-level `enum` key on the variant, but
a tagged object variant nests its tag inside `properties.type`; and its `def_i18n` path only walks
`definitions[X].properties`, which a `oneOf` definition does not have. So both paths skip it and
the variant labels ship English-only, permanently. Confirmed empirically: `Coordinate Frame
Reprojector`'s `BasePoint`, `Coordinate Extractor`'s `CoordinateExtractionMode`, and **five of
HTTP Caller's** (`Authentication`, `RequestBody`, `BinarySource`, `MultipartPart`,
`ResponseHandling`) have no i18n entry of any kind.

This is the same class as §3.4's root-`oneOf` prohibition, one level down, and §3.4 does not
mention it. It is fixable rather than inherent — match the variant on `properties.type.enum[0]`
and walk `definitions[X].oneOf[i].properties` — and wants its own PR, because it changes the i18n
skeleton for every action using the idiom. **Flagged to the HTTP Caller work, whose design leans
on it in five places.** Until it lands, choosing this idiom trades "unrenderable" for
"renderable but English-only", which is the better trade but not a free one.

### Addendum — Coordinate Frame Reprojector and Dissolver, audited and exposed

Both were picked on the hypothesis that new-geometry support implied recent authorship and
therefore near-compliance. Half right: `Coordinate Frame Reprojector` was born 2026-07-23, three
weeks after the standard, and is compliant. `Dissolver` predates the standard by months — only
its geometry port is recent (#2368) — and its metadata was pre-#2240 style.

```
Coordinate Frame Reprojector — kept, one structural fix
  impl:    All three parameters read and applied; no dead surface. Both input ports and both
             output ports emitted. Base-point features are consumed rather than forwarded,
             which is the §4.3 merge/join exemption and is consistent for both the valid and
             invalid cases. Genuinely well-built: PROJ transform cached per worker thread,
             num_threads pinned to 1 only in the mode that correlates two streams.
  params:  §3.2/§3.4 — `epsgCode` was a top-level Option validated at build time, so the
             schema advertised a CRS destination with no code and failed at runtime. Now rides
             inside the `crs` variant of a #[serde(tag = "type")] enum, which is the idiom the
             same file already uses for `basePoint`, so the invalid combination cannot be
             expressed and the runtime check is gone.
  note:    Internally the EPSG code narrows to u16 (the bound reearth-flow-geometry uses)
             while Feature Writer and the CityGML writers use u32. Out-of-range codes now get
             an explicit error rather than a deserialization failure. Worth unifying one day.

Dissolver — kept, documentation was materially wrong
  impl:    All three parameters read and applied; `tolerance` reaches both geometry worlds
             (glue_vertices_closer_than / dissolve_leaves). Ports complete.
  desc:    Was "Dissolve Features by Grouping Attributes" — Title Case imperative, no period,
             and it never said what dissolving does to the geometry. Rewritten.
  desc:    **The input constraints were entirely undocumented.** `accepts()` requires the
             Euclidean2D variant, all leaves sharing one coordinate frame, no leaf carrying an
             elevation, and areal leaves only (Polygon / PolygonMesh / TriangularMesh) — so 3D
             geometry, mixed frames, elevated 2D and line strings are all silently routed to
             `rejected`. Note the frame is per-LEAF, so a CRS-framed 2D geometry is fine; it is
             a MIXTURE of frames that is refused. The substantive finding of the batch: a user
             could wire this up correctly and lose every feature with no indication why. The
             sibling overlayers already carry the guidance sentence; it is now here too.
  prior art: The planar computation is universal — the reference product's equivalent, and
             GEOS/JTS via PostGIS ST_Union ("the result is computed using XY only"), all overlay
             in XY. Refusing 3D input is NOT typical: both accept it and resolve Z by a stated
             policy (the reference product exposes a five-option Z-connection mode; PostGIS
             copies, averages or interpolates). Rejecting areal-only input matches the reference
             product exactly. The mixed-frame check is stricter than either
             and is the one place we are better — both will silently run planar math across
             mismatched coordinate systems. A Z-policy parameter is the natural enhancement here,
             not a defect to fix. The only production user (PLATEAU4 tran) already chains
             Two Dimension Forcer -> Geometry Filter -> Dissolver, so the constraint is
             load-bearing and the added guidance matches what that workflow already does.
  params:  `tolerance`'s default was unstated; it is 0.0, set by an `unwrap_or` carrying a TODO
             that calls it a compatibility choice. Now documented, including that zero can
             leave slivers between edges that nearly meet.
  params:  Variant description leaked the internal `group_by` spelling into user-facing text.
  tags:    Was empty. Now `spatial` (matching Bufferer, Clipper, Grid Divider) and `aggregation`
             (matching the other accumulating processors).
  ports:   `area` → `features` done in a follow-up commit. The cost estimate was wrong twice
             over: 6 edges, not 27 (that count included Area On Area Overlayer's own `area`
             port), and the files under `engine/testing/data/results` that it called committed
             truth fixtures are `.gitignore`d.
```

### Addendum — Batch 7, audited and exposed

Group B. One action turned out to be broken rather than merely undocumented, which is the first
time the audit has found that.

```
Feature Duplicate Filter — REWRITTEN, it could not do what its name promised
  impl:    The dedup key was `HashSet<Feature>`, and `Feature`'s `PartialEq`/`Hash` are its
             `id` alone (feature.rs:69-75, :91-95). Since every feature gets a fresh UUID, it
             could only ever collapse the same feature INSTANCE arriving twice, never a content
             duplicate. Its own test asserted this: two features with identical empty attributes
             and different ids both survived.
  impl:    **It was a no-op in production.** Traced the PLATEAU4 02-bldg graph: the node is
             named `DeduplicateBuildingIds`, has a single input edge from a `Feature Filter`
             that emits each match once, and a single output. No duplicate instance can reach
             it. Its only observable effect was buffering every feature and re-emitting them in
             nondeterministic `HashSet` order. Three workflows use it, all named for
             deduplicating building ids.
  fix:     Compares content, with an optional `filterBy` naming the attributes to compare —
             the same parameter the sibling Attribute Duplicate Filter takes, so the pair now
             agrees. Absent `filterBy` compares every attribute and the geometry.
  fix:     Streams instead of accumulating: a feature leaves as it arrives, so input order is
             preserved, only the comparison keys are held, and the missing `is_accumulating`
             declaration (which the sibling has and this did not) stops mattering.
  ports:   Gained `duplicate`. Safe to add here rather than a data-loss change: before the fix
             nothing was ever discarded, and after it the discarded features would have been
             dropped anyway, so an unwired port preserves the outcome either way.
  note:    The key is a serialization of the values, not a join. The sibling joins on "," and
             so lets `{a: "1", b: "2"}` collide with `{a: "1,2"}`, and drops absent attributes
             via `flat_map`; both are covered by regression tests here. **The sibling still has
             both defects — it is in Group F.**

List Concatenator · List Indexer — kept, metadata plus two accuracy fixes
  impl:    Both clean, and both handle §4.3 correctly already: a missing attribute, a
             non-array, and an out-of-range index all pass through unchanged.
  desc:    List Indexer claimed the copied attributes "become the main attributes of a
             feature". They are merged in — existing attributes survive and only same-named
             ones are overwritten. List Concatenator never mentioned that elements which are
             not key-value pairs, or which lack the attribute, are silently skipped, so a
             five-element list can yield three joined values with no indication.
  params:   All eight parameters lacked a `title` (§3.3). Renamed for §3.1 and to make the two
             siblings agree: `listAttribute`→`list`, `listIndexToCopy`→`index`,
             `separateCharacter`→`separator` (now optional, defaulting to ","),
             `outputAttributeName`→`outputAttribute`, `attribute`→`elementAttribute`.
             ⚠️ `listAttribute` is ALSO a parameter of PLATEAU4/6.SolidIntersectionTestPairCreator
             and `listAttributeName` belongs to CSG Builder, so the fixture sweep had to be
             scoped to each action's own `with:` block. A blanket replace corrupts three other
             actions.
  cat:     `Feature` → `Attribute`. Both read an attribute and write attributes, which is what
             §5 assigns to `Attribute`; List Indexer is Attribute Flattener's operation
             restricted to one index. The `list` tag now joins them to List Exploder, which is
             `Transform` — exactly the cross-category linking §6 exists for.

Feature CityGML 3 Reader — kept, tags and text
  impl:    All six parameters traced through to `build_features`. Clean.
  desc:    No terminating period, and it never said that the attributes of the feature naming a
             file are carried onto the features parsed from it — that was a code comment only.
  tags:    Had NONE, while both sibling readers carry `citygml` and `3d`. Now matches them.
  params:  Block had no root description (§3.3).

Feature GeoJSON Writer — kept, one substantive documentation fix
  impl:    Well built; the sandbox gate is applied at flush time.
  desc:    It emits ONE FEATURE PER FILE WRITTEN, carrying that file's path — not the features
             it received. Nothing said so, so anyone wiring `features` onward got something
             other than what they sent. Same class as Dissolver's undocumented constraints.
  params:  Block title was "FeatureGeoJsonWriter Parameters" — the struct name, leaked.
  i18n:    It had NO translated description in any of the four languages; the key was absent
             rather than stale. Added.
```

**i18n note carried forward.** The es/ja/zh descriptions of `Feature Duplicate Filter`,
`List Indexer` and `List Concatenator` all described behaviour that was wrong or is now wrong
("removes duplicate features", "become the main attributes"). That is the second batch running
in which the translated text was less accurate than the English. Also found while here, and NOT
fixed because it is out of scope: `Coordinate Frame Reprojector` — audited and exposed in
#2394 — has no `description` key in any i18n file, so it ships untranslated in all four
languages. Same for `PLATEAU6.MissingAttributeDetector` and `PLATEAU6.ObjectListExtractor`.

### Addendum — Batch 5, audited and exposed

Group A plus `Boundary Extractor`, which had never appeared in any audit batch. The headline: three
of the five already carried standard-compliant metadata, because their new-geometry ports were done
to the standard. The defects left were in what the good prose did not say, and in the translations.

```
Offsetter — kept, OK
  impl:    All three offsets read and applied via `delta()`; the documented default of zero
             matches `unwrap_or(0.0)`; the per-axis units are right. No changes. The one
             judgement call was `coordinate-system`, which sits with the reprojector family
             though Offsetter does not change the CRS — kept, because shifting coordinates is
             what a user would look for under that tag from outside `Geometry`.

Boundary Extractor — kept, note deleted
  impl:    Clean. The 27-line AUDIT NOTE left by Geometry A is gone: `no-boundary` + `rejected`
             fixed the silent data loss it suspected, `keepEmptyBoundaries` and `exteriorOnly`
             are out of the shipped schema, and the description was rewritten — all four of its
             leads resolved by the port (#2369). Its closing paragraph also asserted that ports
             "cannot vary by parameter", which was disproved on 2026-08-20 (`builder_dag.rs`
             derives ports from `with` at runtime), so the note was propagating a false
             constraint as well as a stale one.
  params:  The legacy params survive but `parameter_schema` is `None` under new-geometry, so
             the shipped schema is honest. A migration artifact; left per §"How to use".
  desc:    ja carried a trailing 。 the other four omit.

Geometry Coercer — kept, text only
  impl:    `targetType` required and applied, all three variants traced, §4.3 correct — a
             geometry the target does not apply to passes through on `features`.
  desc:    No terminating period, and "Coerces AND CONVERTS ... to specified target geometry
             types" was a redundant doublet that restated the parameter.
  params:  The block description restated the action name (§3.3).

Hole Counter — kept, undocumented behaviour change
  impl:    Clean. No `infer_output_schema`, so no repeat of the Batch 1 contradiction.
  desc:    Beyond the §2 style hit, it was wrong twice: the action is not limited to polygons,
             and in the shipped build it now ALWAYS writes the attribute — a point, or a
             feature with no geometry, records 0 where the legacy build passed it through
             untouched. Nothing documented that. Kept as correct (0 is a real answer for a
             counter, and it makes the output attribute unconditional) and now stated.
  tags:    Zero, and correct: Vertex Counter, Area Calculator, Bounds Extractor and Coordinate
             Extractor are all untagged siblings doing the same kind of work.
  note:    The commercial-product name in the test doc comment was reworded. It did not reach
             actions.json, but the repo is public and the rule covers comments.

Hole Extractor — kept, name confirmed, port renamed
  desc:    Understated the action: the exterior ring ALWAYS leaves too, so this is a ring
             split, not a hole extraction. A face with no holes still emits its exterior.
  desc:    **es, ja and zh all claimed it adds holes AS ATTRIBUTES.** It emits them as
             features on ports and never wrote an attribute. The English was merely vague, so
             this was introduced in translation — most likely by copying Hole Counter's
             phrasing. Corrected in all four languages.
  ports:   `outershell` → `exterior`, NOT the `outer-shell` this file previously proposed.
             OGC SFA reserves "shell" for solids, and the suite already uses it that way in
             Boundary Extractor ("the bounding shells of a volume") and Geometry Validator
             (`shellOrientation`). `outershell` was the only use of the word for a polygon
             ring. `exterior` is the spec term and pairs with `hole`. Blast radius was 11
             `fromPort:` edges in workflow YAML and zero truth fixtures.
  name:     A rename to `Ring Extractor` was proposed and REJECTED on prior art. "Ring
             extractor" is not an established term in PostGIS, GDAL/OGR, GEOS, JTS, shapely or
             QGIS; "hole" is the established user-facing term while "interior ring" is the API
             term, and PostGIS deliberately glosses both ("the Nth interior ring (hole)").
             The description now uses that gloss. Do not reopen.
  params:  Zero parameters, confirmed as genuine minimalism — which parts you want is answered
             by which of `exterior` / `hole` you wire.
  impl:    §4.3 correct, and better than the prior art: a multi-part geometry rejects only the
             members that bound no area rather than discarding the areas beside them.
             ST_DumpRings hard-errors on any non-polygon input, and no library recurses into
             multi-part geometry this way.
```

**One methodological trap worth recording.** `cargo check -p reearth-flow-action-processor` and
`cargo test -p reearth-flow-action-processor` do **not** compile new-geometry code. That crate's
own `default = []`, and `coordinate_frame_reprojector` is a `#[cfg(feature = "new-geometry")]`
module, so per-crate commands silently skip it — a per-crate check passed while four of its tests
were broken by the parameter restructure. `cargo make test-rs` catches it because `--workspace`
lets cli/worker (both `default = ["new-geometry"]`) unify the feature on. **Verify new-geometry
actions with the workspace command, never with `-p`.**

---

### Addendum — Batch 6, the overlay/CSG/Excel batch, audited and exposed

All five kept and exposed. The batch's lesson is the inverse of Batch 5's: these five predate the
standard by a wide margin, and every one of them had a user-facing property the code contradicted.
Four of the five defects below are invisible to a schema scan, and two were only findable by
reading what a *fixture* asked for and comparing it against the parameter struct.

```
Area On Area Overlayer — kept, `tolerance` did not do what it said
  impl:    All five parameters read and applied. Both data ports emitted, and `rejected` covers
             every intake refusal. `tolerance`, however, was **never a snapping distance**: the
             only thing the code did with it was `min_area = tolerance * tolerance`, a threshold
             below which an intersection piece was discarded. The description promised vertex
             equality and delivered sliver filtering.
  prior art: Unanimous, and against us. The reference product's own transformer defines Tolerance
             as "the minimum distance between geometries in 2D before they are considered equal";
             JTS/GEOS OverlayNG makes it a snapping distance (SnappingNoder, snap-rounding) and
             documents sliver removal as a *consequence* of snapping; and the desktop GIS suite
             users arrive from defines its cluster tolerance the same way, as the minimum distance
             between coordinates before they count as equal, with its clustering pass performing
             the sliver removal. None of the three exposes an area threshold inside the overlay;
             area-based sliver removal lives in separate cleanup tools. So the fix was to
             implement the documented behaviour, not to redescribe the code.
  impl:    `tolerance` now snaps. `overlay::snap_areal_operands_2d` is new: it snaps every operand
             of a group in ONE pass and hands each back dissolved. That is the whole point of the
             signature — `snap_shapes` picks its anchors per call, so snapping pairwise as each
             pair is compared would put the boundary three neighbours share in three places and
             the pieces cut from either side would stop meeting. The sub-tolerance area filter is
             kept as a secondary guard, and because the legacy world's overlay has no snapping
             to drive, `snap_group` is a no-op there. That scopes the SNAPPING to new geometry
             only; the port rename, the parameter spellings and the overlap-count default below
             change both worlds.
  ports:   `area` → `overlaps`. 23 edges across 15 files, every one verified to originate from an
             Area On Area Overlayer node before rewriting. `remnants` already named its
             counterpart honestly; `area` named a geometry type rather than a role.
  params:  `accumulationMode` → `attributeAccumulation` with `useOneFeature`/`dropAttributes`,
             matching Dissolver's audited spelling. Note the semantics genuinely differ from
             Dissolver's: `dropAttributes` here drops the grouping attributes too, so the
             variant description had to say something different rather than be copied.
  params:  `generateList` → `listAttribute`. The name read as a boolean and the value was a name.
  params:  `outputAttribute` retitled "Overlap Count Attribute" and given the default
             `overlayCount` it shares with its sibling. Previously omitting it wrote no count.
  tags:    Was empty. Now `spatial` + `aggregation`, matching Dissolver.

Line On Line Overlayer — kept, three separate properties were false or missing
  desc:    Claimed each intersection point carries "the merged attributes of the lines that meet
             there". It does not: a point feature carries only the grouping attributes, copied
             from an arbitrary member of the group (the last one received). It is the *line*
             output that carries the merged attributes. Rewritten to describe both outputs.
  impl:    The overlap count was written to a **hard-coded `overlayCount`**, undocumented, with
             no parameter to change it — while 11 of the 15 fixture nodes pass an
             `outputAttribute` that the parameter struct does not declare and serde silently
             discards. Someone expected the sibling's parameter and got no error. Now declared,
             defaulting to `overlayCount` so the four workflows that read it still work.
  ports:   §4.3, and the worst instance found so far: a grouping attribute missing from a source
             line returned `Err` from `finish` and failed the entire run. `process` had already
             admitted that same feature to a group without the attribute, so the two halves of
             the action disagreed about whether the absence was survivable. Now carried forward
             as absent.
  params:  `groupBy` and `tolerance` had no title and no description at all. `tolerance` is the
             load-bearing parameter — it decides which crossings split a line, which crossings
             are one crossing, and which segments coincide, and at zero the action splits
             nothing — and it shipped as a bare camelCase key.
  params:  `overlaidListsAttrName` → `listAttribute` (§3.1 bans `attr`), and the list is now
             opt-in rather than always written under a default name. The two workflows that read
             `overlaidLists` name it explicitly.
  ports:   `point` / `line` KEPT. They look off-vocabulary but they match the prior art exactly,
             and the action genuinely has two semantically distinct outputs (§4.3).
  tags:    Was empty. Now `spatial` + `aggregation`.

CSG Builder — kept, the description misnamed the thing it builds
  desc:    Said "**Consecutive** Solid Geometry" — it is Constructive, which its own sibling
             spells correctly. Also four sentences (§2 allows two), and "it detects union,
             intersection, difference" describes a choice the action does not make: it emits all
             three, unconditionally, on three ports.
  params:  `pairIdAttribute` was schema-optional and the action **rejected every feature without
             it** — a node dropped into a workflow unconfigured sent all its input to `rejected`
             and reported nothing. Now required. Renamed `pairId`: it is an expression, not the
             name of an attribute, and the old name said otherwise.
  params:  `createList` + `listAttributeName` folded into one optional `listAttribute`. The pair
             could express a state that did nothing (`createList: true` with no name silently
             wrote no list), and the description of the second was backwards — "the attribute to
             create the list *from*", when it names the attribute the list is written *to*.
  impl:    Output features carry no attribute from either source unless the list is requested.
             True before and after; it is now in the parameter's description.
  ports:   `left` + `right` inputs and the three operation outputs are all correct and emitted.
  tags:    Was empty. Now `spatial` + `3d`.

CSG Evaluator — kept, one port name and one parameter type
  ports:   `nullport` → `empty`. Unwired everywhere, so the rename cost nothing.
  params:  `tolerance` was a required `Code<FlowExpr>` whose one caller passed the constant
             "0.01", and `build` failed outright when `with` was absent. It is now an optional
             plain number: the kernel already falls back to a small distance at or below zero,
             so "when omitted" had a real answer that the schema was hiding behind a required
             expression.
  impl:    `operation: intersection` appears on all 5 fixture nodes and has never been a
             parameter of this action — serde discarded it silently. Removed from the fixtures.
             It is redundant now that CSG Builder emits one port per operation.
  desc:    Said it "computes the resulting mesh"; it produces a Solid. The input constraints were
             undocumented and they are strict — `evaluate` refuses geographic coordinates
             outright, because it merges vertices within a distance and a degree is not a
             distance, and an open or mis-wound boundary yields an arbitrary volume rather than
             an error. Documented, following the pattern Dissolver established.
  tags:    Was empty. Now `spatial` + `3d`.

Excel Writer — kept, and it had an undocumented feature that did not work
  cat:     `File` → `Output`. It is a genuine sink with no output ports.
  impl:    The real finding: an entire configuration surface driven by companion attributes.
             `<key>.formatting`, `<key>.formula` and `<key>.hyperlink` changed how that column's
             cell was written, and none of it was documented anywhere — not the convention, not
             the semicolon-separated `key,value` formatting grammar, not its PascalCase
             alignment and underline values.
  impl:    Four defects, all in code no test covered:
             1. Applying `.formatting` wrote an empty string with the format into the cell that
                had just been given its value, so **formatting a cell erased its contents**.
             2. Companion attributes were themselves keys of the feature, so they each got their
                own visible column holding the raw directive string.
             3. Numbers were stringified and written as text, so a numeric column arrived in
                Excel as text and could not be summed or sorted. Booleans and composites became
                empty strings.
             4. The header row came from the FIRST feature alone, and any later feature carrying
                a key it lacked returned `Err` and **failed the run**. Optional attributes are
                ordinary, so this was easy to hit.
  scope:   `.formatting` removed rather than fixed (user decision, 2026-08-21). Its grammar has
             nowhere legal to be documented — it is not a parameter, so it gets no title or
             description, and §2 caps the description at two sentences — so fixing it would have
             shipped a feature users cannot learn to use. `.formula` and `.hyperlink` are
             self-describing enough to name in the description, and they stay. Zero usage
             anywhere made the removal free. The other three defects are fixed: header from the
             union of all features, companion keys excluded from the columns, one write per cell,
             and numbers and booleans written in their own type.
  impl:    §7.3 — a 60-line `#[allow(dead_code)] write_map_entry` and a commented-out
             `parse_row_formatting` block both removed, along with the duplicate `ExcelWriterParam`
             that existed only to pass one field between the two files.
  params:  `output` and `sheetName` gained titles; `output`'s per-feature expression evaluation
             (one workbook per distinct path) was undocumented.
  tags:    Was empty. Now `excel`, matching every other audited writer, which all carry their
             format. `excel` is new §6 vocabulary.
```

**Deferred, with triggers.**

- **Line On Line Overlayer's intersection points carry only grouping attributes**, from an
  arbitrary member of the group, where the prior art gives them the attributes of the lines that
  cross there. Doing it properly means tracking, per candidate crossing, which other feature
  produced it, through `polyline_intersections` and `split_polyline` and the point dedup — and
  the legacy world reaches its split through a geometry-crate call that returns no provenance at
  all. Revisit when the legacy overlay path is removed, so it only has to be built once.
- **CSG Builder's `rejected` port mixes two populations**: a feature whose geometry is not a
  solid, and a feature whose partner never arrived. Feature Joiner separates these
  (`unjoined-requestor` / `unjoined-supplier`). Adding an `unpaired` port is a data-loss change
  (§4.3) and wants the same treatment as the Attribute Duplicate Filter `duplicate` port.
  Revisit when that one is decided, so the pair is settled together.
- **The group-key `filter_map` is a family-wide pattern, not a defect of one action.** Both
  overlayers and `Dissolver` build their group key with
  `group_by.iter().filter_map(|a| attributes.get(a))`, so a feature missing one grouping
  attribute produces a *shorter* key and can collide with a feature missing a different one.
  Changing it changes grouping behaviour for all three. Revisit when `Attribute Duplicate
  Filter`'s known key-collision defect is fixed, and fix them with one shared rule.

**Verification note.** `test-qc` ignores every plateau4 quality-check case
(`skipNewGeometry`), so it does not execute any workflow this batch touched. The suite that does
is `cargo test -p workflow-tests -- --test-threads=4`, the legacy world, 185 cases — run before
and after. Leaving `snap_group` a no-op in the legacy build is what makes that run useful: the
snapping is the one change those cases cannot see, so they stay a real regression check on the
rewiring and the parameter renames, which they DO see, rather than a wall of expected diffs.

---

### Addendum — Elevation Extractor and the Shapefile reader/writer, audited and exposed

All three verified **Migrated** in FLOW-DEV-182 before any audit work. `Elevation Extractor` was
exposed; the two Shapefiles already were, so what changed for them is the metadata they had been
exposed with. Every substantive defect was in the accuracy class and none was visible to a schema
scan.

**The batch's lesson: an action that was audited and then RE-IMPLEMENTED carries text describing
code that no longer exists.** `Shapefile Reader`/`Writer` were audited in the old Input/Output
batches, then rewritten from scratch as `shapefile_next` modules for the geometry port (#2361).
The old text came along unchanged. This is a third case beyond Batch 5's "a recent port needs no
metadata work" and Batch 6's "an old action means everything is suspect": **a re-port resets the
audit, and nothing in the process notices.** The tell is a cfg-selected `*_next` sibling module
declared in the parent `file.rs`.

```
Elevation Extractor — kept and newly exposed
  impl:    One parameter, read and applied. Single port, every feature emitted. Clean.
  desc:    Claimed "the elevation of a feature's geometry". `ops::Elevation` returns the z of the
             first vertex in nesting order, which its own module doc says describes the geometry
             as a whole only when the geometry lies at one elevation — on anything else it is one
             arbitrary vertex's z. Rewritten to say first vertex, and to state the pass-through
             for a geometry with no elevation, which had no user-facing mention anywhere.
  i18n:    es AND zh both described different behaviour again ("extracts the first z coordinate
             value of an *entity*"); fr was an English placeholder. Third batch running in which
             the translations carried an error the English did not.

Shapefile Reader — kept, spec-vs-implementation settled on the spec's side
  impl:    All parameters read and applied. `inline` is the exception and is filed as
             cross-cutting finding 8: it evaluates to UTF-8 text and this reader accepts only a
             ZIP archive, so no value a user can write will read.
  desc:    The original named .shp, .dbf and .shx as the archive's required members. The audit
             first "corrected" this to .shp and .dbf, on the grounds that `archive.rs` warns and
             reads shapes in order when the .shx is absent, and `NoCompleteShapefile` requires
             only the two.
  prior art: **That correction was wrong and was reverted in review.** The format defines three
             files — main file, index file, dBASE table — and all three are mandatory, so an
             archive without a .shx is not a valid shapefile even though we read it. Describing
             the two-file case as the requirement presents a spec-invalid archive as normal
             input. The shipped text now states the three the format defines and records the
             missing-index tolerance as a tolerance. **The generalisable rule: where an
             implementation is more permissive than the format it reads, the contract is the
             format's and the leniency is the footnote — do not promote a tolerance to a
             requirement.** Same shape as Batch 6's `tolerance` finding, in the other direction:
             there the code was the defect, here the implementation is fine and only the wording
             over-rotated toward it.
  params:  `force2D` documented only that it drops Z. It also fails the read outright on a
             multipatch, which describes a surface in space and has no 2D form — now stated.
             `allowEmptyPath` was titled "Allow Null Path" and described only the null case while
             `compile` treats an empty string as absent too; retitled and reworded. Its
             `alias = "allowEmptyPath"` duplicated the name `rename_all` already generates and is
             removed, leaving the wire name unchanged.
  verified: `encoding`'s documented case-insensitivity holds — `from_name` upper-cases before
             matching, and `for_label` is ASCII-case-insensitive by specification. Struck from
             the "still to verify" list above.

Shapefile Writer — kept, one defect documented and split out
  impl:    `output` is a directory, and the file sets inside are named after the `groupBy` key —
             the literal "null" when ungrouped. Full detail and the split decision are in
             "Deferred: Shapefile Writer output naming" above. Documented here rather than fixed,
             so the surface stops lying while the behaviour change waits for its own PR.
  desc:    Named a vendor (§2); now matches the reader's wording.
  tests:   No new-geometry workflow coverage at all — all eight 08-dem cases are
             `skipNewGeometry`. Recorded with the deferred item, since a naming fix must land
             coverage with it.
  i18n:    es/fr/zh descriptions stale (fr an English placeholder, es mistranslating "features"
             as "características"); `groupBy`'s description was the OLD English in all four
             languages.
```

Both parameter blocks were titled in PascalCase (`ShapefileReader Parameters`), against the
`<Action Name> Parameters` convention every other audited action follows. Checked before changing:
that convention is universal across the audited set, so §3.3's objection to a block title
restating the action name is a standing exception here, not something to fix per batch.

---

### Addendum — Area Calculator, audited and exposed

Kept and exposed; no correctness defect. Its port (#2385) was written to the current standard
and it shows — Batch 5's lesson holds a third time. The `impl:` trace was run anyway, because
two batches have now found the substantive defect in the action a schema scan called cheapest,
and it is what turned up the one real error here: **the defect was not in the action's schema at
all, but in a user-facing surface the standard did not cover.** §2 was amended in this PR to
cover it.

```
Area Calculator — kept and exposed
  runs:    `#[cfg(feature = "new-geometry")] process` (`area_calculator.rs:165`). Runs.
  impl:    Traced through `Area::surface_area` and clean. Per leaf: `Polygon3D`, `PolygonMesh3D`
             and `TriangularMesh3D` measure half the magnitude of each ring's Newell vector,
             holes subtracted and floored at zero; `Polygon2D` and the 2D meshes take their
             planar area, which for a flat thing IS its surface area; `Solid` sums every
             boundary face via `for_each_boundary_face` (`solid/ops.rs:282`), so a void's faces
             add surface where a polygon's holes subtract it; points, curves and point clouds
             answer `Ok(0.0)` through `no_area!` rather than refusing; collections
             `filter_map(.ok()).sum()`. The one refusal in the model is an unevaluated `Csg`.
             `area_report`'s `walk_2d`/`walk_3d` are exhaustive matches with no wildcard arm, so
             a geometry variant added later is a compile error rather than a silent omission —
             worth preserving.
  params:  One optional parameter, correct default. But `outputAttribute`'s description spent
             two of its three sentences restating the action description's void semantics
             verbatim (§3.3: a parameter description says what the parameter controls), and
             never mentioned the one behaviour that is genuinely the parameter's own: **the
             attribute is always written, recording `0` when the geometry has no area or could
             not be measured.** That promise is asserted in three tests and argued for in code
             comments, and appeared nowhere a user could see it — so a user reading `area: 0`
             could not tell a degenerate polygon from an unmeasurable geometry. Rewritten to
             drop the duplication and state the promise.
  ports:   `features` → `features`, and the single-port design is right rather than a §4.3 gap.
             The action does not fail a feature it cannot measure; it writes zero. That is the
             established model, not a local shortcut: PostGIS `ST_Area` returns 0 for non-areal
             geometry and JTS `Geometry.getArea()` returns `0.0` for every non-areal type. §4.3
             also warns that adding a port is a data-loss change, and there is nothing here to
             route to one.
  desc:    Clean and accurate, including the surprising half — a solid's voids adding surface.
  cat:     `Geometry`. Correct.
  tags:    Zero, and correct. `Vertex Counter`, `Hole Counter` and `Bounds Extractor` — the same
             family of measure-and-attach actions — all carry none, and `3d` would be wrong for
             an action that measures 2D geometry equally.
  i18n:    Was the worst state seen in any batch. The **action description was the English
             placeholder in all four languages**, and es/fr/zh were English throughout including
             the parameter block's own title and description, which are usually the two that do
             get translated. `ja` was in the state that is easiest to misread as finished: block
             title and `outputAttribute.title` translated, action description and
             `outputAttribute.description` English. All four rewritten.
  fixtures: Five nodes, all in `runtime/examples/fixture/workflow/solar-radiation/`, and every
             one passes `outputAttribute` alone — no undeclared `with:` key, so the Batch 6
             signal is absent here. Confirmed by reading all five, not by a single grep.
```

**The action has no automated workflow coverage at all**, and this is recorded rather than filed
(Kyle's call). Its only fixtures are the solar-radiation example workflows, and
`testing/data/testcases/` contains no case that names it — so a green `test-qc` says nothing
whatsoever about this action. Its unit tests are thorough by way of compensation, including the
diagnostics paths, which is why this was judged acceptable.

#### The finding that mattered: diagnostic registry text

`Area Calculator` is the first audited action to emit structured diagnostics. #2385 wired it to
`ctx.warn` with five codes, whose `message` and `help` strings live in
`schema/error-codes/geometry.toml`. That text reaches users the same way a doc comment does —
`DiagnosticEvent` → server ingestion (#2271) → GraphQL `Diagnostic.message` / `Diagnostic.help`
— and **PR #2401 renders both raw in the UI**, in a table whose every other column is translated
through the frontend's own i18n. So this is product copy, and the standard had never said so.
§2 now does.

Reading the five under the new rule found one genuine error, of exactly the kind the new clause
predicts — a string copied from a neighbouring code:

```
geometry.area_not_measurable
  help:    Said "check that it is a supported, non-degenerate type". Both halves name causes
             that cannot occur. **Degeneracy is never the cause** — a degenerate ring measures
             `0.0` through the `Ok` path, and a point or curve answers `Ok(0.0)` too — and every
             type is supported bar one. The `Err` arm is reachable from exactly one thing: an
             unevaluated `Csg` tree. The phrase was copied from `geometry.footprint_unavailable`,
             where degeneracy genuinely IS a cause. Rewritten to name the real cause and point
             at `CSG Evaluator`, which is what resolves it.

geometry.area_skipped_parts
  help:    Accurate but told the user to "check them individually" without saying what to look
             for, when the cause is the same single one. Rewritten to name it.
```

The other three are accurate and were left alone. Also checked and **not** a defect: two of the
five name `Area Calculator` inside their own `help`, which duplicates the diagnostic's
`actionType` field — but `raster.texture_assignment_failed` already names `Image Rasterizer`, so
this is the registry's established convention and §2 now records it as one rather than flagging
it. Verifying before acting was the difference.

**Still open, and not fixable inside an audit: this text has no i18n path.** `schema/i18n/`
covers `actions` only, so all 27 codes ship English in every language. Revisit when error-code
i18n exists, or when #2401 merges and makes the gap visible in the product — whichever comes
first. The 22 codes outside `geometry.area_*` have never been read against any rule and owe a
pass under the amended §2 (Changelog rule: a new rule does not retroactively change a verdict,
but these had no verdict).

**Verified, not trusted: `geometry.toml`'s comment claiming `default_disposition = "warn_drop"`
is inert for these five is correct.** `ExecutorContext::warn` (`executor_operation.rs:281`)
records `WarnContinue` unconditionally; only `report()` (`:239`) calls `handle.resolve` and
branches on the result, and this action never calls `report()`. One consequence the comment does
not draw out and which is worth knowing: a workflow-level `ErrorPolicy` override selecting these
codes — or `category: geometry` — is therefore **silently ignored**. That is true of every
`warn()` call site in the codebase, not of this action, so it is recorded here rather than fixed.

**Bucket arithmetic — and the predicted hazard fired, twice over.** **78 exposed / 6 pending**,
recomputed with `grep -c 'true,' base_actions.go` rather than by subtracting.

This PR predicted a collision with #2413 and put the number at 77 / 7. That was wrong in the
same direction it warned about, because **two** PRs landed while it was open, not one: #2413
exposed `Elevation Extractor` and #2425 exposed `HTTP Caller`. On merging, `base_actions.go`
auto-merged correctly to 78 while the bucket table's text auto-merged to **76 / 8** — this
branch's own numbers, taken silently over main's, with no conflict reported. The code was right
and the document disagreed with it, exactly as in Batches 6 and 7.

**So the rule is not "predict the post-merge number", it is "recount at merge time".** A
predicted figure is one more piece of text that merges cleanly and is wrong. Count the file.

---

## Addendum — Spatial Filter (audited and exposed)

Its new-geometry port merged as #2410 and it had never been reviewed, so §7.2 put it in pending
audit rather than handing it a decision. Full §8 pass run against the shipped (new-geometry)
build; it is now in `base_actions.go`.

**The port did the geometry well and the metadata not at all, and the split is instructive.**
The `impl:` trace found no defect in the predicate logic — the footprint-then-relate strategy,
the frame discipline and the exact `intersects`/`contains`/`covers` fast paths all behave as
[[new_geometry_spatial_predicate_pattern]] settled. Every finding was in the surface *around*
that logic, and the two that mattered were behaviours the code had but no text described.

`impl:`

- **`SpatialPredicate`'s nine variants had no `/// # Title`**, so schemars emitted `description`
  with no `title` and the UI dropdown had no variant labels. `MatchMode`, twenty lines away in
  the same file, had them. The tell was visible in `ja.json`: `MatchMode` had `title` keys and
  `SpatialPredicate` had none. Fixed, with the enum gaining its own block title/description too.
- **Three variant descriptions were wrong, and the wrongest read the best.** `disjoint` said
  "Geometries have no spatial relationship" — disjoint *is* a relationship, and the code is
  `!intersects`. `contains` said "completely contains", which describes `covers`; the exact
  `contains` path excludes a filter lying wholly on the candidate's boundary, and that exclusion
  is the *only* thing separating the two variants. `covers` restated its own name (§3.3). All
  nine rewritten to state the boundary cases, and none had a terminating period (§2).
- **Zero filters passed every candidate, undocumented** (`finish`, was `spatial_filter.rs:325`).
- **A filter set emptied by rejection became indistinguishable from no filter set.** A filter
  failing `prepare` routes to `rejected` and shrinks `filters`; if all of them failed — plausible
  when they share one cause, e.g. every filter 3D in an angular frame — `filters.is_empty()` held
  and the action passed *everything*. An upstream error inverted into pass-all, silently. Now
  separated by a `filters_received` counter: nothing supplied still passes all, but supplied and
  all-rejected fails the candidates and warns once under a new `geometry.no_usable_filter` code.
  Covered by `candidates_fail_when_every_supplied_filter_was_rejected`. Both routes go through
  `emit`, so a configured `outputMatchCountAttribute` is stamped with 0 rather than left absent —
  the branch previously bypassed `emit` entirely, which the parameter's own text contradicted.
- **`mergeFilterAttributes` did not say it overwrites the candidate's own attributes** of the
  same name (`insert`, line 581) — the common case when no prefix is set. It documented only
  filter-vs-filter collisions.
- `mergedAttributesPrefix` is inert when merging is off; now stated rather than changed.

`desc:` action description gained the zero-filter sentence; the parameter block description was
imperative and unterminated. `params:` 5, ordering fine. `ports:` clean — `filter`/`candidate`
in, `passed`/`failed`/`rejected` out, all §4.2, and filter features are consumed join-style,
which §4.3 permits. `cat:`/`tags:` clean (`Filter` + `spatial`, which genuinely cuts across).

**Diagnostics (§2).** The six codes #2410 added trace correctly and follow the registry's
conventions. They declared `default_disposition = "warn_drop"` with no note, which is doubly
misleading here: `ctx.warn()` ignores disposition entirely (`executor_operation.rs:281-292`
records `WarnContinue` unconditionally), *and* the feature is routed to `rejected`, not dropped.
The `geometry.area_*` block below them carried that explanation already; a pointer now sits above
the spatial codes so a reader hits it first.

**Fixture `with:` sweep came back empty** — all 12 nodes across the three solar-radiation files
pass only `predicate`, `mergeFilterAttributes` and `mergedAttributesPrefix`, all declared.

### Deferred: the solar-radiation example workflow's Spatial Filter nodes

Four nodes in `runtime/examples/fixture/workflow/solar-radiation/` almost certainly reject every
feature under the new frame rules, and #2410 touched no fixtures. `adequate_place_judgement.yml`
wires an EPSG:4612 snow shapefile into `filter` against EPSG:6697 buildings and says so in a
comment; three more feed 3D buildings in EPSG:6697, an angular frame. Both are rejections proven
by existing tests (`frames_other_than_the_first_accepted_one_are_rejected`,
`three_dimensional_input_in_angular_frames_is_rejected`), so this is deduction from tested
behaviour, not speculation.

**Deliberately not fixed, for three reasons that are worth keeping together.** The workflow calls
five `PLATEAU4.*` actions, so it belongs to PLATEAU Flow under the audit's settled scope. It
cannot be executed here at all — every input path variable is empty and the repo bundles no
dataset; `generate-examples-cms-workflow` only regenerates the file via `yaml-include` and
nothing runs it. And it is already dead in the shipped build for reasons predating this action:
nine of its actions are unexposed, including both reprojectors, which error on every feature.

**Trigger:** if the solar-radiation workflow is kept rather than removed, route its filter
shapefiles through the existing reprojectors so both operands share one linear-unit frame. If it
is removed, this item goes with it.

---

### Addendum — CSV Reader, audited and exposed

Triaged as a re-check under §7.2's "already reviewed" case, then audited in full. The triage was
overturned before any work started, and the reason generalises: **date the prior review against
the standard's Changelog before calling anything a re-check.** #2280 merged 2026-07-23, earlier
than every Changelog entry except the one it introduced itself. §7 did not exist, §8 had no
`impl:` line, §4.3 and §6 have both been *corrected* since, and §"How to use" was rescoped so
that text which merely reads well is no longer exempt. What survived from #2280 was §1, part of
§3, and §5. Bufferer's review (#2317, 2026-07-31) postdates most of those entries; this one
predates all of them, which is the whole difference between the two cases.

```
CSV Reader
  runs:    OK — `#[cfg(feature = "new-geometry")] start`, file/csv.rs:166
  impl:    `geometryMode` accepted by every fixture and README, applied by nothing
  desc:    OK
  params:  7, under the §3.5 guideline. Block title was `CsvReader Parameters` (pre-#2240)
  ports:   `features` only — fail-the-read vs `rejected` settled by amending §4.3
  cat/tags: Input / ["csv"] — both OK, tags match the sibling readers per §6
  i18n:    es/zh descriptions dropped TSV; fr was an English placeholder; all four
             carried the stale `CsvReader` block title
```

**`geometryMode` was removed deliberately, in two steps, and the leftovers outlived it.** History:
#1615 introduced `#[serde(tag = "geometryMode")]` with a derived schema — tag in the schema, tag
required by serde, consistent. #1641 replaced the derive with a hand-written `impl JsonSchema`
"to hide the redundant geometryMode field from UI" **but kept the tag**, so for that window the
schema omitted a key serde still required: a config built from the schema could not deserialize.
#1655 then made the enum `untagged`, which restored consistency by deleting the discriminator.
The end state is sound — the mode is inferable from which columns are supplied — but every
workflow and both READMEs still passed the dead key: 9 fixture nodes across 6 files and 8 more
occurrences in documentation. Removed. **The tell for this shape is a hand-written
`impl JsonSchema`: it decouples the schema from the struct, so serde and the schema can disagree
without anything failing.**

**Not a translation argument, contrary to a first reading.** Restoring the tag was considered
partly to make the two variant labels translatable. It would not have: `apply_parameter_i18n`
reaches a `oneOf` variant only when it carries a literal `enum` key at its top level, which
neither a tagged variant (its tag sits at `properties.type.enum[0]`) nor an untagged branch does.
Both shapes are equally unreachable, so translation is an argument for neither. The fix is the
queued i18n reach work, not a schema reshape.

**§4.3 amended rather than followed.** #2405 removed a `rejected` port and made an unparseable
geometry value fail the whole read; §4.3's table said malformed input routes to `rejected`. The
code was right and the rule was incomplete: a source has no incoming feature for a rejection to
attach to, and a reader that emits part of a file while dropping the rest hides corrupt input at
the only point the user can still fix it. §4.3 now carves sources out explicitly, with the
absence-versus-malformed line preserved. Note the old port was advertised and never emitted to,
so the pre-#2405 state was its own §4.3 defect.

**The example READMEs were non-functional, which no test could have caught.** Both used
pre-#2240 PascalCase action names — `CsvReader`, `CsvWriter`, `GeoJsonWriter` — while the
fixtures beside them use the current space-separated names, so every YAML snippet a user might
copy would fail with "Action not found". Fixed, along with a parameter list missing `headerRows`
and `encoding` entirely, and a vendor name that §2 now prohibits. **Worth a sweep: nothing links
a README to the schema, so #2240's rename could not have reached them.**

**A failing test that was not a defect.** `test_executor_csv_wkt_roundtrip_3d` is one of the 37
`workflow-tests` failures on main. It fails **only in the legacy build** and passes with
`--features new-geometry`: `parse_geometry` is cfg-swapped (`csv_geometry.rs:207-213`) and only
the new-geometry arm tolerates the bare 3D WKT that our own CSV Writer emits. `workflow-tests`
defaults to `default = []`, i.e. legacy. **Run any failure in that suite both ways before calling
it a defect** — and note `cargo test … | tail` exited 0 on the failing run, so read the body for
`test result:`, never the exit code.

**Filed, not fixed:**

- `CSV Reader` is already listed in the schemars-flatten ordering finding above (`dataset`/`inline`
  render after `format` and `encoding`). Unchanged here; it wants the shared fix, not a local one.
- **50 actions carry a parameter-block title that is an internal PascalCase struct name** —
  `CsvReader Parameters`, `CenterPointReplacerParam`, `GeoJsonWriter Parameters`. CSV Reader's own
  is fixed in all four i18n files as well as the schema, since `parameterI18n[""].title` overrides
  it. **Trigger:** a batch willing to sweep all 50, or the next time each is audited.
- `dataset` and `inline` are both schema-optional while omitting both fails at runtime, against
  §3.2. Shared by all nine readers. **Trigger:** the same flatten fix above, which has to touch
  every reader's param struct anyway.

---

## Addendum — Feature Writer and Geometry Filter (audited and exposed)

Group E, the two of its four that are migrated. Both were restructured out of their root-level
`oneOf`, which is what the group exists for — and doing it turned up that the restructuring on
its own fixes nothing, recorded as cross-cutting finding 9 and corrected in the standard.

```
Geometry Filter — kept, restructured
  impl:    All three modes trace to a branch and every one of the 20 declared ports is
             reachable from some mode; a test already asserts declared == routable. The
             `none` mode gates on an absent geometry only, never an empty collection, which
             matches its text. No dead surface.
  desc:    Was "Filter Features by Geometry Type" — Title Case imperative, no period, and
             wrong for one of its three modes: `none` filters on presence, not type.
             Rewritten to cover all three.
  params:  §3.4 — the block was a root-level `oneOf`. `filterType` is now a plain property
             holding a field-less enum. The YAML is unchanged (`filterType: none` still), so
             no workflow migrated; the schema shape and the i18n reach are what changed. All
             three mode labels now translate, and the Japanese is in this PR.
  ports:   `none` renamed to `no-geometry`. The old name read as "nothing" rather than "the
             features with no geometry", and no fixture wired it, so the sweep cost nothing.
  cat:     `Geometry` -> `Filter`. §5 gives Filter "conditional routing, spatial and type
             filtering", which is this action exactly. Matches the audited siblings
             (`Spatial Filter`, `Dimension Filter`, `Feature Type Filter`); the three still
             sitting in `Geometry` — Closed Curve Filter, Planarity Filter, Geometry Value
             Filter — are all unaudited and owe the same move.
  tags:    Was empty, now `geometry` — which earns its place only because the action left the
             Geometry category (§6). `3d` was considered and rejected as padding: the action
             distinguishes 2D from 3D types but does not filter *on* dimension, which is
             `Dimension Filter`'s job.
  note:    Two vendor-name leaks removed from comments (§2), one in a `///` on DetailedType
             and one inline in `detailed_type`. Neither compiled into actions.json, so this
             was not shipping text — but it is the same class as the open leaks recorded for
             neighbor_finder.rs and center_point_replacer.rs.

Feature Writer — kept, restructured, one format withdrawn
  runs:    §7.3 — `format: citygml` shipped in the schema and could never run. The arm returns
             Err at build time under new-geometry, so a workflow naming it failed before
             touching a feature, while the palette advertised it along with three parameters
             (lodFilter, epsgCode, prettyPrint) that were dead in the shipped build. The
             variant is now behind cfg(not(new-geometry)): gone from actions.json, still
             working in the legacy build, where test-conv's citygml-roundtrip case covers it.
             TRIGGER to restore: the CityGML Writer sink's port landing (#2355), which is what
             the arm delegates to.
  desc:    Was "Writes features from various formats" — writes *to*, not from; no period; and
             silent on the two things that actually surprise a user. The output path is a Code
             expression evaluated PER FEATURE, so it is the grouping key: one file per distinct
             result, with no groupBy parameter. And the features are consumed — what leaves on
             `features` is one freshly-built summary per file carrying filePath and rowCount,
             not the input. Both are now in the description.
  params:  §3.4 — the block was a root-level `oneOf` over `format`. `format` is now a property
             holding a #[serde(tag = "type")] enum, so the JSON-only `converter` rides inside
             the json variant and cannot be set against csv. A flat `format` enum with
             `converter` beside it was considered and rejected: it renders a control the code
             ignores, and it does not scale when citygml returns with three more fields.
             `output`'s title was "Output path" (not title case) with no description; the
             variant blocks were titled "JsonWriter Parameters" / "CityGmlWriter Parameters".
  params:  Internal tagging was chosen over external. External would have left csv/tsv as bare
             strings — 43 nodes to migrate instead of 461 — but a plain JSON write with no
             converter has to be spelled `format: {json: {}}`, and a string-or-object union is
             the hardest thing for a form renderer to handle. One uniform object shape was
             judged worth the larger migration.
  bug:     Caught by the tests added here: dropping the variant's explicit
             #[serde(rename = "citygml")] during the restructure let rename_all produce
             `cityGml`, which would have rejected every existing legacy CityGML workflow —
             including the citygml-roundtrip case test-conv runs. The rename is back.
  tags:    Was empty, now `csv` and `json`, matching every other audited writer (`CSV Writer`
             csv, `JSON Writer` json, `Feature GeoJSON Writer` geojson). No vocabulary term
             exists for TSV and none was invented.
  cat:     Left `Feature`. It is a processor, not a sink, and cross-cutting finding 3 defers
             the Feature-vs-Output question for this whole family rather than settling it one
             action at a time.
  impl:    NOT a delegation to the writer sinks, which the surface nowhere says. The csv and
             json arms are private implementations under feature/writer/, and they have
             already diverged from the sinks of the same name: the CSV Writer sink emits
             geometry columns and accounts for failed rows, while this one drops geometry and
             returns Err on the first missing field. Only SinkOutput (the sandbox gate) and,
             in the legacy build, write_citygml_to_storage are shared.
```

### Deferred: Feature Writer's CSV column handling

```
Feature Writer
  impl:    The header is taken from the FIRST feature written to a file. A later feature
             missing any of those keys fails the whole run with "Field not found"; a later
             feature carrying extra attributes has them silently dropped. Heterogeneous
             attribute sets are the normal output of a Feature Filter, so this is reachable
             without doing anything unusual.
  scope:   Predates new-geometry and is not a port regression. Documented on the `csv` variant
             in this PR so the surface stops being silent about it, but not fixed — the fix is
             a behaviour change (union the keys across the file, or a header parameter) that
             would rewrite committed CSV truth fixtures.
  prior art: A union-of-keys header is what GDAL/OGR's CSV driver does, and it is what a user
             arriving from any spreadsheet tool expects. Failing the run is ours alone.
```

**Trigger:** none pending — ready whenever it is picked up.

### Deferred: Geometry Filter's mode-dependent ports

```
Geometry Filter
  ports:   20 declared, of which any one node uses at most 15 and typically two or three. The
             other modes' ports sit unwired on every node. Per-variant declaration would fix
             it, and this is where the earlier note in Group E was wrong: it claimed the work
             "would also retire the action-name-keyed special cases in builder_dag.rs:258-300
             and schema_infer.rs::effective_output_ports". Those special cases belong to
             Output Router and Feature Filter. Geometry Filter is not among them, so
             per-variant ports would ADD a third, not retire two.
  also:    In `none` mode the useful branch is `unfiltered` (= has geometry) and `no-geometry`
             is the one nobody wires — all 17 fixture nodes take `unfiltered`. Per-variant
             naming (`no-geometry` / `has-geometry`) would read correctly, but port names
             cannot vary by parameter today either.
  fix:     ProcessorFactory::build_output_ports(with), or whatever replaces it. The engine
             authors have already written the case against the ad-hoc approach in a comment at
             builder_dag.rs:270-284 and called for "an architectural revision of port
             handling".
```

**Trigger:** that revision. Until it lands, the ports stay as declared.

---

## Addendum — the CityGML readers, audited

Requested in review after `CityGML 2 Reader`, `CityGML 3 Reader` and `Feature CityGML 2 Reader`
were found exposed in `base_actions.go` without ever having been audited. `Feature CityGML 3
Reader` is included although Batch 7 covered it: that review predates §9 entirely (added
2026-09-18), and per the Changelog rule a review that predates a section supplies no coverage
of it. Batch 7 also missed the title misspelling below, so its other lines are re-read too.

```
All four readers
  params:  §3.3 — FIXED. `cityGmlAttributesKey` was titled "City GML Attributes Key". The
             format is CityGML, one word, as every translation already had it; only the
             English was wrong, and on all four. No other action carries the misspelling.
  diag:    §8 — FIXED. Six user-facing errors printed Rust's Debug format (`{e:?}`): the
             `build()` parameter compile in all four, and the `dataset` evaluation in both
             Feature readers. §9 notes `build()` failures cannot be classified, but their
             text is still the action's to get right. All three error types implement
             `Display` with a real cause, so each now says what failed and why.
  diag:    §9 — FIXED. The parse failure was a plain `Err` in all four, so it reached the
             user as `internal.unclassified`, with no code to search for and nothing to
             write a policy against. Adds `citygml.parse_failed` and raises it at each.

CityGML 2 Reader · CityGML 3 Reader
  diag:    §9 — FIXED. Adds `citygml.malformed_input` for the second failure path: the XML
             parsed, but resolving it found content that cannot be read. Kept distinct from
             `parse_failed` because the two need different user actions, and a test asserts
             a readable document with bad geometry is not reported as unparseable.
  diag:    PLATFORM GAP, flagged not worked around. A source's `NodeContext` sets
             `diagnostics: None` (`executor_operation.rs:85`), so `report_drop` publishes
             one raw event with no disposition resolution. The code therefore arrives as its
             own event beside the read's failure, which still reaches the runtime as a plain
             error; it makes the failure identifiable, not relaxable. Hence both codes are
             `fatal`: `warn_drop` would advertise a skip a source cannot perform. `CSV
             Reader` is in the same position (`reader/csv.rs:235`).
             TRIGGER: sources gaining a diagnostics handle.
  runs:    `citygml.malformed_input` cannot fire in the shipped build. The legacy path
             always reports zero malformations (`pipeline.rs:111`), so it is live only under
             `new-geometry`. A migration artifact per §"How to use", not a finding.
  params:  §3.2 — `required` is empty, so neither `dataset` nor `inline` is required though
             exactly one must be present; `inline`'s description also lacks its period. NOT
             fixed here: both come from `FileReaderCommonParam`, flattened by 13 actions.
             TRIGGER: whoever fixes `FileReaderCommonParam`.
  name/desc/ports/cat/tags: OK. Both were written to this standard in #2464.

Feature CityGML 2 Reader · Feature CityGML 3 Reader
  diag:    §9 state cleanup — the relaxed-policy half FIXED; the runtime half referred.
             `Parser::parse` streams: each city object is committed as it is read
             (`parser_next.rs:190`, and the legacy parser the same way), so a file whose XML
             breaks partway has already added its first objects. Two consequences:
             1. FIXED. A policy relaxing `citygml.parse_failed` would have turned a broken
                file into silently partial output on a run reported as successful. The first
                draft of this audit did exactly that. A relaxed policy is now refused, with the
                reason in the error. This stays in the action because it is about what the
                action's own code promises, not about the runtime.
             2. NOT FIXED HERE, by review. The runtime still calls `finish()` after a fatal in
                `process()` (`processor_node.rs:332`, the fatal slot is read afterwards), so the
                half-read file goes downstream inside a run already reported as failed. This
                predates the audit. A per-action guard (`finish()` emitting nothing after a
                parse failure) was added and then removed in review: every processor that
                buffers until `finish()` has the same exposure, so the guard would have to be
                repeated in each of them and would drift. The run is still reported failed, so
                the user is told the output cannot be trusted.
                TRIGGER: a runtime mechanism that halts the workflow on an unrecoverable
                error. It should keep the intermediate data of actions that did finish, or
                the diagnostics trail gets shorter.
             A test pins the premise at the parser level. TRIGGER: if that test fails because
             the parser gained rollback, a relaxed policy can become a genuine skip of just
             the broken file.
  diag:    DELIBERATELY NOT DONE. The remaining fallible paths (storage resolve, file read,
             URI parse) are ordinary I/O with no CityGML-specific cause. §9.1 says reuse
             before adding, there is no generic `io.*` code, and a private
             `citygml.file_read_failed` is the antipattern it names.
             TRIGGER: a generic `io.read_failed` in the registry.
  diag:    DELIBERATELY NOT DONE. The `dataset` expression failure should reuse
             `expr.evaluation_failed`, §9.1's own example. One line per reader; belongs with a
             sweep across every expression-taking action.
  i18n:    The parameter block description is untranslated in all four languages on both,
             so the English shows through. Not a regression; recorded so it is not mistaken
             for translated.

Feature CityGML 2 Reader
  desc:    §2 — FIXED. It said neither that the path comes from the incoming feature, nor
             that the naming feature's attributes are carried onto the parsed features. Now
             matches its sibling's first two sentences.
  i18n:    FIXED, and worth generalising. All four translations had been written against
             the old English, so correcting it left them asserting what the source no longer
             said. `scaffold-i18n` leaves an existing string in place when the source changes,
             so the drift is silent. **Any description edit anywhere has this property.**
  params:  §3.3 — FIXED. The parameter block had no top-level description.
  cat:     §5 — `Input` while it is a processor; its sibling is `Feature`. NOT settled here:
             cross-cutting finding 3 defers this for the whole family.
  ports:   REFERRED. Since #2499 its sibling reports each malformed site on a `rejected`
             port, while this reader still discards malformations silently. A sibling gap by
             §6's test; adding the port is not a data-loss change (it reroutes nothing), but
             whether the 2.0 reader should follow is a design call.

Feature CityGML 3 Reader — changed by #2499 while this audit was open
  desc:    §2 — REFERRED rather than fixed, since #2499 wrote it deliberately a day ago. It
             is now three sentences against §2's one or two, and it names the `rejected`
             port, which §2 says a description should not do.
  ports:   REFERRED. `rejected` carries a synthesised report per malformed site
             (`malformationFile`, `malformationLocation`, `malformationReason`), not the
             input features §4.2 describes, and those keys are documented nowhere a user
             sees. A custom port name, or a line in the description, would say what arrives.

keepCodeSpace (all four readers, from #2498) — FIXED in #2498
  desc:    It said the path was "needed to write codeSpace back out". No writer reads it
             yet, so that described an intent. Now describes the behaviour only.
  params:  §3.5 — it sat before `inheritInputAttributes` on the Feature readers; now last.
  i18n:    Its translations still carried the original English; now translated.

citygml.toml
  §2 —     FIXED. `citygml.non_citygml_geometry`'s help named "City GML Writer"; the action
             is `CityGML Writer`. The two new codes' help was also corrected before review:
             `parse_failed` had named only the source readers though the Feature readers
             raise it too, and `malformed_input` had pointed users to "a Feature CityGML
             Reader", which is the exact name of the retiring nusamai action.
```

**Bucket move.** None. All four stay exposed; three had been exposed without the review that
should have preceded it, and this supplies it. `Feature CityGML 3 Reader` keeps its Batch 7
status with §9 now covered and its #2499 changes referred.

---

## Addendum: JP Mesh Code Extractor (new, audited and exposed)

A new action, written to this standard and reviewed against §8 before its first exposure. It
assigns each feature the JIS X 0410 standard regional mesh code at a chosen level, choosing the
mesh by largest overlap or by one representative point, the same choice a common third-party
transformer offers. Line numbers are `runtime/action-processor/src/geometry/jp_mesh_code_extractor.rs`
unless another file is named.

```
JP Mesh Code Extractor: exposed
  runs:    `#[cfg(feature = "new-geometry")] process` (:238). The worker and CLI default
             features include `new-geometry` (`worker/Cargo.toml:14`, `cli/Cargo.toml:18`), so it
             runs in the shipped build. The legacy build has no `process` and hits the trait
             default; the action is new-geometry only by design, not a migration gap. A workflow
             test (`runtime/tests/testcase/geometry/jp_mesh_code_extractor.rs`) runs it end to
             end and is wired into `test-rs` (`Makefile.toml:59`).
  impl:    Traced; the findings below are resolved.
             Every mode first requires one frame across the whole geometry
               (`ops::frame::common_frame`, :285), which visits every part, point clouds and
               CSG operands included, so a part no mode can read a point from cannot hide a
               later mixed frame. `location` (:105) is read at :287. `largestOverlap` ->
               `largest_overlap` (:313): 3D refused (:317); a `GeometryCollection` whose members
               are all 2D is flattened into one 2D operand, and one with a 3D or empty member is
               unsupported (`flat_members`, :409); a CRS (:329). A points-only feature goes to
               `majority_cell` (:341-342, :380) in any CRS; otherwise the CRS must be projected
               in metres (`ops::crs_is_projected_metres`, :346), so geographic, geocentric and
               feet-based CRSs are refused, and the highest dimension present decides
               (:349-355): areal parts by area (`jpmesh::overlap::largest_area_overlap`), else
               lines by length (`largest_length_overlap`). Measures are rounded to 0.01
               (`overlap.rs:164`) and the larger measure wins with the smaller code breaking a
               tie (`overlap.rs:170`; `majority_cell` the same via ascending `BTreeMap` keys,
               :397-401). Both match the variant text.
             `centroid` -> `ops::centroid` (:289; area-weighted for surfaces, length-weighted
               for lines, the mean for points, a solid by its boundary surface, a line with no
               length by its point, as the variant text now says), `boundingBoxCenter` ->
               `bbox_center` (:424, box in the feature's own frame, as documented),
               `firstVertex` -> `first_vertex` (:296). A point cloud gets the cell of its box
               centre under `boundingBoxCenter`, but `centroid` and `firstVertex` still reject
               it as `mesh.unsupported_geometry`: neither op reads a point cloud. All three then
               go through `jpmesh::overlap::containing` (:302), which reprojects to EPSG:6668
               and floors onto the grid, so a point on an edge lands north or east as
               `location`'s description says.
             `meshLevel` (:109) maps one-to-one onto `JPMeshType` (:187-199); each level is
               checked against cells of that level (`every_mesh_level_measures_against_the_cells_
               of_that_level`). Digit counts and cell sizes in the variant text match
               `JPMeshCode::to_number` and the bounds fix on this branch.
             `outputAttribute` (:113) is written at :248-251 as a string of digits, as described.
             Defaults (`largestOverlap`, `mesh1km`, `meshCode`) match the schema and `Default`
               (:116-128); an absent `with` builds the default (:89).
  diag:    Every fallible path has a registry code: `Skip` (:210) maps one-to-one onto the eight
             `mesh.*` codes (:222-235) and each rejection raises exactly one via `ctx.warn`
             (:257). No `{:?}` reaches users: the diagnostic carries no message (:255-257), so
             the registry text is what is shown. Each `help` string was traced to the branches
             that raise it (§2) and is accurate.
             No partial state: a rejected feature is forwarded unchanged (:258).
  name:    OK. "JP" matches the existing `JP Standard Grid Accumulator`; `... Extractor` fits
             §1.2 (pulls a value out of a feature's geometry).
  desc:    One sentence, verb-first, cites the open standard. OK.
           FINDING (resolved): `largestOverlap` treats a closed line as a surface. A `LineString`
             whose ends meet is counted as areal (:333-337) and measured by the area it encloses
             (`rings_as_faces_2d`, :351), not by its length. This was a deliberate choice, so the
             text was fixed rather than the behaviour: the variant description (:133-142) and
             its ja/es/fr/zh translations now say that a closed line counts as the surface it
             encloses and that lines are measured by length only when open.
  params:  Three, all optional with working defaults, ordered most-adjusted first (§3.5). Enum
             variants carry per-variant titles and descriptions (§3.4). OK.
  ports:   `features` -> `features` + `rejected`. Every input leaves on one of the two
             (:245-260), so §4.3 completeness holds. A feature with no geometry is rejected
             rather than passed through: that is the failure case of §4.3 for an extractor whose
             output depends on geometry, and matches `Bounds Extractor`, which is audited and
             exposed and does the same.
           DESIGN NOTE (resolved): under `largestOverlap` a points-only feature used to be
             refused in a geographic CRS by the linear-units check, though counting points needs
             no linear units. The points-only case now goes to `majority_cell` (:341-342) before
             that check (:346), so lat/lon point layers work in the default mode. The variant
             text and `mesh.not_projected` help say the projected requirement applies to
             surfaces and lines only.
  cat:     `Geometry` (:63-65). OK.
  tags:    None. `Bounds Extractor`, `Area Calculator` and `JP Standard Grid Accumulator`, the
             siblings, carry none either. OK.
  i18n:    All four languages carry the action description, the block, every parameter and
             every variant. `ja` uses the 地域メッシュ terms (第1次地域区画, 第2次地域区画,
             基準地域メッシュ, 2分の1/4分の1/8分の1/10分の1地域メッシュ; 最大重なり). The
             `mesh.*` registry text has no i18n path, as for every code (see Area Calculator).
  tests:   Unit tests cover every location mode, every level, axis order, the no-CRS,
             not-projected, 3D, out-of-range (both paths), nothing-to-measure and mixed-frame
             rejections (point modes and `largestOverlap`), lines, multi-points (projected and
             geographic), a feature with no geometry in every mode, and a closed line measured
             as the surface it encloses. Review follow-ups add a mixed frame behind a leading
             point cloud in every mode, a point-cloud-only feature in the three point modes, a 2D
             `GeometryCollection` measured, one with a 3D member
             refused, and a feet-based CRS refused. The gaps recorded earlier are closed except
             `mesh.assignment_failed`, which stays untested because it needs fault injection.
  §7.1:    Runs under new-geometry (see `runs`).
  §7.2:    Exposed in this PR: `base_actions.go`, Geometry section, after `Hole Extractor`.
```

**PLATEAU wrappers.** `PLATEAU4.DestinationMeshCodeExtractor` and
`PLATEAU6.DestinationMeshCodeExtractor` stay PLATEAU Flow scope and are not part of this audit.
They now share `jpmesh::overlap` with this action
(`runtime/action-plateau-processor/src/common/destination_mesh_code_extractor.rs:32`); their
names, parameters, ports and generated schema are unchanged (`git diff schema/actions.json`
touches no PLATEAU entry). Their one behaviour change is diagnostic: a failed assignment is
reported as `mesh.assignment_failed` through `ctx.warn` instead of a raw `warn_log`.

**Bucket arithmetic.** Recounted from the file, as the Area Calculator addendum requires, not
added to the old figure. The table said 80 exposed, but `main` already listed 84 general actions
before this PR: #2470 exposed `CityGML 2 Reader` and `CityGML 3 Reader` (audited later in the
CityGML readers addendum) and #2471 exposed `Feature Writer` and `Geometry Filter`, and neither
updated the table. With this action: **85** general actions plus 25 PLATEAU 4/6 actions,
110 in all, from `grep -c 'true,' base_actions.go` minus `grep -c PLATEAU`. The other rows were
not recounted here: this action is new, so it leaves no other bucket.

---

## Addendum: JP Standard Grid Accumulator (redesigned, audited and exposed)

An existing action, redesigned rather than ported. It used to clip each feature into the 1 km
cells it overlapped, but only in the legacy build: the shipped new-geometry build had no
`process`, so it hit the trait default and failed every feature, and it sat in "does not run".
It now collects the cells each group of features touches and outputs one feature per cell in
`finish`. Line numbers are `runtime/action-processor/src/geometry/jp_standard_grid_accumulator.rs`
unless another file is named.

```
JP Standard Grid Accumulator: exposed
  runs:    `#[cfg(feature = "new-geometry")] process` (:259) and `finish` (:296). The worker and
             CLI default features include `new-geometry`, so it runs in the shipped build. A
             workflow test (`runtime/tests/testcase/geometry/jp_standard_grid_accumulator.rs`)
             runs it end to end and is wired into `test-rs`.
  impl:    Traced. FINDING (recorded, not fixable here): the two builds differ under one name.
             Legacy (`cfg(not(new-geometry))`, :194-256) keeps the old behaviour: every
               feature is clipped into its 1 km cells (`bind_geometry_into_mesh_2d`, :409) and
               each piece carries the input's attributes plus `meshcode` (lower case). It reads
               none of the parameters.
             New geometry, the shipped build: a feature's group key is its `groupBy` values,
               a missing attribute and a null one being the same key (:265-275). `AttributeValue`
               finds every two maps equal, so a canonical text of each value breaks the tie; it
               writes a zoned datetime as its instant and signed zero as `0`, since that is what
               the value's own equality reads, and splitting one value in two would double a
               group's cells. `touched`
               (:354) requires one frame across the geometry (`common_frame`, :362), refuses 3D
               (`flat_members`, :393-405, so a collection with any 3D part is 3D), needs a CRS
               (:369-372) and, when the group already has one, the same CRS (:374-376). Cells
               come from `jpmesh::overlap::touched_cells` (:378), which bounds the candidate
               count per bounding box and again across a multipart feature's merged set
               (`MAX_CANDIDATE_CELLS`, 10^7: the whole country fits at `mesh1km`, nothing finer
               does), raising `mesh.too_many_cells` over it rather than enumerating a box no run
               can hold. The aggregate branch has no test of its own: any input that reaches it
               enumerates ten million cells, which no unit test can afford. It works in any CRS
               (geographic included, only ratios are measured) and does not hand a polygon
               lying on a cell edge to the neighbour. Codes go into a `BTreeSet` per group
               (:279-284), so cells are deduplicated and output in ascending code order, groups
               in key order (`BTreeMap`). `finish` writes `outputAttribute` as a string of digits
               (:325-329) plus the group's non-null `groupBy` values (:305-309), with the cell
               face or centre in the group's CRS (:312-324). The code is written last, so a
               `groupBy` naming `outputAttribute` would overwrite the group value and leave two
               groups on one cell identical; `build` refuses that combination. The input feature's other
               attributes are not carried, as the description ("in place of the features
               themselves") and the `groupBy` text say.
             The legacy build now parses the new parameters, which it used to ignore: an
               invalid value (an unknown `meshLevel`, say) now fails at build where the old
               build accepted anything. No workflow in the repository uses the action, and
               the shipped build could never run it, so nothing that worked breaks.
             Defaults (`mesh1km`, `polygon`, `meshCode`, no grouping) match the schema and
               `Default` (:143-152); an absent `with` builds the default (:109).
  diag:    Every per-feature rejection raises one `mesh.*` code through `ctx.warn` (:288) and
             forwards the feature unchanged to `rejected` (:289): `mesh.unsupported_geometry`,
             `mesh.mixed_frames`, `mesh.no_crs`, `mesh.three_dimensional`, `mesh.out_of_range`,
             `mesh.nothing_to_measure`, `mesh.assignment_failed`. No message is attached, so the
             registry text is what users see.
           FINDING (resolved): `mesh.mixed_frames` is also raised when a feature's CRS differs
             from its group's (:375), and its text said only "parts in different coordinate
             systems". The message and help now cover the group case. `mesh.assignment_failed`
             help named only reprojecting "the feature"; it now covers reprojecting to or from
             the mesh's CRS, which is what fails in the Replacer.
           NOTE: a cell that cannot be drawn in `finish` (its face or centre fails to
             reproject) is dropped through `report_drop` as `mesh.assignment_failed`, and the
             group's other cells are still output. No test reaches it: a PROJ failure for one
             cell of a CRS that already worked can't be induced.
           Legacy build: rejections carry no diagnostic. Not shipped, not changed.
  name:    Kept. "Accumulator" fits §1.2 (consumes the stream, emits in `finish`). "Grid" where
             the siblings say "Mesh" is inconsistent, but renaming would break saved workflows
             for a cosmetic gain.
  desc:    Says what is output and in place of what, cites JIS X 0410, and warns that a large
             feature at a fine level produces very many features. OK.
  params:  Four, all optional with working defaults, ordered most-adjusted first (§3.5).
             `meshLevel` reuses the Extractor's `MeshLevel`, so the two share variant text.
             `output` variants carry titles and descriptions (§3.4). OK.
  ports:   `features` -> `features` + `rejected`. An accepted feature is consumed into its
             group's cells, a rejected one leaves on `rejected`, so nothing is silently lost
             (§4.3) for an accumulator.
  cat:     `Geometry`. OK.
  tags:    None, matching the Extractor. OK.
  i18n:    ja/es/fr/zh carry the description, the block, every parameter and every variant.
             The ja description replaced the old "日本標準グリッドで地物を蓄積する", which
             described neither build. `ja` uses 地域メッシュ terms and reuses the Extractor's
             `MeshLevel` translations.
  tests:   Unit tests cover deduplication across features, a polygon across four cells,
             point output at cell centres, two groups, missing and null group attributes, a
             feature in another CRS, 3D, no CRS and empty geometry, out of range, nothing to
             measure, a rejected first feature not setting the group CRS, a collection with a
             3D part, and `meshLevel`. The end-to-end test asserts the exact cell set for a
             polygon across four 1 km cells plus a footprint inside one of them, and a London
             point on `rejected`.
  §7.1:    Runs under new-geometry (see `runs`).
  §7.2:    Leaves "does not run". Exposed in this PR: `base_actions.go`, Geometry section,
             after `JP Mesh Code Replacer`.
```

## Addendum: JP Mesh Code Replacer (new, audited and exposed)

A new action, written to this standard and reviewed against §8 before its first exposure. It
replaces each feature's geometry with the mesh cell an attribute names, the inverse of the
Extractor. Line numbers are `runtime/action-processor/src/geometry/jp_mesh_code_replacer.rs`.

```
JP Mesh Code Replacer: exposed
  runs:    Registered only under `new-geometry` (`mapping.rs:132`); the shipped build has the
             feature on, so it runs. The legacy build does not register it at all, by design.
             A workflow test (`runtime/tests/testcase/geometry/jp_mesh_code_replacer.rs`) runs it
             end to end and is wired into `test-rs`.
  impl:    Traced. `process` (:141) reads `meshCodeAttribute` and calls `cell` (:178). A string
             goes to `JPMeshCode::parse` with the `tenDigitCode` reading (:181-184); a number
             goes through `whole_number` (:206), which accepts a non-negative integer, or a
             float that is integral and below 2^53 (`53394611.0` reads as `53394611`), and
             rejects anything fractional or negative. Any other value, or a missing attribute,
             is `mesh.invalid_code` (:187). The cell is drawn as `cell_face` or `cell_centre`
             in `epsgCode` (:189-199). The output replaces only the geometry (:147-151), so
             every attribute is kept, the code included.
             Defaults (`polygon`, `quarterMesh`, `6668`) match the schema; `meshCodeAttribute`
             is required and an absent `with` fails with that name (:73-77).
  diag:    `mesh.invalid_code` for an unreadable code, `mesh.assignment_failed` when the cell
             cannot be reprojected into `epsgCode`. An unresolvable code no longer reaches a
             feature: `build` demotes `epsgCode` to two dimensions and refuses what PROJ
             cannot resolve, so that case fails the node once instead of warning per feature. One `ctx.warn`
             per rejection (:156), no message attached, feature forwarded unchanged (:157).
           FINDING (resolved): the `mesh.invalid_code` help said a number "must be a whole
             number"; negative numbers are rejected too, so it now says "a non-negative whole
             number". `mesh.assignment_failed` help: see the Accumulator entry.
  name:    OK. `... Replacer` fits §1.2 (replaces the geometry); "JP Mesh Code" matches the
             Extractor, whose output it reads.
  desc:    One sentence, verb-first, cites JIS X 0410, says the input geometry and CRS do not
             matter. OK.
  params:  Four, one required, ordered most-adjusted first (§3.5). `tenDigitCode` exists because
             a 10-digit code is both a 1/4 mesh and a 1/10 mesh code; its variants say which
             digits each allows (§3.4). `epsgCode` is demoted to its 2D counterpart at build
             (6697 becomes 6668, 4979 becomes 4326, a 2D code is unchanged), so flat cells are
             never labelled with a vertical axis; its description says so. NOTE: `meshCodeAttribute` says a number must be "a whole number"
             without "non-negative"; a negative mesh code is meaningless, so left as is.
  ports:   `features` -> `features` + `rejected`, every input leaves on exactly one (§4.3).
  cat:     `Geometry`. OK.
  tags:    None, matching the siblings. OK.
  i18n:    ja/es/fr/zh carry the description, the block, every parameter and every variant,
             with 地域メッシュ terms in `ja` (4分の1地域メッシュ, 10分の1地域メッシュ).
  tests:   Unit tests cover a code becoming its cell polygon, a projected output CRS, an
             integral float and an integer number, fractional and negative numbers, malformed
             codes, both 10-digit readings, an unknown EPSG code as `mesh.assignment_failed`,
             a round trip through the Extractor's codes, attributes kept, and the required
             attribute. The end-to-end test sends a valid and an invalid code through a workflow.
  §7.1:    Runs under new-geometry (see `runs`).
  §7.2:    Exposed in this PR: `base_actions.go`, Geometry section, after
             `JP Mesh Code Extractor`.
```

**Bucket arithmetic.** Recounted from `base_actions.go` after merging main: `grep -c 'true,'`
gives 113 and `grep -c PLATEAU` 25, so **88** actions under this standard plus 25 PLATEAU 4/6
actions. Of the two added, the Accumulator moves from "does not run" (15 to 14, after #2577 had
already taken it from 16 to 15) and the Replacer is new, so no other row changes. The rows below
"exposed" were not otherwise recounted: `actions.json` lists 132 general actions, 45 of them
hidden, while those rows sum to 25, so they have drifted since the table was written and need a
full recount of their own.

---

## Addendum: Extruder, audited and exposed

**Why it was pending.** Before #2553 Extruder's only `process` sat under
`#[cfg(not(feature = "new-geometry"))]`, so it hit the trait default and failed on every feature in
the shipped build. #2553 ported it, which moved it from "does not run" into pending audit under
§7.2's never-reviewed case, but the port touched neither `base_actions.go` nor this file, so the
move went unrecorded and Extruder appeared in no list. Full §8 pass run against the new-geometry
build; it is now in `base_actions.go`.

```
Extruder: kept and exposed
  runs:    OK. `#[cfg(feature = "new-geometry")] process` and `finish`, registered
             unconditionally in geometry/mapping.rs.
  impl:    FIXED (blocked exposure). `output: openBottom` said "The top and walls, open at the
             bottom", but the cap the code leaves off is the one at the BASE positions, i.e. the
             original surface. On a downward `byHeight` sweep that is the physical top, and under
             `vector` and `surfaceNormal` there is no bottom at all, so the text named the wrong
             side of a silent, valid-looking output. Renamed to `openBase` ("Open Base": the swept
             end and the walls, leaving the original surface open), op enum
             `ExtrudeOutput::OpenBottom` -> `OpenBase` with it. `solid` and the vertical `base`
             field were reworded the same way. No fixture, example or UI file names the value.
  impl:    FIXED. `aboveLowest` / `aboveHighest` and their `height` fields now state the
             clearance rule: the flat top must lie above every base vertex of the whole feature,
             or the feature is rejected as `geometry.extrude_degenerate`. Both resolve to one
             flat top over the whole feature, so `aboveLowest` on a sloped or multi-part feature
             needs a height above the base's rise, and `aboveHighest` a positive height.
  impl:    OK otherwise. Every parameter and enum variant traces to a branch, defaults match,
             per-feature extremes span the whole geometry, numbers are strict (a string "12" is
             rejected) and both output ports are emitted.
  diag:    FIXED. `geometry.extrude_invalid_surface` named only surface causes, though it is also
             raised for non-finite coordinates on any geometry (a NaN point included) and for a
             surface with no area; message and help now cover both.
             `geometry.extrude_degenerate`'s help pointed only at the height and direction
             values, while six of its raising branches are caused by the input geometry; it now
             names those as well. Codes unchanged (append-only), text only.
  diag:    FIXED. `expr.evaluation_failed` now names the parameter whose expression failed
             (`height`, `elevation`, `length`, `distance` or `vector`), since a mode can carry
             two expressions. Pinned by two tests. The message reaches the user on the default
             fatal path only; a relaxed policy records the code alone.
  diag:    POLISH. `geometry.extrude_unsupported_frame`'s help now names `Coordinate Frame
             Reprojector`. `extrude_unsupported_type` was left alone: `CSG Evaluator` outputs a
             solid, which cannot be extruded either, so naming it would mislead.
  name:    OK. Single word like Bufferer and Dissolver; matches ST_Extrude in PostGIS/SFCGAL.
  desc:    FIXED. "Sweeps each geometry" overclaimed; a second sentence now says solids, CSG
             trees and point clouds cannot be extruded.
  params:  FIXED. §3.5: in the `vertical` variant the required `top` is now declared before the
             optional `base` (serde is by name, so no migration). 2 top-level parameters, at
             most 3 leaves in any mode.
  ports:   OK. `features` in; `features` + `rejected` out (§4.2).
  cat:     OK. `Geometry`.
  tags:    OK. `3d`, as on the comparable 3D-producing siblings.
  i18n:    Every changed string re-translated in ja/es/fr/zh, since scaffold-i18n leaves a
             stale translation in place when the English changes.
```

**The finding that mattered: a geometric word in a mode label is only true for the default
direction.** "Bottom" in the op meant the source surface, not the lower one, and every sweep other
than an upward vertical one made the label false. Check any "top", "bottom", "up" or "down" in a
mode's text against every direction the action supports.

**Notes worth keeping, recorded rather than fixed:**

- **The legacy arm (N1) was left alone.** The `cfg(not(new-geometry))` path still has `{e:?}` in
  two error strings and a polygon-only description. Neither reaches `actions.json`; they go with
  the legacy cleanup, as does `GeometryProcessorError::Extruder`, now used only there.
- **The five `geometry.extrude_*` codes go through `ctx.warn`, so their disposition is inert
  (N3).** `default_disposition` and any `errorPolicy` naming them have no effect, as
  `geometry.toml` already says, and the per-feature cause reaches only `debug_log`. Platform
  behaviour, not this action's.
- **Undocumented but acceptable shapes (N7).** Disconnected pieces of one mesh become a collection
  of results, each sweeping along its own normal under `surfaceNormal`; a 2D area's front normal is
  always +Z whatever its winding; textures survive on one cap only.
- **A missing or null value is rejected, not passed through (N8).** The transformation was
  attempted and has no value, and passing a 2D footprint through on `features` would mix untouched
  input into a solids stream. Recorded so a later §4.3 sweep does not "fix" it.
- **No workflow coverage (N9).** No `testing/data/testcases/` case names Extruder; coverage is the
  action's unit tests and the op's own suites. Same position as Area Calculator: record, do not
  file.

**Bucket arithmetic.** Extruder entered pending audit (owed since #2553) and left it in this PR,
so pending audit is unchanged at its corrected 3; "does not run" drops by one to 15; exposed and
audited rises to 86, since #2562 added the JP Mesh Code Extractor before this merged. Totals
recounted with `grep -c 'true,' base_actions.go` after adding Extruder: **111**, of which 25 are
PLATEAU. The table had not been updated since #2437, so this
PR also corrects it; see "Where the palette stands". Recount at merge time if anything else
touching `base_actions.go` lands first.

### Deferred: reconcile the does-not-run bucket

The "does not run" count (16 before this PR, 15 after) has never been checked against the code:
this file does not list the actions it counts, and a rough scan of `cfg` attributes on each hidden
action's `process`/`start` disagrees with it, finding hidden actions that look runnable yet sit in
no bucket. The 15 is the ledger's own arithmetic, not a verified figure, and the buckets do not
reconcile with the number of hidden actions.

**Trigger:** the next PR that moves an action into or out of "does not run" (a geometry port
landing, or a removal) enumerates the bucket by name from the code, records the list here, and
files any runnable-but-unlisted action under pending audit.

## Addendum: CityGML Writer, audited and exposed

**Why it was pending.** The writer's new-geometry port landed in #2355 (merged 2026-10-01), which
moved it from "does not run" into pending audit under §7.2's never-reviewed case. As with
Elevation Extractor and Extruder, the port recorded the move nowhere, so the writer sat in no list;
#2605 and #2621 then rebuilt most of its output without touching its exposure. Full §8 pass run
against the new-geometry build, which is the shipped one.

```
CityGML Writer: kept and exposed
  runs:    OK. `process` buffers and `finish` writes in both worlds; the geometry conversion is
             `converter_next.rs` under new-geometry. Registered unconditionally in mapping.rs.
  impl:    FIXED (blocked exposure). `lodFilter` accepted any u8, and the LOD mask is a u8 bit
             mask, so a value of 8 or more shifted out of range: a panic in a debug build, and in
             a release build a silent wrap onto another level (8 selected LOD 0). 5 to 7 matched no
             geometry, so a filter of only those dropped every feature as `citygml.empty_geometry`. `build()` now
             refuses a level above 4, and the schema declares `maximum: 4`. Pinned by a test.
  impl:    FIXED (blocked exposure). `epsgCode` said it was the CRS "to declare in the output".
             Under new-geometry the srsName is taken from the geometry's own CRS; `epsgCode` is
             used only when the coordinates carry none, and a different code is an error, as the
             writer does not reproject. Reworded to say so.
  impl:    FIXED. `output` was "Output path or expression", but it is evaluated once in
             `build()` with workflow variables only, so an expression over feature attributes
             cannot work. Now says so.
  impl:    OK otherwise. `prettyPrint` (default true), `attributeKeys` (all eight keys resolved,
             blank ones refused) and `adeSchemas` (validated in `build()`, loaded in `finish`) are
             all read and applied; their defaults match the text.
  diag:    FIXED. `build()` printed the `output` compile and evaluation errors with `{e:?}`; both
             error types implement Display, so the message now gives the cause. §9 notes `build()`
             cannot classify.
  diag:    FIXED. `citygml.empty_geometry` named an internal "LOD mask" and a vague "LOD
             configuration". It is raised when a feature's tree has no geometry to write, either
             none at all or none at the levels `lodFilter` selects; message and help now say both
             and name `lodFilter`. Code unchanged (append-only), text only.
  diag:    DEFERRED. `finish()` returns plain errors for failures the user can fix: the three
             srsName cases (geometry in two CRSs, `epsgCode` contradicting the geometry, no CRS and
             no `epsgCode`), an unusable output path, texture staging, and the final storage
             write. They reach the user as `internal.unclassified`.
             Their text already names the cause and the fix. Classifying them needs a
             finish()-time report that carries a message: `report_drop` records the code alone,
             which would lose the EPSG codes and paths. TRIGGER: the diagnostics handle gaining a
             message-bearing fatal for `finish()`.
  diag:    FIXED. The ADE schemas were read in `finish()`, so a bad `schemaLocation` failed only
             after every feature had been accumulated. They are now read in `build()`, which fails
             the job before it processes anything.
  diag:    NOTE. `citygml.non_citygml_geometry` is raised only by the legacy converter; the
             new-geometry converter accepts any geometry. Its text goes with the legacy cleanup.
  name:    OK.
  desc:    FIXED. "Writes features to CityGML 2.0 files" was plural, but every feature written goes
             to the one file `output` names; "all features" would overclaim too, as a feature with
             nothing to write is left out and reported. "With the CityGML properties they were read with" did not
             cover data from other sources, and omitted that attributes without a prefix are never
             written (they are Flow data unless `attributeKeys.cityGmlAttributes` is set, and then
             reported). Both now said.
  params:  FIXED. `adeSchemas` was four sentences (§3.3); now two. `lodFilter` now says its range.
  params:  ACCEPTED. Six top-level parameters; `attributeKeys` is a grouped object of eight
             optional keys (§3.5), each of which the writer reads. Most of their descriptions run to
             three short sentences, the last naming the default attribute; that sentence is what
             a user of non-CityGML input needs, so they were left as they are.
  ports:   OK. `features` in, no outputs (sink, §4.3 exempt).
  cat:     OK. `Output`.
  tags:    OK. `citygml`, `3d`, as on Cesium 3D Tiles Writer.
  i18n:    Every changed string re-translated in ja/es/fr/zh. The es/fr/zh parameter entries
             were English placeholders and the action descriptions there were stale; only the
             changed ones were translated here.
```

**Open writer PRs.** #2624 does not change the writer's schema. #2628 adds a sentence on
`dem:TINRelief` to the description, and #2637 makes each `adeSchemas` entry either a `builtIn`
module (`iur-uro-3.2` and the like) or a `file` path, in place of the `iurVersion` it first
proposed; each owes a check of its new text against this standard when it lands, and whichever
merges second regenerates the schema rather than resolving it by hand. The `builtIn` modules
were later removed again: `schemaLocation` now also takes an `https://` URL, such as the official
i-UR schema, so an entry is back to `prefix`, `namespace`, `schemaLocation` and
`declaredLocation`, with no `type`.

**Reopened: Feature Writer `format: citygml`.** Its withdrawal above recorded "TRIGGER to restore:
the CityGML Writer sink's port landing (#2355)". #2355 merged on 2026-10-01 and nothing reopened
the item, which is the expired-deferral failure §8 describes. Not acted on here: restoring the arm
is a Feature Writer change, and its legacy `build_lod_mask` copy carries the same unbounded shift.

**Bucket arithmetic.** The writer was in no list (owed since #2355) and leaves pending audit in
this PR, so pending audit stays at 3, "does not run" stays at 15, and exposed and audited rises to
87. Palette recounted with `grep -c 'true,' base_actions.go`: **112**, of which 25 are PLATEAU.

## Addendum: CZML Reader and CZML Writer, audited and exposed

**Why they were pending.** The writer's new-geometry port landed in #2444 and the reader's in
#2468, both merged 2026-09-29. Before those, the writer's only `process`/`finish` pair was
`cfg(not(feature = "new-geometry"))`, so it hit the loud `Sink` trait default and failed on every
feature; the reader was in the same state. Both started running the moment their ports merged and
moved into pending audit under §7.2's never-reviewed case, and — as with Elevation Extractor,
Extruder and the CityGML Writer — neither port recorded the move, so both sat in no list at all.
Full §8 pass run against the new-geometry build, which is the shipped one (`cli` sets
`default = ["new-geometry"]`).

The two were audited together because they are one surface: the reader's `preserveRaw` strategy
exists to round-trip through the writer's Embedded Mode, and the attribute contract between them
is what `docs/czml-timeseries.md` documents.

```
CZML Reader: kept and exposed
  runs:    OK. `start` reads through `czml_next::read` under new-geometry.
             Registered unconditionally in mapping.rs.
  impl:    OK. `force2D`, `skipDocumentPacket` and `timeSampling` are all read and applied, and
             all three `TimeSamplingStrategy` variants have a branch in `czml_next.rs`.
             `preserveRaw` is the real default in both the schema and `Default`.
  diag:    OK on the drop paths: an unsupported position, an INERTIAL cartesian frame and
             `force2D` on a geocentric packet all go through `ctx.report_drop` with a registry
             code, and the packet is skipped rather than silently vanishing.
  diag:    FIXED. A malformed file used to fail the read with a plain `SourceError`, so it
             reached the user as `internal.unclassified`/Fatal even though a bad CZML file is
             exactly the kind of failure a user can fix. §9 says a source `start()` *can*
             classify (`CSV Reader` raises `csv.no_data_rows` this way), so this was reachable,
             not a platform gap. Deferred at first because the registry had no generic parse
             code to reuse and adding one drags in the manual `schema/error-codes.json`
             regeneration — then the trigger ("the next PR that adds a CZML error code for any
             reason takes this one with it") fired inside this same PR, which added
             `czml.untimed_sample`. `czml.parse_failed` now sits alongside
             `citygml.parse_failed` and is raised at all four failure points in
             `czml_next::read`, with a test that pins the classification and a passing file as
             its control.
  name:    OK.
  desc:    OK. Verb-first, two sentences, and it matches what the three strategies actually do.
  params:  FIXED. `force2d` was the only reader on that spelling; `GeoPackage Reader` and
             `Shapefile Reader` both use `force2D`, and both are audited. Renamed to match, with
             `alias = "force2d"` so a workflow written against the old spelling still loads.
  params:  NOTE. `inline`'s description ends without a period (§2). It comes from the shared
             `FileReaderCommonParam`, so fixing it here would change every file reader's schema
             at once; it belongs to whoever audits that struct, not to this action.
  ports:   OK. `features` out, no inputs. Sources sit outside §4.3, and this reader takes the
             carve-out correctly: malformed input fails the read rather than routing anywhere.
  cat:     OK. `Input`.
  tags:    OK. `czml`, `3d`.
```

```
CZML Writer: kept and exposed
  runs:    OK. `process` buffers and `finish` writes in both worlds; under new-geometry the
             geometry work goes through `czml/next/`. Registered unconditionally in mapping.rs.
  impl:    FIXED (blocked exposure). `colorAttribute`, `opacity` and `heightAttribute` were
             accepted by the schema and then ignored on the grouped-timeseries path:
             `build_entity_packet_next` called the unstyled `polygon_value_for`, where the old
             world's `build_entity_packet` called `feature_geometry_to_polygon_json`, which
             applies all three. So the port silently dropped the styling from every
             grouped-timeseries entity — not a gap it inherited, a regression it introduced.
             Now calls `styled_polygon_value_for`. Pinned by a test, which was mutation-checked
             against the old call: it fails with no `material` and no `extrudedHeight`.
  impl:    OK otherwise. `output`, `groupBy`, `timeField`, `groupTimeseriesBy`, `epoch`,
             `interpolationAlgorithm` and `interpolationDegree` are all read and applied in the
             new-geometry build, and the epoch auto-detection to the Unix epoch fires on both
             the grouped and the per-entity path, as the text now says.
  impl:    FIXED. `interpolationDegree` accepted 0, which is not an interpolation — CZML's own
             `interpolationDegree` is the degree of the polynomial, so 0 was written straight
             into the output for a viewer to reject. `build()` now refuses it and the schema
             declares `minimum: 1`.
  diag:    FIXED (blocked exposure). Embedded Mode and the grouped-timeseries path both took an
             `Option` from `cartographic_position` and wrote the entity with no position,
             reporting nothing — a batch could lose every position with the run still green, and
             the function's own doc comment recorded this as intended. `cartographic_position`
             now returns a `Result` separating "nothing to place" from "frame cannot be
             resolved", and both paths report the same two codes mode 3 already reported for the
             same two causes. The entity is still written: in Embedded Mode its `czml.*`
             attributes carry graphics worth keeping, and it was the silence that was the defect.
  impl:    FIXED (found in review). The document clock resolved numeric times against
             `params.epoch` only when one was set, so a grouped batch of numeric times with no
             `epoch` wrote `clock.interval: "0/60"` — raw numbers, where CZML wants ISO 8601 —
             while the entities in the same document had already defaulted to the Unix epoch.
             One document, two readings of the same times. All three inference sites now share
             an `effective_epoch` helper so they cannot drift again.
  impl:    FIXED (found in review). `hex_to_rgba` checked `hex.len() != 6`, which counts bytes,
             then sliced `&hex[0..2]`. A six-byte, five-character value such as `#aé123` passed
             the check and panicked on the slice. The colour comes from a feature attribute, so
             it was reachable from data, and routing the grouped-timeseries path through
             `styled_polygon_value_for` widened who could reach it. ASCII hex digits are now
             required before slicing.
  diag:    FIXED (found in review). Deferring the placement diagnostic: a feature read with
             `preserveRaw` can carry no geometry and a valid `czml.polygon` that places itself,
             and the first cut of the diagnostics fix reported `czml.empty_geometry` for it
             while the packet went out fully drawn. The error is now held until the `czml.*`
             restoration and the geometry auto-convert have had their turn, and raised only if
             the entity ends with neither a position nor a graphic.
  diag:    FIXED. `build()` printed the `output` compile and evaluation errors with `{e:?}`.
             Both types implement Display, so the message now gives the cause. §9 notes `build()`
             cannot classify at all.
  diag:    NOTE. `czml.missing_feature_id` and `czml.non_citygml_geometry` are raised only by
             the legacy `feature_to_packets`. Their help text ("Ensure upstream features carry a
             CityGML gml:id", "CZML Writer only converts CityGML geometry to polygons") is false
             of the shipped build, which parents packets on `feature.id` and draws any geometry.
             Codes are append-only, and the text goes with the legacy cleanup rather than being
             rewritten to describe a path that no longer exists.
  name:    OK.
  desc:    FIXED. "Export features as CZML for Cesium visualization. Supports static entities and
             time-animated timeseries. Configure timeField, groupTimeseriesBy, and epoch..." was
             imperative rather than third-person (§2), ran to three sentences, and read as setup
             instructions. It also said "a CZML file" nowhere near `groupBy`, which writes one
             file per group. Both now said, in two sentences.
  params:  FIXED. The parameter block's description was a 1,200-character markdown document with
             two YAML examples and three heading levels, which §3.3 asks to be one sentence
             summarising what the block configures; `timeField` and `epoch` carried their own
             YAML examples and bold-headed sections. All three rewritten. The depth is not lost:
             `docs/czml-timeseries.md` is where it already lived.
  params:  FIXED. `InterpolationAlgorithm`'s values were `LINEAR`/`LAGRANGE`/`HERMITE`, which
             §3.4 prohibits outright, and the variants carried a description but no `title`.
             Values are now camelCase with a title each, with uppercase serde aliases so an
             existing workflow still loads. The uppercase spelling is what CZML requires in the
             file, so `Display` still emits it — the wire value and the output value are
             deliberately different, and the note saying so was moved out of the doc comment,
             which ships to users.
  params:  FIXED. Ten top-level parameters, over §3.5's guideline of 8. `colorAttribute`,
             `opacity` and `heightAttribute` are one thing — `opacity` does nothing without
             `colorAttribute`, and all three apply to the same derived polygon — so they are now
             a `polygonStyle` group, which is one parameter by §3.5 and legitimately optional as
             a whole. That brings the count to 8, and the group's description is the natural
             place for the one fact that could not be stated per-leaf: the styling applies to
             entity packets, not to a feature written straight from its geometry. Remaining
             properties reordered required-first per §3.5.
  params:  FIXED. `opacity`'s description ended "Default: 180.", restating the schema `default`
             (§3.3). `groupBy` now says what the per-group path actually does.
  params:  ACCEPTED. `groupBy` names the house parameter, as on `GeoJSON Writer`, `Shapefile
             Writer` and nine processors, so it keeps the name despite sitting next to
             `groupTimeseriesBy`; the two descriptions carry the distinction instead.
  params:  DEFERRED. With `groupBy` set, each group's file is named `<hash>.json` under the
             `output` path — a hash of the group's values, and a `.json` extension on a CZML
             file. `GeoJSON Writer` and `Shapefile Writer` both name the file after the group's
             value instead. Changing it is an output-naming change of the kind already parked
             for the Shapefile Writer ("Deferred: Shapefile Writer output naming"), not an audit
             fix, and the description now states the behaviour accurately. TRIGGER: whoever
             takes the Shapefile Writer naming decision settles this writer in the same PR.
  ports:   OK. `features` in, no outputs (sink, §4.3 exempt).
  cat:     FIXED. `File`, which is for file utilities such as decompression and path handling.
             Sinks take `Output` (§5). `OBJ Writer` and `glTF Writer` are still on `File` and are
             both unaudited; this is a finding against them, not fixed here.
  tags:    FIXED. No tags at all. `czml` and `3d`, matching the reader and the pattern every
             audited writer follows (`citygml`/`3d` on CityGML Writer, `3d`/`tiling` on Cesium
             3D Tiles Writer).
  i18n:    Every changed string translated in ja/es/fr/zh, including the new `polygonStyle`
             leaves and the renamed enum variants. The nested `definitionI18n.PolygonStyleParam`
             keys were checked in `ja.json` and in the generated `actions_ja.json` rather than
             assumed from the schema shape, per §3.4's closing warning.
```

**`docs/czml-timeseries.md` stays orphaned, and this audit cannot adopt it.** The "Deferred:
Extended action documentation" item at the top of this file says the home and format for
per-action extended docs still need planning, and that until then concise wins. Inventing a
convention for one action would pre-empt that decision. What the audit *did* owe it is accuracy:
its `interpolationAlgorithm` examples were updated for the camelCase values, `polygonStyle` was
added to its parameter table, and its claim that the writer "falls back to legacy CityGML polygon
output" was corrected — #2444 replaced that fallback with per-feature geometry packets.

**The does-not-run reconciliation is still open, and this PR narrowed it.** Its trigger is a PR
that moves an action into or out of that bucket; these two left it when their ports merged in
September, so this PR does not meet it. What it did do is name the three departures the 15 never
recorded (`CityGML Writer`, `CZML Reader`, `CZML Writer`), so the bucket table now says the
figure is an upper bound and gives 12 as the number to verify when the item is finally done.

**Bucket arithmetic.** Both actions were in no list (owed since #2444 and #2468) and leave pending
audit in this PR, so pending audit stays at 3, and exposed and audited rises from 87 to 89. The
"does not run" figure stays written as 15 but is now labelled an upper bound: it still counts
these two and the `CityGML Writer`, so the real number is 12, pending the reconciliation item. Palette recounted with `grep -c 'true,' base_actions.go`: **114**, of which
25 are PLATEAU, cross-checked per section comment (Input 13, Output 13, Geometry 27, Attribute 13,
Feature / Flow 16, Utility 7, PLATEAU 25) with no duplicate keys.


### Post-review round — defects found reviewing this PR

A full review of this PR, run across the writer's logic, the generated surface and the audit's
own claims, found nine defects the audit had missed or created. All are fixed here.

**Two were silent wrong output.** A group where *no* feature carries a time is static, and the
untimed guard only fired when a sibling had one, so each feature pushed a bare triple into one
`cartographicDegrees`: Cesium reads a list longer than three as time-tagged quads, so three
untimed features put the entity at a garbage coordinate at a garbage time. Reachable from a
misspelled `timeField`, since the grouped path is chosen from the parameters alone. And grouping
`colorAttribute`, `opacity` and `heightAttribute` under `polygonStyle` left a workflow on the
flat spelling deserializing clean and writing an unstyled polygon, because `CzmlWriterParam`
does not deny unknown fields — the one place this PR broke compatibility while keeping `force2d`
and the uppercase interpolation values working two files away. The flat names are now hidden
`#[schemars(skip)]` fields that `build()` folds in, so the advertised surface is unchanged.

**Three were silent data loss.** `faces_of` returns `Ok` whenever any face exists, so a feature
holding both a polygon and a line string never reached `lines_of` and lost the line. A time value
that is neither a timestamp nor a number went into the file verbatim, where `JulianDate.fromIso8601`
throws and the whole document fails to load. An areal grouped-timeseries entity discards every
sample it collected, because a CZML polygon carries its own coordinates and cannot be moved by
`position` — kept, since animating areal features is a different output, but now reported under
`czml.areal_samples_dropped` instead of happening in silence.

**Two were descriptions that did not match the code**, which §8 calls a defect in its own right.
`timeField` promised that setting it alone makes "a time-dynamic entity of its own", but the
per-entity path writes a *static* position plus an availability window; the maintainer comment at
`build_embedded_czml_next` said so correctly while the shipped text did not. And `polygonStyle`
said an unstyled face packet gets "the default outline only" when it gets no outline at all — the
styled path is the one that adds it. Both corrected in all five languages, along with the two
interpolation parameters, which are read only on the grouped path and now say so.

**One was an accepted-but-unapplied parameter.** `polygonStyle` does not reach the geometry-only
path, which is the default one, so the most ordinary configuration there is accepted the block and
ignored it. The restriction stands, but it now says so once per node under
`czml.style_not_applied`.

**One was an unvalidated parameter written straight into the output.** `build()` refuses
`interpolationDegree: 0` on the argument that a bad value "would be written straight into the
output for a viewer to reject", and `epoch` got no such check: `2024-01-01` is not RFC 3339, so
every conversion that counts a numeric time from it failed and the file was unusable from a green
run. Refused in `build()` now, beside the degree.

Four codes were added for this round — `czml.unparsable_time`, `czml.areal_samples_dropped`,
`czml.style_not_applied` and `czml.parse_failed` — taking the registry from 79 to 83, and
`czml.untimed_sample`'s help text now covers the static shape as well as the time-dynamic one.
Every fix is pinned by a test that was mutation-checked: each one was re-run with its fix reverted
and observed to fail.

## Addendum: CityGML 3 Writer added to the palette

#2872 adds `CityGML 3 Writer`, which writes CityGML 3.0 through the audited `CityGML Writer` sink
with the version fixed by the action, and is refused at build without new-geometry. Its 3.0 path
was reviewed engine-side in #2872's review rounds, which is what counts it as audited.
`CityGML Writer` is unchanged and stays exposed and audited.

**Bucket arithmetic.** Exposed and audited rises from 89 to 90 and the palette from 114 to 115
(Output 13 to 14). No other bucket moves.

## Addendum: CityGML 3 Writer hidden from the palette

`CityGML 3 Writer` moves to `paletteHidden` until its CityGML 3.0 output is complete: point clouds,
terrain and the i-UR 4.0 work are still to come. This follows how the `CityGML Writer` was handled,
which reached the palette only with its audit. It stays in `baseActions`, so workflows that already
use it keep loading and running. The palette loses one Output entry; no audit bucket moves.
