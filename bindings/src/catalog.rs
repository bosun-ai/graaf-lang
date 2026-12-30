#[cfg(test)]
mod checkpoint;
#[cfg(test)]
mod runtime;

use graaf::{Edge, GraphSchema, Requirements};
use graaf_bindings::{Registry, graphs};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The prebuilt packages share the same graph types. Hosts can supply their own
/// registry without changing any parser, graph rule or foreign entry point.
///
/// # Examples
///
/// ```
/// use graaf_packages::GRAPHS;
/// use serde_json::Value;
///
/// let response = GRAPHS.call(r#"{"op":"schemas"}"#);
/// let data: Value = serde_json::from_str(&response)?;
/// assert_eq!(data["ok"][0], "Graph");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const GRAPHS: Registry<3> = graphs![described; Graph, Dag, Multigraph].with_runtime();

macro_rules! graph {
    ($(#[$rule:meta])* $name:ident) => {
        /// A graph with an entry point, ordered nodes and directed arrows.
        #[derive(Deserialize, Serialize, JsonSchema, GraphSchema)]
        #[serde(deny_unknown_fields)]
        $(#[$rule])*
        struct $name {
            /// ID of the node where traversal starts.
            #[graaf(entry)]
            entry: String,
            /// Nodes in declaration order.
            #[graaf(nodes)]
            nodes: Vec<Node>,
            /// Arrows in source order.
            #[graaf(edges)]
            edges: Vec<Connection>,
            /// Application data keyed by field name.
            #[serde(default, skip_serializing_if = "Map::is_empty")]
            meta: Map<String, Value>,
        }
    };
}

graph!(Graph);
graph!(
    #[graaf(require(reachable, acyclic, unique_edges))]
    Dag
);

/// A node with optional metadata and required results.
#[derive(Deserialize, Serialize, JsonSchema, graaf::Node)]
#[serde(deny_unknown_fields)]
struct Node {
    /// Unique node ID used in arrows and requirements.
    #[graaf(id)]
    id: String,
    /// Node variant and its payload.
    #[graaf(kind)]
    kind: NodeKind,
    /// Facts that must hold on every arrival at this node.
    #[graaf(requires)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    requires: Option<Requirements>,
    /// Optional display name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    /// Application data keyed by field name.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    meta: Map<String, Value>,
}

/// A plain node or a node with a JSON-compatible value.
#[derive(Deserialize, Serialize, JsonSchema, graaf::NodeKind)]
enum NodeKind {
    /// A node with no payload.
    Node,
    /// An ordinary Graaf value, including null, a record or a list.
    Data(Value),
}

/// One directed arrow in declaration order.
#[derive(Deserialize, Serialize, JsonSchema, Edge)]
#[serde(deny_unknown_fields)]
#[serde(bound(deserialize = "K: Deserialize<'de>"))]
#[schemars(rename = "Connection_{K}")]
struct Connection<K: graaf::EdgeKind = EdgeKind> {
    /// Source node ID.
    #[graaf(from)]
    from: String,
    /// Target node ID.
    #[graaf(to)]
    to: String,
    /// Explicit arrow kind. A plain arrow uses the schema default.
    #[graaf(kind)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    on: Option<K>,
    /// Optional display name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    /// Application data keyed by field name.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    meta: Map<String, Value>,
}

/// The execution arrow kinds accepted by Graph and Dag.
#[derive(Deserialize, Serialize, JsonSchema, graaf::EdgeKind)]
#[serde(rename_all = "snake_case")]
enum EdgeKind {
    /// The default result of a plain arrow.
    #[graaf(outcome, default)]
    Pass,
    /// A negative result that a later node can require.
    #[graaf(outcome)]
    Fail,
    /// A route with no known result.
    #[graaf(route)]
    Fallback,
}

/// A structural graph. No entry, routing outcomes or arrival requirements.
#[derive(Deserialize, Serialize, JsonSchema, GraphSchema)]
#[serde(deny_unknown_fields)]
struct Multigraph {
    /// Entities in declaration order, including isolated nodes.
    #[graaf(nodes)]
    nodes: Vec<StructuralNode>,
    /// Structural links in order, including duplicates.
    #[graaf(edges)]
    edges: Vec<Connection<Relation>>,
    /// Application data keyed by field name.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    meta: Map<String, Value>,
}

/// A node in a structural graph.
#[derive(Deserialize, Serialize, JsonSchema, graaf::Node)]
#[serde(deny_unknown_fields)]
struct StructuralNode {
    /// Unique node ID used in arrows and requirements.
    #[graaf(id)]
    id: String,
    /// Node variant and its payload.
    #[graaf(kind)]
    kind: NodeKind,
    /// Optional display name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    /// Application data keyed by field name.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    meta: Map<String, Value>,
}

/// The arrow kinds accepted by Multigraph.
#[derive(Deserialize, Serialize, JsonSchema, graaf::EdgeKind)]
#[serde(rename_all = "snake_case")]
enum Relation {
    /// A directed structural relationship, optionally labelled.
    #[graaf(default)]
    Link,
}
