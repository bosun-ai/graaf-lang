//! Typed graph construction with compact, ordered outgoing adjacency.
mod adjacency;
mod checked;
#[cfg(feature = "petgraph")]
mod petgraph;
mod position;
mod reachability;
pub use position::{EdgeIndex, Link, NodeIndex};

pub use checked::Checked;
pub use reachability::Reachability;
