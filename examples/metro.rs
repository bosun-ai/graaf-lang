//! Run with an optional .graaf file or --schema.
use graaf::{Edge, GraphSchema, Node, NodeKind};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(GraphSchema, Deserialize, Serialize, JsonSchema)]
#[graaf(require(reachable))]
#[serde(deny_unknown_fields)]
struct Metro {
    #[graaf(entry)]
    start: String,
    #[graaf(nodes)]
    stops: Vec<Stop>,
    #[graaf(edges)]
    routes: Vec<Route>,
}

#[derive(Node, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Stop {
    #[graaf(id)]
    id: String,
    #[graaf(kind)]
    kind: Kind,
}

#[derive(NodeKind, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
enum Kind {
    Station { lines: u8 },
    Interchange,
}

#[derive(Edge, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Route {
    #[graaf(from)]
    from: String,
    #[graaf(to)]
    to: String,
    minutes: u16,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let checked = match std::env::args().nth(1) {
        Some(name) if name == "--schema" => {
            println!(
                "{}",
                serde_json::to_string_pretty(&graaf_schemars::schema_for::<Metro>())?
            );
            return Ok(());
        }
        Some(name) => graaf::from_file::<Metro>(name)?,
        None => graaf::from_str_at::<Metro>("metro.graaf", include_str!("metro.graaf"))?,
    };
    let metro = checked.graph();
    let root = metro
        .stops
        .iter()
        .position(|stop| stop.id == metro.start)
        .expect("checked entry");
    let proof = checked.reachability_from(root)?;
    assert!(proof.verify(metro, root));
    println!(
        "All {} stops are reachable from {}.",
        metro.stops.len(),
        metro.start
    );
    for (i, stop) in metro.stops.iter().enumerate() {
        for (next, route) in checked.outgoing(i) {
            println!(
                "{} -> {} in {} min",
                stop.id, metro.stops[next].id, route.minutes
            );
        }
    }
    Ok(())
}
