#![doc = include_str!("../README.md")]
#![doc = include_str!("schema_errors.md")]
#[cfg(feature = "diff")]
pub use graaf_diff as diff;

#[cfg(feature = "edit")]
pub use graaf_edit::{Document, Edit, EditError, Occurrence, Preview};

#[cfg(feature = "analysis")]
pub use graaf_analysis::{Analysis, Analyze, Cycle, Path};
#[cfg(feature = "proofs")]
pub use graaf_analysis::{ArrivalStates, Claim, Evidence, Trace, Verdict};
pub use graaf_core::{Checked, EdgeIndex, Link, NodeIndex, Reachability};
pub use graaf_derive::{Edge, EdgeKind, GraphSchema, Node, NodeKind, Ports};
pub use graaf_format::{
    Error, Expected, Segment, SourceMap, expected, from_file, from_str, from_str_at,
    from_str_with_spans, to_string, to_writer,
};
pub use graaf_schema::{
    Edge, EdgeKind, EdgeRole, EdgeVariant, GraphSchema, Kind, Node, NodeIssue, NodeKind, Outcomes,
    Payload, Ports, Requirement, Requirements, Rules, Schema, Violation, schema_for,
};
