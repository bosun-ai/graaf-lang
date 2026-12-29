#[path = "codebase/schema.rs"]
mod schema;
use graaf::Analyze;
use schema::{Codebase, Relation};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let checked = graaf::from_str::<Codebase>(
        r#"Codebase {
        src: Directory("src")
        lib: File("src/lib.rs")
        parse: Symbol("parse")
        src -contains-> lib -declares {line: 12}-> parse
        lib -references(22)-> parse
    }"#,
    )?;
    let view = checked.analysis();
    let start = view.node("src")?;
    let item = view.node("parse")?;
    let routes = view.simple_paths(start, item, 2, 10).collect::<Vec<_>>();
    let declarations = view.select(|e| !matches!(e.relation, Relation::References(_)));
    assert_eq!(routes.len(), 2);
    assert_eq!(declarations.simple_paths(start, item, 2, 10).count(), 1);
    println!(
        "{} paths, {} incoming connections",
        routes.len(),
        view.predecessors(item).count()
    );
    Ok(())
}
