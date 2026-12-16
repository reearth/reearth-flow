use serde::Deserialize;

#[derive(Deserialize, Debug, PartialEq, Default)]
#[serde(rename = "Dictionary")]
pub(crate) struct Dictionary {
    pub(crate) name: Name,
    #[serde(rename = "dictionaryEntry")]
    pub(crate) entries: Vec<DictionaryEntry>,
}

#[derive(Deserialize, Debug, PartialEq, Default)]
#[serde(rename = "dictionaryEntry")]
pub(crate) struct DictionaryEntry {
    #[serde(rename = "Definition")]
    pub(crate) definition: Definition,
}

#[derive(Deserialize, Debug, PartialEq, Default, Clone)]
#[serde(default)]
pub(crate) struct Definition {
    #[serde(rename = "@id")]
    pub(crate) id: String,
    pub(crate) description: Description,
    pub(crate) name: Name,
}

#[derive(Deserialize, Debug, PartialEq, Default, Clone)]
#[serde(rename = "description")]
pub(crate) struct Description {
    #[serde(rename = "$text", default, deserialize_with = "trimmed")]
    pub(crate) value: String,
}

#[derive(Deserialize, Debug, PartialEq, Default, Clone)]
#[serde(rename = "name")]
pub(crate) struct Name {
    #[serde(rename = "$text", default, deserialize_with = "trimmed")]
    pub(crate) value: String,
}

/// Element text without the XML whitespace around it, so an indented code list
/// matches codes written inline.
fn trimmed<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    let text = String::deserialize(deserializer)?;
    let is_space = |c: char| matches!(c, ' ' | '\t' | '\r' | '\n');
    Ok(text.trim_matches(is_space).to_owned())
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    const TEST_XML: &str = r#"
<?xml version="1.0" encoding="UTF-8"?>
<gml:Dictionary xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:gml="http://www.opengis.net/gml" xsi:schemaLocation="http://www.opengis.net/gml http://schemas.opengis.net/gml/3.1.1/profiles/SimpleDictionary/1.0.0/gmlSimpleDictionaryProfile.xsd" gml:id="cl_9d8ed669-98d2-430a-8e2c-c4158b869749">
	<gml:name>Common_localPublicAuthoritiesType</gml:name>
	<gml:dictionaryEntry>
		<gml:Definition gml:id="id1">
			<gml:description>北海道</gml:description>
			<gml:name>01</gml:name>
		</gml:Definition>
	</gml:dictionaryEntry>
	<gml:dictionaryEntry>
		<gml:Definition gml:id="id2">
			<gml:description>北海道札幌市</gml:description>
			<gml:name>01100</gml:name>
		</gml:Definition>
	</gml:dictionaryEntry>
</gml:Dictionary>
    "#;

    #[test]
    fn test_deserialize_dictionary_entry() {
        let dic: Dictionary = quick_xml::de::from_str(TEST_XML).unwrap();
        assert_eq!(dic.name.value, "Common_localPublicAuthoritiesType");
        assert_eq!(dic.entries.len(), 2);
        assert_eq!(dic.entries[0].definition.id, "id1");
        assert_eq!(dic.entries[0].definition.description.value, "北海道");
        assert_eq!(dic.entries[0].definition.name.value, "01");
        assert_eq!(dic.entries[1].definition.id, "id2");
        assert_eq!(dic.entries[1].definition.description.value, "北海道札幌市");
        assert_eq!(dic.entries[1].definition.name.value, "01100");
    }

    #[test]
    fn text_is_trimmed_of_the_whitespace_around_it() {
        let xml = "<Dictionary><gml:name> list </gml:name><dictionaryEntry><Definition gml:id=\"id1\">\n  <gml:description>\n    a &amp; b\n  </gml:description>\n  <gml:name>\n    01\n  </gml:name>\n</Definition></dictionaryEntry></Dictionary>";
        let dic: Dictionary = quick_xml::de::from_str(xml).unwrap();
        assert_eq!(dic.name.value, "list");
        assert_eq!(dic.entries[0].definition.description.value, "a & b");
        assert_eq!(dic.entries[0].definition.name.value, "01");
    }

    #[test]
    fn blank_text_is_an_empty_string() {
        let xml = "<Dictionary><gml:name>list</gml:name><dictionaryEntry><Definition gml:id=\"id1\"><gml:description>&#32;</gml:description><gml:name> </gml:name></Definition></dictionaryEntry></Dictionary>";
        let dic: Dictionary = quick_xml::de::from_str(xml).unwrap();
        assert_eq!(dic.entries[0].definition.description.value, "");
        assert_eq!(dic.entries[0].definition.name.value, "");
    }
}
