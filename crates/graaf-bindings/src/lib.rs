//! Expose a set of Rust graph schemas through a JSON request and response.
//!
//! Register the types the caller is allowed to use with [`graphs!`]. Each
//! type supplies the same names, Serde types and graph rules it uses in Rust.
//! Send a request with [`Registry::call`]. All processing happens in memory.

mod diagnostic;
mod registry;
mod request;

pub use registry::{GraphType, Registry};
