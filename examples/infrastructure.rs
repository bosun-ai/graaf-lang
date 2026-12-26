//! A dependency graph can have cycles and needs no entry or outcomes.
use graaf::{Edge, EdgeKind, GraphSchema, Node, NodeKind};
use serde::Deserialize;

#[derive(Deserialize, GraphSchema)]
struct Infrastructure {
    #[graaf(nodes)]
    resources: Vec<Resource>,
    #[graaf(edges)]
    links: Vec<Link>,
}

#[derive(Deserialize, Node)]
struct Resource {
    #[graaf(id)]
    id: String,
    #[graaf(kind)]
    kind: ResourceKind,
}

#[derive(Deserialize, NodeKind)]
enum ResourceKind {
    Service,
    Queue,
    Database,
}

#[derive(Deserialize, Edge)]
struct Link {
    #[graaf(from)]
    from: String,
    #[graaf(to)]
    to: String,
    #[graaf(kind)]
    kind: Dependency,
}

#[derive(Deserialize, EdgeKind)]
enum Dependency {
    #[graaf(from(Service), to(Queue))]
    Publishes,
    #[graaf(from(Queue), to(Service))]
    Delivers,
    #[graaf(from(Service), to(Database))]
    Writes,
}

fn main() -> Result<(), graaf::Error> {
    let network = graaf::from_str_at::<Infrastructure>(
        "infrastructure.graaf",
        include_str!("infrastructure.graaf"),
    )?;
    for link in &network.graph().links {
        println!("{} -{}-> {}", link.from, link.port().unwrap(), link.to);
    }
    Ok(())
}
