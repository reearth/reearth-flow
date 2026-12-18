//! Checks that every local reference in the CityGML Writer's goldens names a
//! `gml:id` in the same golden.

use std::collections::{BTreeSet, HashSet};

use anyhow::Result;
use quick_xml::NsReader;
use quick_xml::events::{BytesStart, Event};
use quick_xml::name::{Namespace, ResolveResult};
use reearth_flow_common::xml_text;

/// GML 3.1.1 (CityGML 2.0) and GML 3.2 (CityGML 3.0).
const GML_NAMESPACES: [&str; 2] = [
    "http://www.opengis.net/gml",
    "http://www.opengis.net/gml/3.2",
];

/// `xlink:href`, and a CityGML 2.0 texture's `uri` and `ring`, matched by local name.
const REFERENCE_ATTRIBUTES: [&str; 3] = ["href", "uri", "ring"];

/// The fragments of local references (`#...`) that name no `gml:id` in `xml`.
/// An empty fragment is always dangling; references to other files or URLs are not checked.
fn dangling_references(xml: &str) -> Result<BTreeSet<String>> {
    let mut reader = NsReader::from_str(xml);
    xml_text::configure(reader.config_mut());
    let mut ids = HashSet::new();
    let mut fragments = BTreeSet::new();
    let mut buf = Vec::new();
    loop {
        buf.clear();
        let (_, event) = xml_text::read_resolved_event_into(&mut reader, &mut buf)?;
        match event {
            Event::Start(element) | Event::Empty(element) => {
                collect(&reader, &element, &mut ids, &mut fragments)?
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(fragments
        .into_iter()
        .filter(|fragment| fragment.is_empty() || !ids.contains(fragment))
        .collect())
}

fn collect(
    reader: &NsReader<&[u8]>,
    element: &BytesStart,
    ids: &mut HashSet<String>,
    fragments: &mut BTreeSet<String>,
) -> Result<()> {
    for attribute in element.attributes() {
        let attribute = attribute?;
        let (namespace, local) = reader.resolver().resolve_attribute(attribute.key);
        let local = local.as_ref();
        if local == "id" {
            if let ResolveResult::Bound(Namespace(uri)) = namespace
                && GML_NAMESPACES.contains(&uri)
            {
                ids.insert(xml_text::attribute_value(&attribute)?.into_owned());
            }
        } else if REFERENCE_ATTRIBUTES.contains(&local) {
            let value = xml_text::attribute_value(&attribute)?;
            if let Some(fragment) = value.strip_prefix('#') {
                fragments.insert(fragment.to_owned());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Context;
    use pretty_assertions::assert_eq;
    use std::fs;
    use std::path::Path;

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn local_references_resolve_against_gml_ids() -> Result<()> {
        let xml = r##"<root xmlns:gml="http://www.opengis.net/gml" xmlns:xlink="http://www.w3.org/1999/xlink">
            <gml:Polygon gml:id="a"/>
            <member xlink:href="#a"/>
            <member xlink:href="#missing"/>
            <member xlink:href="#"/>
            <member xlink:href="other.gml#a"/>
            <member xlink:href="other.gml#elsewhere"/>
            <target uri="#a"/>
            <target uri="#gone"/>
            <textureCoordinates ring="#a"/>
            <textureCoordinates ring="#lost"/>
        </root>"##;
        assert_eq!(
            dangling_references(xml)?,
            set(&["", "gone", "lost", "missing"])
        );
        Ok(())
    }

    #[test]
    fn only_gml_ids_count_as_targets() -> Result<()> {
        let xml = r##"<root xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:other="urn:other">
            <gml:Polygon gml:id="gml32"/>
            <thing id="plain" other:id="foreign"/>
            <member xlink:href="#gml32"/>
            <member xlink:href="#plain"/>
            <member xlink:href="#foreign"/>
        </root>"##;
        assert_eq!(dangling_references(xml)?, set(&["foreign", "plain"]));
        Ok(())
    }

    /// Fails both ways: a case in `known-dangling.txt` must still dangle, and any other
    /// case must not.
    #[test]
    fn citygml_writer_goldens_have_no_unexpected_dangling_references() -> Result<()> {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let known_path = manifest.join("../../tools/citygml-schema/known-dangling.txt");
        let known: BTreeSet<String> = fs::read_to_string(&known_path)
            .with_context(|| format!("reading {}", known_path.display()))?
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(str::to_owned)
            .collect();

        let cases = manifest.join("../data/testcases/citygml_writer");
        let mut names = BTreeSet::new();
        let mut failures = Vec::new();
        for entry in fs::read_dir(&cases).with_context(|| format!("reading {}", cases.display()))? {
            let dir = entry?.path();
            let golden = dir.join("expected_output.gml");
            if !golden.is_file() {
                continue;
            }
            let name = dir
                .file_name()
                .context("case directory has no name")?
                .to_string_lossy()
                .into_owned();
            let xml = fs::read_to_string(&golden)
                .with_context(|| format!("reading {}", golden.display()))?;
            let dangling = dangling_references(&xml).with_context(|| format!("parsing {name}"))?;
            match (known.contains(&name), dangling.is_empty()) {
                (true, true) => failures.push(format!(
                    "{name} has no dangling reference now: drop it from tools/citygml-schema/known-dangling.txt"
                )),
                (false, false) => {
                    let list: Vec<String> = dangling.iter().map(|f| format!("#{f}")).collect();
                    failures.push(format!(
                        "{name} has a local reference with no matching gml:id: {}",
                        list.join(", ")
                    ));
                }
                _ => {}
            }
            names.insert(name);
        }
        for name in known.difference(&names) {
            failures.push(format!(
                "{name} in tools/citygml-schema/known-dangling.txt names no case with an expected_output.gml"
            ));
        }

        assert!(
            !names.is_empty(),
            "no goldens found under {}",
            cases.display()
        );
        failures.sort();
        assert!(failures.is_empty(), "{}", failures.join("\n"));
        Ok(())
    }
}
