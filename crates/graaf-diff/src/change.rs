use serde::Serialize;
use serde_json::Value;

/// One difference between two revisions.
///
/// Reports list explicit renames first, then graph fields, nodes and edges.
/// All positions are zero-based. A field can be absent or explicitly null.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum Change {
    /// An explicit ID change supplied to [`crate::compare`].
    Rename {
        /// Node ID in the earlier revision.
        from: String,
        /// Node ID in the later revision.
        to: String,
    },
    /// A field on the graph itself was added, removed or changed.
    Field {
        /// Serialized field name.
        field: String,
        /// Earlier value. `None` means the field was absent.
        #[serde(skip_serializing_if = "Option::is_none")]
        before: Option<Value>,
        /// Later value. `Some(Value::Null)` means an explicit null.
        #[serde(skip_serializing_if = "Option::is_none")]
        after: Option<Value>,
    },
    /// A node changed under the identity chosen for this comparison.
    Node {
        /// Node ID after applying renames, or the key supplied by `compare_by`.
        id: String,
        /// Operation and serialized node data.
        #[serde(flatten)]
        edit: Edit,
    },
    /// One connection changed. Parallel edges are reported separately.
    Edge {
        /// Source node identity used in the comparison.
        from: String,
        /// Target node identity used in the comparison.
        to: String,
        /// Effective Graaf kind name, if the edge has one.
        kind: Option<&'static str>,
        /// Operation and serialized edge data.
        #[serde(flatten)]
        edit: Edit,
    },
    /// Original positions of the surviving items, listed in their new order.
    Reorder {
        /// Serialized name of the node or edge collection.
        collection: &'static str,
        /// Earlier positions of surviving records in their new relative order.
        before_indices: Vec<usize>,
    },
}

/// An operation on one node or edge record.
///
/// [`Change`] names the subject. Positions refer to the collection in
/// the indicated revision, even if other records were reordered.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "operation", rename_all = "snake_case")]
pub enum Edit {
    /// A record appears only in the later revision.
    Added {
        /// Position in the later collection.
        index: usize,
        /// Added record.
        value: Value,
    },
    /// A record appears only in the earlier revision.
    Removed {
        /// Position in the earlier collection.
        index: usize,
        /// Removed record.
        value: Value,
    },
    /// Records with matching identities have different data.
    Updated {
        /// Position in the earlier collection.
        before_index: usize,
        /// Position in the later collection.
        after_index: usize,
        /// Record before the change.
        before: Value,
        /// Record after the change.
        after: Value,
    },
}
