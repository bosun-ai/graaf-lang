//! Compare two checked revisions of the same graph type.
//!
//! Use [`compare`] when node IDs are stable or you know which IDs changed.
//! Use [`compare_by`] when exported IDs are temporary and another field
//! identifies the same node in both revisions.
//!
//! [`Comparison::changes`] gives the data changes. To check a policy,
//! inspect [`Comparison::policies`] even if the data is unchanged.
//! The `graaf` crate exposes this module as `graaf::diff` with the `diff`
//! feature.
//!
//! # Example
//!
//! A policy can fail in both revisions without changing status. To decide
//! whether to accept the later graph, check every requested policy.
//!
//! ```
//! use graaf_diff::{Comparison, Status};
//!
//! fn all_pass(report: &Comparison<'_>) -> bool {
//!     report.policies().iter().all(|policy| policy.after == Status::Proven)
//! }
//! ```

mod change;
mod compare;
mod diagnostic;
mod display;
mod matching;
mod payload;
mod policy;
mod rename;
mod schema;

pub use change::{Change, Edit};
pub use compare::{Comparison, compare, compare_by};
pub use diagnostic::Error;
pub use policy::{Policy, Status};
pub use rename::Rename;
pub use schema::{DocumentCheck, SchemaChange, SchemaComparison, SchemaValue, compare_schemas};
