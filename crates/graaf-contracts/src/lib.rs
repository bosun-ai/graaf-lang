//! Path requirements over resolved, ordered transitions.
mod arrivals;
#[cfg(feature = "proofs")]
mod query;
mod requirements;
#[cfg(feature = "proofs")]
pub use query::{Arrival, ArrivalStates, Hop, query};

pub use requirements::check;
