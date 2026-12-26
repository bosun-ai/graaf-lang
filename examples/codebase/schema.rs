use graaf::{Edge, EdgeKind, GraphSchema, Node, NodeKind};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Serialize, Deserialize, JsonSchema, GraphSchema)]
pub struct Codebase {
    #[graaf(nodes)]
    pub nodes: Vec<Entity>,
    #[graaf(edges)]
    pub edges: Vec<Link>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize, JsonSchema, Node)]
pub struct Entity {
    #[graaf(id)]
    pub id: String,
    #[graaf(kind)]
    pub kind: EntityKind,
}

#[derive(Debug, PartialEq, Serialize, Deserialize, JsonSchema, NodeKind)]
pub enum EntityKind {
    Directory(String),
    File(String),
    Symbol(String),
}

#[derive(Debug, PartialEq, Serialize, Deserialize, JsonSchema, Edge)]
#[serde(deny_unknown_fields)]
pub struct Link {
    #[graaf(from)]
    pub from: String,
    #[graaf(to)]
    pub to: String,
    #[graaf(kind)]
    pub relation: Relation,
}

#[derive(Debug, PartialEq, Serialize, Deserialize, JsonSchema, EdgeKind)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Relation {
    #[graaf(from(Directory), to(Directory, File))]
    Contains,
    #[graaf(from(File), to(Symbol))]
    Declares { line: u32 },
    #[graaf(from(File), to(Symbol))]
    #[serde(rename = "ref")]
    References(u32),
    #[graaf(from(Symbol), to(Symbol))]
    Uses { kind: UseKind, site_count: u32 },
}

#[derive(Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UseKind {
    Call,
    Type,
    Inherit,
    Reference,
}
