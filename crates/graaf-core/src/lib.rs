//! Typed graph construction with compact, ordered outgoing adjacency.
mod adjacency;
mod checked;
#[cfg(feature = "petgraph")]
mod petgraph;
mod reachability;

pub use checked::Checked;
pub use reachability::Reachability;
