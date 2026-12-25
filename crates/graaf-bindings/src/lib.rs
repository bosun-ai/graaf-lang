//! Expose a closed set of Rust graph types to other languages via JSON.
mod diagnostic;
mod registry;
mod request;

pub use registry::{GraphType, Registry};
