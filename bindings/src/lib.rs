//! Build the Python, TypeScript and Go packages for Graaf.
//!
//! Each runtime has its own feature (`python`, `typescript` or `go`).
//! The shared `catalog` feature provides `GRAPHS`, the registry that
//! answers requests for `Graph`, `Dag` and `Multigraph`. The package
//! enables no runtime by default.

#[cfg(feature = "catalog")]
mod catalog;
#[cfg(feature = "python")]
mod python;
#[cfg(feature = "typescript")]
mod typescript;

#[cfg(feature = "catalog")]
pub use catalog::GRAPHS;
