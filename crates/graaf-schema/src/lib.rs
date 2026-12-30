//! Describe a graph using the types that already hold your data.
//!
//! [`GraphSchema`] identifies the node and edge collections. [`Node`] and
//! [`Edge`] identify the fields used for ID lookup, while [`NodeKind`] and
//! [`EdgeKind`] list the allowed variants. Use the derives from `graaf` to
//! implement these traits on your own types.
//!
//! Use [`schema_for!`] to inspect the contract without a document. The
//! schema describes graph roles, names and constraints. Serde handles the
//! remaining fields.

#[doc(hidden)]
pub mod discovery;
#[doc(hidden)]
pub use discovery as __private;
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
