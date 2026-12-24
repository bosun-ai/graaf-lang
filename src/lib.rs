//! Typed graph documents. Derive a schema, then load into an immutable checked graph.
pub use graaf_core::{Checked, Reachability, Violation};
pub use graaf_derive::{Edge, GraphSchema, Node, NodeKind, Ports};
pub use graaf_format::{Error, SourceMap, from_str, from_str_with_spans, to_string};
pub use graaf_schema::{Edge, GraphSchema, Kind, Node, NodeKind, Ports, Rules, Schema, schema_for};
