use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::sync::Arc;

use approx::AbsDiffEq;
use quick_xml::events::Event;
use quick_xml::Reader;
use reearth_flow_geometry::types::{
    coordinate::Coordinate3D, geometry::Geometry3D, line_string::LineString3D,
    triangular_mesh::TriangularMesh,
};
use reearth_flow_runtime::{
    errors::BoxedError,
    event::EventHub,
    executor_operation::{ExecutorContext, NodeContext},
    forwarder::ProcessorChannelForwarder,
    node::{Port, Processor, ProcessorFactory, DEFAULT_PORT, REJECTED_PORT},
};
use reearth_flow_types::{
    Attribute, AttributeValue, Expr, Feature, Geometry as FlowGeometry, GeometryValue,
};
use rhai::AST;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::errors::PlateauProcessorError;

#[derive(Debug, Clone, Default)]
pub struct CityGmlMeshBuilderFactory;

impl ProcessorFactory for CityGmlMeshBuilderFactory {
    fn name(&self) -> &str {
        "PLATEAU4.CityGmlMeshBuilder"
    }

    fn description(&self) -> &str {
        "Validates CityGML mesh triangles by parsing raw XML: (1) each triangle has exactly 4 vertices, (2) each triangle is closed (first vertex equals last vertex)"
    }

    fn parameter_schema(&self) -> Option<schemars::schema::RootSchema> {
        Some(schemars::schema_for!(CityGmlMeshBuilderParam))
    }

    fn categories(&self) -> &[&'static str] {
        &["PLATEAU", "Geometry"]
    }

    fn get_input_ports(&self) -> Vec<Port> {
        vec![DEFAULT_PORT.clone()]
    }

    fn get_output_ports(&self) -> Vec<Port> {
        vec![
            DEFAULT_PORT.clone(),
            Port::new("not_closed"),
            Port::new("incorrect_vertices"),
            Port::new("wrong_orientation"),
            Port::new("degenerate_triangle"),
            Port::new("summary"),
            REJECTED_PORT.clone(),
        ]
    }

    fn build(
        &self,
        ctx: NodeContext,
        _event_hub: EventHub,
        _action: String,
        with: Option<HashMap<String, Value>>,
    ) -> Result<Box<dyn Processor>, BoxedError> {
        let params: CityGmlMeshBuilderParam = if let Some(with) = with.as_ref() {
            let value: Value = serde_json::to_value(with).map_err(|e| {
                PlateauProcessorError::CityGmlMeshBuilderFactory(format!(
                    "Failed to serialize `with` parameter: {e}"
                ))
            })?;
            serde_json::from_value(value).map_err(|e| {
                PlateauProcessorError::CityGmlMeshBuilderFactory(format!(
                    "Failed to deserialize `with` parameter: {e}"
                ))
            })?
        } else {
            return Err(PlateauProcessorError::CityCodeExtractorFactory(
                "Missing required parameter `with`".to_string(),
            )
            .into());
        };

        // Compile EPSG code expression for runtime evaluation
        let expr_engine = Arc::clone(&ctx.expr_engine);
        let epsg_code_ast = expr_engine
            .compile(params.epsg_code.as_ref())
            .map_err(|e| {
                PlateauProcessorError::CityGmlMeshBuilderFactory(format!(
                    "Failed to compile epsg_code expression: {e}"
                ))
            })?;

        Ok(Box::new(CityGmlMeshBuilder {
            params,
            relief_feature_counter: 0,
            global_params: with,
            epsg_code_ast,
        }))
    }
}

/// # CityGML Mesh Builder Parameters
/// Configure validation rules for CityGML mesh triangles
#[derive(Serialize, Deserialize, Debug, Clone, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CityGmlMeshBuilderParam {
    /// # Error Attribute Name
    /// Attribute name to store validation error messages (default: "_validation_error")
    #[serde(default = "default_error_attr")]
    pub error_attribute: Attribute,

    /// # Target EPSG Code
    /// EPSG code for coordinate transformation from source EPSG 6697. Accepts integer or string expression.
    pub epsg_code: Expr,
}

fn default_error_attr() -> Attribute {
    Attribute::new("_validation_error")
}

#[derive(Debug, Clone)]
pub struct CityGmlMeshBuilder {
    params: CityGmlMeshBuilderParam,
    relief_feature_counter: u64,
    global_params: Option<HashMap<String, Value>>,
    epsg_code_ast: AST,
}

impl Processor for CityGmlMeshBuilder {
    fn num_threads(&self) -> usize {
        16
    }

    fn process(
        &mut self,
        ctx: ExecutorContext,
        fw: &ProcessorChannelForwarder,
    ) -> Result<(), BoxedError> {
        let mut feature = ctx.feature.clone();

        // Evaluate EPSG code expression at runtime with feature context
        let target_epsg_code = self.evaluate_epsg_code(&ctx.feature, &ctx)?;

        // Get the CityGML file path from feature attributes
        let file_path = match feature.attributes.get(&Attribute::new("path")) {
            Some(AttributeValue::String(path)) => {
                // Remove file:// prefix if present
                path.strip_prefix("file://").unwrap_or(path).to_string()
            }
            _ => {
                // No path attribute, pass through unchanged
                fw.send(ctx.new_with_feature_and_port(feature.clone(), DEFAULT_PORT.clone()));
                // Also send summary feature for consistency
                let mut summary_feature = feature.clone();
                summary_feature.geometry = Arc::new(FlowGeometry::default());
                summary_feature.attributes_mut().insert(
                    Attribute::new("_relief_index"),
                    AttributeValue::Number(self.relief_feature_counter.into()),
                );
                fw.send(ctx.new_with_feature_and_port(summary_feature, Port::new("summary")));
                return Ok(());
            }
        };

        // Parse the raw XML and validate triangles
        let validation_result =
            match self.parse_and_validate_triangles(&file_path, &target_epsg_code) {
                Ok(result) => result,
                Err(e) => {
                    // If we can't parse the file, pass through with error
                    feature.attributes_mut().insert(
                        self.params.error_attribute.clone(),
                        AttributeValue::String(format!("Failed to parse CityGML: {e}")),
                    );
                    fw.send(ctx.new_with_feature_and_port(feature.clone(), DEFAULT_PORT.clone()));
                    // Also send summary feature for consistency
                    let mut summary_feature = feature.clone();
                    summary_feature.geometry = Arc::new(FlowGeometry::default());
                    summary_feature.attributes_mut().insert(
                        Attribute::new("_relief_index"),
                        AttributeValue::Number(self.relief_feature_counter.into()),
                    );
                    fw.send(ctx.new_with_feature_and_port(summary_feature, Port::new("summary")));
                    return Ok(());
                }
            };

        // Add the Relief Index attribute
        feature.attributes_mut().insert(
            Attribute::new("_relief_index"),
            AttributeValue::Number(self.relief_feature_counter.into()),
        );

        let ValidationResult {
            errors,
            triangular_mesh,
            epsg_code,
        } = validation_result;

        // Create and send summary feature
        // This contains file metadata with a null geometry for aggregation
        let mut summary_feature = feature.clone();
        summary_feature.geometry = Arc::new(FlowGeometry::default()); // Null geometry

        fw.send(ctx.new_with_feature_and_port(summary_feature, Port::new("summary")));
        if let Some(triangular_mesh) = triangular_mesh {
            let geometry_value =
                GeometryValue::FlowGeometry3D(Geometry3D::TriangularMesh(triangular_mesh));
            let geometry = FlowGeometry {
                epsg: epsg_code,
                value: geometry_value,
            };
            feature.geometry = Arc::new(geometry);

            // Send to default port
            fw.send(ctx.new_with_feature_and_port(feature.clone(), DEFAULT_PORT.clone()));
            return Ok(());
        }

        // Handle validation results - route to appropriate ports
        for error in errors {
            let mut error_feature = feature.clone();
            let Error {
                error_type,
                geometry,
            } = error;
            error_feature.geometry = Arc::new(FlowGeometry {
                epsg: epsg_code,
                value: geometry,
            });
            let port_name = match error_type {
                ErrorType::NotClosed => "not_closed",
                ErrorType::IncorrectNumVertices => "incorrect_vertices",
                ErrorType::WrongOrientation => "wrong_orientation",
                ErrorType::DegenerateTriangle => "degenerate_triangle",
            };
            fw.send(ctx.new_with_feature_and_port(error_feature, Port::new(port_name)));
        }

        Ok(())
    }

    fn finish(
        &mut self,
        _ctx: NodeContext,
        _fw: &ProcessorChannelForwarder,
    ) -> Result<(), BoxedError> {
        Ok(())
    }

    fn name(&self) -> &str {
        "CityGmlMeshBuilder"
    }
}

/// Validation result with categorized errors and geometry data
#[derive(Debug)]
struct ValidationResult {
    errors: Vec<Error>,
    // Geometry data
    triangular_mesh: Option<TriangularMesh<f64>>,
    epsg_code: Option<nusamai_projection::crs::EpsgCode>,
}

#[derive(Debug)]
struct Error {
    pub error_type: ErrorType,
    pub geometry: GeometryValue,
}

#[derive(Debug)]
enum ErrorType {
    NotClosed,
    IncorrectNumVertices,
    WrongOrientation,
    DegenerateTriangle,
}

impl CityGmlMeshBuilder {
    /// Evaluate the EPSG code expression at runtime
    fn evaluate_epsg_code(
        &self,
        feature: &Feature,
        ctx: &ExecutorContext,
    ) -> Result<String, BoxedError> {
        let expr_engine = Arc::clone(&ctx.expr_engine);
        let scope = feature.new_scope(expr_engine.clone(), &self.global_params);
        let epsg_code = scope
            .eval_ast::<rhai::Dynamic>(&self.epsg_code_ast)
            .map_err(|e| {
                PlateauProcessorError::CityGmlMeshBuilderFactory(format!(
                    "Failed to evaluate epsg_code expression: {e:?}"
                ))
            })?;

        // Handle both string and integer EPSG codes
        if let Some(s) = epsg_code.clone().try_cast::<String>() {
            Ok(s)
        } else if let Some(i) = epsg_code.clone().try_cast::<i64>() {
            Ok(i.to_string())
        } else {
            Err(PlateauProcessorError::CityGmlMeshBuilderFactory(format!(
                "epsg_code expression ({:?}) did not evaluate to a string or integer",
                epsg_code
            ))
            .into())
        }
    }

    /// Transform a 3D coordinate from EPSG 6697 to the target EPSG code
    fn transform_coordinate(
        &self,
        coord: Coordinate3D<f64>,
        proj: &proj::Proj,
    ) -> Result<Coordinate3D<f64>, BoxedError> {
        // CityGML coordinates are in lat/lon order (y, x in geographic terms)
        // coord.x = latitude, coord.y = longitude for EPSG 6697
        let transformed = proj.convert((coord.y, coord.x))?;

        // z coordinate remains unchanged
        Ok(Coordinate3D::new__(transformed.1, transformed.0, coord.z))
    }

    /// Parse CityGML XML and validate triangle coordinates before polygon construction
    fn parse_and_validate_triangles(
        &mut self,
        file_path: &str,
        target_epsg: &str,
    ) -> Result<ValidationResult, BoxedError> {
        let file = File::open(file_path)?;
        let buf_reader = BufReader::new(file);
        // No trim_text: quick-xml trims each text piece around a character
        // reference separately, which would glue numbers together. The
        // posList is split on whitespace below anyway.
        let mut reader = Reader::from_reader(buf_reader);

        let mut errors = Vec::new();
        let mut buf = Vec::new();
        let mut inside_triangle = false;
        let mut inside_pos_list = false;
        // quick-xml 0.42 splits text around references, so the posList is
        // collected up to its end tag before it is parsed.
        let mut pos_list_text = String::new();

        // Use target EPSG code for output geometry
        let epsg_code: Option<nusamai_projection::crs::EpsgCode> = target_epsg.parse::<u16>().ok();

        // Collect triangle faces for TriangularMesh
        let mut valid_faces: Vec<[Coordinate3D<f64>; 3]> = Vec::new();

        const EPSILON: f64 = 1e-6;

        let proj = proj::Proj::new_known_crs("EPSG:6697", &format!("EPSG:{}", target_epsg), None)
            .map_err(|e| {
            PlateauProcessorError::CityGmlMeshBuilderFactory(format!(
                "Failed to create PROJ transformation from 6697 to {target_epsg}: {e}"
            ))
        })?;
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => {
                    let name = e.name();

                    if name.as_ref() == "gml:Triangle" {
                        inside_triangle = true;
                    } else if inside_triangle && name.as_ref() == "gml:posList" {
                        inside_pos_list = true;
                        pos_list_text.clear();
                    } else if name.as_ref() == "dem:ReliefFeature" {
                        self.relief_feature_counter += 1;
                    }
                }
                Ok(Event::Text(e)) if inside_pos_list => {
                    pos_list_text.push_str(&e);
                }
                Ok(Event::GeneralRef(e)) if inside_pos_list => {
                    if let Ok(Some(c)) = e.resolve_char_ref() {
                        pos_list_text.push(c);
                    } else if let Some(v) = quick_xml::escape::resolve_predefined_entity(&e) {
                        pos_list_text.push_str(v);
                    }
                }
                Ok(Event::End(ref e)) if inside_pos_list && e.name().as_ref() == "gml:posList" => {
                    inside_pos_list = false;
                    // Parse the coordinate list
                    let text = std::mem::take(&mut pos_list_text);
                    let coords_text = text.trim();

                    // Split by whitespace and parse as f64
                    let values: Vec<f64> = coords_text
                        .split_whitespace()
                        .filter_map(|s| s.parse::<f64>().ok())
                        .collect();

                    // Values come in groups of 3 (x, y, z)
                    if !values.len().is_multiple_of(3) {
                        let error = Error {
                            error_type: ErrorType::IncorrectNumVertices,
                            geometry: GeometryValue::None,
                        };
                        errors.push(error);
                        continue;
                    }
                    let num_vertices = values.len() / 3;

                    // Build coordinates for the triangle and transform to target EPSG
                    let mut coords = Vec::new();
                    for i in 0..num_vertices {
                        let x = values[i * 3];
                        let y = values[i * 3 + 1];
                        let z = values[i * 3 + 2];
                        let source_coord = Coordinate3D::new__(x, y, z);

                        // Transform coordinate from EPSG 6697 to target EPSG
                        let transformed = self.transform_coordinate(source_coord, &proj)?;
                        coords.push(transformed);
                    }

                    // Validation 1: Check vertex count
                    if num_vertices != 4 {
                        let error = Error {
                            error_type: ErrorType::IncorrectNumVertices,
                            geometry: GeometryValue::FlowGeometry3D(Geometry3D::LineString(
                                LineString3D::new(coords.clone()),
                            )),
                        };
                        errors.push(error);
                        continue;
                    }

                    // Validation 2: Check if triangle is closed (first == last)
                    let first = coords[0];
                    let last = coords[3];
                    if (first - last).norm() > EPSILON {
                        let error = Error {
                            error_type: ErrorType::NotClosed,
                            geometry: GeometryValue::FlowGeometry3D(Geometry3D::LineString(
                                LineString3D::new(coords.clone()),
                            )),
                        };
                        errors.push(error);
                        continue;
                    }

                    // Validation 3: Check triangle orientation via normal vector
                    // Use transformed coordinates for orientation check
                    let v0 = coords[0];
                    let v1 = coords[1];
                    let v2 = coords[2];

                    // Edge vectors
                    let edge1_x = v1.x - v0.x;
                    let edge1_y = v1.y - v0.y;

                    let edge2_x = v2.x - v0.x;
                    let edge2_y = v2.y - v0.y;

                    // Cross product: edge1 × edge2
                    let normal_z = edge1_x * edge2_y - edge1_y * edge2_x;

                    // Check if z-component is negative
                    if normal_z > 0.0 {
                        let error = Error {
                            error_type: ErrorType::WrongOrientation,
                            geometry: GeometryValue::FlowGeometry3D(Geometry3D::LineString(
                                LineString3D::new(coords.clone()),
                            )),
                        };
                        errors.push(error);
                        continue;
                    }

                    // Validation 4: Check for degenerate triangle (area zero)
                    let a = coords[0];
                    let b = coords[1];
                    let c = coords[2];

                    let ab = (b - a).norm();
                    let ac = (c - a).norm();
                    let bc = (c - b).norm();
                    let is_degenerate = (ab + ac).abs_diff_eq(&bc, EPSILON)
                        || (ab + bc).abs_diff_eq(&ac, EPSILON)
                        || (ac + bc).abs_diff_eq(&ab, EPSILON);
                    if is_degenerate {
                        let error = Error {
                            error_type: ErrorType::DegenerateTriangle,
                            geometry: GeometryValue::FlowGeometry3D(Geometry3D::LineString(
                                LineString3D::new(coords.clone()),
                            )),
                        };
                        errors.push(error);
                        continue;
                    }

                    // If no errors, add this triangle as a valid face
                    valid_faces.push([coords[0], coords[1], coords[2]]);
                }
                Ok(Event::End(ref e)) => {
                    let name = e.name();
                    if name.as_ref() == "gml:Triangle" {
                        inside_triangle = false;
                    }
                }
                Ok(Event::Eof) => break,
                Err(e) => {
                    return Err(format!(
                        "XML parse error at position {}: {}",
                        reader.buffer_position(),
                        e
                    )
                    .into())
                }
                _ => {}
            }
            buf.clear();
        }

        // Build the TriangularMesh if we have valid faces and no errors
        let triangular_mesh = if !valid_faces.is_empty() && errors.is_empty() {
            Some(TriangularMesh::from_triangles(valid_faces))
        } else {
            None
        };

        Ok(ValidationResult {
            errors,
            triangular_mesh,
            epsg_code,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn builder() -> CityGmlMeshBuilder {
        CityGmlMeshBuilder {
            params: CityGmlMeshBuilderParam {
                error_attribute: default_error_attr(),
                epsg_code: Expr::new("6697"),
            },
            relief_feature_counter: 0,
            global_params: None,
            epsg_code_ast: AST::empty(),
        }
    }

    fn validate(pos_list: &str) -> ValidationResult {
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<dem:ReliefFeature xmlns:dem="urn:dem" xmlns:gml="urn:gml">
<gml:Triangle><gml:exterior><gml:LinearRing>
<gml:posList>{pos_list}</gml:posList>
</gml:LinearRing></gml:exterior></gml:Triangle>
</dem:ReliefFeature>"#
        );
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(xml.as_bytes()).unwrap();
        builder()
            .parse_and_validate_triangles(file.path().to_str().unwrap(), "6697")
            .unwrap()
    }

    fn summary(result: &ValidationResult) -> (Vec<String>, bool) {
        let errors = result
            .errors
            .iter()
            .map(|e| format!("{:?}", e.error_type))
            .collect();
        (errors, result.triangular_mesh.is_some())
    }

    #[test]
    fn pos_list_with_character_references_is_read_whole() {
        let plain = "35 139 1 35 139.001 1 35.001 139 1 35 139 1";
        let with_refs = "35&#32;139 1 35 139.001&#x20;1 35.001 139 1&#10;35 139 1";
        let expected = summary(&validate(plain));
        assert!(expected.0.iter().all(|e| e != "IncorrectNumVertices"));
        assert_eq!(summary(&validate(with_refs)), expected);
    }
}
