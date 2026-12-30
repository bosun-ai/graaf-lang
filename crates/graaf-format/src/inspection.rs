//! Source facts for diagnostics and repair. Keep these separate from a checked graph.
use crate::{Error, SourceMap, decode::Decode, parser};
use graaf_schema::GraphSchema;
use serde::Serialize;
use std::{ops::Range, path::Path};

/// The names and locations written in a document, in source order.
///
/// IDs may repeat or be missing at the other end of an arrow. There is no
/// adjacency or host graph here. Check the edited source with [`crate::from_str_at`]
/// or [`crate::Schema::parse`] before using it as a graph.
#[derive(Debug)]
pub struct Inspection<'s> {
    /// Entry ID as written, even if it has no declaration.
    pub entry: Option<&'s str>,
    /// Every node declaration, including repeated IDs.
    pub nodes: Vec<AuthoredNode<'s>>,
    /// Each hop of a chain in order. A plain arrow has no explicit kind.
    pub edges: Vec<AuthoredEdge<'s>>,
    /// Paths to the original values and endpoints, in UTF-8 bytes.
    pub locations: SourceMap,
    /// Range of each arrow token, including any kind and payload.
    pub arrows: Vec<Range<usize>>,
    /// Comment ranges with the opening markers.
    pub comments: Vec<Range<usize>>,
}

/// An ID and its declared node kind. Both names borrow existing text.
#[derive(Debug, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct AuthoredNode<'s> {
    /// ID on the left of the colon.
    pub id: &'s str,
    /// Kind in the Graaf vocabulary.
    pub kind: &'s str,
}

/// One authored connection. Both endpoints may be unresolved.
#[derive(Debug, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct AuthoredEdge<'s> {
    /// ID before the arrow.
    pub from: &'s str,
    /// ID after the arrow.
    pub to: &'s str,
    /// Explicit name on this arrow. A plain arrow leaves this empty even if the schema has a default.
    pub kind: Option<&'s str>,
}

/// Locate declarations and references before the graph passes its checks.
///
/// The source must have complete syntax and use known kinds. Inspection skips
/// payload decoding, graph rules and host checks. Use [`crate::expected`] for
/// unfinished text at a cursor.
///
/// ```
/// use graaf_format::inspect_source;
/// use graaf_schema::SchemaDefinition;
/// let text = r#"Schema { name: "Map" Town: Unit Town -edge("road")-> City }"#;
/// let written = inspect_source::<SchemaDefinition>("map.schema.graaf", text)?;
/// assert_eq!(written.nodes.len(), 1);
/// assert_eq!(written.edges[0].to, "City");
/// assert_eq!(&text[written.locations["relations[0].to"].clone()], "City");
/// # Ok::<(), graaf_format::Error>(())
/// ```
///
/// # Errors
///
/// A syntax error or unknown kind includes the file, field path and byte range.
pub fn inspect_source<G: GraphSchema>(
    path: impl AsRef<Path>,
    source: &str,
) -> Result<Inspection<'_>, Error> {
    read(&G::SCHEMA, path.as_ref(), source, |edge| AuthoredEdge {
        from: edge.from,
        to: edge.to,
        kind: edge.port.map(|kind| kind.name),
    })
}

pub(super) fn read<'s, V: Decode>(
    schema: &'s V,
    path: &Path,
    source: &'s str,
    edge: impl Fn(V::Edge<'s>) -> AuthoredEdge<'s>,
) -> Result<Inspection<'s>, Error> {
    let (rows, locations, syntax) =
        parser::parse::<true, true, true, V>(source, schema).map_err(|e| e.in_document(path))?;
    let nodes = rows
        .nodes
        .iter()
        .map(|row| {
            let (id, kind) = V::node_names(row);
            AuthoredNode { id, kind }
        })
        .collect();
    Ok(Inspection {
        entry: rows.entry,
        nodes,
        edges: rows.edges.into_iter().map(edge).collect(),
        locations,
        arrows: syntax.arrows,
        comments: syntax.comments,
    })
}
