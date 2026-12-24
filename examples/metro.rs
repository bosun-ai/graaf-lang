//! Run with an optional .graaf file or --schema.
use graaf::{Edge, GraphSchema, Node, NodeKind};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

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
    let source = match std::env::args().nth(1) {
        Some(name) if name == "--schema" => {
            println!(
                "{}",
                serde_json::to_string_pretty(&graaf_schemars::schema_for::<Metro>())?
            );
            return Ok(());
        }
        Some(name) => Cow::Owned(std::fs::read_to_string(name)?),
        None => Cow::Borrowed(include_str!("metro.graaf")),
    };
    let checked = graaf::from_str::<Metro>(&source).map_err(|error| {
        let span = error.span();
        format!("bytes {}..{}: {error}", span.start, span.end)
    })?;
    let metro = checked.graph();
    let root = metro
        .stops
        .iter()
        .position(|stop| stop.id == metro.start)
        .ok_or("missing entry")?;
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
