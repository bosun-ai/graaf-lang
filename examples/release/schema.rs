use graaf::{Edge, EdgeKind, GraphSchema, Node, NodeKind, Requirement};
use serde::{Deserialize, Serialize};

#[derive(Debug, Eq, PartialEq, Deserialize, Serialize, GraphSchema)]
pub(super) struct Release {
    #[graaf(entry)]
    pub(super) start: String,
    #[graaf(nodes)]
    pub(super) steps: Vec<Step>,
    #[graaf(edges)]
    pub(super) edges: Vec<Route>,
}

#[derive(Debug, Eq, PartialEq, Deserialize, Serialize, Node)]
pub(super) struct Step {
    #[graaf(id)]
    pub(super) id: String,
    #[graaf(kind)]
    pub(super) kind: Action,
    #[graaf(requires)]
    #[serde(default, rename = "needs", skip_serializing_if = "Option::is_none")]
    pub(super) requirement: Option<Requirement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) label: Option<String>,
}

#[derive(Debug, Eq, PartialEq, Deserialize, Serialize, NodeKind)]
pub(super) enum Action {
    Check,
    Run(String),
}

#[derive(Debug, Eq, PartialEq, Deserialize, Serialize, Edge)]
pub(super) struct Route {
    #[graaf(from)]
    pub(super) from: String,
    #[graaf(to)]
    pub(super) to: String,
    #[graaf(kind)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) on: Option<Outcome>,
}

#[derive(Debug, Eq, PartialEq, Deserialize, Serialize, EdgeKind)]
pub(super) enum Outcome {
    #[graaf(outcome, default)]
    #[serde(rename = "approved")]
    Pass,
    #[graaf(outcome)]
    Fail,
    #[graaf(route)]
    Limit,
}
