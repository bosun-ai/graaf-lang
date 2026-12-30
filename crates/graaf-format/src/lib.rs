//! Read and write Graaf text using a Rust schema and Serde.
//!
//! - Read a file with [`from_file`] or a string with [`from_str`]. Use
//!   [`from_str_at`] to attach a filename to errors from an editor buffer.
//! - Use [`from_str_with_spans`] for diagnostics after a successful read.
//!   For incomplete input, ask [`expected`] what can appear at the cursor.
//! - Format typed records with [`to_string`] or stream them with [`to_writer`].
//!   Formatting replaces whitespace and drops comments.
//!
//! The `syntax` feature adds the token ranges and row printers used by the
//! document editor.

#[cfg(feature = "runtime")]
extern crate graaf_schema as graaf;

mod block;
mod de;
mod field;
pub use graaf_schema::Segment;
mod diagnostic;
mod parser;
mod print;
mod projection;
mod reader;
/// Define a graph at runtime using a checked Graaf schema document.
#[cfg(feature = "runtime")]
pub mod runtime;
mod syntax;
mod vocabulary;

#[cfg(feature = "syntax")]
pub use print::{data_text, edge_text, node_text};
#[cfg(feature = "syntax")]
pub use reader::with_syntax;
#[cfg(feature = "syntax")]
pub use syntax::Syntax;

pub use diagnostic::{Error, SourceMap};
pub use parser::{Expected, expected};
pub use print::{to_string, to_writer};
pub use reader::{from_file, from_str, from_str_at, from_str_with_spans};
