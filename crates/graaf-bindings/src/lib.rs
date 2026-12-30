//! Expose a set of Rust graph schemas through a JSON request and response.
//!
//! Register the types the caller is allowed to use with [`graphs!`]. Each
//! type supplies the same names, Serde types and graph rules it uses in Rust.
//! Send a request with [`Registry::call`]. All processing happens in memory.

mod api;
mod comparison;
mod diagnostic;
mod document;
mod expected;
mod policy;
mod queries;
mod registry;
mod request;
#[cfg(feature = "runtime")]
mod runtime;
mod vocabulary;

pub use registry::{GraphType, Registry};
