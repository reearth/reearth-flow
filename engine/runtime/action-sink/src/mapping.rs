use std::collections::HashMap;

use once_cell::sync::Lazy;
use reearth_flow_runtime::node::{NodeKind, SinkFactory};

use crate::{
    echo::EchoSinkFactory,
    file::{
        cesium3dtiles::sink::Cesium3DTilesSinkFactory, citygml::CityGmlWriterFactory,
        csv::CsvWriterFactory, czml::CzmlWriterFactory, excel_writer::ExcelWriterFactory,
        geojson::GeoJsonWriterFactory, geopackage::GeoPackageWriterFactory,
        gltf::GltfWriterSinkFactory, json::JsonWriterFactory, mvt::sink::MVTSinkFactory,
        obj::ObjWriterFactory, xml::XmlWriterFactory, zip::ZipFileWriterFactory,
    },
    noop::NoopSinkFactory,
};

#[cfg(not(feature = "new-geometry"))]
use crate::file::shapefile::ShapefileWriterFactory;
#[cfg(feature = "new-geometry")]
use crate::file::shapefile_next::ShapefileWriterFactory;

pub static ACTION_FACTORY_MAPPINGS: Lazy<HashMap<String, NodeKind>> = Lazy::new(|| {
    let factories: Vec<Box<dyn SinkFactory>> = vec![
        Box::<Cesium3DTilesSinkFactory>::default(),
        Box::new(CityGmlWriterFactory::Legacy),
        Box::new(CityGmlWriterFactory::V2),
        Box::new(CityGmlWriterFactory::V3),
        Box::<CsvWriterFactory>::default(),
        Box::<EchoSinkFactory>::default(),
        Box::<ExcelWriterFactory>::default(),
        Box::<JsonWriterFactory>::default(),
        Box::<NoopSinkFactory>::default(),
        Box::<GeoPackageWriterFactory>::default(),
        Box::<GeoJsonWriterFactory>::default(),
        Box::<MVTSinkFactory>::default(),
        Box::<GltfWriterSinkFactory>::default(),
        Box::<CzmlWriterFactory>::default(),
        Box::<ObjWriterFactory>::default(),
        Box::<ShapefileWriterFactory>::default(),
        Box::<XmlWriterFactory>::default(),
        Box::<ZipFileWriterFactory>::default(),
    ];
    factories
        .into_iter()
        .map(|f| (f.name().to_string(), NodeKind::Sink(f)))
        .collect::<HashMap<_, _>>()
});
