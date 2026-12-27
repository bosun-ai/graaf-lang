//! Checked, revision-scoped edits to a Graaf source document.
mod document;
mod edges;
mod edit;
mod error;
mod preview;
pub use document::{Document, Occurrence};
pub use edit::Edit;
pub use error::EditError;
pub use preview::Preview;
