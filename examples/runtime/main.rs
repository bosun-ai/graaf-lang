//! Read the same text with a schema that can change between runs.
use graaf::runtime::Schema;

fn main() -> Result<(), graaf::Error> {
    let schema = Schema::load(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/examples/runtime/codebase.schema.graaf"
    ))?;
    let graph = schema.parse("example.graaf", include_str!("example.graaf"))?;
    for edge in graph.edges() {
        println!("{} -{}-> {}", edge.from, edge.kind, edge.to);
    }
    Ok(())
}
