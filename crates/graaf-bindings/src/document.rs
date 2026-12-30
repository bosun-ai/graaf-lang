use crate::diagnostic::Diagnostic;
use graaf::{Declaration, Document, EditError, GraphSchema, Segment as RustSegment};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::collections::HashMap;

/// A graph and byte positions from one checked revision.
#[derive(Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "generate", schemars(rename = "Located{G}"))]
pub(crate) struct Located<G> {
    pub graph: G,
    /// Serialized paths mapped to half-open UTF-8 byte ranges.
    pub locations: HashMap<String, [usize; 2]>,
    /// The contents of the graph body, excluding the braces.
    body: [usize; 2],
    /// Individual arrow tokens in declaration order, including their kinds and payloads.
    arrows: Vec<[usize; 2]>,
    /// All comments, including their opening markers.
    comments: Vec<[usize; 2]>,
    /// A complete rewrite could remove comments from this revision.
    has_comments: bool,
}

fn span(range: &std::ops::Range<usize>) -> [usize; 2] {
    [range.start, range.end]
}

pub(super) fn locations(fields: graaf::SourceMap) -> HashMap<String, [usize; 2]> {
    fields
        .into_iter()
        .map(|(key, value)| (key, span(&value)))
        .collect()
}

/// Written names and UTF-8 byte ranges for repair. References can be unresolved.
#[derive(Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
pub(crate) struct Inspection<'s> {
    entry: Option<&'s str>,
    nodes: Vec<graaf::AuthoredNode<'s>>,
    edges: Vec<graaf::AuthoredEdge<'s>>,
    locations: HashMap<String, [usize; 2]>,
    arrows: Vec<[usize; 2]>,
    comments: Vec<[usize; 2]>,
}

impl<'s> From<graaf::Inspection<'s>> for Inspection<'s> {
    fn from(written: graaf::Inspection<'s>) -> Self {
        Self {
            entry: written.entry,
            nodes: written.nodes,
            edges: written.edges,
            locations: locations(written.locations),
            arrows: written.arrows.iter().map(span).collect(),
            comments: written.comments.iter().map(span).collect(),
        }
    }
}

/// Edited text and all positions from the very same checked revision.
#[derive(Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "generate", schemars(rename = "Revision{G}"))]
pub(crate) struct Revision<G> {
    source: String,
    pub located: Located<G>,
}

impl<G: GraphSchema> From<Document<G>> for Revision<G> {
    fn from(doc: Document<G>) -> Self {
        let syntax = doc.syntax();
        let body = span(&syntax.body);
        let arrows = syntax.arrows.iter().map(span).collect();
        let comments = syntax.comments.iter().map(span).collect();
        let has_comments = doc.has_comments();
        let (source, checked, fields) = doc.into_parts();
        let locations = locations(fields);
        Self {
            source,
            located: Located {
                graph: checked.into_inner(),
                locations,
                body,
                arrows,
                comments,
                has_comments,
            },
        }
    }
}

/// Source keys and compact declaration fields for a token at a specific byte offset.
#[derive(Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
pub(crate) struct Token {
    /// Key for a value that starts here.
    key: Option<[usize; 2]>,
    /// Group name when the position points at the opening brace of a group.
    group_key: Option<[usize; 2]>,
    /// Serialized members when the position starts a compact type name.
    declaration: Option<&'static Declaration>,
}

pub(crate) fn token<G: GraphSchema + DeserializeOwned>(
    file: &str,
    source: &str,
    index: usize,
) -> Result<Token, Diagnostic> {
    let (_, _, syntax) =
        graaf_format::with_syntax::<G>(source).map_err(|error| Diagnostic::syntax(file, error))?;
    Ok(Token {
        key: syntax.key_for(index).as_ref().map(span),
        group_key: syntax.group_key(index).as_ref().map(span),
        declaration: syntax.declaration(index),
    })
}

/// A checked candidate document. Review a rewrite before saving it.
#[derive(Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
pub(crate) struct Preview {
    pub source: String,
    /// True if the requested graph needed a full format and reparse.
    pub is_rewrite: bool,
}

impl<G: GraphSchema> From<graaf::Preview<G>> for Preview {
    fn from(next: graaf::Preview<G>) -> Self {
        let is_rewrite = next.is_rewrite();
        let (graaf::Preview::Patch(doc) | graaf::Preview::Rewrite(doc)) = next;
        Self {
            source: doc.into_parts().0,
            is_rewrite,
        }
    }
}

/// A literal field or key, or a zero-based list index.
#[derive(Deserialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub(crate) enum Segment {
    Key(String),
    Index(usize),
}

impl Segment {
    pub fn borrowed(&self) -> RustSegment<'_> {
        match self {
            Self::Key(key) => RustSegment::Key(key),
            Self::Index(index) => RustSegment::Index(*index),
        }
    }
}

pub(crate) fn segments(path: &[Segment]) -> Vec<RustSegment<'_>> {
    path.iter().map(Segment::borrowed).collect()
}

/// A change to the original document. Edge indices refer to arrows in source order.
#[derive(Deserialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "generate", schemars(rename = "Edit{N}"))]
pub(crate) enum Edit<N, E> {
    /// Update the node ID and references to it.
    Rename { from: String, to: String },
    /// Replace the value at a sequence of literal keys and list indices.
    Set { path: Vec<Segment>, value: Value },
    /// Add a node record.
    Insert { node: N },
    /// Delete a node by ID.
    Remove { id: String },
    /// Add an arrow.
    Connect { edge: E },
    /// Remove one occurrence, even between parallel edges.
    Disconnect { index: usize },
    /// Change one arrow.
    ReplaceEdge { index: usize, edge: E },
    /// Split one arrow into two through a new node.
    InsertBetween {
        index: usize,
        node: N,
        left: E,
        right: E,
    },
}

pub(crate) fn apply<G>(
    file: &str,
    source: String,
    edits: &[Edit<G::Node, G::Edge>],
) -> Result<Document<G>, EditError>
where
    G: GraphSchema + DeserializeOwned,
    G::Node: Serialize,
    G::Edge: Serialize,
{
    let doc = Document::<G>::parse(file, source)?;
    let mut batch = doc.edit();
    for edit in edits {
        match edit {
            Edit::Rename { from, to } => batch.rename(from, to)?,
            Edit::Set { path, value } => batch.set(&segments(path), value)?,
            Edit::Insert { node } => batch.insert(node)?,
            Edit::Remove { id } => batch.remove(id)?,
            Edit::Connect { edge } => batch.connect(edge)?,
            Edit::Disconnect { index } => batch.disconnect(&doc.edge(*index)?)?,
            Edit::ReplaceEdge { index, edge } => batch.replace_edge(&doc.edge(*index)?, edge)?,
            Edit::InsertBetween {
                index,
                node,
                left,
                right,
            } => {
                batch.insert_between(&doc.edge(*index)?, node, left, right)?;
            }
        }
    }
    batch.apply()
}

pub(crate) fn edge_spans<G: GraphSchema>(
    file: &str,
    doc: &Document<G>,
    edges: &[usize],
) -> Result<Vec<[usize; 2]>, Diagnostic> {
    edges
        .iter()
        .map(|&index| {
            let key = RustSegment::path(&[
                RustSegment::Field(G::SCHEMA.edges),
                RustSegment::Index(index),
            ]);
            doc.locations()
                .get(&key)
                .map(span)
                .ok_or_else(|| Diagnostic::new(file, &key, "missing edge location"))
        })
        .collect()
}
