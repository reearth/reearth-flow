use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Cursor},
    sync::RwLock,
};

use bytes::Bytes;
use nusamai_citygml::{CityGmlElement, CityGmlReader, Envelope, ParseError, SubTreeReader};
use nusamai_plateau::{
    Entity, FlattenTreeTransform, GeometricMergedownTransform, appearance::AppearanceStore, models,
};
use quick_xml_nusamai::NsReader;
use reearth_flow_common::{str::to_hash, uri::Uri};
use reearth_flow_runtime::node::{FEATURES_PORT, IngestionMessage, Port};
use reearth_flow_types::{
    Attribute, AttributeValue, CitygmlFeatureExt, Feature,
    conversion::nusamai::from_nusamai_citygml_value, geometry::Geometry, lod::LodMask,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc::Sender;
use url::Url;

/// # CityGmlReader Parameters
///
/// Configuration for reading CityGML files as a data source.
#[derive(Serialize, Deserialize, Debug, Clone, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CityGmlReaderParam {
    /// # Flatten Feature Tree
    /// When enabled, extracts nested child city objects as separate features, each tagged with `parentId` and `parentType` attributes. Defaults to false.
    pub(super) flatten: Option<bool>,
}

#[cfg(not(feature = "new-geometry"))]
pub(crate) async fn read_citygml(
    content: &Bytes,
    input_path: Option<Uri>,
    params: &CityGmlReaderParam,
    sender: Sender<(Port, IngestionMessage)>,
) -> Result<(), crate::errors::SourceError> {
    let code_resolver = nusamai_plateau::codelist::Resolver::new();
    let cursor = Cursor::new(content);
    let buf_reader = BufReader::new(cursor);

    let base_url: Url = if let Some(input_path) = input_path {
        input_path.into()
    } else {
        Url::parse(".")
            .map_err(|e| crate::errors::SourceError::CityGmlFileReader(format!("{e:?}")))?
    };
    let mut xml_reader = NsReader::from_reader(buf_reader);
    let context = nusamai_citygml::ParseContext::new(base_url.clone(), &code_resolver);
    let mut citygml_reader = CityGmlReader::new(context);
    let mut st = citygml_reader
        .start_root(&mut xml_reader)
        .map_err(|e| crate::errors::SourceError::CityGmlFileReader(format!("{e:?}")))?;
    parse_tree_reader(&mut st, base_url, params.flatten.unwrap_or(false), sender)
        .await
        .map_err(|e| crate::errors::SourceError::CityGmlFileReader(format!("{e:?}")))?;
    Ok(())
}

#[cfg(not(feature = "new-geometry"))]
async fn parse_tree_reader<R: BufRead>(
    st: &mut SubTreeReader<'_, '_, R>,
    base_url: Url,
    flatten: bool,
    sender: Sender<(Port, IngestionMessage)>,
) -> Result<(), crate::errors::SourceError> {
    let mut entities = Vec::new();
    let mut global_appearances = AppearanceStore::default();
    let mut envelope = Envelope::default();

    st.parse_children(|st| {
        let path: &[u8] = &st.current_path();
        match path {
            b"gml:boundedBy" => {
                // skip
                Ok(())
            }
            b"gml:boundedBy/gml:Envelope" => {
                envelope.parse(st)?;
                Ok(())
            }
            b"core:cityObjectMember" => {
                let mut cityobj: models::TopLevelCityObject = Default::default();
                cityobj.parse(st)?;
                let geometry_store = st.collect_geometries(envelope.crs_uri.clone());
                let id = cityobj.id();
                let typename = cityobj.name();
                if let Some(root) = cityobj.into_object() {
                    let entity = Entity {
                        id: Some(id.to_string()),
                        typename: Some(typename.to_string()),
                        root,
                        base_url: base_url.clone(),
                        geometry_store: RwLock::new(geometry_store).into(),
                        appearance_store: Default::default(),
                        cross_file_feature_refs: vec![],
                    };
                    entities.push(entity);
                }
                Ok(())
            }
            b"app:appearanceMember" => {
                let mut app: models::appearance::AppearanceProperty = Default::default();
                app.parse(st)?;
                let models::appearance::AppearanceProperty::Appearance(app) = app else {
                    unreachable!();
                };
                global_appearances.update(app);
                Ok(())
            }
            other => Err(ParseError::SchemaViolation(format!(
                "Unrecognized element {}",
                String::from_utf8_lossy(other)
            ))),
        }
    })
    .map_err(|e| crate::errors::SourceError::CityGmlFileReader(format!("{e:?}")))?;
    let mut transformer = GeometricMergedownTransform::new();
    for entity in entities {
        {
            let geom_store = entity.geometry_store.read().unwrap();
            entity.appearance_store.write().unwrap().merge_global(
                &mut global_appearances,
                &geom_store.ring_ids,
                &geom_store.surface_spans,
            );
        }
        {
            let mut geom_store = entity.geometry_store.write().unwrap();
            geom_store.vertices.iter_mut().for_each(|v| {
                // Swap x and y (lat, lng -> lng, lat)
                (v[0], v[1], v[2]) = (v[1], v[0], v[2]);
            });
        }
        let attributes = from_nusamai_citygml_value(&entity.root);
        let city_gml_attributes = match attributes.len() {
            0 => AttributeValue::Null,
            1 => attributes.values().next().unwrap().clone(),
            _ => AttributeValue::Map(attributes),
        };
        let city_gml_attributes = city_gml_attributes.flatten();
        let gml_id = entity.root.id();
        let name = entity.root.typename();
        let attributes = HashMap::<Attribute, AttributeValue>::from([
            (Attribute::new("cityGmlAttributes"), city_gml_attributes),
            (
                Attribute::new("gmlName"),
                name.map(|s| AttributeValue::String(s.to_string()))
                    .unwrap_or(AttributeValue::Null),
            ),
            (
                Attribute::new("gmlId"),
                gml_id
                    .map(|s| AttributeValue::String(s.to_string()))
                    .unwrap_or(AttributeValue::Null),
            ),
            (
                Attribute::new("gmlRootId"),
                AttributeValue::String(format!("root_{}", to_hash(base_url.as_str()))),
            ),
        ]);
        let lod = LodMask::find_lods_by_citygml_value(&entity.root);
        let citygml_gml_id = gml_id.map(|id| id.to_string());
        let citygml_feature_type = name.map(|name| name.to_string());
        let citygml_lod = lod.to_u8();
        let entities = if flatten {
            FlattenTreeTransform::transform(entity)
        } else {
            vec![entity]
        };

        for mut ent in entities {
            transformer.transform(&mut ent);
            let geometry: Geometry = ent
                .try_into()
                .map_err(|e| crate::errors::SourceError::CityGmlFileReader(format!("{e:?}")))?;
            let mut feature: Feature = geometry.into();
            feature.extend(attributes.clone());
            if let Some(id) = &citygml_gml_id {
                feature.update_feature_id(id.clone());
            }
            if let Some(ft) = &citygml_feature_type {
                feature.update_feature_type(ft.clone());
            }
            feature.update_lod_mask(LodMask::from_u8(citygml_lod));
            sender
                .send((
                    FEATURES_PORT.clone(),
                    IngestionMessage::OperationEvent { feature },
                ))
                .await
                .map_err(|e| crate::errors::SourceError::CityGmlFileReader(format!("{e:?}")))?;
        }
    }
    Ok(())
}
