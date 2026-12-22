package app

// baseActions is the curated set of actions the Re:Earth Flow SaaS UI can use: GET /actions/:id
// serves them, and the palette lists them less paletteHidden. All other actions in the schema
// are available for workflow execution but hidden from the UI.
//
// An action is listed here only if it BOTH runs in the shipped build (action-standard.md §7.1)
// and has passed an engine-side review against that standard. Four reasons an action is absent,
// each with the trigger that would bring it back. The full inventory, with preliminary findings
// per action, is engine/dev-docs/action-review-findings.md.
//
//  1. Does not run in the shipped build. Its process/start exists only under
//     #[cfg(not(feature = "new-geometry"))], so it hits the trait default and errors on every
//     feature. Re-add as each port lands — tracked in Notion FLOW-DEV-182 "GEOM: Actions
//     Migration".
//
//  2. Pending audit. Runs, but has never had an engine-side pass against the action standard,
//     so its metadata is in whatever state it was authored in. Re-add per action as it is
//     audited.
//
//  3. Flagged for removal. Horizontal Reprojector and Vertical Reprojector are absent
//     permanently: the tracker marks both "To Be Removed", and their new-geometry impls are
//     stubs that error with a pointer to Coordinate Frame Reprojector, which is exposed below
//     and supersedes both. They owe an engine-side deletion, not a re-exposure.
//
//  4. Retired on design grounds, both unused in any workflow:
//     Attribute File Path Info Extractor duplicates File Property Extractor exactly (same five
//     output attributes, same values); the File one is documented and stays.
//     Attribute Bulk Array Joiner joins every array attribute with a hard-coded comma and an
//     opt-out list, and silently drops non-scalar elements. Its purpose looks to be CityGML
//     attribute flattening; it needs a decision on scope before it is offered.
var baseActions = map[string]bool{
	// Input
	"CityGML 2 Reader":    true,
	"CityGML 3 Reader":    true,
	"CSV Reader":          true,
	"CZML Reader":         true,
	"Feature Creator":     true,
	"File Path Extractor": true,
	"GeoJSON Reader":      true,
	"GeoPackage Reader":   true,
	"glTF Reader":         true,
	"JSON Reader":         true,
	"OBJ Reader":          true,
	"Shapefile Reader":    true,
	"SQL Reader":          true,
	// Output
	"Cesium 3D Tiles Writer": true,
	"CityGML Writer":         true,
	"CityGML 3 Writer":       true,
	"CSV Writer":             true,
	"CZML Writer":            true,
	"Echo Sink":              true,
	"Excel Writer":           true,
	"GeoJSON Writer":         true,
	"JSON Writer":            true,
	"MVT Writer":             true,
	"Noop Sink":              true,
	"Shapefile Writer":       true,
	"XML Writer":             true,
	"Zip File Writer":        true,
	// Geometry
	"Appearance Remover":           true,
	"Area Calculator":              true,
	"Area On Area Overlayer":       true,
	"Boundary Extractor":           true,
	"Bounds Extractor":             true,
	"Bufferer":                     true,
	"Coordinate Frame Reprojector": true,
	"CSG Builder":                  true,
	"CSG Evaluator":                true,
	"Dissolver":                    true,
	"Elevation Extractor":          true,
	"Extruder":                     true,
	"Footprint Replacer":           true,
	"Geometry Coercer":             true,
	"Geometry Extractor":           true,
	"Geometry Filter":              true,
	"Geometry Remover":             true,
	"Geometry Replacer":            true,
	"Geometry Splitter":            true,
	"Geometry Validator":           true,
	"Hole Counter":                 true,
	"Hole Extractor":               true,
	"JP Mesh Code Extractor":       true,
	"JP Mesh Code Replacer":        true,
	"JP Standard Grid Accumulator": true,
	"Line On Line Overlayer":       true,
	"Offsetter":                    true,
	"Spatial Filter":               true,
	"Two Dimension Forcer":         true,
	// Attribute
	"Attribute Aggregator":       true,
	"Attribute Conversion Table": true,
	"Attribute Flattener":        true,
	"Attribute Manager":          true,
	"Attribute Mapper":           true,
	"Attribute Range Mapper":     true,
	"Attribute Table Extractor":  true,
	"Bulk Attribute Renamer":     true,
	"Date Time Converter":        true,
	"List Concatenator":          true,
	"List Indexer":               true,
	"Null Attribute Mapper":      true,
	"Statistics Calculator":      true,
	// Feature / Flow
	"Feature CityGML 2 Reader":    true,
	"Feature CityGML 3 Reader":    true,
	"Feature Counter":             true,
	"Feature Duplicate Filter":    true,
	"Feature File Path Extractor": true,
	"Feature Filter":              true,
	"Feature GeoJSON Writer":      true,
	"Feature Joiner":              true,
	"Feature Merger":              true,
	"Feature Sorter":              true,
	"Feature Transformer":         true,
	"Feature Type Filter":         true,
	"Feature Writer":              true,
	"HTTP Caller":                 true,
	"Input Router":                true,
	"Output Router":               true,
	// Utility
	"Directory Decompressor":  true,
	"Echo Processor":          true,
	"File Property Extractor": true,
	"List Exploder":           true,
	"Noop Processor":          true,
	"XML Fragmenter":          true,
	"XML Validator":           true,
	// PLATEAU
	"PLATEAU4.AttributeFlattener":                      true,
	"PLATEAU4.BuildingInstallationGeometryTypeChecker": true,
	"PLATEAU4.BuildingUsageAttributeValidator":         true,
	"PLATEAU4.CityCodeExtractor":                       true,
	"PLATEAU4.DestinationMeshCodeExtractor":            true,
	"PLATEAU4.DomainOfDefinitionValidator":             true,
	"PLATEAU4.GmlNameCodeSpaceValidator":               true,
	"PLATEAU4.MaxLodExtractor":                         true,
	"PLATEAU4.MissingAttributeDetector":                true,
	"PLATEAU4.ObjectListExtractor":                     true,
	"PLATEAU4.SolidIntersectionTestPairCreator":        true,
	"PLATEAU4.TransitiveLinkResolver":                  true,
	"PLATEAU4.TransportationXlinkDetector":             true,
	"PLATEAU4.UDXFolderExtractor":                      true,
	"PLATEAU4.UnmatchedXlinkDetector":                  true,
	"PLATEAU6.BuildingUsageAttributeValidator":         true,
	"PLATEAU6.DestinationMeshCodeExtractor":            true,
	"PLATEAU6.DomainOfDefinitionValidator":             true,
	"PLATEAU6.MissingAttributeDetector":                true,
	"PLATEAU6.ObjectListExtractor":                     true,
	"PLATEAU6.SolidIntersectionTestPairCreator":        true,
	"PLATEAU6.TransitiveLinkResolver":                  true,
	"PLATEAU6.TransportationXlinkDetector":             true,
	"PLATEAU6.UDXFolderExtractor":                      true,
	"PLATEAU6.UnmatchedXlinkDetector":                  true,
}

// paletteHidden lists base actions the palette does not offer, either superseded or not yet finished.
// Their details are still served, so workflows that already use them keep loading and editing.
var paletteHidden = map[string]bool{
	// Superseded by JP Mesh Code Extractor.
	"PLATEAU4.DestinationMeshCodeExtractor": true,
	"PLATEAU6.DestinationMeshCodeExtractor": true,
	// Offered once its CityGML 3.0 output is complete and audited.
	"CityGML 3 Writer": true,
}

// inPalette reports whether the palette lists the action named name.
func inPalette(name string) bool {
	return baseActions[name] && !paletteHidden[name]
}
