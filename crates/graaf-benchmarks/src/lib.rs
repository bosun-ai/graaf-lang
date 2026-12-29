//! Parser comparison only. No Graaf library depends on this crate.
// Compile the format's private document machinery directly. Benchmarks can
// measure that boundary without adding it to Graaf's public interface.
#[expect(dead_code, reason = "The comparison only reads block strings")]
#[path = "../../graaf-format/src/block.rs"]
mod block;
mod comparison;
use graaf::Segment;
#[path = "../../graaf-format/src/de.rs"]
mod de;
#[expect(dead_code, reason = "Successful reads skip the diagnostic replay pass")]
#[path = "../../graaf-format/src/diagnostic.rs"]
mod diagnostic;
#[expect(
    dead_code,
    reason = "The editor completion API is outside the comparison"
)]
#[path = "../../graaf-format/src/parser.rs"]
mod parser;
mod peg;
#[expect(
    dead_code,
    reason = "The editor's key lookup is outside the comparison"
)]
#[path = "../../graaf-format/src/syntax.rs"]
mod syntax;
#[cfg(test)]
mod tests;
mod workloads;

pub use comparison::{Parsed, Reader};
pub use diagnostic::Error;
use diagnostic::SourceMap;
pub use workloads::{code_graphs, workloads};
