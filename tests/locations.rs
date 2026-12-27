use graaf::{Edge, GraphSchema, Node, NodeKind};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Deserialize, Serialize, GraphSchema)]
struct Catalog {
    #[graaf(nodes)]
    nodes: Vec<Item>,
    #[graaf(edges)]
    edges: Vec<Link>,
}
#[derive(Debug, Deserialize, Serialize, Node)]
struct Item {
    #[graaf(id)]
    id: String,
    #[graaf(kind)]
    kind: Kind,
}
#[derive(Debug, Deserialize, Serialize, NodeKind)]
enum Kind {
    Record(Value),
}
#[derive(Debug, Deserialize, Serialize, Edge)]
struct Link {
    #[graaf(from)]
    from: String,
    #[graaf(to)]
    to: String,
}
#[cfg(feature = "edit")]
#[test]
fn map_keys_are_literal_edit_targets() {
    use graaf::Segment::{Field, Index, Key};
    let doc = graaf::Document::<Catalog>::parse("locations.graaf", SOURCE).unwrap();
    let mut edits = doc.edit();
    edits
        .set(
            &[
                Field("nodes"),
                Index(0),
                Field("kind"),
                Field("Record"),
                Key("a.b"),
            ],
            &"changed",
        )
        .unwrap();
    let edited = edits.apply().unwrap();
    assert_eq!(edited.source(), SOURCE.replace("literal", "changed"));
}

const SOURCE: &str = r#"Catalog {
    a: Record { "a.b": "literal", a: { b: "nested" }, "labels[0]": 22, labels: [33] }
}"#;

#[test]
fn literal_keys_have_their_own_locations() {
    let (_, spans) = graaf::from_str_with_spans::<Catalog>(SOURCE).unwrap();
    let at = |suffix: &str| {
        spans
            .get(&format!("nodes[0].kind.Record{suffix}"))
            .map(|r| &SOURCE[r.clone()])
    };
    assert_eq!(at(r#"["a.b"]"#), Some("\"literal\""));
    assert_eq!(at(".a.b"), Some("\"nested\""));
    assert_eq!(at(r#"["labels[0]"]"#), Some("22"));
    assert_eq!(at(".labels[0]"), Some("33"));
}
