//! Edit a Graaf document while preserving the original text around changes.
//!
//! Start with [`Document::parse`], collect related changes in one [`Edit`]
//! and call [`Edit::apply`] to check the result. The original document stays
//! available if a change fails. Get fresh edge handles from the new revision.
//!
//! Use [`Document::format`] to adjust layout and keep comments.
//! If your application already has a replacement graph, [`Document::preview`]
//! shows whether it can be applied as a patch or needs a full rewrite.
//! The `graaf` crate exports these types with the `edit` feature.
//!
//! # Example
//!
//! Rename a node and check the new revision. Callers can keep displaying
//! the old revision when the rename fails.
//!
//! ```
//! use graaf::GraphSchema;
//! use graaf_edit::{Document, EditError};
//! use serde::de::DeserializeOwned;
//!
//! fn rename<G: GraphSchema + DeserializeOwned>(
//!     doc: &Document<G>,
//!     old: &str,
//!     new: &str,
//! ) -> Result<Document<G>, EditError> {
//!     let mut edit = doc.edit();
//!     edit.rename(old, new)?;
//!     edit.apply()
//! }
//! ```

mod document;
mod edges;
mod edit;
mod error;
mod format;
mod preview;
pub use document::{Document, Occurrence};
pub use edit::Edit;
pub use error::EditError;
pub use preview::Preview;
