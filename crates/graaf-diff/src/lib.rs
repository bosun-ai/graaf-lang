//! Compare checked graphs using stable node identities and the schema's edge key.
mod change;
mod compare;
mod diagnostic;
mod display;
mod matching;
mod payload;
mod policy;
mod rename;

pub use change::{Change, Edit};
pub use compare::{Comparison, compare, compare_by};
pub use diagnostic::Error;
pub use policy::{Policy, Status};
pub use rename::Rename;
