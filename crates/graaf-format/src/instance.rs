//! Decode a checked instance one row at a time. The schema owns the
//! declarations and constraints. The core owns the graph and its adjacency.
use crate::{
    Error, Expected, PayloadValue, SourceMap, de, decode::Decode, payload::reject_metadata, reader,
};
use graaf_core::Checked;
use graaf_schema::{
    CompiledSchema, Endpoints, FieldSet, GraphSchema, KindDefinition, RelationDefinition, Rules,
    SchemaInfo, Tag, Violation, Vocabulary,
};
use serde::{Serialize, Serializer};
/// A checked instance of a [`Schema`](crate::Schema). Serialize it as data or call
/// `to_string()` to format it as a Graaf document.
#[derive(Debug)]
#[cfg_attr(
    feature = "schemars",
    derive(schemars::JsonSchema),
    schemars(rename = "GraphInstance", with = "Records<'s>")
)]
pub struct GraphInstance<'s>(Checked<Records<'s>>);

/// A node's ID, declared kind and checked payload.
///
/// The ID borrows the document and the kind borrows the schema.
#[derive(Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct NodeInstance<'s> {
    /// Identifier used by arrows and the entry.
    pub id: &'s str,
    /// Name of the declared kind.
    pub kind: &'s str,
    /// A checked scalar or record. Bare kinds have no payload.
    #[cfg_attr(feature = "schemars", schemars(with = "serde_json::Value"))]
    pub payload: PayloadValue<'s>,
}

/// One checked arrow in document order.
#[derive(Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct EdgeInstance<'s> {
    /// Source node ID.
    pub from: &'s str,
    /// Target node ID.
    pub to: &'s str,
    /// Relationship name written on the arrow.
    pub kind: &'s str,
    /// Data supplied on this arrow only.
    #[cfg_attr(feature = "schemars", schemars(with = "serde_json::Value"))]
    pub payload: PayloadValue<'s>,
    #[serde(skip)]
    endpoints: &'s Endpoints,
}

// The endpoint index belongs to the schema. Neither its contents nor the
// order of declarations is part of the arrow's value.
impl PartialEq for EdgeInstance<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.from == other.from
            && self.to == other.to
            && self.kind == other.kind
            && self.payload == other.payload
    }
}

impl std::fmt::Debug for EdgeInstance<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EdgeInstance")
            .field("from", &self.from)
            .field("to", &self.to)
            .field("kind", &self.kind)
            .field("payload", &self.payload)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub(super) struct Records<'s> {
    pub name: &'s str,
    pub entry: Option<&'s str>,
    pub nodes: Box<[NodeInstance<'s>]>,
    pub edges: Box<[EdgeInstance<'s>]>,
    #[serde(skip)]
    rules: Rules,
}

impl<'s> GraphInstance<'s> {
    pub(super) fn read<const MAP: bool>(
        schema: &'s CompiledSchema,
        source: &'s str,
    ) -> Result<(Self, SourceMap), Error> {
        reader::read::<_, _, _, MAP, MAP>(
            source,
            schema,
            |document| Records::decode(schema, document),
            Checked::new,
        )
        .map(|(checked, spans, _)| (Self(checked), spans))
    }

    /// Borrow the checked graph for structural queries.
    ///
    /// The view shares the nodes, arrows and adjacency of this instance.
    /// Read the graph name from [`Self::name`] and select arrows by
    /// [`EdgeInstance::kind`]. A file schema describes relationships,
    /// so a name such as `pass` does not declare an execution outcome.
    ///
    /// ```
    /// use graaf_format::Schema;
    ///
    /// let schema = Schema::from_str_at("map.schema.graaf",
    ///     r#"Schema { name: "Map" Town: Unit Town -edge("road")-> Town }"#)?;
    /// let map = schema.parse("map.graaf", "Map { a: Town b: Town a -road-> b }")?;
    /// let graph = map.checked();
    /// let first = graph.node_at(0).unwrap();
    /// assert_eq!(graph.links_from(first), map.outgoing(0));
    /// # Ok::<(), graaf_format::Error>(())
    /// ```
    #[must_use]
    pub fn checked(
        &self,
    ) -> &Checked<impl GraphSchema<Node = NodeInstance<'s>, Edge = EdgeInstance<'s>> + 's> {
        &self.0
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
    pub fn nodes(&self) -> &[NodeInstance<'s>] {
        &self.0.graph().nodes
    }

    /// Borrow the checked arrows in source order, including all links of a chain.
    #[must_use]
    pub fn edges(&self) -> &[EdgeInstance<'s>] {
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

impl Serialize for GraphInstance<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.graph().serialize(serializer)
    }
}

impl<'s> Records<'s> {
    fn decode(
        schema: &'s CompiledSchema,
        document: de::Document<'s, CompiledSchema>,
    ) -> Result<Self, Error> {
        reject_metadata(&document.fields)?;
        Ok(Self {
            name: schema.name(),
            entry: document.entry,
            nodes: document.nodes.into_boxed_slice(),
            edges: document.edges.into_boxed_slice(),
            rules: (&schema.definition().rules).into(),
        })
    }
}

impl graaf_schema::Node for NodeInstance<'_> {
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

impl graaf_schema::Edge for EdgeInstance<'_> {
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
    type Node = NodeInstance<'s>;
    type Edge = EdgeInstance<'s>;
    const SCHEMA: SchemaInfo = SchemaInfo {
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
        if edge.endpoints.accepts(Some(from.kind), Some(to.kind)) {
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

impl Decode for CompiledSchema {
    type Node<'s> = NodeInstance<'s>;
    type Edge<'s> = EdgeInstance<'s>;

    fn node_names<'s>(row: &Self::Node<'s>) -> (&'s str, &'s str) {
        (row.id, row.kind)
    }

    fn node<'s>(&'s self, row: de::Node<'s, KindDefinition>) -> Result<NodeInstance<'s>, Error> {
        if let Some(fields) = row.metadata {
            reject_metadata(&fields)?;
        }
        let payload = row
            .payload
            .map_or(Ok(PayloadValue::Unit), |value| {
                PayloadValue::node(row.kind, value)
            })
            .map_err(|e| e.under("kind"))?;
        Ok(NodeInstance {
            id: row.id,
            kind: row.kind.name(),
            payload,
        })
    }

    fn edge<'s>(
        &'s self,
        row: de::Edge<'s, RelationDefinition>,
    ) -> Result<EdgeInstance<'s>, Error> {
        if let Some(fields) = row.metadata {
            reject_metadata(&fields)?;
        }
        let relation = row.port.expect("the grammar requires a named edge");
        let payload = row
            .payload
            .map_or(Ok(PayloadValue::Unit), |value| {
                PayloadValue::edge(relation, *value)
            })
            .map_err(|e| e.under("relation"))?;
        Ok(EdgeInstance {
            from: row.from,
            to: row.to,
            kind: relation.name(),
            endpoints: self
                .endpoints(relation.name())
                .expect("the reader looked up this relation"),
            payload,
        })
    }

    fn layout(&self) -> &SchemaInfo {
        &Records::SCHEMA
    }

    fn choices<'s>(&'s self, source: Option<&'s str>, expected: Expected<'s>) -> Expected<'s> {
        if matches!(expected, Expected::EdgeKind(_)) {
            Expected::EdgeKind(self.edge_names(source, None).collect())
        } else {
            Expected::EdgeKind(Vec::new())
        }
    }
}
