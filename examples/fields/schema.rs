use graaf::{Edge, Field, GraphSchema, Node, NodeKind};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Deserialize, Serialize, PartialEq, GraphSchema, JsonSchema)]
#[serde(deny_unknown_fields)]
#[graaf(header(name))]
pub(super) struct Calibration {
    name: String,
    limits: BTreeMap<String, Limit>,
    #[graaf(nodes)]
    nodes: Vec<Stage>,
    #[graaf(edges)]
    edges: Vec<Wire>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Field, JsonSchema)]
pub(super) struct Limit {
    #[graaf(ty)]
    unit: Unit,
    #[graaf(required)]
    enforced: bool,
    #[graaf(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    ceiling: Option<u16>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, JsonSchema)]
pub(super) enum Unit {
    Pixels,
    Frames,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Node, JsonSchema)]
pub(super) struct Stage {
    #[graaf(id)]
    id: String,
    #[graaf(kind)]
    kind: Kind,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, NodeKind, JsonSchema)]
pub(super) enum Kind {
    Capture,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Edge, JsonSchema)]
pub(super) struct Wire {
    #[graaf(from)]
    source: String,
    #[graaf(to)]
    target: String,
}
