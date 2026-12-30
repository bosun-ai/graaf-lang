use crate::{Edge, EdgeVariant, FieldSet, Kind, Node, Outcomes, Violation};
use serde::Serialize;
use std::hash::Hash;

/// Structural requirements selected by the host type.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Rules {
    /// Require a directed path from the entry to every node.
    pub reachable: bool,
    /// Reject directed cycles, including self-loops.
    pub acyclic: bool,
    /// At most one connection per ordered pair, regardless of payload.
    pub unique_edges: bool,
    /// Name of the callback that distinguishes connections with equal endpoints.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edge_key: Option<&'static str>,
    /// Host-defined constraint. Interop clients must call the host to evaluate it.
    pub edge_rule: Option<&'static str>,
    /// Host-defined rules for translating routing decisions to actual results.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outcome_rule: Option<&'static str>,
}

/// The field names, allowed variants and rules of one graph type.
///
/// Use [`schema_for!`](crate::schema_for) to read this value without loading a graph. Field
/// names follow the serialized form, so they also work in diagnostic paths.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Serialize)]
pub struct SchemaInfo {
    /// Name before the opening brace, such as `Metro` in `Metro { ... }`.
    pub name: &'static str,
    /// Serialized field that stores the starting node ID, if declared.
    pub entry: Option<&'static str>,
    /// Serialized name of the node collection.
    pub nodes: &'static str,
    /// Serialized name of the edge collection.
    pub edges: &'static str,
    /// Field that holds the ID of each node.
    pub id: &'static str,
    /// Field containing the node kind, or `None` for a flattened enum.
    pub action: Option<&'static str>,
    /// Node variants available after the colon in a declaration.
    pub kinds: &'static [Kind],
    /// Edge field that stores the source ID.
    pub from: &'static str,
    /// Edge field that stores the target ID.
    pub to: &'static str,
    /// Edge field that stores the relationship kind or outcome, if any.
    pub port: Option<&'static str>,
    /// Named arrows available in this graph, in enum order.
    pub ports: &'static [EdgeVariant],
    /// Every arrow needs an explicit kind when this is true.
    pub kind_required: bool,
    /// The host accepts an untagged string condition in the edge record.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub allows_custom: bool,
    /// Default variant to insert into a required kind field for a plain arrow.
    /// Optional fields can stay absent even when [`Self::default_port`] is set.
    #[serde(skip)]
    pub implicit: Option<&'static EdgeVariant>,
    /// Node field that receives `requires` clauses, if supported.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires: Option<&'static str>,
    /// Effective kind name for a plain arrow, if a default is declared.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_port: Option<&'static str>,
    /// Structural checks and host callbacks selected for this graph.
    pub rules: Rules,
    /// Graph fields to print first, in the requested order.
    pub header: &'static [&'static str],
    /// Graph fields to print after the connections.
    pub footer: &'static [&'static str],
    /// Type-directed syntax for data in ordinary graph fields.
    #[cfg_attr(
        feature = "schemars",
        schemars(with = "std::collections::BTreeMap<String, crate::Declaration>")
    )]
    pub fields: FieldSet,
}

impl SchemaInfo {
    /// Named kinds compatible with the endpoint kinds known to an editor.
    /// An absent endpoint leaves that side unrestricted.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::SchemaInfo;
    ///
    /// fn outgoing_kinds(schema: &SchemaInfo) -> Vec<&'static str> {
    ///     schema.suggest_edges(Some("File"), None).map(|k| k.name).collect()
    /// }
    /// ```
    pub fn suggest_edges<'a>(
        &self,
        from: Option<&'a str>,
        to: Option<&'a str>,
    ) -> impl Iterator<Item = &'static EdgeVariant> + 'a {
        self.ports.iter().filter(move |edge| {
            from.is_none_or(|name| edge.accepts_source(name))
                && to.is_none_or(|name| edge.accepts_target(name))
        })
    }

    /// Evaluate endpoint references once when deriving this graph.
    ///
    /// # Panics
    /// An unknown node kind makes a derived schema invalid at compile time.
    #[doc(hidden)]
    #[must_use]
    pub const fn check_kinds(self) -> Self {
        let mut ports = self.ports;
        while let [kind, rest @ ..] = ports {
            kind.check_kinds(self.kinds);
            ports = rest;
        }
        self
    }
}

/// Expose the records and rules that make a Rust value a graph.
///
/// Derive this trait on the struct that owns the two collections. A manual
/// implementation must keep their order and the IDs stable while borrowed.
/// Positions in a checked graph refer to these slices.
///
/// # Examples
///
/// ```
/// use graaf::{Edge, GraphSchema, Node};
///
/// fn has_loop<G: GraphSchema>(graph: &G) -> bool {
///     graph.edges().iter().any(|e| e.source_id() == e.target_id())
/// }
///
/// fn ids<G: GraphSchema>(graph: &G) -> impl Iterator<Item = &str> {
///     graph.nodes().iter().map(Node::id)
/// }
/// ```
pub trait GraphSchema {
    /// Record returned by [`nodes`](Self::nodes).
    type Node: Node;
    /// Record returned by [`edges`](Self::edges).
    type Edge: Edge;
    /// Names, kinds and rules shared by all documents of this type.
    const SCHEMA: SchemaInfo;
    /// Borrow all nodes in declaration order. Node positions index this slice.
    fn nodes(&self) -> &[Self::Node];
    /// Borrow all edges in declaration order, including parallel edges.
    fn edges(&self) -> &[Self::Edge];
    /// Select the rules to apply when this value is checked.
    ///
    /// Derived graphs share their type's rules. A graph loaded with its
    /// own schema can supply the rules selected by that schema. Keep them
    /// stable while the graph is borrowed. Choose at most one of
    /// [`Rules::unique_edges`] and [`Rules::edge_key`].
    fn rules(&self) -> Rules {
        Self::SCHEMA.rules
    }

    /// Return the part of an edge's identity beyond its ordered endpoints.
    ///
    /// A graph with `#[graaf(edge_key = key)]` rejects two edges with the
    /// same endpoints and key. Graaf calls this method only when
    /// [`Rules::edge_key`] is set. Otherwise, comparison uses the ordered
    /// endpoints alone for unique pairs, and includes the kind for parallel edges.
    /// Prefer a small value or a reference to immutable data.
    fn edge_key(edge: &Self::Edge) -> impl Eq + Hash {
        edge.port()
    }

    /// Check whether an edge kind can connect these two kinds of node.
    ///
    /// Derived graphs use the declarations on the edge enum, including its
    /// default. A graph with a schema loaded from a file can look up the
    /// permitted pairs on the graph itself. Graaf resolves both IDs and checks
    /// uniqueness before calling this method, then runs [`Self::check_edge`].
    ///
    /// # Errors
    ///
    /// Return a [`Violation`] relative to the edge for a missing kind or a
    /// disallowed pair. Graaf adds the collection and edge position.
    ///
    /// ```
    /// use graaf::GraphSchema;
    ///
    /// fn fits<G: GraphSchema>(g: &G, from: &G::Node, edge: &G::Edge, to: &G::Node) -> bool {
    ///     g.check_endpoints(from, edge, to).is_ok()
    /// }
    /// ```
    fn check_endpoints(
        &self,
        from: &Self::Node,
        edge: &Self::Edge,
        to: &Self::Node,
    ) -> Result<(), Violation> {
        let Some(field) = Self::SCHEMA.port else {
            return Ok(());
        };
        if let Some(kind) = edge.variant() {
            kind.check(from.kind_name(), to.kind_name(), field)
        } else if edge.missing_kind() {
            Err(Violation::at(
                crate::Segment::path(&[crate::Segment::Field(field)]),
                "expected an edge kind",
            ))
        } else {
            Ok(())
        }
    }

    /// Check a domain rule on an edge after resolving both of its nodes.
    ///
    /// The first argument is the position in [`Self::edges`]. A derived
    /// `#[graaf(check_edge = rule)]` callback gets the source, edge and target.
    /// Graaf adds the edge position to the callback's relative error path.
    ///
    /// # Errors
    ///
    /// Return a [`Violation`] explaining which field broke the rule and why.
    fn check_edge(
        _index: usize,
        _from: &Self::Node,
        _edge: &Self::Edge,
        _to: &Self::Node,
    ) -> Result<(), Violation> {
        Ok(())
    }
    /// Describe which results can take each edge, in [`Self::edges`] order.
    ///
    /// By default, structural edges never run, routes have an unknown result
    /// and outcomes carry their name. Supply `#[graaf(outcomes = model)]`
    /// when the host can take a route for several results. Include fallbacks
    /// so a requirement covers every possible arrival.
    ///
    /// # Errors
    ///
    /// Return a [`Violation`] if the host cannot describe its behavior as
    /// a sequence of transitions.
    fn outcomes(&self) -> Result<Vec<Outcomes>, Violation> {
        Ok(self
            .edges()
            .iter()
            .map(|edge| {
                edge.variant()
                    .map_or(Outcomes::Unknown, EdgeVariant::outcomes)
            })
            .collect())
    }

    /// Return the starting node ID, or `None` if the graph has no entry.
    fn entry(&self) -> Option<&str> {
        None
    }
}

// A host can check an edited document by reference without cloning its data.
impl<G: GraphSchema> GraphSchema for &G {
    type Node = G::Node;
    type Edge = G::Edge;
    const SCHEMA: SchemaInfo = G::SCHEMA;
    fn edge_key(edge: &Self::Edge) -> impl Eq + Hash {
        G::edge_key(edge)
    }
    fn nodes(&self) -> &[Self::Node] {
        G::nodes(self)
    }
    fn edges(&self) -> &[Self::Edge] {
        G::edges(self)
    }
    fn rules(&self) -> Rules {
        G::rules(self)
    }
    fn entry(&self) -> Option<&str> {
        G::entry(self)
    }
    fn outcomes(&self) -> Result<Vec<Outcomes>, Violation> {
        G::outcomes(self)
    }
    fn check_endpoints(
        &self,
        from: &Self::Node,
        edge: &Self::Edge,
        to: &Self::Node,
    ) -> Result<(), Violation> {
        G::check_endpoints(self, from, edge, to)
    }

    fn check_edge(
        index: usize,
        from: &Self::Node,
        edge: &Self::Edge,
        to: &Self::Node,
    ) -> Result<(), Violation> {
        G::check_edge(index, from, edge, to)
    }
}

/// Read the static [`SchemaInfo`] for a graph type without creating an instance.
///
/// # Examples
///
/// ```
/// use graaf::{Edge, GraphSchema, Node, NodeKind, schema_for};
///
/// #[derive(GraphSchema)]
/// struct Index {
///     #[graaf(nodes)] files: Vec<File>,
///     #[graaf(edges)] links: Vec<Link>,
/// }
/// #[derive(Node)]
/// struct File {
///     #[graaf(id)] path: String,
///     #[graaf(kind)] kind: Kind,
/// }
/// #[derive(NodeKind)]
/// enum Kind { Source, Test }
/// #[derive(Edge)]
/// struct Link {
///     #[graaf(from)] from: String,
///     #[graaf(to)] to: String,
/// }
///
/// let schema = schema_for!(Index);
/// assert_eq!(schema.nodes, "files");
/// assert_eq!(schema.id, "path");
/// assert_eq!(schema.kinds[0].name, "Source");
/// ```
#[macro_export]
macro_rules! schema_for {
    ($ty:ty) => {
        <$ty as $crate::GraphSchema>::SCHEMA
    };
}
