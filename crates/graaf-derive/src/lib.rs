//! Derive a graph schema from the Rust types that hold your data.
//!
//! Import the derives from `graaf`. Each derive generates an implementation of
//! the trait with the same name. Use [`GraphSchema`] on the document,
//! [`Node`] and [`Edge`] on its records, and [`NodeKind`] and [`EdgeKind`]
//! on the enums that name the allowed variants. Serde handles ordinary fields.
//!
//! [`Field`] and [`Fields`] support compact declarations in graph metadata.

mod edge;
mod edge_options;
mod expansion;
mod field;
mod fields;
mod graph;
mod node;
mod positional;
mod roles;
mod vocabulary;

expansion::derive! {
    /// Describe the graph stored in a struct.
    ///
    /// Mark the node and edge collections with `#[graaf(nodes)]` and
    /// `#[graaf(edges)]`. Mark a starting ID with `#[graaf(entry)]` if the
    /// graph has one. The struct name becomes the document name unless you
    /// supply `#[graaf(name = "Map")]`.
    ///
    /// Use `require(reachable)` to check that the entry reaches every node,
    /// `require(acyclic)` to reject cycles, or `require(unique_edges)` to allow
    /// at most one edge per ordered pair. Combine rules in one `require(...)`.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::{Edge, GraphSchema, Node, NodeKind};
    ///
    /// #[derive(GraphSchema)]
    /// #[graaf(require(reachable, acyclic))]
    /// struct Trail {
    ///     #[graaf(entry)] start: String,
    ///     #[graaf(nodes)] stops: Vec<Stop>,
    ///     #[graaf(edges)] paths: Vec<Path>,
    /// }
    ///
    /// #[derive(Node)]
    /// struct Stop {
    ///     #[graaf(id)] id: String,
    ///     #[graaf(kind)] kind: Place,
    /// }
    ///
    /// #[derive(NodeKind)]
    /// enum Place { Lake, Hut }
    ///
    /// #[derive(Edge)]
    /// struct Path {
    ///     #[graaf(from)] from: String,
    ///     #[graaf(to)] to: String,
    /// }
    ///
    /// assert_eq!(Trail::SCHEMA.nodes, "stops");
    /// assert!(Trail::SCHEMA.rules.reachable);
    /// ```
    ///
    /// Add Serde's `Deserialize` to read text and `Serialize` to write it.
    /// You can inspect the schema without constructing a graph.
    GraphSchema, graph_schema, graph::graph
}
expansion::derive! {
    /// Mark the ID and kind of a node record.
    ///
    /// Use `#[graaf(id)]` on a string ID and `#[graaf(kind)]` on an enum
    /// that derives `NodeKind`. The enum can be a named field or use
    /// `#[serde(flatten)]`. Other fields carry data written in `with { ... }`.
    ///
    /// To accept `requires` clauses, mark an `Option<Requirement>` or
    /// `Option<Requirements>` field with `#[graaf(requires)]`.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::{Node, NodeKind};
    ///
    /// #[derive(NodeKind)]
    /// enum Item { File, Symbol }
    ///
    /// #[derive(Node)]
    /// struct Entry {
    ///     #[graaf(id)] key: String,
    ///     #[graaf(kind)] item: Item,
    /// }
    ///
    /// let file = Entry { key: "lib".into(), item: Item::File };
    /// assert_eq!(file.id(), "lib");
    /// assert_eq!(file.kind_name(), "File");
    /// ```
    Node, derive_node, node::node
}
expansion::derive! {
    /// Allow compact declarations in a map whose values use this struct.
    ///
    /// Mark the type, required flag (`bool`), and default value. For example,
    /// `retries: Integer?` names the type and sets the flag to `false`.
    /// `retries: Integer = 3` also supplies a default. Additional fields
    /// can follow the declaration in `with { ... }`.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::Field;
    ///
    /// #[derive(Field)]
    /// struct Setting {
    ///     #[graaf(ty)] kind: String,
    ///     #[graaf(required)] mandatory: bool,
    ///     #[graaf(default)] fallback: Option<u32>,
    /// }
    ///
    /// assert_eq!(Setting::DECLARATION.required, "mandatory");
    /// assert!(Setting::DECLARATION.is_reserved("kind"));
    /// ```
    Field, derive_field, field::field
}
expansion::derive! {
    /// Expose the declaration maps of a flattened struct.
    ///
    /// Apply this to a record included with `#[serde(flatten)]`. The graph
    /// derive already finds maps on the graph itself. Values in a declaration
    /// map must implement `Field`.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::{Field, Fields};
    /// use std::collections::BTreeMap;
    ///
    /// #[derive(Field)]
    /// struct Setting {
    ///     #[graaf(ty)] kind: String,
    ///     #[graaf(required)] required: bool,
    ///     #[graaf(default)] default: Option<u32>,
    /// }
    ///
    /// #[derive(Fields)]
    /// struct Options {
    ///     inputs: BTreeMap<String, Setting>,
    ///     description: String,
    /// }
    ///
    /// assert!(Options::FIELDS.resolve("inputs").is_some());
    /// assert!(Options::FIELDS.resolve("description").is_none());
    /// ```
    Fields, derive_fields, fields::fields
}
expansion::derive! {
    /// Identify the source and target IDs of a directed edge.
    ///
    /// Use `#[graaf(kind)]` to select a relationship from an `EdgeKind` enum.
    /// Omit that field for plain arrows. Extra fields hold data on each
    /// connection, such as a distance or a cost.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::Edge;
    ///
    /// #[derive(Edge)]
    /// struct Ride {
    ///     #[graaf(from)] departure: String,
    ///     #[graaf(to)] arrival: String,
    ///     minutes: u16,
    /// }
    ///
    /// let ride = Ride { departure: "pier".into(), arrival: "park".into(), minutes: 8 };
    /// assert_eq!((ride.source_id(), ride.target_id()), ("pier", "park"));
    /// ```
    Edge, derive_edge, edge::edge
}
expansion::derive! {
    /// Use the variants of an externally tagged enum as the graph's node kinds.
    ///
    /// A unit variant takes no data. A single unnamed field uses parentheses.
    /// A variant with named fields uses braces. The Rust variant supplies the
    /// Graaf name, while Serde attributes control the serialized tag.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::{NodeKind, Payload};
    ///
    /// #[derive(NodeKind)]
    /// #[serde(rename_all = "snake_case")]
    /// enum Place {
    ///     Park,
    ///     Stop(String),
    ///     TicketOffice { lanes: u8 },
    /// }
    ///
    /// assert_eq!(Place::Park.kind_name(), "Park");
    /// let office = &Place::KINDS[2];
    /// assert_eq!(office.name, "TicketOffice");
    /// assert_eq!(office.field, "ticket_office");
    /// assert_eq!(office.payload, Payload::Record);
    /// ```
    NodeKind, node_kind, vocabulary::kinds
}
expansion::derive! {
    /// Derive the older outcome vocabulary for an edge's `#[graaf(ports)]` field.
    ///
    /// Each named variant is an outcome unless marked `#[graaf(route_only)]`.
    /// A default outcome must be a unit variant. Use [`EdgeKind`] for new
    /// schemas that also need structural edges or endpoint restrictions.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::{EdgeRole, Ports};
    ///
    /// #[derive(Ports)]
    /// enum ResultPort {
    ///     #[graaf(default)] Pass,
    ///     #[graaf(route_only)] Retry,
    /// }
    ///
    /// assert_eq!(ResultPort::DEFAULT_PORT, Some("pass"));
    /// assert_eq!(ResultPort::Retry.variant().unwrap().role, EdgeRole::Route);
    /// ```
    Ports, derive_ports, vocabulary::ports
}
expansion::derive! {
    /// Define the named arrows allowed by an edge's `#[graaf(kind)]` field.
    ///
    /// Variant names become snake case in Graaf. By default an arrow describes
    /// a structural relation. Use `#[graaf(route)]` for a transition or
    /// `#[graaf(outcome)]` for a result that a node can require. One unit
    /// variant may take `#[graaf(default)]` to give plain `->` a meaning.
    ///
    /// # Examples
    ///
    /// `file -declares { line: 3 }-> parse` needs a file and a symbol.
    /// Use node kind names in `from(...)` and `to(...)` to express this rule.
    ///
    /// ```
    /// use graaf::{EdgeKind, EdgeRole};
    ///
    /// #[derive(EdgeKind)]
    /// enum Relation {
    ///     #[graaf(from(File), to(Symbol))]
    ///     Declares { line: u32 },
    ///     #[graaf(default)]
    ///     References,
    /// }
    ///
    /// let edge = Relation::Declares { line: 3 };
    /// let kind = edge.variant().unwrap();
    /// assert_eq!(kind.role, EdgeRole::Relation);
    /// assert!(kind.check("File", "Symbol", "kind").is_ok());
    /// assert!(kind.check("Symbol", "File", "kind").is_err());
    /// assert_eq!(Relation::DEFAULT_PORT, Some("references"));
    /// ```
    EdgeKind, edge_kind, vocabulary::edge_kinds
}

expansion::derive! {
    /// Mark one field of a named record with #[graaf(positional)].
    Record, record, positional::record
}
