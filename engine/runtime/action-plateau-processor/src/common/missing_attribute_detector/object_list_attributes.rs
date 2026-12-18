//! C05 (必須属性等の欠落) and C06 (現われない属性等): whether the features have
//! the attributes that the objectlist marks as 作成対象.

use std::collections::{HashMap, HashSet};

use fastxml::transform::{EditableNode, EditableNodeRef};

use crate::common::PlateauProfile;
use crate::object_list::ObjectListValue;

/// The element paths of a feature, in qualified names: for each element, the
/// chains of ancestors that lead to it, from the element alone (`c`, `b/c`) up
/// to the whole path from the root (`root/a/b/c`).
#[derive(Debug, Default)]
pub(super) struct ElementPaths(HashSet<String>);

impl ElementPaths {
    pub(super) fn collect(root: &EditableNode) -> Self {
        let mut paths = Self(HashSet::from([root.qname()]));
        let mut ancestors = vec![root.qname()];
        for child in root.children() {
            paths.add(&child, &mut ancestors);
        }
        paths
    }

    fn add(&mut self, node: &EditableNodeRef, path: &mut Vec<String>) {
        path.push(node.qname());
        for start in 0..path.len() {
            self.0.insert(path[start..].join("/"));
        }
        for child in node.children() {
            self.add(&child, path);
        }
        path.pop();
    }

    fn contains(&self, path: &str) -> bool {
        self.0.contains(path)
    }
}

/// An attribute path of the objectlist, split into pairs of a property and its
/// value element (e.g. `a/B`, `c/D`, `e`).
#[derive(Debug, Clone)]
struct AttributePath(Vec<String>);

impl AttributePath {
    fn new(path: &str) -> Self {
        let names: Vec<&str> = path.split('/').collect();
        Self(names.chunks(2).map(|pair| pair.join("/")).collect())
    }

    /// Whether the feature has what holds the attribute, but not the attribute.
    fn is_missing_in(&self, elements: &ElementPaths) -> bool {
        self.0.split_last().is_some_and(|(attribute, holders)| {
            holders.iter().all(|holder| elements.contains(holder)) && !elements.contains(attribute)
        })
    }
}

impl std::fmt::Display for AttributePath {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0.join("/"))
    }
}

/// The attributes that the objectlist expects of a feature type.
#[derive(Debug, Clone, Default)]
struct ExpectedAttributes {
    required: Vec<AttributePath>,
    conditional: Vec<AttributePath>,
    /// The C06 targets that no feature has had so far
    unseen: HashSet<String>,
}

impl From<&ObjectListValue> for ExpectedAttributes {
    fn from(value: &ObjectListValue) -> Self {
        let paths = |paths: &[String]| paths.iter().map(|path| AttributePath::new(path)).collect();
        Self {
            required: paths(&value.required),
            conditional: paths(&value.conditional),
            unseen: value.target.iter().cloned().collect(),
        }
    }
}

/// A C05 error or warning of a feature.
pub(super) struct MissingAttribute {
    pub(super) path: String,
    pub(super) severity: &'static str,
}

/// A C06 target that no feature of the type has.
pub(super) struct UnseenAttribute<'a> {
    pub(super) feature_type: &'a str,
    pub(super) path: &'a str,
}

/// C05 and C06 over the features of a package.
#[derive(Debug, Clone, Default)]
pub(super) struct ObjectListAttributes {
    expected: HashMap<String, ExpectedAttributes>,
    /// Number of the missing required attributes (C05)
    pub(super) required_count: usize,
}

impl ObjectListAttributes {
    /// Returns the C05 errors of the feature, and records for C06 the
    /// attributes it has.
    pub(super) fn check(
        &mut self,
        feature_type: &str,
        object_list_value: Option<&ObjectListValue>,
        elements: &ElementPaths,
        profile: &PlateauProfile,
    ) -> Vec<MissingAttribute> {
        let expected = self
            .expected
            .entry(feature_type.to_string())
            .or_insert_with(|| object_list_value.map(Into::into).unwrap_or_default());
        expected.unseen.retain(|path| !elements.contains(path));

        let missing = |paths: &[AttributePath], severity| -> Vec<MissingAttribute> {
            paths
                .iter()
                .filter(|path| path.is_missing_in(elements))
                .map(|path| MissingAttribute {
                    path: path.to_string(),
                    severity,
                })
                .collect()
        };
        // Only a root without parts must have the conditional attributes itself.
        let conditional_severity = match profile.part_property(feature_type) {
            Some(property) if !elements.contains(&format!("{feature_type}/{property}")) => "Error",
            _ => "Warn",
        };
        let mut errors = missing(&expected.required, "Error");
        self.required_count += errors.len();
        errors.extend(missing(&expected.conditional, conditional_severity));
        errors
    }

    /// The C06 errors of the features checked so far.
    pub(super) fn unseen(&self) -> impl Iterator<Item = UnseenAttribute<'_>> {
        self.expected.iter().flat_map(|(feature_type, expected)| {
            expected
                .unseen
                .iter()
                .map(move |path| UnseenAttribute { feature_type, path })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::FeatureFragment;
    use super::super::tests::TEST_PROFILE;

    /// Multi-segment paths are rejected when their parent-child
    /// pairs exist in different parts of the tree but never as a contiguous chain.
    #[test]
    fn test_element_paths_reject_non_contiguous_chain() {
        // XML where uro:aaa has child uro:BBB, and uro:ccc has child uro:BBB
        // with child uro:ddd.  The pair (uro:aaa, uro:BBB) exists and
        // (uro:BBB, uro:ddd) exists, but NOT as a contiguous chain under uro:aaa.
        let xml = r#"
<bldg:Building xmlns:bldg="http://www.opengis.net/citygml/building/2.0"
    xmlns:gml="http://www.opengis.net/gml"
    xmlns:uro="https://www.geospatial.jp/iur/uro/3.0"
    gml:id="test1">
  <uro:aaa>
    <uro:BBB/>
  </uro:aaa>
  <uro:ccc>
    <uro:BBB>
      <uro:ddd>value</uro:ddd>
    </uro:BBB>
  </uro:ccc>
</bldg:Building>"#;

        let paths = FeatureFragment::read(xml, "bldg", &TEST_PROFILE)
            .unwrap()
            .element_paths;

        // Individual elements exist
        assert!(paths.contains("uro:aaa"));
        assert!(paths.contains("uro:BBB"));
        assert!(paths.contains("uro:ddd"));

        // Two-segment paths that actually exist
        assert!(paths.contains("uro:aaa/uro:BBB"));
        assert!(paths.contains("uro:ccc/uro:BBB"));
        assert!(paths.contains("uro:BBB/uro:ddd"));

        // Three-segment contiguous chain that DOES exist: ccc > BBB > ddd
        assert!(paths.contains("uro:ccc/uro:BBB/uro:ddd"));

        // Three-segment path that does NOT exist as contiguous chain:
        // aaa > BBB exists, BBB > ddd exists, but aaa's BBB has no child ddd.
        assert!(!paths.contains("uro:aaa/uro:BBB/uro:ddd"));
    }
}
