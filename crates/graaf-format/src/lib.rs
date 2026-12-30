//! Read and write Graaf text using a derived or file-defined schema.
//!
//! - Read a file with [`from_file`] or a string with [`from_str`]. Use
//!   [`from_str_at`] to attach a filename to errors from an editor buffer.
//! - Use [`from_str_with_spans`] for diagnostics after a successful read.
//!   For incomplete input, ask [`expected`] what can appear at the cursor.
//! - Format typed records with [`to_string`] or stream them with [`to_writer`].
//!   Formatting replaces whitespace and drops comments.
//! - Load a [`Schema`] from a Graaf file or a typed definition to
//!   check documents whose kinds become known at load time.
//!
//! The `syntax` feature adds the token ranges and row printers used by the
//! document editor.

mod block;
mod de;
mod field;
pub use graaf_schema::Segment;
mod diagnostic;
#[cfg(feature = "syntax")]
mod inspection;
mod instance;
mod instance_text;
mod parser;
mod payload;
mod print;
mod projection;
mod reader;
mod schema;
mod schema_json;
pub use instance::{EdgeInstance, GraphInstance, NodeInstance};
pub use payload::PayloadValue;
pub use schema::Schema;
mod decode;
mod syntax;

#[cfg(feature = "syntax")]
pub use inspection::{AuthoredEdge, AuthoredNode, Inspection, inspect_source};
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
