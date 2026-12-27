use crate::{Edge, EdgeVariant, Kind, Node, Outcomes, Violation};
use serde::Serialize;
use std::hash::Hash;

/// Structural requirements selected by the host type.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Rules {
    pub reachable: bool,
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
    pub ports: &'static [EdgeVariant],
    /// Every arrow needs an explicit kind when this is true.
    pub kind_required: bool,
    /// The host accepts an untagged string condition in the edge record.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub allows_custom: bool,
    /// A non-optional field needs the default value supplied to Serde.
    #[serde(skip)]
    pub implicit: Option<&'static EdgeVariant>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_port: Option<&'static str>,
    pub rules: Rules,
    /// Graph fields to print first, in the requested order.
    pub header: &'static [&'static str],
    /// Graph fields to print after the connections.
    pub footer: &'static [&'static str],
    /// Maps supporting the compact typed parameter syntax.
    pub parameters: &'static [&'static str],
}

impl Schema {
    /// Named kinds compatible with the endpoint kinds known to an editor.
    /// An absent endpoint leaves that side unrestricted.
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

/// The typed view used for checking. Implementations must preserve order and
/// identity while borrowed. The derive reads directly from the annotated fields.
pub trait GraphSchema {
    type Node: Node;
    type Edge: Edge;
    const SCHEMA: Schema;
    fn nodes(&self) -> &[Self::Node];
    fn edges(&self) -> &[Self::Edge];
    /// A schema key augments the ordered endpoints. Return a small value or
    /// borrow immutable fields. Without a key rule, parallel edges are legal
    /// and the effective kind only helps comparisons match occurrences.
    fn edge_key(edge: &Self::Edge) -> impl Eq + Hash {
        edge.port()
    }

    /// Optional domain constraint on two resolved node types and their edge.
    ///
    /// # Errors
    /// Return a user-facing explanation of why the edge is illegal.
    fn check_edge(
        _index: usize,
        _from: &Self::Node,
        _edge: &Self::Edge,
        _to: &Self::Node,
    ) -> Result<(), Violation> {
        Ok(())
    }
    /// One set of possible results per edge in storage order. Requested for
    /// inline obligations and independent arrival queries. Include every possible fallback.
    ///
    /// # Errors
    /// Reject host behavior that cannot be described as sequential transitions.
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

    fn entry(&self) -> Option<&str> {
        None
    }
}

// A host can check an edited document by reference without cloning its data.
impl<G: GraphSchema> GraphSchema for &G {
    type Node = G::Node;
    type Edge = G::Edge;
    const SCHEMA: Schema = G::SCHEMA;
    fn edge_key(edge: &Self::Edge) -> impl Eq + Hash {
        G::edge_key(edge)
    }
    fn nodes(&self) -> &[Self::Node] {
        G::nodes(self)
    }
    fn edges(&self) -> &[Self::Edge] {
        G::edges(self)
    }
    fn entry(&self) -> Option<&str> {
        G::entry(self)
    }
    fn outcomes(&self) -> Result<Vec<Outcomes>, Violation> {
        G::outcomes(self)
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

/// Get the graph contract without instantiating the document.
#[macro_export]
macro_rules! schema_for {
    ($ty:ty) => {
        <$ty as $crate::GraphSchema>::SCHEMA
    };
}
