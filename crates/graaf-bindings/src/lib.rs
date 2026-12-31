//! Expose a set of Rust graph schemas through a JSON request and response.
//!
//! Register the types the caller is allowed to use with [`graphs!`]. Each
//! type supplies the same names, Serde types and graph rules it uses in Rust.
//! Unnamed schema operations use a separate definition and never replace a
//! host type. Use [`Registry::registered_only`] to disable them.
//! Send a request with [`Registry::call`]. All processing happens in memory.

mod api;
#[cfg(feature = "cli")]
mod cli;
mod comparison;
mod diagnostic;
mod document;
mod expected;
mod policy;
mod queries;
mod registry;
mod request;
mod schema;
mod vocabulary;

pub use registry::{GraphType, Registry};
