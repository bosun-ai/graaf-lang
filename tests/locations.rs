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
fn path_keys_with_delimiters_and_control_characters_round_trip_as_literals() {
    let key = "a.b[0]\"\\\r\n\t\u{08}\u{0c}\u{1}🚢";
    let quoted = serde_json::to_string(key).unwrap();
    let text = format!("Catalog {{ item: Record {{ {quoted}: 123 }} }}");
    let (_, spans) = graaf::from_str_with_spans::<Catalog>(&text).unwrap();
    let path = format!("nodes[0].kind.Record[{quoted}]");
    assert_eq!(&text[spans[&path].clone()], "123");
}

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

#[cfg(feature = "edit")]
#[test]
fn a_host_can_rekey_a_record_without_reformatting_its_contents() {
    let source = concat!(
        "Catalog {\r\n    a: Record { positions: { ",
        "\"a\" // keep this key quoted\r\n       : { x: 1, y: 2 } }, ",
        "aliases: { a: 42 }, note: \"a\" }\r\n}\r\n"
    );
    let doc = graaf::Document::<Catalog>::parse("locations.graaf", source).unwrap();
    let mut next = graaf::from_str::<Catalog>(source).unwrap().into_inner();
    next.nodes[0].id = "moved".to_owned();
    let Kind::Record(data) = &mut next.nodes[0].kind;
    for name in ["positions", "aliases"] {
        let map = data[name].as_object_mut().unwrap();
        let value = map.remove("a").unwrap();
        map.insert("moved".into(), value);
    }
    let edit = doc.preview(&next).unwrap();
    assert!(!edit.is_rewrite());
    assert_eq!(
        edit.source(),
        source
            .replace("a: ", "moved: ")
            .replace("\"a\" //", "\"moved\" //")
    );
}

#[cfg(feature = "edit")]
#[test]
fn ambiguous_key_changes_need_review() {
    let source = "Catalog { a: Record { x: 1 // x\n y: 1 // y\n } }";
    let doc = graaf::Document::<Catalog>::parse("locations.graaf", source).unwrap();
    let mut next = graaf::from_str::<Catalog>(source).unwrap().into_inner();
    next.nodes[0].kind = Kind::Record(serde_json::json!({"u":1,"v":1}));
    assert!(doc.preview(&next).unwrap().is_rewrite());
}

#[cfg(feature = "edit")]
#[test]
fn a_new_field_uses_the_existing_separator_and_urls_are_ordinary_data() {
    let source = r#"Catalog { a: Record { links: ["https://example.org"] } }"#;
    let doc = graaf::Document::<Catalog>::parse("locations.graaf", source).unwrap();
    let mut next = graaf::from_str::<Catalog>(source).unwrap().into_inner();
    let Kind::Record(data) = &mut next.nodes[0].kind;
    data["id"] = Value::from("first");
    data["links"] = serde_json::json!([]);
    let edit = doc.preview(&next).unwrap();
    assert!(!edit.is_rewrite());
    assert_eq!(
        edit.source(),
        r#"Catalog { a: Record { id: "first" links: [] } }"#
    );
}

#[derive(Deserialize, Debug, graaf::GraphSchema)]
struct Labels {
    #[serde(rename = "labels")]
    _names: std::collections::BTreeMap<ShortName, String>,
    #[graaf(nodes)]
    nodes: Vec<Item>,
    #[graaf(edges)]
    edges: Vec<Link>,
}

#[derive(Debug, Ord, PartialOrd, PartialEq, Eq)]
struct ShortName(String);

impl<'de> Deserialize<'de> for ShortName {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        if value.len() > 5 {
            return Err(serde::de::Error::custom(format_args!(
                "invalid key `{value}`, expected at most five bytes"
            )));
        }
        Ok(Self(value))
    }
}

#[test]
fn rejected_map_keys_point_to_their_authored_spelling() {
    let source = r#"Labels {
    labels: {
        "short": "A"
        "too.long":
            "B"
    }
}"#;
    let err = graaf::from_str::<Labels>(source).unwrap_err();
    assert_eq!(err.path(), r#"labels["too.long"]"#);
    assert_eq!(&source[err.span()], r#""too.long""#);
}

#[derive(Debug, Deserialize, GraphSchema)]
struct Registry {
    #[serde(rename = "storage")]
    _storage: Storage,
    #[graaf(nodes)]
    nodes: Vec<Item>,
    #[graaf(edges)]
    edges: Vec<Link>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "backend", deny_unknown_fields)]
enum Storage {
    Local {
        #[serde(rename = "dir")]
        _dir: String,
    },
}

#[test]
fn a_rejected_field_inside_an_internally_tagged_record_keeps_its_own_location() {
    let source = r#"Registry {
    storage: {
        backend: "Local"
        dir: "/tmp"
        "dir.bad":
            true
    }
}"#;
    let err = graaf::from_str::<Registry>(source).unwrap_err();
    assert_eq!(err.path(), r#"storage["dir.bad"]"#);
    assert_eq!(&source[err.span()], r#""dir.bad""#);
}

#[test]
fn an_object_of_the_wrong_type_keeps_the_line_of_the_value() {
    let source = "Labels {
    labels: {
        ok:
            { key: true }
    }
}";
    let err = graaf::from_str::<Labels>(source).unwrap_err();
    assert_eq!(err.path(), "labels.ok");
    assert_eq!(&source[err.span()], "{ key: true }");
}
