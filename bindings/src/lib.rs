//! Build the Python, TypeScript, Go and Ruby packages for Graaf.
//!
//! Each runtime has its own feature (`python`, `typescript`, `go` or `ruby`).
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
