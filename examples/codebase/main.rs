//! Inspect typed edges, print the schema or complete an unfinished connection.
mod schema;

use schema::Codebase;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let checked = match std::env::args_os().nth(1) {
        Some(name) if name == "--schema" => {
            println!(
                "{}",
                serde_json::to_string_pretty(&graaf_schemars::schema_for::<Codebase>())?
            );
            return Ok(());
        }
        Some(name) if name == "--complete" => {
            let prefix = std::io::read_to_string(std::io::stdin())?;
            let schema = graaf_schemars::schema_for::<Codebase>();
            for item in graaf::complete::<Codebase>(&prefix, schema.as_value()) {
                println!("{}", item.insert_text);
            }
            return Ok(());
        }
        Some(name) => graaf::from_file::<Codebase>(name)?,
        None => graaf::from_str_at::<Codebase>("codebase.graaf", include_str!("codebase.graaf"))?,
    };
    for (i, node) in checked.graph().nodes.iter().enumerate() {
        for (next, edge) in checked.outgoing(i) {
            println!(
                "{} {:?} {}",
                node.id,
                edge.relation,
                checked.graph().nodes[next].id
            );
        }
    }
    Ok(())
}
