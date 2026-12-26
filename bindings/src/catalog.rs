use graaf::{Edge, EdgeKind, GraphSchema, Node, NodeKind, Requirement};
use graaf_bindings::{Registry, graphs};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The prebuilt packages share the same graph types. Hosts can supply their own
/// registry without changing any parser, graph rule or foreign entry point.
pub const GRAPHS: Registry<2> = graphs![Graph, Dag];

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
    requires: Option<Requirement>,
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
struct Connection {
    #[graaf(from)]
    from: String,
    #[graaf(to)]
    to: String,
    #[graaf(kind)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    on: Option<Port>,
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
