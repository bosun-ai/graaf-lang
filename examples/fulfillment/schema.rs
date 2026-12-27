use graaf::{Edge, EdgeKind, GraphSchema, Node, NodeKind, Requirements};
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize, GraphSchema)]
pub(super) struct Order {
    #[graaf(entry)]
    pub(super) start: String,
    #[graaf(nodes)]
    pub(super) stages: Vec<Stage>,
    #[graaf(edges)]
    pub(super) routes: Vec<Route>,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize, Node)]
pub(super) struct Stage {
    #[graaf(id)]
    pub(super) id: String,
    #[graaf(kind)]
    pub(super) action: Action,
    #[graaf(requires)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) requires: Option<Requirements>,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize, NodeKind)]
pub(super) enum Action {
    Authorize,
    Reserve,
    Ship,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize, Edge)]
pub(super) struct Route {
    #[graaf(from)]
    pub(super) from: String,
    #[graaf(to)]
    pub(super) to: String,
    #[graaf(kind)]
    pub(super) kind: Kind,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize, EdgeKind)]
pub(super) enum Kind {
    #[graaf(outcome)]
    Authorized,
    #[graaf(outcome)]
    Reserved,
    #[graaf(outcome)]
    Denied,
    Documents,
}
