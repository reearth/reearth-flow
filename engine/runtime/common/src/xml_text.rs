//! Joins the text pieces quick-xml splits around references.
//!
//! quick-xml reports each reference in text (`&amp;`, `&#38;`, `&custom;`) as an
//! [`Event::GeneralRef`] and splits the text around it. The readers here rejoin such a run
//! into one raw [`Event::Text`], so [`unescape`] and [`trim`] see the whole run.

use std::borrow::Cow;
use std::io::BufRead;

use quick_xml::events::attributes::Attribute;
use quick_xml::events::{BytesText, Event};
use quick_xml::name::ResolveResult;
use quick_xml::reader::Config;
use quick_xml::{NsReader, Reader};

/// Configures a reader for joining: every byte of text is reported and no piece is trimmed.
/// Use [`trim`] on a joined run instead of `trim_text(true)`.
pub fn configure(config: &mut Config) {
    config.allow_dangling_amp = true;
    config.trim_text(false);
}

/// A pull reader whose text runs can be joined.
trait Pull {
    type Input: BufRead;
    fn next<'b>(&mut self, buf: &'b mut Vec<u8>) -> quick_xml::Result<Event<'b>>;
    fn input(&mut self) -> &mut Self::Input;
}

impl<R: BufRead> Pull for Reader<R> {
    type Input = R;
    fn next<'b>(&mut self, buf: &'b mut Vec<u8>) -> quick_xml::Result<Event<'b>> {
        self.read_event_into(buf)
    }
    fn input(&mut self) -> &mut R {
        self.get_mut()
    }
}

impl<R: BufRead> Pull for NsReader<R> {
    type Input = R;
    fn next<'b>(&mut self, buf: &'b mut Vec<u8>) -> quick_xml::Result<Event<'b>> {
        self.read_event_into(buf)
    }
    fn input(&mut self) -> &mut R {
        self.get_mut()
    }
}

/// Reads the next event into `buf`, joining a run of text and references.
pub fn read_event_into<'b, R: BufRead>(
    reader: &mut Reader<R>,
    buf: &'b mut Vec<u8>,
) -> quick_xml::Result<Event<'b>> {
    let event = reader.read_event_into(buf)?;
    join(reader, event)
}

/// Reads the next event into `buf` with its namespace resolved, joining a run of text
/// and references.
pub fn read_resolved_event_into<'r, 'b, R: BufRead>(
    reader: &'r mut NsReader<R>,
    buf: &'b mut Vec<u8>,
) -> quick_xml::Result<(ResolveResult<'r>, Event<'b>)> {
    let event = reader.read_event_into(buf)?;
    let event = join(reader, event)?;
    Ok(reader.resolver().resolve_event(event))
}

/// Joins `first` with the text and references that follow it.
fn join<'b, P: Pull>(reader: &mut P, first: Event<'b>) -> quick_xml::Result<Event<'b>> {
    match first {
        Event::Text(_) | Event::GeneralRef(_) => {}
        other => return Ok(other),
    }
    if matches!(first, Event::Text(_)) && !more_text(reader)? {
        return Ok(first);
    }
    let mut text = String::new();
    push_piece(&mut text, &first);
    let mut scratch = Vec::new();
    while more_text(reader)? {
        scratch.clear();
        let piece = reader.next(&mut scratch)?;
        push_piece(&mut text, &piece);
    }
    Ok(Event::Text(BytesText::from_escaped(text)))
}

/// Whether the text run goes on: the input continues, and not with markup.
fn more_text<P: Pull>(reader: &mut P) -> quick_xml::Result<bool> {
    loop {
        match reader.input().fill_buf() {
            Ok(rest) => return Ok(rest.first().is_some_and(|&b| b != b'<')),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e.into()),
        }
    }
}

/// Appends a piece of a text run as it was written.
fn push_piece(text: &mut String, piece: &Event<'_>) {
    match piece {
        Event::Text(t) => text.push_str(t),
        Event::GeneralRef(r) => {
            text.push('&');
            text.push_str(r);
            text.push(';');
        }
        // Before the next `<`, quick-xml reads only text and references.
        other => unreachable!("expected text or a reference in a text run, got {other:?}"),
    }
}

/// Replaces the predefined entities and character references in raw text.
/// An undefined entity or a `&` without `;` is an error.
pub fn unescape(raw: &str) -> quick_xml::Result<Cow<'_, str>> {
    quick_xml::escape::unescape(raw).map_err(quick_xml::Error::Escape)
}

/// The unescaped value of an attribute, with its whitespace kept as written.
/// quick-xml's own `normalized_value` turns tabs and line breaks into spaces.
pub fn attribute_value<'a>(attribute: &'a Attribute<'_>) -> quick_xml::Result<Cow<'a, str>> {
    unescape(&attribute.value)
}

/// Trims XML whitespace from both ends of a joined text run, as `trim_text(true)` trimmed
/// a whole text event; `None` when nothing is left.
pub fn trim(text: BytesText<'_>) -> Option<BytesText<'_>> {
    let is_space = |c: char| matches!(c, ' ' | '\t' | '\r' | '\n');
    match text.into_inner() {
        Cow::Borrowed(s) => {
            let s = s.trim_matches(is_space);
            (!s.is_empty()).then(|| BytesText::from_escaped(s))
        }
        Cow::Owned(s) => {
            let t = s.trim_matches(is_space);
            (!t.is_empty()).then(|| BytesText::from_escaped(t.to_owned()))
        }
    }
}

/// Trims a joined text event as `trim_text(true)` did; `None` for text that was only whitespace.
/// Other events pass through.
pub fn trim_event(event: Event<'_>) -> Option<Event<'_>> {
    match event {
        Event::Text(text) => trim(text).map(Event::Text),
        other => Some(other),
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    fn describe(event: &Event<'_>) -> String {
        match event {
            Event::Text(t) => format!("text:{}", &**t),
            Event::Start(s) => format!("start:{}", s.name().as_ref()),
            Event::End(e) => format!("end:{}", e.name().as_ref()),
            other => format!("{other:?}"),
        }
    }

    /// The events of `xml`, read through a buffer filled `chunk` bytes at a time.
    fn events(xml: &str, chunk: usize) -> Vec<String> {
        let mut reader =
            Reader::from_reader(std::io::BufReader::with_capacity(chunk, xml.as_bytes()));
        configure(reader.config_mut());
        let mut buf = Vec::new();
        let mut out = Vec::new();
        loop {
            buf.clear();
            match read_event_into(&mut reader, &mut buf).unwrap() {
                Event::Eof => break,
                event => out.push(describe(&event)),
            }
        }
        out
    }

    #[test]
    fn joins_text_around_references() {
        let xml = "<a>x &amp; y&#38;&e;z</a>";
        let expected = ["start:a", "text:x &amp; y&#38;&e;z", "end:a"];
        for chunk in 1..=xml.len() {
            assert_eq!(events(xml, chunk), expected, "chunk {chunk}");
        }
    }

    /// Input served `chunk` bytes at a time that fails with `Interrupted` before every chunk.
    struct Interrupting<'a> {
        data: &'a [u8],
        chunk: usize,
        interrupt: bool,
    }

    impl std::io::Read for Interrupting<'_> {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            let n = std::io::BufRead::fill_buf(self)?.len().min(out.len());
            out[..n].copy_from_slice(&self.data[..n]);
            std::io::BufRead::consume(self, n);
            Ok(n)
        }
    }

    impl BufRead for Interrupting<'_> {
        fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
            self.interrupt = !self.interrupt;
            if self.interrupt && !self.data.is_empty() {
                return Err(std::io::ErrorKind::Interrupted.into());
            }
            Ok(&self.data[..self.chunk.min(self.data.len())])
        }
        fn consume(&mut self, n: usize) {
            self.data = &self.data[n..];
        }
    }

    #[test]
    fn interrupted_reads_do_not_end_a_text_run() {
        let xml = "<a>0 &#48; 0 1</a>";
        for chunk in 1..=xml.len() {
            let mut reader = Reader::from_reader(Interrupting {
                data: xml.as_bytes(),
                chunk,
                interrupt: false,
            });
            configure(reader.config_mut());
            let mut buf = Vec::new();
            let mut out = Vec::new();
            loop {
                buf.clear();
                match read_event_into(&mut reader, &mut buf) {
                    Ok(Event::Eof) => break,
                    Ok(event) => out.push(describe(&event)),
                    // quick-xml's own reads surface `Interrupted` for the caller to retry.
                    Err(quick_xml::Error::Io(e)) if e.kind() == std::io::ErrorKind::Interrupted => {
                    }
                    Err(e) => panic!("chunk {chunk}: {e}"),
                }
            }
            assert_eq!(
                out,
                ["start:a", "text:0 &#48; 0 1", "end:a"],
                "chunk {chunk}"
            );
        }
    }

    #[test]
    fn keeps_a_dangling_ampersand_as_text() {
        for (xml, text) in [("<a>x & y</a>", "text:x & y"), ("<a>&</a>", "text:&")] {
            assert_eq!(events(xml, 2), ["start:a", text, "end:a"], "{xml}");
        }
    }

    #[test]
    fn resolves_namespaces_around_joined_text() {
        let xml = r#"<p:a xmlns:p="urn:p">1 &lt; 2</p:a>"#;
        let mut reader = NsReader::from_reader(xml.as_bytes());
        configure(reader.config_mut());
        let mut buf = Vec::new();
        let mut out = Vec::new();
        loop {
            buf.clear();
            let (ns, event) = read_resolved_event_into(&mut reader, &mut buf).unwrap();
            let ns = match ns {
                ResolveResult::Bound(n) => n.as_ref().to_owned(),
                _ => String::new(),
            };
            match event {
                Event::Eof => break,
                event => out.push(format!("{ns}|{}", describe(&event))),
            }
        }
        assert_eq!(out, ["urn:p|start:p:a", "|text:1 &lt; 2", "urn:p|end:p:a"]);
    }

    #[test]
    fn unescapes_entities_and_character_references() {
        assert_eq!(unescape("a &amp; b&#x20;&lt;").unwrap(), "a & b <");
        assert!(unescape("x & y").is_err());
        assert!(unescape("&custom;").is_err());
    }

    #[test]
    fn attribute_values_keep_their_whitespace() {
        let xml = "<a v=\"1&#10;2\t3\n4 &amp;\"/>";
        let mut reader = Reader::from_str(xml);
        let Event::Empty(start) = reader.read_event().unwrap() else {
            panic!("expected an empty element");
        };
        let attribute = start.attributes().next().unwrap().unwrap();
        assert_eq!(attribute_value(&attribute).unwrap(), "1\n2\t3\n4 &");
    }

    #[test]
    fn trims_a_whole_run() {
        let text = |s: &'static str| BytesText::from_escaped(s);
        assert_eq!(trim(text("  a &amp; b \n")).as_deref(), Some("a &amp; b"));
        assert_eq!(trim(text(" \t\r\n ")), None);
        assert_eq!(trim(text("\u{a0}a")).as_deref(), Some("\u{a0}a"));
    }

    #[test]
    fn trim_event_drops_whitespace_only_text() {
        let event = |s: &'static str| Event::Text(BytesText::from_escaped(s));
        assert_eq!(trim_event(event(" \n\t")), None);
        assert_eq!(trim_event(event(" 1 2 ")), Some(event("1 2")));
        assert_eq!(trim_event(Event::Eof), Some(Event::Eof));
    }
}
