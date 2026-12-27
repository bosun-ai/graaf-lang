//! Optional graph views and traversal algorithms for checked Graaf documents.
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
