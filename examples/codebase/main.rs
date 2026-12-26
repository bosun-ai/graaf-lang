//! Inspect the typed edges, or pass --schema for the host's data and graph rules.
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
