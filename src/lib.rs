#![doc = include_str!("intro.md")]
#![doc = include_str!("guide.md")]
#![doc = include_str!("schema_errors.md")]
#![cfg_attr(all(doctest, feature = "proofs"), doc = include_str!("../README.md"))]

/// Compare checked revisions and their policy results with [`diff::compare`].
#[cfg(feature = "diff")]
pub use graaf_diff as diff;

#[cfg(feature = "edit")]
pub use graaf_edit::{Document, Edit, EditError, Occurrence, Preview};
#[cfg(feature = "edit")]
pub use graaf_format::{AuthoredEdge, AuthoredNode, Inspection, inspect_source};

#[cfg(feature = "analysis")]
pub use graaf_analysis::{Analysis, Analyze, Cycle, Path};
#[cfg(feature = "proofs")]
pub use graaf_analysis::{ArrivalStates, Claim, Evidence, Trace, Verdict};
pub use graaf_core::{Checked, EdgeIndex, Link, NodeIndex, Reachability};
pub use graaf_derive::{Edge, EdgeKind, Field, Fields, GraphSchema, Node, NodeKind, Ports, Record};
pub use graaf_format::{
    EdgeInstance, Error, Expected, GraphInstance, NodeInstance, PayloadValue, Schema, Segment,
    SourceMap, expected, from_file, from_str, from_str_at, from_str_with_spans, to_string,
    to_writer,
};
#[doc(hidden)]
pub use graaf_schema::discovery as __private;
pub use graaf_schema::{
    Declaration, Edge, EdgeKind, EdgeRole, EdgeVariant, Field, FieldSet, Fields, GraphSchema, Kind,
    KindDefinition, Node, NodeIssue, NodeKind, NodeShape, Outcomes, Payload, Ports, Positional,
    Record, RecordFields, RelationDefinition, RelationShape, Requirement, Requirements, Rules,
    Scalar, SchemaDefinition, SchemaInfo, SchemaRules, Violation, schema_for,
};
