//! The graph portion of a document's schema. No parser or graph storage is required.
use serde::Serialize;

/// A variant in the language and its Serde field on the wire.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Kind {
    pub name: &'static str,
    pub field: &'static str,
    pub unit: bool,
}

/// Static vocabulary of a node enum.
pub trait NodeKind {
    const KINDS: &'static [Kind];
}

/// Named outgoing routes encoded by an edge enum.
pub trait Ports {
    const PORTS: &'static [Kind];
}

impl<T: Ports> Ports for Option<T> {
    const PORTS: &'static [Kind] = T::PORTS;
}

/// A vertex with a stable external identifier.
pub trait Node {
    const ID: &'static str;
    /// None for a flattened, externally tagged enum.
    const ACTION: Option<&'static str>;
    const KINDS: &'static [Kind];
    fn id(&self) -> &str;
}

/// Directed connection. Parallel edges remain distinct unless a rule forbids them.
pub trait Edge {
    const FROM: &'static str;
    const TO: &'static str;
    const PORT: Option<&'static str> = None;
    const PORTS: &'static [Kind] = &[];
    fn source_id(&self) -> &str;
    fn target_id(&self) -> &str;
}

/// Structural requirements selected by the host type.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Rules {
    pub reachable: bool,
    pub acyclic: bool,
    /// At most one connection per ordered pair, regardless of payload.
    pub unique_edges: bool,
    /// Host-defined constraint. Interop clients must call the host to evaluate it.
    pub edge_rule: Option<&'static str>,
}

/// The graph mapping, independent of the format used for ordinary data.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Schema {
    pub name: &'static str,
    pub entry: Option<&'static str>,
    pub nodes: &'static str,
    pub edges: &'static str,
    pub id: &'static str,
    pub action: Option<&'static str>,
    pub kinds: &'static [Kind],
    pub from: &'static str,
    pub to: &'static str,
    pub port: Option<&'static str>,
    pub ports: &'static [Kind],
    pub rules: Rules,
    /// Graph fields to print first, in the requested order.
    pub header: &'static [&'static str],
    /// Graph fields to print after the connections.
    pub footer: &'static [&'static str],
    /// Maps supporting the compact typed parameter syntax.
    pub parameters: &'static [&'static str],
}

/// The typed view used for checking. Implementations must preserve order and
/// identity while borrowed. The derive reads directly from the annotated fields.
pub trait GraphSchema {
    type Node: Node;
    type Edge: Edge;
    const SCHEMA: Schema;
    fn nodes(&self) -> &[Self::Node];
    fn edges(&self) -> &[Self::Edge];
    /// Optional domain constraint on two resolved node types and their edge.
    ///
    /// # Errors
    /// Return a user-facing explanation of why the edge is illegal.
    fn check_edge(_from: &Self::Node, _edge: &Self::Edge, _to: &Self::Node) -> Result<(), String> {
        Ok(())
    }
    fn entry(&self) -> Option<&str> {
        None
    }
}

/// Get the graph contract without instantiating the document.
#[macro_export]
macro_rules! schema_for {
    ($ty:ty) => {
        <$ty as $crate::GraphSchema>::SCHEMA
    };
}
