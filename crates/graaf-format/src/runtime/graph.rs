use super::{Payload, Schema, payload::reject_metadata, schema::Endpoints};
use crate::{Error, SourceMap, de::Document, reader};
use graaf_core::Checked;
use graaf_schema::{FieldSet, GraphSchema, Rules, Violation};
use serde::{Serialize, Serializer};

/// A checked instance of a [`Schema`]. Serialize it as data or call
/// `to_string()` to format it as a Graaf document.
#[derive(Debug)]
#[cfg_attr(
    feature = "schemars",
    derive(schemars::JsonSchema),
    schemars(rename = "RuntimeGraph", with = "Records<'s>")
)]
pub struct Graph<'s>(Checked<Records<'s>>);

/// One declaration. Its ID borrows the document and its kind borrows the schema.
#[derive(Debug, PartialEq, Serialize)]
#[cfg_attr(
    feature = "schemars",
    derive(schemars::JsonSchema),
    schemars(rename = "RuntimeNode")
)]
pub struct Node<'s> {
    /// Identifier used by arrows and the entry.
    pub id: &'s str,
    /// Name of the declared kind.
    pub kind: &'s str,
    /// A checked scalar or record. Bare kinds have no payload.
    #[cfg_attr(feature = "schemars", schemars(with = "serde_json::Value"))]
    pub payload: Payload<'s>,
}

/// One checked arrow in document order.
#[derive(Debug, PartialEq, Serialize)]
#[cfg_attr(
    feature = "schemars",
    derive(schemars::JsonSchema),
    schemars(rename = "RuntimeEdge")
)]
pub struct Edge<'s> {
    /// Source node ID.
    pub from: &'s str,
    /// Target node ID.
    pub to: &'s str,
    /// Relationship name written on the arrow.
    pub kind: &'s str,
    /// Data supplied on this arrow only.
    #[cfg_attr(feature = "schemars", schemars(with = "serde_json::Value"))]
    pub payload: Payload<'s>,
    #[serde(skip)]
    pub(super) endpoints: &'s Endpoints,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub(super) struct Records<'s> {
    pub name: &'s str,
    pub entry: Option<&'s str>,
    pub nodes: Box<[Node<'s>]>,
    pub edges: Box<[Edge<'s>]>,
    #[serde(skip)]
    rules: Rules,
}

impl<'s> Graph<'s> {
    pub(super) fn read<const MAP: bool>(
        schema: &'s Schema,
        source: &'s str,
    ) -> Result<(Self, SourceMap), Error> {
        reader::read::<_, _, MAP, MAP>(source, schema, |document| Records::decode(schema, document))
            .map(|(checked, spans, _)| (Self(checked), spans))
    }

    /// The graph type that appears at the start of the document.
    #[must_use]
    pub fn name(&self) -> &'s str {
        self.0.graph().name
    }

    /// The entry node ID, if declared.
    #[must_use]
    pub fn entry(&self) -> Option<&'s str> {
        self.0.graph().entry
    }

    /// Borrow the checked declarations in source order.
    #[must_use]
    pub fn nodes(&self) -> &[Node<'s>] {
        &self.0.graph().nodes
    }

    /// Borrow the checked arrows in source order, including all links of a chain.
    #[must_use]
    pub fn edges(&self) -> &[Edge<'s>] {
        &self.0.graph().edges
    }

    /// Borrow the outgoing links from a zero-based node position.
    /// Each link holds the target node and original edge positions.
    /// Unknown positions return an empty slice.
    #[must_use]
    pub fn outgoing(&self, source: usize) -> &[graaf_core::Link] {
        self.0
            .node_at(source)
            .map_or(&[], |index| self.0.links_from(index))
    }
}

impl Serialize for Graph<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.graph().serialize(serializer)
    }
}

impl<'s> Records<'s> {
    fn decode(schema: &'s Schema, document: Document<'s, Schema>) -> Result<Self, Error> {
        reject_metadata(&document.fields)?;
        let rules = &schema.definition().rules;
        Ok(Self {
            name: schema.name(),
            entry: document.entry,
            nodes: document.nodes.into_boxed_slice(),
            edges: document.edges.into_boxed_slice(),
            rules: Rules {
                reachable: rules.reachable,
                acyclic: rules.acyclic,
                unique_edges: rules.unique_edges,
                ..Rules::default()
            },
        })
    }
}

impl graaf_schema::Node for Node<'_> {
    const ID: &'static str = "id";
    const ACTION: Option<&'static str> = Some("kind");
    const KINDS: &'static [graaf_schema::Kind] = &[];
    fn kind_name(&self) -> &str {
        self.kind
    }
    fn id(&self) -> &str {
        self.id
    }
}

impl graaf_schema::Edge for Edge<'_> {
    const FROM: &'static str = "from";
    const TO: &'static str = "to";
    const PORT: Option<&'static str> = Some("relation");
    const KIND_REQUIRED: bool = true;
    fn source_id(&self) -> &str {
        self.from
    }
    fn target_id(&self) -> &str {
        self.to
    }
}

// Only the serialized layout is static. Names, pairs and rules belong to
// this document's checked schema, never to a global schema registry.
impl<'s> GraphSchema for Records<'s> {
    type Node = Node<'s>;
    type Edge = Edge<'s>;
    const SCHEMA: graaf_schema::Schema = graaf_schema::Schema {
        name: "",
        entry: Some("entry"),
        nodes: "nodes",
        edges: "edges",
        id: "id",
        action: Some("kind"),
        kinds: &[],
        from: "from",
        to: "to",
        port: Some("relation"),
        ports: &[],
        kind_required: true,
        allows_custom: false,
        implicit: None,
        requires: None,
        default_port: None,
        header: &[],
        footer: &[],
        fields: FieldSet::Plain,
        rules: Rules {
            reachable: false,
            acyclic: false,
            unique_edges: false,
            edge_rule: None,
            edge_key: None,
            outcome_rule: None,
        },
    };

    fn nodes(&self) -> &[Self::Node] {
        &self.nodes
    }
    fn edges(&self) -> &[Self::Edge] {
        &self.edges
    }
    fn entry(&self) -> Option<&str> {
        self.entry
    }
    fn rules(&self) -> Rules {
        self.rules
    }

    fn check_edge(
        i: usize,
        from: &Self::Node,
        edge: &Self::Edge,
        to: &Self::Node,
    ) -> Result<(), Violation> {
        if edge.endpoints.accepts(Some(from.kind), to.kind) {
            return Ok(());
        }
        Err(Violation::at(
            format!("edges[{i}].relation"),
            format!(
                "'{}' cannot connect {} to {}",
                edge.kind, from.kind, to.kind
            ),
        ))
    }
}
