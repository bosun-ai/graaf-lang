use graaf::{Edge, EdgeKind, GraphSchema, Node, NodeKind, Requirements};
use graaf_bindings::{Registry, graphs};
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
pub const GRAPHS: Registry<3> = graphs![Graph, Dag, Multigraph];

macro_rules! graph {
    ($(#[$rule:meta])* $name:ident) => {
        #[derive(Deserialize, Serialize, GraphSchema)]
        #[serde(deny_unknown_fields)]
        $(#[$rule])*
        struct $name {
            #[graaf(entry)]
            entry: String,
            #[graaf(nodes)]
            nodes: Vec<Vertex>,
            #[graaf(edges)]
            edges: Vec<Connection>,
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

#[derive(Deserialize, Serialize, Node)]
#[serde(deny_unknown_fields)]
struct Vertex {
    #[graaf(id)]
    id: String,
    #[graaf(kind)]
    kind: Kind,
    #[graaf(requires)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    requires: Option<Requirements>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    meta: Map<String, Value>,
}

#[derive(Deserialize, Serialize, NodeKind)]
enum Kind {
    Node,
    Data(Value),
}

#[derive(Deserialize, Serialize, Edge)]
#[serde(deny_unknown_fields)]
#[serde(bound(deserialize = "K: Deserialize<'de>"))]
struct Connection<K: EdgeKind = Port> {
    #[graaf(from)]
    from: String,
    #[graaf(to)]
    to: String,
    #[graaf(kind)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    on: Option<K>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    meta: Map<String, Value>,
}

#[derive(Deserialize, Serialize, EdgeKind)]
#[serde(rename_all = "snake_case")]
enum Port {
    #[graaf(outcome, default)]
    Pass,
    #[graaf(outcome)]
    Fail,
    #[graaf(route)]
    Fallback,
}

/// A structural graph. No entry, routing outcomes or arrival requirements.
#[derive(Deserialize, Serialize, GraphSchema)]
#[serde(deny_unknown_fields)]
struct Multigraph {
    #[graaf(nodes)]
    nodes: Vec<Entity>,
    #[graaf(edges)]
    edges: Vec<Connection<Relation>>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    meta: Map<String, Value>,
}

#[derive(Deserialize, Serialize, Node)]
#[serde(deny_unknown_fields)]
struct Entity {
    #[graaf(id)]
    id: String,
    #[graaf(kind)]
    kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    meta: Map<String, Value>,
}

#[derive(Deserialize, Serialize, EdgeKind)]
#[serde(rename_all = "snake_case")]
enum Relation {
    /// A directed structural relationship, optionally labelled.
    #[graaf(default)]
    Link,
}
