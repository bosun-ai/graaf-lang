//! Graaf text codec. The schema describes graph syntax, and Serde decodes the data.
mod block;
mod de;
mod field;
pub use graaf_schema::Segment;
mod diagnostic;
mod parser;
mod print;
mod projection;
mod reader;
mod syntax;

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
