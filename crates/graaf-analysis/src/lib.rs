//! Explore a checked graph without changing it.
//!
//! With the `analysis` feature, import `graaf::Analyze` and call
//! [`analysis`](Analyze::analysis) on a checked graph. Look up a node by
//! ID, then ask for its neighbors, a shortest [`Path`] or a topological
//! order. Reuse the view to share its lookup tables between queries.
//!
//! The `proofs` feature adds policy queries. Only a proven verdict satisfies
//! a required policy. A disconnected target cannot establish a guarantee
//! about all paths to that target.

mod analysis;
mod order;
mod path;
#[cfg(feature = "proofs")]
mod proof;
mod reverse;
#[cfg(feature = "proofs")]
pub use graaf_contracts::ArrivalStates;
#[cfg(feature = "proofs")]
pub use proof::{Claim, Evidence, Trace, Verdict};

pub use analysis::{Analysis, Analyze};
pub use order::Cycle;
pub use path::Path;
