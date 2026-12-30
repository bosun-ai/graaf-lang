use graaf::{Completion, CompletionKind, Edge, GraphSchema, Node, NodeKind, Schema};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(GraphSchema, JsonSchema, Serialize, Deserialize)]
struct Library {
    #[graaf(entry)]
    first: String,
    /// Name on the library card.
    title: String,
    #[graaf(nodes)]
    shelves: Vec<Shelf>,
    #[graaf(edges)]
    links: Vec<Link>,
}

#[derive(Node, JsonSchema, Serialize, Deserialize)]
struct Shelf {
    #[graaf(id)]
    id: String,
    #[graaf(kind)]
    kind: Item,
    location: Option<String>,
}

#[derive(NodeKind, JsonSchema, Serialize, Deserialize)]
enum Item {
    Book {
        #[graaf(positional)]
        #[serde(alias = "book_title")]
        title: String,
        editions: Vec<Edition>,
        labels: BTreeMap<String, Edition>,
        attributes: BTreeMap<String, String>,
    },
    Author(String),
}

#[derive(JsonSchema, Serialize, Deserialize)]
struct Edition {
    /// Printed on recycled paper.
    recycled: bool,
    year: u32,
    #[serde(rename = "print.style")]
    style: Style,
    copy: Option<Box<Edition>>,
}

#[derive(JsonSchema, Serialize, Deserialize)]
enum Style {
    #[serde(rename = "b&w")]
    Plain,
    Color,
}

#[derive(Edge, JsonSchema, Serialize, Deserialize)]
struct Link {
    #[graaf(from)]
    source: String,
    #[graaf(to)]
    target: String,
    signed: bool,
}

fn labels(items: &[Completion]) -> Vec<&str> {
    items.iter().map(|item| item.label.as_str()).collect()
}

fn exported() -> Value {
    graaf_schemars::schema_for::<Library>().into()
}

#[test]
fn nested_fields_follow_the_serialized_type_and_omit_provided_values() {
    let schema = exported();
    let complete = |prefix: &str| graaf::complete::<Library>(prefix, &schema);
    let list = complete(r#"Library { b: Book("Earthsea") { "#);
    assert_eq!(labels(&list), ["attributes", "editions", "labels"]);
    assert_eq!(
        complete(r#"Library { b: Book { book_title: "Earthsea", "#),
        list
    );
    assert_eq!(
        labels(&complete(
            r#"Library { b: Book { labels: { fr: { book_title: "x", "#
        )),
        ["copy", "print.style", "recycled", "year"]
    );
    for prefix in [
        "Library { b: Book { editions: [ { ",
        r#"Library { b: Book { labels: { "fr.ca": { "#,
        "Library { b: Book { editions: [ { copy: { copy: { ",
    ] {
        let list = complete(prefix);
        assert_eq!(
            labels(&list),
            ["copy", "print.style", "recycled", "year"],
            "{prefix}"
        );
        assert_eq!(list[1].insert_text, r#""print.style""#);
        assert_eq!(list[2].kind, CompletionKind::Field);
        assert_eq!(list[3].detail.as_deref(), Some("u32"));
        assert_eq!(list[2].detail.as_deref(), Some("bool"));
        assert_eq!(
            list[2].documentation.as_deref(),
            Some("Printed on recycled paper.")
        );
        let used = complete(&format!("{prefix} recycled: false, "));
        assert_eq!(labels(&used), ["copy", "print.style", "year"]);
        let boolean = complete(&format!("{prefix} recycled: "));
        assert_eq!(labels(&boolean), ["false", "true"]);
        assert_eq!(boolean[0].insert_text, "false");
        let choices = complete(&format!(r#"{prefix} "print.style": "#));
        assert_eq!(labels(&choices), ["b&w", "Color"]);
        assert_eq!(choices[0].insert_text, r#""b&w""#);
        assert_eq!(choices[0].kind, CompletionKind::Value);
    }
    assert_eq!(complete("Library { b: Book { attributes: { "), []);
}

#[test]
fn the_cursor_and_schema_together_distinguish_fields_from_graph_names() {
    let schema = exported();
    let complete = |prefix: &str| graaf::complete::<Library>(prefix, &schema);
    assert_eq!(labels(&complete("Library { ")), ["entry", "title"]);
    assert_eq!(labels(&complete("Library { entry: a ")), ["title"]);
    assert_eq!(complete("Library { title: "), []);
    assert_eq!(labels(&complete("Library { a: ")), ["Book", "Author"]);
    assert_eq!(
        labels(&complete("Library { b: Book {} with { ")),
        ["location"]
    );
    assert_eq!(labels(&complete("Library { a -> b { ")), ["signed"]);
    assert_eq!(
        labels(&complete("Library { a -> b { signed: ")),
        ["false", "true"]
    );
    assert_eq!(complete("Library { b: Book { // waiting"), []);
    assert_eq!(complete("Library { b: Book { title: \"unfinished"), []);
}

#[test]
fn local_reference_cycles_and_unknown_shapes_offer_no_invented_keys() {
    let mut schema = exported();
    for unknown in [
        json!({"$ref":"#/$defs/loop"}),
        json!({"$ref":"https://example.invalid/never-fetch"}),
        json!({"$ref":"#/$defs/missing"}),
    ] {
        schema["$defs"]["loop"] = json!({"allOf":[{"$ref":"#/$defs/loop"}]});
        schema["properties"]["shelves"] = unknown;
        assert_eq!(
            graaf::complete::<Library>("Library { b: Book { ", &schema),
            []
        );
    }
}

#[test]
fn a_loaded_schema_supplies_field_types_and_keeps_endpoint_filters() {
    let schema = Schema::from_str_at(
        "library.graaf",
        include_str!("../bindings/fixtures/library.schema.graaf"),
    )
    .unwrap();
    let list = schema.complete(r#"Library { book: Book { title: "Dune", "#);
    assert_eq!(labels(&list), ["year"]);
    assert_eq!(list[0].detail.as_deref(), Some("u32"));
    assert_eq!(list[0].kind, CompletionKind::Field);
    let graph = r#"Library { a: Author("Ada") b: Book { title: "Notes", year: 1843 } a -owns"#;
    assert_eq!(schema.complete(&format!("{graph}-> ")), []);
    let prefix = format!("{graph} {{ since: 1843 }}-> ");
    let targets = schema.complete(&prefix);
    assert_eq!(labels(&targets), ["b"]);
    schema
        .parse(
            "shelves.graaf",
            &format!("{prefix}{} }}", targets[0].insert_text),
        )
        .unwrap();
    assert_eq!(labels(&schema.complete(&format!("{graph} {{ "))), ["since"]);
    assert_eq!(schema.complete("Library { b: Book { // still typing"), []);
    let schema = Schema::from_str_at(
        "map.graaf",
        r#"Schema { name: "Map" Town: Record { "on.sale": "bool" } }"#,
    )
    .unwrap();
    let items = schema.complete("Map { a: Town { ");
    assert_eq!(items[0].insert_text, r#""on.sale""#);
    assert_eq!(
        labels(&schema.complete(r#"Map { a: Town { "on.sale": "#)),
        ["false", "true"]
    );
}

#[path = "../examples/fields/schema.rs"]
mod calibration;

#[test]
fn a_declaration_suggests_type_names_without_string_delimiters() {
    use calibration::Calibration;
    let schema = graaf_schemars::schema_for::<Calibration>();
    let prefix = r#"Calibration { name: "test" limits { width: "#;
    let items = graaf::complete::<Calibration>(prefix, schema.as_value());
    assert_eq!(labels(&items), ["Pixels", "Frames"]);
    for item in items {
        assert_eq!(item.insert_text, item.label);
        graaf::from_str::<Calibration>(&format!("{prefix}{} }} }}", item.insert_text)).unwrap();
    }
}
