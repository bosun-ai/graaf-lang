//! Check a graph in memory and walk its outgoing edges.
//!
//! Use [`Checked::new`] when you already have a Rust value. The Graaf reader
//! performs the same checks when it loads text. Keep the [`Checked`] value to
//! traverse the graph without copying node or edge data.
//!
//! A [`NodeIndex`] or [`EdgeIndex`] is a position in one particular graph.
//! Keep the node ID if you need to find the node again after an edit.
//! Enable `petgraph` to borrow the records in a separate `DiGraph`.
//!
//! # Example
//!
//! Find the nodes with no outgoing edges by borrowing the existing index.
//!
//! ```
//! use graaf::{Checked, GraphSchema, Node};
//!
//! fn terminals<G: GraphSchema>(graph: &Checked<G>) -> Vec<&str> {
//!     let nodes = graph.graph().nodes();
//!     graph.node_indices()
//!         .filter(|&node| graph.links_from(node).is_empty())
//!         .map(|node| nodes[node.index()].id())
//!         .collect()
//! }
//! ```

mod adjacency;
mod checked;
#[cfg(feature = "petgraph")]
mod petgraph;
mod position;
mod reachability;
pub use position::{EdgeIndex, Link, NodeIndex};

pub use checked::Checked;
pub use reachability::Reachability;
