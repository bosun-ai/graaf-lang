//! Stream an entry-free structural graph to stdout.
#[path = "codebase/schema.rs"]
mod schema;
use schema::Codebase;
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = include_str!("codebase/codebase.graaf");
    let graph = graaf::from_str_at::<Codebase>("codebase.graaf", source)?;
    let mut output = io::BufWriter::new(io::stdout().lock());
    graaf::to_writer(&mut output, graph.graph())?;
    output.flush()?;
    Ok(())
}
