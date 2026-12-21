use std::collections::{HashMap, hash_map::Entry};
use std::io::BufRead;
use std::sync::Arc;

use indexmap::IndexMap;
use quick_xml::NsReader;
use quick_xml::events::Event;
use quick_xml::name::ResolveResult;
use reearth_flow_common::xml_text;
use reearth_flow_types::{Attribute, AttributeValue, Attributes, CitygmlFeatureExt, Feature};
use url::Url;

use super::codespace::CodelistResolver;
pub use super::coordinate_handling::CoordinateHandling;
pub use super::utils::CityGmlVersion;
use super::utils::{
    EMPTY_NS_ID, ElementGroup, NamespaceRegistry, QName, XLINK_NS_ID, XmlChild, XmlNode,
    gml_id_attr, hoisted_attributes, local_name, xlink_href_attr,
};

pub(super) type RawNodeKey = (String, String); // (file_url, gml_id)

pub(crate) struct RawNode {
    pub(crate) name: QName,
    pub(crate) attrs: Vec<(QName, String)>,
    pub(crate) children: Vec<RawChild>,
    pub(crate) source_url: Arc<Url>,
}

pub(crate) enum RawChild {
    Element(Arc<RawNode>),
    Text(String),
    Ref(RawNodeKey),
}

pub(crate) type RawRegistry = HashMap<RawNodeKey, Arc<RawNode>>;

#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("XML error: {0}")]
    Xml(#[from] quick_xml::Error),
    #[error("Encoding error: {0}")]
    Encoding(String),
    #[error("Malformed XML: {0}")]
    Malformed(String),
    #[error("No CityModel root element found")]
    NoCityModel,
    #[error(
        "CityModel root element doesn't match the expected CityGML version {expected:?}: found tag {found}"
    )]
    VersionMismatch {
        expected: CityGmlVersion,
        found: String,
    },
    #[error("Unexpected end of file inside CityModel")]
    UnexpectedEof,
}

/// First pass parser which builds gml:id and namespace lookups
/// Call `parse()` once per file, then `finish()` to hand off the raw state for xlink resolution.
pub struct Parser {
    raw_registry: RawRegistry,
    pub(super) ns_registry: NamespaceRegistry,
    pending: Vec<Arc<RawNode>>,
    version: CityGmlVersion,
}

impl std::fmt::Debug for Parser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Parser")
            .field("pending", &self.pending.len())
            .field("raw_registry", &self.raw_registry.len())
            .finish_non_exhaustive()
    }
}

impl Parser {
    pub fn new(version: CityGmlVersion) -> Self {
        Self {
            raw_registry: RawRegistry::new(),
            ns_registry: NamespaceRegistry::new(),
            pending: Vec::new(),
            version,
        }
    }

    /// The CityGML edition this parser reads.
    pub fn version(&self) -> CityGmlVersion {
        self.version
    }

    /// Same shape as the new-geometry `Parser`'s constructor, ignored here: this
    /// legacy parser doesn't do `gml:id` synthesis.
    pub fn with_extract_tags(
        version: CityGmlVersion,
        _extract_tags: std::collections::HashSet<String>,
    ) -> Self {
        Self::new(version)
    }

    /// Same shape as the new-geometry `Parser`'s option, not implemented by this
    /// legacy parser and ignored.
    pub fn coordinate_handling(self, _handling: CoordinateHandling) -> Self {
        self
    }

    pub fn parse(&mut self, source: &[u8], source_url: &Url) -> Result<(), ParseError> {
        let src = std::str::from_utf8(source)
            .map_err(|e| ParseError::Encoding(format!("Non-UTF-8 content: {e}")))?;
        let mut reader = NsReader::from_str(src);
        xml_text::configure(reader.config_mut());
        let mut buf = Vec::new();
        let source_url_arc = Arc::new(source_url.clone());

        let core_ns_id = self.version.core_ns_id();

        loop {
            match next_event(&mut reader, &mut buf, &mut self.ns_registry)? {
                OwnedEvent::Start { name, .. }
                    if local_name(&name.0) == "CityModel" && name.1 == core_ns_id =>
                {
                    break;
                }
                OwnedEvent::Start { name, .. } if local_name(&name.0) == "CityModel" => {
                    return Err(ParseError::VersionMismatch {
                        expected: self.version,
                        found: name.0,
                    });
                }
                OwnedEvent::Eof => return Err(ParseError::NoCityModel),
                _ => {}
            }
        }

        loop {
            match next_event(&mut reader, &mut buf, &mut self.ns_registry)? {
                OwnedEvent::Start { name, attrs } => {
                    let ln = local_name(&name.0);
                    if ln == "cityObjectMember" || ln == "featureMember" {
                        let member = parse_element(
                            &mut reader,
                            &mut buf,
                            name,
                            attrs,
                            &source_url_arc,
                            &mut self.ns_registry,
                        )?;
                        if let Some(feature_node) =
                            member.children.iter().find_map(|child| match child {
                                RawChild::Element(node) => Some(Arc::clone(node)),
                                _ => None,
                            })
                        {
                            collect_ids(
                                &feature_node,
                                source_url_arc.as_str(),
                                &mut self.raw_registry,
                            );
                            self.pending.push(feature_node);
                        } else {
                            tracing::warn!("empty cityObjectMember/featureMember, skipped");
                        }
                    } else {
                        skip_element(&mut reader, &mut buf, &mut self.ns_registry)?;
                    }
                }
                OwnedEvent::End => break,
                OwnedEvent::Eof => return Err(ParseError::UnexpectedEof),
                _ => {}
            }
        }

        Ok(())
    }

    /// Consume the parser and return raw state for xlink resolution and downstream processing.
    /// Caller is responsible for running `xlink::resolve(pending, &raw_registry)`.
    pub(super) fn finish(self) -> (Vec<Arc<RawNode>>, RawRegistry, NamespaceRegistry) {
        (self.pending, self.raw_registry, self.ns_registry)
    }
}

pub fn to_feature(
    node: &XmlNode,
    citygml_attribute_key: Option<&str>,
    hoist_attributes: &[String],
    resolver: &mut CodelistResolver,
    keep_absolute_code_space: bool,
) -> Feature {
    let content =
        match node_to_attribute_value(node, hoist_attributes, resolver, keep_absolute_code_space) {
            // A city object with nothing but geometry still has an attribute tree.
            AttributeValue::String(_) => AttributeValue::Map(Attributes::new()),
            content => content,
        };
    build_feature(
        &node.name.0,
        gml_id_attr(&node.attrs).as_deref(),
        content,
        citygml_attribute_key,
    )
}

pub fn node_to_attribute_value(
    node: &XmlNode,
    hoist_attributes: &[String],
    resolver: &mut CodelistResolver,
    keep_absolute_code_space: bool,
) -> AttributeValue {
    let mut elem_groups: IndexMap<String, ElementGroup> = IndexMap::new();
    let mut text_parts: Vec<String> = Vec::new();

    for child in &node.children {
        match child {
            XmlChild::Element(e) => {
                let group = elem_groups.entry(e.name.0.clone()).or_default();
                let coded = resolver.resolve(e);
                let hoisted = hoisted_attributes(e, hoist_attributes, keep_absolute_code_space);
                let value = node_to_attribute_value(
                    e,
                    hoist_attributes,
                    resolver,
                    keep_absolute_code_space,
                );
                match coded {
                    Some(coded) => coded.push_into(group, value, hoisted),
                    None => group.push(value, hoisted),
                }
            }
            XmlChild::Text(t) => text_parts.push(t.clone()),
            XmlChild::Geometry(..) => {}
        }
    }

    if elem_groups.is_empty() {
        return AttributeValue::String(text_parts.join(""));
    }

    let mut map = Attributes::new();
    if !text_parts.is_empty() {
        map.insert(
            Attribute::new("$"),
            AttributeValue::String(text_parts.join("")),
        );
    }
    for (name, group) in elem_groups {
        // Legacy collects no malformations (see `build_features_reporting`); clashes go unreported.
        group.insert_into(&mut map, &name);
    }

    AttributeValue::Map(map)
}

fn collect_ids(node: &Arc<RawNode>, source_url: &str, registry: &mut RawRegistry) {
    if let Some(id) = gml_id_attr(&node.attrs) {
        let key = (source_url.to_string(), id.clone());
        if let Entry::Vacant(entry) = registry.entry(key) {
            entry.insert(Arc::clone(node));
        } else {
            tracing::error!(
                id,
                source_url,
                "duplicate gml:id encountered; keeping first definition and skipping duplicate"
            );
        }
    }
    for child in &node.children {
        if let RawChild::Element(e) = child {
            collect_ids(e, source_url, registry);
        }
    }
}

fn href_to_key(href: &str, base: &Url) -> Option<RawNodeKey> {
    if let Some(frag) = href.strip_prefix('#') {
        Some((base.as_str().to_string(), frag.to_string()))
    } else if let Some((file, frag)) = href.split_once('#') {
        base.join(file)
            .ok()
            .map(|u| (u.to_string(), frag.to_string()))
    } else {
        tracing::warn!(href, "unsupported xlink:href format, skipped");
        None
    }
}

enum OwnedEvent {
    Start {
        name: QName,
        attrs: Vec<(QName, String)>,
    },
    End,
    Empty {
        name: QName,
        attrs: Vec<(QName, String)>,
    },
    Text(String),
    Eof,
    Other,
}

fn next_event<R: BufRead>(
    reader: &mut NsReader<R>,
    buf: &mut Vec<u8>,
    ns_reg: &mut NamespaceRegistry,
) -> Result<OwnedEvent, ParseError> {
    let (ns_result, event) =
        xml_text::read_resolved_event_into(reader, buf).map_err(ParseError::Xml)?;
    let elem_ns_id = match ns_result {
        ResolveResult::Bound(ns) => ns_reg.intern(ns.into_inner()),
        _ => EMPTY_NS_ID,
    };
    match event {
        Event::Start(e) => Ok(OwnedEvent::Start {
            name: (e.name().as_ref().to_owned(), elem_ns_id),
            attrs: extract_attrs(&e, reader, ns_reg)?,
        }),
        Event::End(_) => Ok(OwnedEvent::End),
        Event::Empty(e) => Ok(OwnedEvent::Empty {
            name: (e.name().as_ref().to_owned(), elem_ns_id),
            attrs: extract_attrs(&e, reader, ns_reg)?,
        }),
        Event::Text(t) => Ok(OwnedEvent::Text(
            xml_text::unescape(&t)
                .map_err(ParseError::Xml)?
                .into_owned(),
        )),
        Event::CData(c) => Ok(OwnedEvent::Text(c.into_inner().into_owned())),
        Event::Eof => Ok(OwnedEvent::Eof),
        _ => Ok(OwnedEvent::Other),
    }
}

fn parse_element<R: BufRead>(
    reader: &mut NsReader<R>,
    buf: &mut Vec<u8>,
    name: QName,
    attrs: Vec<(QName, String)>,
    source_url_arc: &Arc<Url>,
    ns_reg: &mut NamespaceRegistry,
) -> Result<RawNode, ParseError> {
    let href = xlink_href_attr(&attrs)
        .and_then(|href| href_to_key(href, source_url_arc.as_ref()))
        .map(|key| {
            let filtered = attrs
                .iter()
                .filter(|((q, ns), _)| !(local_name(q) == "href" && *ns == XLINK_NS_ID))
                .cloned()
                .collect::<Vec<_>>();
            (key, filtered)
        });
    let mut children = Vec::new();

    loop {
        match next_event(reader, buf, ns_reg)? {
            OwnedEvent::Start {
                name: cn,
                attrs: ca,
            } => {
                let child = parse_element(reader, buf, cn, ca, source_url_arc, ns_reg)?;
                children.push(RawChild::Element(Arc::new(child)));
            }
            OwnedEvent::Empty {
                name: cn,
                attrs: ca,
            } => {
                if let Some(href) = xlink_href_attr(&ca) {
                    if let Some(key) = href_to_key(href, source_url_arc.as_ref()) {
                        let filtered: Vec<(QName, String)> = ca
                            .into_iter()
                            .filter(|((q, ns), _)| !(local_name(q) == "href" && *ns == XLINK_NS_ID))
                            .collect();
                        children.push(RawChild::Element(Arc::new(RawNode {
                            name: cn,
                            attrs: filtered,
                            children: vec![RawChild::Ref(key)],
                            source_url: Arc::clone(source_url_arc),
                        })));
                    } else {
                        children.push(RawChild::Element(Arc::new(RawNode {
                            name: cn,
                            attrs: ca,
                            children: Vec::new(),
                            source_url: Arc::clone(source_url_arc),
                        })));
                    }
                } else {
                    children.push(RawChild::Element(Arc::new(RawNode {
                        name: cn,
                        attrs: ca,
                        children: Vec::new(),
                        source_url: Arc::clone(source_url_arc),
                    })));
                }
            }
            OwnedEvent::End => break,
            OwnedEvent::Eof => return Err(ParseError::UnexpectedEof),
            OwnedEvent::Text(t) if !t.trim().is_empty() => {
                children.push(RawChild::Text(t));
            }
            _ => {}
        }
    }

    if let Some((key, filtered_attrs)) = href {
        if !children.is_empty() {
            tracing::warn!(
                element = name.0,
                id = key.1,
                "xlink:href element had inline content; inline content ignored"
            );
        }
        return Ok(RawNode {
            name,
            attrs: filtered_attrs,
            children: vec![RawChild::Ref(key)],
            source_url: Arc::clone(source_url_arc),
        });
    }

    Ok(RawNode {
        name,
        attrs,
        children,
        source_url: Arc::clone(source_url_arc),
    })
}

fn skip_element<R: BufRead>(
    reader: &mut NsReader<R>,
    buf: &mut Vec<u8>,
    ns_reg: &mut NamespaceRegistry,
) -> Result<(), ParseError> {
    let mut depth: usize = 1;
    loop {
        match next_event(reader, buf, ns_reg)? {
            OwnedEvent::Start { .. } => depth += 1,
            OwnedEvent::End => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            OwnedEvent::Eof => return Err(ParseError::UnexpectedEof),
            _ => {}
        }
    }
    Ok(())
}

fn extract_attrs<R: BufRead>(
    e: &quick_xml::events::BytesStart<'_>,
    reader: &NsReader<R>,
    ns_reg: &mut NamespaceRegistry,
) -> Result<Vec<(QName, String)>, ParseError> {
    e.attributes()
        .map(|a| {
            let a = a.map_err(|err| ParseError::Malformed(format!("invalid attribute: {err}")))?;
            let qname_str = a.key.as_ref().to_owned();
            let ns_id = match reader.resolver().resolve_attribute(a.key).0 {
                ResolveResult::Bound(ns) => ns_reg.intern(ns.into_inner()),
                _ => EMPTY_NS_ID,
            };
            let v = xml_text::attribute_value(&a)
                .map_err(|err| ParseError::Malformed(format!("invalid attribute value: {err}")))?
                .to_string();
            Ok(((qname_str, ns_id), v))
        })
        .collect()
}

fn build_feature(
    feature_type: &str,
    gml_id: Option<&str>,
    content: AttributeValue,
    citygml_attribute_key: Option<&str>,
) -> Feature {
    let mut attrs = Attributes::new();

    match citygml_attribute_key {
        Some(key) => {
            attrs.insert(Attribute::new(key), content);
        }
        None => {
            if let AttributeValue::Map(map) = content {
                attrs.extend(map);
            }
        }
    }

    let mut feature = Feature::new_with_attributes(attrs);
    feature.update_feature_type(feature_type.to_string());
    if let Some(id) = gml_id {
        feature.update_feature_id(id.to_string());
    }
    feature
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::super::utils::NsId;
    use super::*;

    /// The attributes `node` builds, with no codelists to resolve.
    fn attribute_value(node: &XmlNode, flatten: &[String]) -> AttributeValue {
        node_to_attribute_value(node, flatten, &mut CodelistResolver::new(), false)
    }
    use reearth_flow_types::CitygmlFeatureExt;
    use url::Url;

    use crate::utils::{EMPTY_NS_ID, GML_NS_ID, XmlChild, XmlNode, test_url};

    fn dummy_url() -> Url {
        Url::parse("file:///test.gml").unwrap()
    }

    fn make_node(
        name: &str,
        ns: NsId,
        attrs: Vec<(&str, NsId, &str)>,
        children: Vec<XmlChild>,
    ) -> XmlNode {
        XmlNode {
            name: (name.to_string(), ns),
            attrs: attrs
                .into_iter()
                .map(|(q, ns, v)| ((q.to_string(), ns), v.to_string()))
                .collect(),
            children,
            source_url: test_url(),
        }
    }

    fn text(s: &str) -> XmlChild {
        XmlChild::Text(s.to_string())
    }

    fn elem(node: XmlNode) -> XmlChild {
        XmlChild::Element(Arc::new(node))
    }

    fn parse_test(xml: &[u8]) -> Result<(), ParseError> {
        let mut parser = Parser::new(CityGmlVersion::V3);
        parser.parse(xml, &dummy_url())
    }

    #[test]
    fn parse_errors_for_non_citygml() {
        assert!(matches!(
            parse_test(b"<Foo/>"),
            Err(ParseError::NoCityModel)
        ));
    }

    #[test]
    fn parse_extracts_top_level_features() {
        let xml = br#"
<core:CityModel
  xmlns:core="http://www.opengis.net/citygml/3.0"
  xmlns:bldg="http://www.opengis.net/citygml/building/3.0"
  xmlns:gml="http://www.opengis.net/gml/3.2">
  <core:cityObjectMember>
    <bldg:Building gml:id="bldg001">
      <bldg:lod1Solid/>
    </bldg:Building>
  </core:cityObjectMember>
  <core:cityObjectMember>
    <bldg:Building gml:id="bldg002"/>
  </core:cityObjectMember>
</core:CityModel>"#;

        let mut parser = Parser::new(CityGmlVersion::V3);
        parser.parse(xml, &dummy_url()).unwrap();
        let (pending, _, _) = parser.finish();

        assert_eq!(pending.len(), 2);
        assert_eq!(gml_id_attr(&pending[0].attrs), Some("bldg001".to_string()));
        assert_eq!(gml_id_attr(&pending[1].attrs), Some("bldg002".to_string()));
        assert_eq!(pending[0].name.0, "bldg:Building");
    }

    #[test]
    fn parse_non_standard_gml_prefix() {
        let xml = br#"
<core:CityModel
  xmlns:core="http://www.opengis.net/citygml/3.0"
  xmlns:bldg="http://www.opengis.net/citygml/building/3.0"
  xmlns:g="http://www.opengis.net/gml/3.2">
  <core:cityObjectMember>
    <bldg:Building g:id="bldg001"/>
  </core:cityObjectMember>
</core:CityModel>"#;

        let mut parser = Parser::new(CityGmlVersion::V3);
        parser.parse(xml, &dummy_url()).unwrap();
        let (pending, raw_reg, _) = parser.finish();
        assert_eq!(gml_id_attr(&pending[0].attrs), Some("bldg001".to_string()));
        assert!(raw_reg.contains_key(&(dummy_url().to_string(), "bldg001".to_string())));
    }

    #[test]
    fn parse_registers_ids_in_registry() {
        let xml = br#"
<core:CityModel
  xmlns:core="http://www.opengis.net/citygml/3.0"
  xmlns:bldg="http://www.opengis.net/citygml/building/3.0"
  xmlns:gml="http://www.opengis.net/gml/3.2">
  <core:cityObjectMember>
    <bldg:Building gml:id="bldg001">
      <bldg:part gml:id="part001"/>
    </bldg:Building>
  </core:cityObjectMember>
</core:CityModel>"#;

        let mut parser = Parser::new(CityGmlVersion::V3);
        parser.parse(xml, &dummy_url()).unwrap();
        let (_, raw_reg, _) = parser.finish();

        let url = dummy_url().to_string();
        assert!(raw_reg.contains_key(&(url.clone(), "bldg001".to_string())));
        assert!(raw_reg.contains_key(&(url, "part001".to_string())));
    }

    #[test]
    fn parse_cross_file_gml_id_collision() {
        let xml = br#"
<core:CityModel
  xmlns:core="http://www.opengis.net/citygml/3.0"
  xmlns:bldg="http://www.opengis.net/citygml/building/3.0"
  xmlns:gml="http://www.opengis.net/gml/3.2">
  <core:cityObjectMember>
    <bldg:Building gml:id="shared001"/>
  </core:cityObjectMember>
</core:CityModel>"#;

        let url_a = Url::parse("file:///a.gml").unwrap();
        let url_b = Url::parse("file:///b.gml").unwrap();

        let mut parser = Parser::new(CityGmlVersion::V3);
        parser.parse(xml, &url_a).unwrap();
        parser.parse(xml, &url_b).unwrap();
        let (_, raw_reg, _) = parser.finish();

        assert_eq!(raw_reg.len(), 2);
        assert!(raw_reg.contains_key(&(url_a.to_string(), "shared001".to_string())));
        assert!(raw_reg.contains_key(&(url_b.to_string(), "shared001".to_string())));
        let node_a = raw_reg
            .get(&(url_a.to_string(), "shared001".to_string()))
            .unwrap();
        let node_b = raw_reg
            .get(&(url_b.to_string(), "shared001".to_string()))
            .unwrap();
        assert!(!Arc::ptr_eq(node_a, node_b));
    }

    #[test]
    fn parse_skips_non_member_children() {
        let xml = br#"
<core:CityModel
  xmlns:core="http://www.opengis.net/citygml/3.0"
  xmlns:bldg="http://www.opengis.net/citygml/building/3.0"
  xmlns:gml="http://www.opengis.net/gml/3.2">
  <gml:boundedBy><gml:Envelope/></gml:boundedBy>
  <core:cityObjectMember>
    <bldg:Building gml:id="bldg001"/>
  </core:cityObjectMember>
</core:CityModel>"#;

        let mut parser = Parser::new(CityGmlVersion::V3);
        parser.parse(xml, &dummy_url()).unwrap();
        let (pending, _, _) = parser.finish();
        assert_eq!(pending.len(), 1);
    }

    #[test]
    fn parse_errors_on_truncated_citygml() {
        let xml = br#"
<core:CityModel
  xmlns:core="http://www.opengis.net/citygml/3.0"
  xmlns:bldg="http://www.opengis.net/citygml/building/3.0"
  xmlns:gml="http://www.opengis.net/gml/3.2">
  <core:cityObjectMember>
    <bldg:Building gml:id="bldg001"/>
  </core:cityObjectMember>"#;

        assert!(matches!(parse_test(xml), Err(ParseError::UnexpectedEof)));
    }

    #[test]
    fn parse_skips_empty_member_without_panic() {
        let xml = br#"
<core:CityModel
  xmlns:core="http://www.opengis.net/citygml/3.0"
  xmlns:bldg="http://www.opengis.net/citygml/building/3.0"
  xmlns:gml="http://www.opengis.net/gml/3.2">
  <core:cityObjectMember/>
  <core:cityObjectMember>
    <bldg:Building gml:id="bldg001"/>
  </core:cityObjectMember>
</core:CityModel>"#;

        let mut parser = Parser::new(CityGmlVersion::V3);
        parser.parse(xml, &dummy_url()).unwrap();
        let (pending, _, _) = parser.finish();
        assert_eq!(pending.len(), 1);
    }

    #[test]
    fn node_to_attribute_value_pure_text() {
        let node = make_node("gml:name", GML_NS_ID, vec![], vec![text("Building A")]);
        let av = attribute_value(&node, &[]);
        assert_eq!(av, AttributeValue::String("Building A".to_string()));
    }

    #[test]
    fn node_to_attribute_value_mixed_text_is_kept_under_dollar() {
        let node = make_node(
            "parent",
            EMPTY_NS_ID,
            vec![("gml:id", GML_NS_ID, "p1")],
            vec![
                text("hello"),
                elem(make_node("item", EMPTY_NS_ID, vec![], vec![text("x")])),
                text("world"),
            ],
        );
        let AttributeValue::Map(map) = attribute_value(&node, &[]) else {
            panic!("expected Map");
        };
        assert_eq!(
            map.get("$"),
            Some(&AttributeValue::String("helloworld".to_string()))
        );
        assert!(!map.contains_key("@gml:id"));
    }

    #[test]
    fn hoisted_attribute_applies_at_any_depth() {
        let leaf = elem(make_node(
            "name",
            EMPTY_NS_ID,
            vec![
                ("gml:id", GML_NS_ID, "n1"),
                ("other", EMPTY_NS_ID, "dropped"),
            ],
            vec![text("foo")],
        ));
        let node = make_node(
            "parent",
            EMPTY_NS_ID,
            vec![],
            vec![elem(make_node("mid", EMPTY_NS_ID, vec![], vec![leaf]))],
        );
        let AttributeValue::Map(parent) = attribute_value(&node, &["gml:id".to_string()]) else {
            panic!("expected Map");
        };
        let Some(AttributeValue::Map(mid)) = parent.get("mid") else {
            panic!("expected Map");
        };
        assert_eq!(
            mid.get("name@gml:id"),
            Some(&AttributeValue::String("n1".to_string()))
        );
        assert!(!mid.contains_key("name_other"));
    }

    #[test]
    fn parse_unescapes_attribute_values() {
        let xml = br#"
<core:CityModel
  xmlns:core="http://www.opengis.net/citygml/3.0"
  xmlns:bldg="http://www.opengis.net/citygml/building/3.0"
  xmlns:gml="http://www.opengis.net/gml/3.2">
  <core:cityObjectMember>
    <bldg:Building gml:id="bldg001" codeSpace="A &amp; B &lt;test&gt;"/>
  </core:cityObjectMember>
</core:CityModel>"#;

        let mut parser = Parser::new(CityGmlVersion::V3);
        parser.parse(xml, &dummy_url()).unwrap();
        let (pending, _, _) = parser.finish();

        assert_eq!(
            pending[0]
                .attrs
                .iter()
                .find(|((q, _), _)| q == "codeSpace")
                .map(|(_, v)| v.as_str()),
            Some("A & B <test>")
        );
    }

    #[test]
    fn parse_keeps_text_around_references_and_attribute_whitespace() {
        let xml = b"<core:CityModel xmlns:core=\"http://www.opengis.net/citygml/3.0\" \
xmlns:bldg=\"http://www.opengis.net/citygml/building/3.0\" \
xmlns:gml=\"http://www.opengis.net/gml/3.2\"><core:cityObjectMember>\
<bldg:Building gml:id=\"b1\"><bldg:class codeSpace=\"a&#10;b\tc\"> x &amp; y&#x20;z </bldg:class>\
</bldg:Building></core:cityObjectMember></core:CityModel>";

        let mut parser = Parser::new(CityGmlVersion::V3);
        parser.parse(xml, &dummy_url()).unwrap();
        let (pending, _, _) = parser.finish();

        let class = pending[0]
            .children
            .iter()
            .find_map(|child| match child {
                RawChild::Element(node) if node.name.0 == "bldg:class" => Some(node),
                _ => None,
            })
            .expect("bldg:class is parsed");
        let texts: Vec<&str> = class
            .children
            .iter()
            .filter_map(|child| match child {
                RawChild::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(texts, [" x & y z "]);
        assert_eq!(
            class.attrs,
            [(
                ("codeSpace".to_string(), EMPTY_NS_ID),
                "a\nb\tc".to_string()
            )]
        );
    }

    #[test]
    fn node_to_attribute_value_repeated_children_become_array() {
        let node = make_node(
            "parent",
            EMPTY_NS_ID,
            vec![],
            vec![
                elem(make_node("item", EMPTY_NS_ID, vec![], vec![text("a")])),
                elem(make_node("item", EMPTY_NS_ID, vec![], vec![text("b")])),
            ],
        );
        let AttributeValue::Map(map) = attribute_value(&node, &[]) else {
            panic!("expected Map");
        };
        let AttributeValue::Array(arr) = map.get("item").unwrap() else {
            panic!("expected Array");
        };
        assert_eq!(arr.len(), 2);
    }

    #[test]
    fn node_to_attribute_value_single_child_not_wrapped_in_array() {
        let node = make_node(
            "parent",
            EMPTY_NS_ID,
            vec![],
            vec![elem(make_node(
                "item",
                EMPTY_NS_ID,
                vec![],
                vec![text("only")],
            ))],
        );
        let AttributeValue::Map(map) = attribute_value(&node, &[]) else {
            panic!("expected Map");
        };
        assert!(matches!(map.get("item"), Some(AttributeValue::String(_))));
    }

    #[test]
    fn node_to_attribute_value_hoists_arbitrary_attribute_name() {
        // Regression test: hoist_attributes must not be hardcoded to "uom".
        let node = make_node(
            "parent",
            EMPTY_NS_ID,
            vec![],
            vec![elem(make_node(
                "con:value",
                EMPTY_NS_ID,
                vec![("codeSpace", EMPTY_NS_ID, "m")],
                vec![text("10.5")],
            ))],
        );
        let AttributeValue::Map(map) = attribute_value(&node, &["codeSpace".to_string()]) else {
            panic!("expected Map");
        };
        assert_eq!(
            map.get("con:value"),
            Some(&AttributeValue::String("10.5".to_string()))
        );
        assert_eq!(
            map.get("con:value@codeSpace"),
            Some(&AttributeValue::String("m".to_string()))
        );
    }

    #[test]
    fn node_to_attribute_value_does_not_hoist_unlisted_attribute_name() {
        let node = make_node(
            "parent",
            EMPTY_NS_ID,
            vec![],
            vec![elem(make_node(
                "con:value",
                EMPTY_NS_ID,
                vec![("uom", EMPTY_NS_ID, "m")],
                vec![text("10.5")],
            ))],
        );
        let AttributeValue::Map(map) = attribute_value(&node, &["codeSpace".to_string()]) else {
            panic!("expected Map");
        };
        assert_eq!(
            map.get("con:value"),
            Some(&AttributeValue::String("10.5".to_string()))
        );
        assert_eq!(map.get("con:value@uom"), None);
    }

    #[test]
    fn to_feature_sets_feature_type_and_id() {
        let node = make_node(
            "bldg:Building",
            EMPTY_NS_ID,
            vec![("gml:id", GML_NS_ID, "bldg001")],
            vec![],
        );
        let feature = to_feature(&node, None, &[], &mut CodelistResolver::new(), false);
        assert_eq!(feature.feature_type(), Some("bldg:Building".to_string()));
        assert_eq!(feature.feature_id(), Some("bldg001".to_string()));
    }

    #[test]
    fn to_feature_without_attribute_children_has_an_empty_tree() {
        let node = make_node("bldg:Building", EMPTY_NS_ID, vec![], vec![]);
        let feature = to_feature(
            &node,
            Some("tree"),
            &[],
            &mut CodelistResolver::new(),
            false,
        );
        assert_eq!(
            feature.attributes.get("tree"),
            Some(&AttributeValue::Map(Attributes::new()))
        );
    }
}
