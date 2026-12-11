//! Reads each `core:cityObjectMember` of a city GML as a document of its own
//! from the streaming events, so the whole file is never held as one
//! document, and every element keeps its line and column in the file.

use fastxml::event::XmlEvent;
use fastxml::{DocumentBuilder, Namespace, XmlDocument};

pub(super) struct MemberReader<'a> {
    core_ns: &'a str,
    /// The namespace declarations of each open element of the file.
    scopes: Vec<Vec<Namespace>>,
    /// The member being built, with the number of its open elements.
    member: Option<(DocumentBuilder, usize)>,
}

impl<'a> MemberReader<'a> {
    pub(super) fn new(core_ns: &'a str) -> Self {
        Self {
            core_ns,
            scopes: Vec::new(),
            member: None,
        }
    }

    /// Feeds the next event of the file, returning the document of the member
    /// it ends.
    pub(super) fn push(&mut self, event: &XmlEvent) -> Option<XmlDocument> {
        let Self {
            core_ns,
            scopes,
            member,
        } = self;
        match event {
            XmlEvent::StartElement {
                name,
                prefix,
                attributes,
                namespace_decls,
                line,
                column,
                ..
            } => {
                scopes.push(namespace_decls.clone());
                // The events do not resolve namespaces.
                let namespace = resolve(scopes, prefix.as_deref().unwrap_or(""));
                let decls = match member {
                    Some(_) => namespace_decls.clone(),
                    None if namespace == Some(*core_ns) && &**name == "cityObjectMember" => {
                        *member = Some((DocumentBuilder::new(), 0));
                        // The member keeps the prefixes its ancestors bind.
                        in_scope(scopes)
                    }
                    None => return None,
                };
                let (builder, depth) = member.as_mut()?;
                let attribute_ns: Vec<_> = attributes
                    .iter()
                    .filter_map(|(key, _)| {
                        let (prefix, local) = key.split_once(':')?;
                        Some((local, prefix, resolve(scopes, prefix)?))
                    })
                    .collect();
                builder.start_element(
                    name,
                    prefix.as_deref(),
                    namespace,
                    attributes
                        .iter()
                        .map(|(key, value)| (key.as_str(), value.as_str()))
                        .collect(),
                    attribute_ns,
                    decls,
                    *line,
                    *column,
                );
                *depth += 1;
            }
            XmlEvent::EndElement { .. } => {
                scopes.pop();
                let (builder, depth) = member.as_mut()?;
                builder.end_element();
                *depth -= 1;
                if *depth == 0 {
                    return member.take().map(|(builder, _)| builder.build());
                }
            }
            XmlEvent::Text(text) => {
                if let Some((builder, _)) = member {
                    builder.text(text);
                }
            }
            XmlEvent::CData(text) => {
                if let Some((builder, _)) = member {
                    builder.cdata(text);
                }
            }
            XmlEvent::Comment(text) => {
                if let Some((builder, _)) = member {
                    builder.comment(text);
                }
            }
            XmlEvent::ProcessingInstruction { target, content } => {
                if let Some((builder, _)) = member {
                    builder.processing_instruction(target, content.as_deref());
                }
            }
            XmlEvent::Declaration { .. } | XmlEvent::Eof => {}
        }
        None
    }
}

/// The namespace `prefix` is bound to, the empty prefix being the default
/// namespace. `xmlns=""` undeclares the default namespace.
fn resolve<'s>(scopes: &'s [Vec<Namespace>], prefix: &str) -> Option<&'s str> {
    scopes
        .iter()
        .rev()
        .flat_map(|scope| scope.iter().rev())
        .find(|ns| ns.prefix() == prefix)
        .map(Namespace::uri)
        .filter(|uri| !uri.is_empty())
}

/// The declarations in scope, the innermost one of each prefix.
fn in_scope(scopes: &[Vec<Namespace>]) -> Vec<Namespace> {
    let mut decls: Vec<Namespace> = Vec::new();
    for ns in scopes.iter().rev().flat_map(|scope| scope.iter().rev()) {
        if !decls.iter().any(|d| d.prefix() == ns.prefix()) {
            decls.push(ns.clone());
        }
    }
    decls
}
