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
//!
//! You can also describe the graph with a [`SchemaDefinition`]. Convert it
//! to a [`CompiledSchema`] to check names, payloads and endpoint pairs.
//! Both [`SchemaInfo`] and [`CompiledSchema`] implement [`Vocabulary`].
//! Use `graaf::Schema::load` to read a Graaf file.

extern crate self as graaf;

mod compiled;
mod definition;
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
mod scalar;
mod violation;
mod vocabulary;

pub use compiled::{CompiledSchema, Endpoints};
pub use definition::{
    KindDefinition, NodeShape, RecordFields, RelationDefinition, RelationShape, SchemaDefinition,
    SchemaRules,
};
pub use edge::{Edge, EdgeKind, EdgeKind as Ports, Outcomes};
pub use field::{Declaration, DeclaredMap, Field, FieldSet, Fields};
// The low-level crate exposed this alias in 0.1.1. New code uses
// SchemaInfo to distinguish type metadata from a loaded graaf::Schema.
#[doc(hidden)]
pub use graph::SchemaInfo as Schema;
pub use graph::{GraphSchema, Rules, SchemaInfo};
pub use node::{Node, NodeKind};
pub use path::Segment;
pub use relation::{EdgeRole, EdgeVariant, Payload};
pub use requirement::{Requirement, is_identifier};
pub use requirements::Requirements;
pub use scalar::Scalar;
pub use violation::{NodeIssue, Violation};
pub use vocabulary::{Kind, Positional, Record, Tag, Vocabulary};
