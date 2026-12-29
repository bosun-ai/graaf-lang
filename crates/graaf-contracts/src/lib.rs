//! Check whether each required result holds whenever a node is reached.
//!
//! Most callers use the Graaf reader, which invokes [`check`] after resolving
//! IDs. Use this crate directly if you already have the node positions and
//! outgoing edges for the same graph.
//!
//! A result starts absent. Each visit to the producing node replaces its
//! previous result, so a failed retry can undo a previous success. The
//! `proofs` feature lets a host query one requirement independently.

mod arrivals;
#[cfg(feature = "proofs")]
mod query;
mod requirements;
#[cfg(feature = "proofs")]
pub use query::{Arrival, ArrivalStates, Hop, query};

pub use requirements::check;
