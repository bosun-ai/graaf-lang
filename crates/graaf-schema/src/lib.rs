//! The graph portion of a document's schema. No parser or graph storage is required.
mod edge;
mod graph;
mod node;
mod requirement;
mod violation;
mod vocabulary;

pub use edge::{Edge, Outcomes, Ports};
pub use graph::{GraphSchema, Rules, Schema};
pub use node::{Node, NodeKind};
pub use requirement::{Requirement, is_identifier};
pub use violation::Violation;
pub use vocabulary::Kind;
