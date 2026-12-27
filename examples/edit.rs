//! Rename a station without changing a route label or a comment.
use graaf::{Document, Edge, GraphSchema, Node, NodeKind};
use serde::Deserialize;

#[derive(Deserialize, GraphSchema)]
struct Network {
    #[graaf(nodes)]
    stops: Vec<Stop>,
    #[graaf(edges)]
    links: Vec<Link>,
}
#[derive(Deserialize, Node)]
struct Stop {
    #[graaf(id)]
    id: String,
    #[graaf(kind)]
    kind: Kind,
}
#[derive(Deserialize, NodeKind)]
enum Kind {
    Station,
}
#[derive(Deserialize, Edge)]
struct Link {
    #[graaf(from)]
    from: String,
    #[graaf(to)]
    to: String,
}

fn main() -> Result<(), graaf::EditError> {
    let source = "Network {\n    park: Station\n    museum: Station\n    pier: Station\n    park -> museum -> pier // eastbound\n}";
    let map = Document::<Network>::parse("city.graaf", source)?;
    let mut edit = map.edit();
    edit.rename("museum", "gallery")?;
    let updated = edit.apply()?;
    assert_eq!(updated.source(), source.replace("museum", "gallery"));
    println!("{}", updated.source());
    Ok(())
}
