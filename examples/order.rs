//! Legal state transitions and an obligation on every path to delivery.
use graaf::{Edge, EdgeKind, GraphSchema, Node, NodeKind, Requirement};
use serde::Deserialize;

#[derive(Deserialize, GraphSchema)]
#[graaf(require(reachable, acyclic))]
struct Order {
    #[graaf(entry)]
    entry: String,
    #[graaf(nodes)]
    states: Vec<State>,
    #[graaf(edges)]
    transitions: Vec<Transition>,
}

#[derive(Deserialize, Node)]
struct State {
    #[graaf(id)]
    id: String,
    #[graaf(kind)]
    status: Status,
    #[graaf(requires)]
    requires: Option<Requirement>,
}

#[derive(Deserialize, NodeKind)]
enum Status {
    Pending,
    Paid,
    Shipped,
    Delivered,
    Cancelled,
}

#[derive(Deserialize, Edge)]
struct Transition {
    #[graaf(from)]
    from: String,
    #[graaf(to)]
    to: String,
    #[graaf(kind)]
    event: Event,
}

#[derive(Deserialize, EdgeKind)]
enum Event {
    #[graaf(outcome, from(Pending), to(Paid))]
    Pay,
    #[graaf(outcome, from(Pending), to(Cancelled))]
    Cancel,
    #[graaf(route, from(Paid), to(Shipped))]
    Ship,
    #[graaf(route, from(Shipped), to(Delivered))]
    Deliver,
}

fn main() -> Result<(), graaf::Error> {
    let order = graaf::from_str_at::<Order>("order.graaf", include_str!("order.graaf"))?;
    for state in &order.graph().states {
        if let Some(result) = &state.requires {
            println!("{} requires {result}", state.id);
        }
    }
    Ok(())
}
