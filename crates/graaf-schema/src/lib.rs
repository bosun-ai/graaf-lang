//! The graph portion of a document's schema. No parser or graph storage is required.
#[doc(hidden)]
pub mod discovery;
mod edge;
mod field;
mod graph;
mod node;
mod path;
mod relation;
mod requirement;
mod requirements;
pub use requirements::Requirements;
mod violation;
mod vocabulary;

pub use edge::{Edge, EdgeKind, EdgeKind as Ports, Outcomes};
pub use field::{Declaration, DeclaredMap, Field, FieldSet, Fields};
pub use graph::{GraphSchema, Rules, Schema};
pub use node::{Node, NodeKind};
pub use path::Segment;
pub use relation::{EdgeRole, EdgeVariant, Payload};
pub use requirement::{Requirement, is_identifier};
pub use violation::{NodeIssue, Violation};
pub use vocabulary::Kind;
