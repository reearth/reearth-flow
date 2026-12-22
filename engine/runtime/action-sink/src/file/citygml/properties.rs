//! A feature's attributes as CityGML property elements, before placement.
//!
//! This inverts the shapes the CityGML readers write (`parser_next.rs`
//! `node_to_attribute_value`, `codespace.rs`): `"$"` is mixed text, an array
//! repeats its element, a nested map nests, and the hoisted
//! `{element}@{attribute}` sibling keys fold back onto the element they were
//! split from; the resolved code stays in a `{element}_code` sibling. Nothing here knows the schema; `placement` decides where, and
//! whether, each top-level property goes.

use std::collections::HashSet;

use reearth_flow_citygml::schema::{CityGmlVersion, QName};
use reearth_flow_diagnostics::ErrorCode;
use reearth_flow_types::{AttributeValue, Attributes};

use super::classes::Prefixes;
use super::writer::is_ncname;

/// Hoisted attributes written first, in this order; any other follows in the order it was read.
const ATTRIBUTE_ORDER: &[&str] = &["gml:id", "xlink:href", "xml:lang", "name", "Type"];

/// Keys a CityGML reader writes that the writer produces itself.
const NEVER_WRITTEN: &[&str] = &["gml:boundedBy", "app:appearance"];

const CODE_SUFFIX: &str = "_code";
const CODE_SPACE_SUFFIX: &str = "@codeSpace";
const XLINK_HREF: &str = "xlink:href";
const GML_ID: &str = "gml:id";

/// One element built from an attribute.
#[derive(Debug, Clone, PartialEq)]
pub struct XmlProperty {
    /// One of the prefixes the writer's `Prefixes` binds.
    pub prefix: String,
    pub local: String,
    /// XML attributes by the qualified name written, such as `uom`,
    /// `codeSpace`, `gml:id` or `xlink:href`.
    pub attrs: Vec<(String, String)>,
    pub text: Option<String>,
    pub children: Vec<XmlProperty>,
    /// Whether a child was left out because it had no value. Placement
    /// then drops this element if the schema requires a child it no longer
    /// has, rather than write it invalid.
    pub emptied: bool,
}

impl XmlProperty {
    pub fn new(prefix: &str, local: &str) -> Self {
        Self {
            prefix: prefix.to_owned(),
            local: local.to_owned(),
            attrs: Vec::new(),
            text: None,
            children: Vec::new(),
            emptied: false,
        }
    }

    /// The expanded name, through the table the property was built against.
    pub fn qname(&self, prefixes: &Prefixes) -> QName {
        QName::new(
            prefixes
                .namespace(&self.prefix)
                .expect("properties are built with known prefixes"),
            self.local.as_str(),
        )
    }

    /// Whether the element has something to write: a value, a child, an
    /// `xlink:href`, which makes it a reference, or a `gml:id`, which makes it
    /// an object the writer matches geometry to. Other XML attributes, such as `uom` or `codeSpace`, describe a
    /// value and never stand for one.
    pub fn has_content(&self) -> bool {
        self.text.is_some()
            || !self.children.is_empty()
            || self.attr(XLINK_HREF).is_some()
            || self.attr(GML_ID).is_some()
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

/// Why content was left out. Each maps to one registry code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skip {
    NotPlaced,
    OverLimit,
    NestedObject,
    /// An empty string, an element left with no value but XML attributes,
    /// one an empty value left without a part its schema requires, or an
    /// empty XML attribute. `null` is never one: nothing was there.
    EmptyValue,
    /// An object of a listed ADE, given as its own attribute, that its
    /// class has no single hook property for, or that is abstract.
    AdeObjectNotPlaced,
}

impl Skip {
    pub fn code(self) -> ErrorCode {
        match self {
            Skip::NotPlaced => ErrorCode::CitygmlAttributeNotPlaced,
            Skip::OverLimit => ErrorCode::CitygmlAttributeOverLimit,
            Skip::NestedObject => ErrorCode::CitygmlNestedObjectNotWritten,
            Skip::EmptyValue => ErrorCode::CitygmlEmptyValueNotWritten,
            Skip::AdeObjectNotPlaced => ErrorCode::CitygmlAdeObjectNotPlaced,
        }
    }
}

#[derive(Debug, Default)]
pub struct Converted {
    pub properties: Vec<XmlProperty>,
    pub skipped: Vec<Skip>,
    /// Absolute codelist URLs taken from `@codeSpace` siblings, first-seen
    /// order. Only these are staged: a relative `codeSpace` is the source's own
    /// text, relative to a document the output no longer sits beside, and is
    /// written as-is.
    pub code_spaces: Vec<String>,
    /// Top-level keys without a prefix, in order. A feature's own are Flow
    /// data, but in a configured CityGML map each is a source element in a
    /// default namespace, so the caller decides whether to report them.
    pub unprefixed: Vec<String>,
    /// Elements whose whole value was an empty string, in source order. One
    /// without an `href` is left out and counted once in `skipped` as
    /// [`Skip::EmptyValue`]. A reader that extracts a nested city object leaves
    /// its wrapper property so, so the caller, which knows the schema, decides
    /// whether to report each.
    pub blank_elements: Vec<BlankElement>,
}

/// An element whose whole value was an empty string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlankElement {
    /// The `(prefix, local)` of the element it sat in, or `None` for a
    /// top-level attribute, which sits in the feature itself.
    pub parent: Option<(String, String)>,
    pub prefix: String,
    pub local: String,
    /// Its `xlink:href`, which makes it a reference that is written.
    pub href: Option<String>,
}

/// The top-level attributes that are CityGML properties, as elements.
///
/// `__` keys, `$` and `excluded` are pipeline data, not properties,
/// and are passed over without a report. Unprefixed keys are never written
/// and are handed back in `unprefixed`. A prefix `prefixes` does not bind,
/// such as `uro` with no i-UR entry in `adeSchemas`, or a source's own choice
/// such as `building` for the building namespace, is not placed.
///
/// `is_geometry` says whether `(prefix, local)` is a geometry property, which
/// is written from geometry, never from text, and so is not placed;
/// `placement::is_geometry_property` answers it from the schema.
pub fn from_attributes(
    attributes: &Attributes,
    excluded: &HashSet<&str>,
    prefixes: &Prefixes,
    is_geometry: &dyn Fn(&str, &str) -> bool,
) -> Converted {
    let mut out = Converted::default();
    for (key, value) in attributes {
        let key = key.as_str();
        if excluded.contains(key) || is_never_written(key, attributes) {
            continue;
        }
        let Some((prefix, local)) = key.split_once(':') else {
            out.unprefixed.push(key.to_owned());
            continue;
        };
        if !is_known_name(prefix, local, prefixes) || is_geometry(prefix, local) {
            out.skipped.push(Skip::NotPlaced);
            continue;
        }
        let siblings = Siblings::of(key, attributes);
        let mut elements = Vec::new();
        push_elements(
            None,
            prefix,
            local,
            value,
            &siblings,
            prefixes,
            &mut elements,
            &mut out,
        );
        for element in elements {
            if is_nameless_2_0_generic_attribute(&element, prefixes) {
                out.skipped.push(Skip::NotPlaced);
            } else {
                out.properties.push(element);
            }
        }
    }
    out
}

/// The CityGML 2.0 generic attributes, each of which requires a `name` attribute.
const GENERIC_ATTRIBUTES_2_0: [&str; 7] = [
    "stringAttribute",
    "intAttribute",
    "doubleAttribute",
    "dateAttribute",
    "uriAttribute",
    "measureAttribute",
    "genericAttributeSet",
];

/// Whether `element` is a CityGML 2.0 generic attribute without its required
/// `name`, which a reader that does not hoist `name` drops.
fn is_nameless_2_0_generic_attribute(element: &XmlProperty, prefixes: &Prefixes) -> bool {
    prefixes.version() == CityGmlVersion::V2
        && prefixes.namespace(&element.prefix) == Some(prefixes.profile().generics)
        && GENERIC_ATTRIBUTES_2_0.contains(&element.local.as_str())
        && element.attr("name").is_none()
}

/// Whether `prefix:local` is a name the writer can bind and write.
fn is_known_name(prefix: &str, local: &str, prefixes: &Prefixes) -> bool {
    prefixes.namespace(prefix).is_some() && is_ncname(prefix) && is_ncname(local)
}

/// Whether `local` is named like the reader's geometry properties: `lod<N>…`
/// and `tin`. An ADE may give an attribute such a name, so on its own the name
/// is a guess; `placement::is_geometry_property` checks it against the schema.
pub(super) fn has_geometry_name(local: &str) -> bool {
    local == "tin"
        || local
            .strip_prefix("lod")
            .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

fn id_at(ids: Option<&AttributeValue>, index: usize) -> Option<&AttributeValue> {
    match ids {
        Some(AttributeValue::Array(ids)) => ids.get(index),
        Some(single) if index == 0 => Some(single),
        _ => None,
    }
}

/// The values of `map`, each repeat on its own, with the `gml:id` hoisted beside
/// it: a repeated element takes its id by position.
pub(super) fn with_gml_ids(map: &Attributes) -> Vec<(&str, &AttributeValue, Option<&str>)> {
    let mut out = Vec::new();
    for (key, value) in map {
        let ids = map.get(format!("{key}@{GML_ID}").as_str());
        let items = match value {
            AttributeValue::Array(items) => items.iter().collect(),
            single => vec![single],
        };
        for (index, item) in items.into_iter().enumerate() {
            let id = match id_at(ids, index) {
                Some(AttributeValue::String(id)) if !id.is_empty() => Some(id.as_str()),
                _ => None,
            };
            out.push((key.as_str(), item, id));
        }
    }
    out
}

/// Whether `key` of `map` is never written as a property of its own: a key
/// internal to Flow, one of [`NEVER_WRITTEN`], or a sibling of another key.
fn is_never_written(key: &str, map: &Attributes) -> bool {
    key.starts_with("__") || key == "$" || NEVER_WRITTEN.contains(&key) || is_sibling(key, map)
}

/// Whether `key` is a hoisted `@{attribute}` or `_code` sibling of a key in `map`.
fn is_sibling(key: &str, map: &Attributes) -> bool {
    key.split_once('@')
        .map(|(base, _)| base)
        .or_else(|| key.strip_suffix(CODE_SUFFIX))
        .is_some_and(|base| map.contains_key(base))
}

struct Siblings<'a> {
    code: Option<&'a AttributeValue>,
    code_space: Option<&'a AttributeValue>,
    /// The other hoisted attributes, ordered by [`ATTRIBUTE_ORDER`].
    attrs: Vec<(&'a str, &'a AttributeValue)>,
}

impl<'a> Siblings<'a> {
    fn of(key: &str, map: &'a Attributes) -> Self {
        let get = |suffix: &str| map.get(format!("{key}{suffix}").as_str());
        let mut attrs: Vec<(&'a str, &'a AttributeValue)> = map
            .iter()
            .filter_map(|(sibling, value)| {
                let attr = sibling.as_str().strip_prefix(key)?.strip_prefix('@')?;
                let declaration = attr == "xmlns" || attr.starts_with("xmlns:");
                (!declaration && attr != "codeSpace").then_some((attr, value))
            })
            .collect();
        attrs.sort_by_key(|(attr, _)| {
            ATTRIBUTE_ORDER
                .iter()
                .position(|known| known == attr)
                .unwrap_or(ATTRIBUTE_ORDER.len())
        });
        Self {
            code: get(CODE_SUFFIX),
            code_space: get(CODE_SPACE_SUFFIX),
            attrs,
        }
    }
}

/// Builds the element for each of `value`'s repeats and pairs the siblings
/// with the values they were split from.
///
/// `parent` is the element the value sits in, `None` at top level, and is
/// recorded with each [`BlankElement`].
///
/// Returns whether a value was left out because it had no value.
#[allow(clippy::too_many_arguments)]
fn push_elements(
    parent: Option<(&str, &str)>,
    prefix: &str,
    local: &str,
    value: &AttributeValue,
    siblings: &Siblings,
    prefixes: &Prefixes,
    into: &mut Vec<XmlProperty>,
    out: &mut Converted,
) -> bool {
    let items: Vec<&AttributeValue> = match value {
        AttributeValue::Array(items) => items.iter().collect(),
        _ => vec![value],
    };
    let takes: Vec<bool> = items.iter().map(|item| takes_code(item)).collect();
    // Sibling lists that match neither the values nor the values taking them
    // leave the whole property out.
    let (Ok(code), Ok(code_space)) = (
        align(entries(siblings.code), &takes),
        align(entries(siblings.code_space), &takes),
    ) else {
        out.skipped.push(Skip::NotPlaced);
        return false;
    };
    let mut emptied = false;
    for (index, item) in items.iter().copied().enumerate() {
        if matches!(item, AttributeValue::Array(_) | AttributeValue::Bytes(_)) {
            out.skipped.push(Skip::NotPlaced);
            continue;
        }
        let own = Siblings {
            code: code.as_ref().and_then(|list| list[index]),
            code_space: code_space.as_ref().and_then(|list| list[index]),
            // One entry per value, or one for all.
            attrs: siblings
                .attrs
                .iter()
                .filter_map(|(attr, value)| match value {
                    AttributeValue::Array(values) => Some((*attr, values.get(index)?)),
                    single => Some((*attr, *single)),
                })
                .collect(),
        };
        let empty = matches!(item, AttributeValue::String(text) if text.is_empty());
        let bare = own.code.is_none() && own.code_space.is_none() && own.attrs.is_empty();
        let written = element(prefix, local, item, &own, prefixes, out);
        let href = written
            .as_ref()
            .and_then(|element| element.attr(XLINK_HREF))
            .map(str::to_owned);
        if empty && (href.is_some() || (bare && written.is_none())) {
            out.blank_elements.push(BlankElement {
                parent: parent.map(|(prefix, local)| (prefix.to_owned(), local.to_owned())),
                prefix: prefix.to_owned(),
                local: local.to_owned(),
                href,
            });
        }
        match written {
            Some(element) => into.push(element),
            None => emptied = true,
        }
    }
    emptied
}

/// The sibling values of one key as a list: an array is its entries, a single
/// value is a list of one.
fn entries(value: Option<&AttributeValue>) -> Option<Vec<&AttributeValue>> {
    match value? {
        AttributeValue::Array(items) => Some(items.iter().collect()),
        single => Some(vec![single]),
    }
}

/// Pairs a `_code`/`@codeSpace` list with the values, one slot per value; a
/// value that takes no code gets `None`. The list has one entry per value, as
/// the reader writes it, or one per value that takes a code. `Err` if it has
/// neither length.
fn align<'a>(
    list: Option<Vec<&'a AttributeValue>>,
    takes: &[bool],
) -> Result<Option<Vec<Option<&'a AttributeValue>>>, ()> {
    let Some(list) = list else { return Ok(None) };
    if list.len() == takes.len() {
        return Ok(Some(
            list.into_iter()
                .zip(takes)
                .map(|(value, takes)| takes.then_some(value))
                .collect(),
        ));
    }
    if list.len() == takes.iter().filter(|takes| **takes).count() {
        let mut list = list.into_iter();
        return Ok(Some(
            takes
                .iter()
                .map(|takes| if *takes { list.next() } else { None })
                .collect(),
        ));
    }
    Err(())
}

/// Whether `value` can take a `_code`/`@codeSpace` sibling.
fn takes_code(value: &AttributeValue) -> bool {
    !matches!(value, AttributeValue::Array(_) | AttributeValue::Bytes(_))
}

/// One element, or `None` when the value has nothing to write.
///
/// As in FME, whose reader reads `<gen:value/>` as a missing value, an empty
/// string is no value. An element is written only with a value, a child, or
/// an `xlink:href` reference (`has_content`): an empty string writes nothing,
/// like `null`, and so does a map whose every entry was left out, or one left
/// with only XML attributes such as `uom`. An empty XML attribute is left off
/// an element that is written. `null` was never there, so it is not reported;
/// everything else left out here is, as `Skip::EmptyValue`.
fn element(
    prefix: &str,
    local: &str,
    value: &AttributeValue,
    siblings: &Siblings,
    prefixes: &Prefixes,
    out: &mut Converted,
) -> Option<XmlProperty> {
    let mut property = XmlProperty::new(prefix, local);
    let mut blank = match value {
        AttributeValue::Map(map) => fill_from_map(&mut property, map, prefixes, out),
        scalar => set_text(&mut property, scalar_text(scalar)),
    };
    if let Some(code) = siblings.code.and_then(scalar_text) {
        blank |= set_text(&mut property, Some(code));
    }
    if let Some(url) = siblings.code_space.and_then(scalar_text) {
        if url.is_empty() {
            out.skipped.push(Skip::EmptyValue);
        } else if set_attr(&mut property, "codeSpace", &url)
            && url::Url::parse(&url).is_ok()
            && !out.code_spaces.contains(&url)
        {
            out.code_spaces.push(url);
        }
    }
    for (attr, value) in &siblings.attrs {
        match scalar_text(value) {
            _ if !is_writable_attribute(attr, prefixes) => out.skipped.push(Skip::NotPlaced),
            Some(text) if text.is_empty() => out.skipped.push(Skip::EmptyValue),
            Some(text) => {
                set_attr(&mut property, attr, &text);
            }
            None if matches!(value, AttributeValue::Null) => {}
            None => out.skipped.push(Skip::NotPlaced),
        }
    }
    if !lifespan_date_fits(&property, prefixes) {
        out.skipped.push(Skip::NotPlaced);
        return None;
    }
    if property.has_content() {
        return Some(property);
    }
    if blank || !property.attrs.is_empty() {
        out.skipped.push(Skip::EmptyValue);
    }
    None
}

/// Whether `property` is not a `core:creationDate`, `core:terminationDate`,
/// `core:validFrom` or `core:validTo` whose value CityGML 3.0 rejects. In 3.0
/// all four are `xs:dateTime`, and the writer does not convert a date-only value.
fn lifespan_date_fits(property: &XmlProperty, prefixes: &Prefixes) -> bool {
    let lifespan = matches!(
        property.local.as_str(),
        "creationDate" | "terminationDate" | "validFrom" | "validTo"
    ) && prefixes.version() == CityGmlVersion::V3
        && prefixes.namespace(&property.prefix) == prefixes.namespace("core");
    match &property.text {
        Some(text) if lifespan => is_xs_date_time(text),
        _ => true,
    }
}

/// Whether `text` is in the lexical space of `xs:dateTime`, such as
/// `2020-01-01T00:00:00` or `2020-01-01T00:00:00+09:00`, once the leading and
/// trailing XML whitespace the type collapses is set aside.
fn is_xs_date_time(text: &str) -> bool {
    let text = text.trim_matches([' ', '\t', '\r', '\n']);
    fn digits(text: &str, count: usize) -> Option<u32> {
        (text.len() == count && text.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| text.parse().ok())
            .flatten()
    }
    // A time zone is `Z` or `±hh:mm` within 14:00.
    let (body, zone_ok) = if let Some(body) = text.strip_suffix('Z') {
        (body, true)
    } else if text.len() > 6 && matches!(text.as_bytes()[text.len() - 6], b'+' | b'-') {
        let (body, zone) = text.split_at(text.len() - 6);
        let offset = zone[1..]
            .split_once(':')
            .and_then(|(hours, minutes)| Some((digits(hours, 2)?, digits(minutes, 2)?)));
        let ok = offset.is_some_and(|(hours, minutes)| {
            minutes < 60 && (hours < 14 || (hours == 14 && minutes == 0))
        });
        (body, ok)
    } else {
        (text, true)
    };
    let Some((date, time)) = body.split_once('T') else {
        return false;
    };
    let (negative, date) = match date.strip_prefix('-') {
        Some(date) => (true, date),
        None => (false, date),
    };
    let mut parts = date.rsplitn(3, '-');
    let (Some(day), Some(month), Some(year)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    // Four digits at least, and no leading zero beyond four.
    let year_ok = year.len() >= 4
        && year.bytes().all(|byte| byte.is_ascii_digit())
        && (year.len() == 4 || !year.starts_with('0'));
    let (Ok(year), Some(month), Some(day)) =
        (year.parse::<i32>(), digits(month, 2), digits(day, 2))
    else {
        return false;
    };
    let year = if negative { -year } else { year };
    // XML Schema 1.0, which validators check against, has no year 0000.
    let date_ok =
        year_ok && year != 0 && chrono::NaiveDate::from_ymd_opt(year, month, day).is_some();

    let (clock, fraction) = match time.split_once('.') {
        Some((clock, fraction)) => (clock, Some(fraction)),
        None => (time, None),
    };
    let fraction_ok = fraction.is_none_or(|fraction| {
        !fraction.is_empty() && fraction.bytes().all(|byte| byte.is_ascii_digit())
    });
    let mut fields = clock.split(':');
    let (Some(hour), Some(minute), Some(second), None) = (
        fields.next().and_then(|hour| digits(hour, 2)),
        fields.next().and_then(|minute| digits(minute, 2)),
        fields.next().and_then(|second| digits(second, 2)),
        fields.next(),
    ) else {
        return false;
    };
    let zero_fraction = fraction.is_none_or(|fraction| fraction.bytes().all(|byte| byte == b'0'));
    let clock_ok = minute < 60
        && second < 60
        && (hour < 24 || (hour == 24 && minute == 0 && second == 0 && zero_fraction));
    zone_ok && date_ok && fraction_ok && clock_ok
}

/// Sets the element's value, an empty string as none. Returns whether it was
/// an empty string.
fn set_text(property: &mut XmlProperty, text: Option<String>) -> bool {
    let blank = text.as_deref() == Some("");
    property.text = text.filter(|text| !text.is_empty());
    blank
}

/// Adds the attribute unless the value already carries one of that name,
/// which then wins. Returns whether it was added.
fn set_attr(property: &mut XmlProperty, name: &str, value: &str) -> bool {
    if property.attr(name).is_some() {
        return false;
    }
    property.attrs.push((name.to_owned(), value.to_owned()));
    true
}

/// Fills `property` from a reader map. Returns whether its `"$"` value was an
/// empty string.
fn fill_from_map(
    property: &mut XmlProperty,
    map: &Attributes,
    prefixes: &Prefixes,
    out: &mut Converted,
) -> bool {
    let mut blank = false;
    for (key, value) in map {
        let key = key.as_str();
        if key == "$" {
            blank = set_text(property, scalar_text(value));
        } else if is_sibling(key, map) {
            continue;
        } else {
            match key.split_once(':') {
                Some((prefix, local)) if is_known_name(prefix, local, prefixes) => {
                    let siblings = Siblings::of(key, map);
                    let mut children = std::mem::take(&mut property.children);
                    let emptied = push_elements(
                        Some((property.prefix.as_str(), property.local.as_str())),
                        prefix,
                        local,
                        value,
                        &siblings,
                        prefixes,
                        &mut children,
                        out,
                    );
                    property.emptied |= emptied;
                    property.children = children;
                }
                _ => out.skipped.push(Skip::NotPlaced),
            }
        }
    }
    blank
}

/// Whether `name` can be written as an XML attribute: an `NCName`, or a
/// `prefix:local` pair of them whose prefix is bound. `xml` is bound by XML
/// itself and never declared, so `xml:lang` and its kin pass without a table
/// entry.
fn is_writable_attribute(name: &str, prefixes: &Prefixes) -> bool {
    match name.split_once(':') {
        Some((prefix, local)) => {
            is_ncname(prefix)
                && is_ncname(local)
                && (prefix == "xml" || prefixes.namespace(prefix).is_some())
        }
        None => is_ncname(name),
    }
}

fn scalar_text(value: &AttributeValue) -> Option<String> {
    match value {
        AttributeValue::String(text) => Some(text.clone()),
        AttributeValue::Number(number) => Some(format_number(number)),
        AttributeValue::Bool(flag) => Some(flag.to_string()),
        AttributeValue::DateTime(datetime) => Some(datetime.to_raw()),
        _ => None,
    }
}

/// A number as `xs:integer` and `xs:double` both accept it: an integral value
/// prints without a fraction, so a reader's `3.0` goes back out as `3`.
pub fn format_number(number: &serde_json::Number) -> String {
    if let Some(integer) = number.as_i64() {
        return integer.to_string();
    }
    if let Some(integer) = number.as_u64() {
        return integer.to_string();
    }
    // `f64`'s `Display` never adds a fraction to an integral value, and a
    // `serde_json::Number` is never NaN or infinite.
    number
        .as_f64()
        .map(|float| float.to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use pretty_assertions::assert_eq;
    use reearth_flow_types::{AttributeValue, Attributes};
    use serde_json::json;

    use super::*;

    fn attrs(value: serde_json::Value) -> Attributes {
        match AttributeValue::from(value) {
            AttributeValue::Map(map) => map,
            other => panic!("expected a map, got {other:?}"),
        }
    }

    /// The name test alone, which the schema check refines.
    fn by_name(_prefix: &str, local: &str) -> bool {
        has_geometry_name(local)
    }

    fn convert(value: serde_json::Value) -> Converted {
        from_attributes(
            &attrs(value),
            &HashSet::new(),
            &Prefixes::citygml2(),
            &by_name,
        )
    }

    fn names(properties: &[XmlProperty]) -> Vec<String> {
        properties
            .iter()
            .map(|p| format!("{}:{}", p.prefix, p.local))
            .collect()
    }

    fn convert_3_0(value: serde_json::Value) -> Converted {
        from_attributes(
            &attrs(value),
            &HashSet::new(),
            &Prefixes::for_version(reearth_flow_citygml::schema::CityGmlVersion::V3),
            &by_name,
        )
    }

    #[test]
    fn a_lifespan_date_without_a_time_is_left_out_under_3_0_only() {
        let value = json!({
            "core:creationDate": "2020-01-01",
            "core:terminationDate": "2030-01-01T00:00:00",
            "core:validFrom": "2020-01-01",
            "core:validTo": " 2030-01-01T00:00:00\n",
            "bldg:class": "2020-01-01"
        });

        let out = convert_3_0(value.clone());
        assert_eq!(
            names(&out.properties),
            ["core:terminationDate", "core:validTo", "bldg:class"]
        );
        assert_eq!(
            out.properties[1].text.as_deref(),
            Some(" 2030-01-01T00:00:00\n")
        );
        assert_eq!(out.skipped, [Skip::NotPlaced, Skip::NotPlaced]);

        let out = convert(value);
        assert_eq!(names(&out.properties).len(), 5);
        assert!(out.skipped.is_empty());
    }

    #[test]
    fn only_a_valid_xs_date_time_is_one() {
        for valid in [
            "2020-01-01T00:00:00",
            "2020-01-01T23:59:59.125",
            "2020-01-01T00:00:00Z",
            "2020-01-01T00:00:00+09:00",
            "2020-02-29T12:00:00-05:30",
            "-0044-03-15T00:00:00",
            "12020-01-01T00:00:00",
            "2020-01-01T24:00:00",
            " 2020-01-01T00:00:00 ",
            "\t\r\n2020-01-01T00:00:00Z\n",
        ] {
            assert!(is_xs_date_time(valid), "{valid}");
        }
        for invalid in [
            "2020-01-01",
            "2020-01-01 00:00:00",
            "2020-1-01T00:00:00",
            "2021-02-29T00:00:00",
            "2020-01-01T24:00:01",
            "2020-01-01T00:60:00",
            "2020-01-01T0:00:00",
            "2020-01-01T00:00:00.",
            "2020-01-01T00:00:00+9:00",
            "2020-01-01T00:00:00+15:00",
            "020-01-01T00:00:00",
            "02020-01-01T00:00:00",
            "0000-01-01T00:00:00",
            "-0000-01-01T00:00:00",
            " 2020-01-01 ",
            "2020-01-01 T00:00:00",
            "\u{a0}2020-01-01T00:00:00",
            "",
            " ",
        ] {
            assert!(!is_xs_date_time(invalid), "{invalid}");
        }
    }

    #[test]
    fn a_plain_text_property_becomes_one_element() {
        let out = convert(json!({ "bldg:storeysAboveGround": "3" }));
        assert_eq!(names(&out.properties), ["bldg:storeysAboveGround"]);
        assert_eq!(out.properties[0].text.as_deref(), Some("3"));
        assert!(out.skipped.is_empty());
    }

    #[test]
    fn unprefixed_reserved_and_never_written_keys_are_ignored_silently() {
        let out = convert(json!({
            "path": "a.gml", "lod": 2, "__citygml_gml_id": "b1", "$": "x",
            "gml:boundedBy": { "gml:Envelope": {} }, "app:appearance": { "app:Appearance": {} }
        }));
        assert!(out.properties.is_empty());
        assert!(out.skipped.is_empty());
    }

    #[test]
    fn configured_keys_are_excluded() {
        let excluded: HashSet<&str> = ["bldg:kind"].into_iter().collect();
        let out = from_attributes(
            &attrs(json!({ "bldg:kind": "x" })),
            &excluded,
            &Prefixes::citygml2(),
            &by_name,
        );
        assert!(out.properties.is_empty());
    }

    #[test]
    fn an_unknown_prefix_a_flattened_key_or_a_geometry_name_is_not_placed() {
        let out = convert(json!({
            "uro:buildingIDAttribute": { "uro:BuildingIDAttribute": {} },
            "uro:BuildingIDAttribute_uro:city": "x",
            "bldg:lod2Solid": "x",
            "dem:tin": "x"
        }));
        assert!(out.properties.is_empty());
        assert_eq!(out.skipped, vec![Skip::NotPlaced; 4]);
    }

    /// The reader keeps the source's own prefixes, and the writer binds only
    /// its own, so a source that chose another prefix is reported.
    #[test]
    fn a_source_prefix_the_writer_does_not_bind_is_not_placed() {
        let out = convert(json!({ "building:measuredHeight": "10.5" }));
        assert!(out.properties.is_empty());
        assert_eq!(out.skipped, vec![Skip::NotPlaced]);
    }

    /// Unprefixed keys are handed back for the caller to judge: most are
    /// pipeline data, but one may be a property read from a default namespace.
    #[test]
    fn unprefixed_keys_are_handed_back_unwritten() {
        let out = convert(json!({ "measuredHeight": "10.5", "__citygml_gml_id": "b1" }));
        assert!(out.properties.is_empty());
        assert!(out.skipped.is_empty());
        assert_eq!(out.unprefixed, ["measuredHeight"]);
    }

    #[test]
    fn a_text_property_takes_its_hoisted_uom() {
        let out = convert(json!({ "bldg:measuredHeight": "10.5", "bldg:measuredHeight@uom": "m" }));
        let p = &out.properties[0];
        assert_eq!(p.attrs, vec![("uom".to_string(), "m".to_string())]);
        assert_eq!(p.text.as_deref(), Some("10.5"));
    }

    #[test]
    fn a_numeric_measure_takes_its_hoisted_uom() {
        let out = convert(json!({ "bldg:measuredHeight": 10.0, "bldg:measuredHeight@uom": "m" }));
        assert_eq!(names(&out.properties), ["bldg:measuredHeight"]);
        let p = &out.properties[0];
        assert_eq!(p.text.as_deref(), Some("10"));
        assert_eq!(p.attr("uom"), Some("m"));
    }

    #[test]
    fn a_resolved_code_writes_the_code_and_its_codelist() {
        let out = convert(json!({
            "bldg:class": "普通建物",
            "bldg:class_code": "3001",
            "bldg:class@codeSpace": "file:///data/codelists/Building_class.xml"
        }));
        assert_eq!(names(&out.properties), ["bldg:class"]);
        let p = &out.properties[0];
        assert_eq!(p.text.as_deref(), Some("3001"));
        assert_eq!(
            p.attr("codeSpace"),
            Some("file:///data/codelists/Building_class.xml")
        );
        assert_eq!(
            out.code_spaces,
            ["file:///data/codelists/Building_class.xml"]
        );
    }

    #[test]
    fn a_code_without_a_kept_codelist_writes_the_code_alone() {
        let out = convert(json!({ "bldg:class": "普通建物", "bldg:class_code": "3001" }));
        let p = &out.properties[0];
        assert_eq!(p.text.as_deref(), Some("3001"));
        assert!(p.attrs.is_empty());
        assert!(out.code_spaces.is_empty());
    }

    #[test]
    fn repeated_codes_pair_each_value_with_its_own_sibling() {
        let out = convert(json!({
            "bldg:usage": ["住宅", "店舗"],
            "bldg:usage_code": ["411", "401"],
            "bldg:usage@codeSpace": ["file:///c/Building_usage.xml", "file:///c/Building_usage.xml"]
        }));
        assert_eq!(names(&out.properties), ["bldg:usage", "bldg:usage"]);
        assert_eq!(out.properties[0].text.as_deref(), Some("411"));
        assert_eq!(out.properties[1].text.as_deref(), Some("401"));
        assert_eq!(out.code_spaces, ["file:///c/Building_usage.xml"]);
    }

    #[test]
    fn nested_maps_become_nested_elements_with_siblings_resolved_at_every_level() {
        let out = convert(json!({
            "gen:measureAttribute": { "gen:value": 12.0, "gen:value@uom": "m" },
            "gen:measureAttribute@name": "高さ"
        }));
        let p = &out.properties[0];
        assert_eq!(p.attr("name"), Some("高さ"));
        assert_eq!(names(&p.children), ["gen:value"]);
        assert_eq!(p.children[0].attr("uom"), Some("m"));
        assert_eq!(p.children[0].text.as_deref(), Some("12"));
    }

    #[test]
    fn an_unknown_prefix_below_the_top_level_drops_only_that_element() {
        let out = convert(json!({
            "bldg:address": { "core:Address": {
                "foo:bar": "x",
                "core:xalAddress": { "xAL:AddressDetails": { "xAL:Country": { "xAL:CountryName": "日本" } } }
            } }
        }));
        let address = &out.properties[0].children[0];
        assert_eq!(names(&address.children), ["core:xalAddress"]);
        assert_eq!(out.skipped, vec![Skip::NotPlaced]);
    }

    #[test]
    fn a_2_0_generic_object_keeps_its_class_function_and_usage() {
        let out = convert(json!({
            "gen:class": "1000",
            "gen:function": ["a", "b"],
            "gen:usage": "c"
        }));
        assert_eq!(
            names(&out.properties),
            ["gen:class", "gen:function", "gen:function", "gen:usage"]
        );
        assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    }

    #[test]
    fn under_3_0_no_gen_property_needs_a_name_attribute() {
        let out = convert_3_0(json!({ "gen:class": "1000" }));
        assert_eq!(out.properties.len(), 1);
        assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    }

    #[test]
    fn the_2_0_generic_attributes_are_the_schemas() {
        let schema = reearth_flow_citygml::schema::SchemaSet::core_of(CityGmlVersion::V2).unwrap();
        let generics = Prefixes::citygml2().profile().generics;
        let head = QName::new(generics, "_genericAttribute");
        let mut found: Vec<&str> = schema
            .global_elements()
            .filter(|e| e.namespace == generics && **e != head && schema.substitutes_for(e, &head))
            .map(|e| e.local.as_str())
            .collect();
        found.sort_unstable();
        let mut expected = GENERIC_ATTRIBUTES_2_0.to_vec();
        expected.sort_unstable();
        assert_eq!(found, expected);
    }

    #[test]
    fn a_generic_attribute_without_its_name_is_not_placed() {
        let out = convert(json!({
            "gen:stringAttribute": [{ "gen:value": "x" }, { "gen:value": "y" }],
            "gen:stringAttribute@name": ["a", null]
        }));
        assert_eq!(out.properties.len(), 1);
        assert_eq!(out.skipped, vec![Skip::NotPlaced]);
    }

    /// `null` is no value, so nothing is written and nothing is reported, at
    /// every depth.
    #[test]
    fn a_null_value_writes_nothing_and_is_not_reported() {
        let out = convert(json!({
            "bldg:function": null,
            "bldg:usage": [null, null],
            "bldg:address": { "core:Address": { "core:xalAddress": null } }
        }));
        assert!(out.properties.is_empty(), "{:?}", out.properties);
        assert!(out.skipped.is_empty());
    }

    /// A `null` beside an ADE object in a list adds no second object.
    #[test]
    fn an_array_with_null_gives_one_property() {
        let (_, prefixes) = super::super::ade::iur4();
        let out = from_attributes(
            &attrs(json!({ "uro:BuildingIDAttribute": [
                { "uro:buildingID": "13104-bldg-1", "uro:city": "13104" },
                null
            ] })),
            &HashSet::new(),
            &prefixes,
            &by_name,
        );
        assert_eq!(names(&out.properties), ["uro:BuildingIDAttribute"]);
        assert_eq!(
            names(&out.properties[0].children),
            ["uro:buildingID", "uro:city"]
        );
        assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    }

    /// As in FME, an empty string is no value: it writes nothing, at every
    /// depth, and is reported.
    #[test]
    fn an_empty_value_writes_nothing_and_is_reported() {
        for value in [
            json!({ "bldg:roofType": "" }),
            json!({ "bldg:usage": ["", null] }),
            json!({ "bldg:roofType": { "$": "" } }),
            json!({ "bldg:address": { "core:Address": { "core:xalAddress": {
                "xAL:AddressDetails": { "xAL:Country": { "xAL:CountryName": "" } }
            } } } }),
        ] {
            let out = convert(value.clone());
            assert!(out.properties.is_empty(), "{value}: {:?}", out.properties);
            assert_eq!(out.skipped, vec![Skip::EmptyValue], "{value}");
        }
    }

    /// XML attributes such as `uom` describe a value and never stand for
    /// one, so an element with no value but attributes is not written.
    #[test]
    fn an_element_with_only_attributes_is_not_written_and_is_reported() {
        for value in [
            json!({ "bldg:measuredHeight": "", "bldg:measuredHeight@uom": "m" }),
            json!({ "bldg:class": "", "bldg:class@codeSpace": "../c.xml" }),
            json!({ "gen:stringAttribute": { "gen:value": null }, "gen:stringAttribute@name": "gone" }),
        ] {
            let out = convert(value.clone());
            assert!(out.properties.is_empty(), "{value}: {:?}", out.properties);
            assert_eq!(out.skipped, vec![Skip::EmptyValue], "{value}");
        }
    }

    /// An `xlink:href` makes the element a reference, which is content of its
    /// own.
    #[test]
    fn an_element_holding_only_a_reference_is_written() {
        let out = convert(json!({ "bldg:address": "", "bldg:address@xlink:href": "#a1" }));
        assert_eq!(names(&out.properties), ["bldg:address"]);
        assert_eq!(
            out.properties[0].attrs,
            vec![("xlink:href".to_string(), "#a1".to_string())]
        );
        assert!(out.skipped.is_empty());
    }

    /// A `gml:id` makes an element an object the writer matches geometry
    /// to, so a nested object read without data is still there to match.
    #[test]
    fn an_element_holding_only_its_gml_id_is_kept() {
        let out = convert(json!({
            "bldg:boundedBy": { "bldg:WallSurface": "", "bldg:WallSurface@gml:id": "w1" }
        }));
        assert_eq!(names(&out.properties), ["bldg:boundedBy"]);
        let wall = &out.properties[0].children[0];
        assert_eq!(wall.attr("gml:id"), Some("w1"));
        assert!(out.skipped.is_empty());
    }

    /// An empty XML attribute is left off; the element keeps its value.
    #[test]
    fn an_empty_xml_attribute_is_left_off_and_reported() {
        let out = convert(json!({
            "bldg:class": "3001",
            "bldg:class@codeSpace": "",
            "bldg:usage": "411",
            "bldg:usage_code": "411",
            "bldg:usage@codeSpace": "",
            "bldg:measuredHeight": 10.0,
            "bldg:measuredHeight@uom": ""
        }));
        assert_eq!(
            names(&out.properties),
            ["bldg:class", "bldg:usage", "bldg:measuredHeight"]
        );
        for (property, text) in out.properties.iter().zip(["3001", "411", "10"]) {
            assert_eq!(property.text.as_deref(), Some(text));
            assert!(property.attrs.is_empty(), "{property:?}");
        }
        assert!(out.code_spaces.is_empty());
        assert_eq!(out.skipped, vec![Skip::EmptyValue; 3]);
    }

    /// `null` for an XML attribute is no value either, and is not reported.
    #[test]
    fn a_null_xml_attribute_is_left_off_silently() {
        let out = convert(json!({ "bldg:class": "3001", "bldg:class@codeSpace": null }));
        assert_eq!(out.properties[0].text.as_deref(), Some("3001"));
        assert!(out.properties[0].attrs.is_empty());
        assert!(out.skipped.is_empty());
    }

    /// The parent keeps its other content, and is marked so placement can
    /// drop it if the schema required what was left out.
    #[test]
    fn an_empty_child_is_left_out_and_marks_its_parent() {
        let out = convert(json!({
            "bldg:address": { "core:Address": {
                "core:xalAddress": { "xAL:AddressDetails": "" },
                "core:multiPoint": "",
                "core:multiPoint@xlink:href": "#p1"
            }, "core:Address@gml:id": "a1" },
            "gen:intAttribute": { "gen:value": 3 },
            "gen:intAttribute@name": "n"
        }));
        assert_eq!(names(&out.properties), ["bldg:address", "gen:intAttribute"]);
        let address = &out.properties[0].children[0];
        assert_eq!(names(&address.children), ["core:multiPoint"]);
        assert!(address.emptied);
        let full = &out.properties[1];
        assert_eq!(names(&full.children), ["gen:value"]);
        assert!(!full.emptied);
        assert_eq!(out.skipped, vec![Skip::EmptyValue]);
    }

    #[test]
    fn numbers_print_without_a_trailing_zero() {
        assert_eq!(format_number(&serde_json::Number::from(3)), "3");
        assert_eq!(
            format_number(&serde_json::Number::from_f64(3.0).unwrap()),
            "3"
        );
        assert_eq!(
            format_number(&serde_json::Number::from_f64(10.25).unwrap()),
            "10.25"
        );
    }

    #[test]
    fn the_predefined_xml_prefix_is_kept_without_a_declaration() {
        let out = convert(json!({ "gml:name": "東京", "gml:name@xml:lang": "ja" }));
        assert_eq!(out.properties[0].attr("xml:lang"), Some("ja"));
        assert!(out.skipped.is_empty());
    }

    #[test]
    fn xmlns_attributes_are_dropped_and_unknown_attribute_prefixes_are_not_placed() {
        let out = convert(json!({
            "core:externalReference": "",
            "core:externalReference@xmlns:foo": "u",
            "core:externalReference@foo:x": "1",
            "core:externalReference@xlink:href": "#a"
        }));
        let p = &out.properties[0];
        assert_eq!(p.attrs, vec![("xlink:href".to_string(), "#a".to_string())]);
        assert_eq!(out.skipped, vec![Skip::NotPlaced]);
    }

    #[test]
    fn an_attribute_name_that_is_not_a_valid_xml_name_is_not_placed() {
        let out = convert(json!({
            "core:externalReference": "",
            "core:externalReference@gml:bad:name": "1",
            "core:externalReference@bad name": "2",
            "core:externalReference@xlink:href": "#a"
        }));
        let p = &out.properties[0];
        assert_eq!(p.attrs, vec![("xlink:href".to_string(), "#a".to_string())]);
        assert_eq!(out.skipped, vec![Skip::NotPlaced, Skip::NotPlaced]);
    }

    #[test]
    fn any_hoisted_attribute_with_a_bound_prefix_is_written_after_the_known_ones() {
        let out = convert(json!({
            "gml:name": "東京",
            "gml:name@xlink:title": "t",
            "gml:name@codeSpace": "file:///c/names.xml",
            "gml:name@xml:lang": "ja"
        }));
        let p = &out.properties[0];
        assert_eq!(
            p.attrs,
            vec![
                ("codeSpace".to_string(), "file:///c/names.xml".to_string()),
                ("xml:lang".to_string(), "ja".to_string()),
                ("xlink:title".to_string(), "t".to_string()),
            ]
        );
        assert!(out.skipped.is_empty());
    }

    #[test]
    fn a_relative_code_space_is_written_but_not_staged() {
        let out = convert(json!({
            "bldg:class": "3001",
            "bldg:class@codeSpace": "../../codelists/Building_class.xml"
        }));
        assert_eq!(
            out.properties[0].attr("codeSpace"),
            Some("../../codelists/Building_class.xml")
        );
        assert!(out.code_spaces.is_empty());
    }

    #[test]
    fn code_entries_that_do_not_match_the_values_leave_the_property_out() {
        let out = convert(json!({ "bldg:usage": ["住宅", "999"], "bldg:usage_code": "411" }));
        assert!(out.properties.is_empty());
        assert_eq!(out.skipped, vec![Skip::NotPlaced]);
    }

    /// Repeats where only some codes resolved; an unresolved value is a bare string.
    #[test]
    fn padded_code_siblings_pair_by_position() {
        let out = convert(json!({
            "bldg:usage": ["999", "住宅", "998", "店舗"],
            "bldg:usage_code": [null, "411", null, "401"],
            "bldg:usage@codeSpace": [null, "file:///c/one.xml", null, "file:///c/one.xml"]
        }));
        let texts: Vec<_> = out.properties.iter().map(|p| p.text.as_deref()).collect();
        assert_eq!(texts, [Some("999"), Some("411"), Some("998"), Some("401")]);
        assert_eq!(out.properties[0].attr("codeSpace"), None);
        assert_eq!(
            out.properties[1].attr("codeSpace"),
            Some("file:///c/one.xml")
        );
        assert_eq!(out.code_spaces, ["file:///c/one.xml"]);
        assert!(out.skipped.is_empty());
    }

    /// `@uom` has one entry per value, read by the value's position.
    #[test]
    fn padded_uom_sibling_pairs_by_position() {
        let out = convert(json!({
            "bldg:measuredHeight": ["3", 4.0, "5"],
            "bldg:measuredHeight@uom": [null, "m", null]
        }));
        assert_eq!(out.properties.len(), 3);
        assert_eq!(out.properties[0].attr("uom"), None);
        assert_eq!(out.properties[1].attr("uom"), Some("m"));
        assert_eq!(out.properties[2].attr("uom"), None);
    }
}
