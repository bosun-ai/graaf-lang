use serde::Serialize;
use serde_json::Value;

/// Changes appear in this order: explicit renames, graph fields, nodes, edges.
/// Positions are zero based. An absent field differs from a field set to null.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum Change {
    Rename {
        from: String,
        to: String,
    },
    Field {
        field: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        before: Option<Value>,
        #[serde(skip_serializing_if = "Option::is_none")]
        after: Option<Value>,
    },
    Node {
        id: String,
        #[serde(flatten)]
        edit: Edit,
    },
    Edge {
        from: String,
        to: String,
        kind: Option<&'static str>,
        #[serde(flatten)]
        edit: Edit,
    },
    /// Original positions of the surviving items, listed in their new order.
    Reorder {
        collection: &'static str,
        before_indices: Vec<usize>,
    },
}

/// A change to one occurrence. Identity fields live on the enclosing change.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "operation", rename_all = "snake_case")]
pub enum Edit {
    Added {
        index: usize,
        value: Value,
    },
    Removed {
        index: usize,
        value: Value,
    },
    Updated {
        before_index: usize,
        after_index: usize,
        before: Value,
        after: Value,
    },
}
