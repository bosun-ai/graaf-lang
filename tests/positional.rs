use graaf::{Edge, EdgeKind, GraphSchema, Node, NodeKind, Requirement};
use serde::{Deserialize, Serialize};

#[derive(Debug, Eq, PartialEq, Deserialize, Serialize, GraphSchema)]
struct Release {
    #[graaf(entry)]
    start: String,
    #[graaf(nodes)]
    steps: Vec<Step>,
    #[graaf(edges)]
    edges: Vec<Route>,
}

#[derive(Debug, Eq, PartialEq, Deserialize, Serialize, Node)]
struct Step {
    #[graaf(id)]
    id: String,
    #[graaf(kind)]
    kind: Action,
    #[graaf(requires)]
    #[serde(default, rename = "needs", skip_serializing_if = "Option::is_none")]
    requirement: Option<Requirement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    label: Option<String>,
}

#[derive(Debug, Eq, PartialEq, Deserialize, Serialize, NodeKind)]
enum Action {
    Check,
    Container {
        #[graaf(positional)]
        #[serde(rename = "image", alias = "tag")]
        source: String,
        command: String,
    },
    Query(#[graaf(record)] Sql),
    Run(String),
}

#[derive(Debug, Eq, PartialEq, Deserialize, Serialize, Edge)]
struct Route {
    #[graaf(from)]
    from: String,
    #[graaf(to)]
    to: String,
    #[graaf(kind)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    on: Option<Outcome>,
}

#[derive(Debug, Eq, PartialEq, Deserialize, Serialize, EdgeKind)]
enum Outcome {
    #[graaf(outcome, default)]
    #[serde(rename = "approved")]
    Pass,
    #[graaf(outcome)]
    Fail,
    #[graaf(route)]
    Limit,
}
#[derive(Debug, Eq, PartialEq, Deserialize, Serialize, graaf::Record)]
struct Sql {
    #[graaf(positional)]
    statement: String,
}
#[test]
fn records_accept_one_argument_and_keep_metadata_separate() {
    let text = r#"Release { entry: a a: Container("rust") { command: "test" } with { label: "CI" } b: Query("select 1") a -> b }"#;
    let graph = graaf::from_str::<Release>(text).unwrap().into_inner();
    let named = text.replace(r#"("rust") {"#, r#"{ image: "rust","#);
    assert_eq!(
        graph,
        graaf::from_str::<Release>(&named).unwrap().into_inner()
    );
    let printed = graaf::to_string(&graph).unwrap();
    assert!(printed.contains(r#"Container("rust") {"#));
    assert!(printed.contains(r#"Query("select 1")"#));
    assert_eq!(
        graph,
        graaf::from_str::<Release>(&printed).unwrap().into_inner()
    );
    for bad in ["image: 1,", "tag: 1,"] {
        assert!(
            graaf::from_str::<Release>(&text.replace("command:", &format!("{bad} command:")))
                .is_err()
        );
    }
}

#[test]
#[cfg(feature = "edit")]
fn settings_and_arguments_have_independent_source_ranges() {
    use graaf::Segment::{Field, Index};
    let source = r#"Release { entry: a a: Container("rust") { // keep
 command: "test" } }"#;
    let doc = graaf::Document::<Release>::parse("build.graaf", source).unwrap();
    let mut edit = doc.edit();
    for (key, value) in [("image", "alpine"), ("command", "run")] {
        edit.set(
            &[
                Field("steps"),
                Index(0),
                Field("kind"),
                Field("Container"),
                Field(key),
            ],
            &value,
        )
        .unwrap();
    }
    assert_eq!(
        edit.apply().unwrap().source(),
        source.replace("rust", "alpine").replace("test", "run")
    );
}

#[test]
#[cfg(feature = "edit")]
fn formatting_keeps_the_chosen_field_spelling_and_the_surrounding_metadata() {
    use graaf::Document;
    for (record, expected) in [
        (
            r#"Container( "rust" ){command:"test"}"#,
            r#"Container("rust") { command: "test" }"#,
        ),
        (
            r#"Container{image:"rust",command:"test"}"#,
            r#"Container { image: "rust", command: "test" }"#,
        ),
        (
            r#"Container{tag:"rust",command:"test"}"#,
            r#"Container { tag: "rust", command: "test" }"#,
        ),
    ] {
        let source = format!(
            "Release{{entry:review review:Check\n// test in this image\nci:{record} requires review.pass with {{label:\"CI\"}} // keep\nreview->ci}}"
        );
        let doc = Document::<Release>::parse("build.graaf", &source).unwrap();
        let next = doc.format().unwrap();
        assert_eq!(doc.checked().graph(), next.checked().graph());
        assert_eq!(next.source(), next.format().unwrap().source());
        assert!(next.source().contains(&format!(
            "// test in this image\n    ci: {expected} requires review.pass with {{ label: \"CI\" }} // keep"
        )), "{}", next.source());
        let key = if record.contains("tag:") {
            "tag"
        } else {
            "image"
        };
        let image = next.locations()[&format!("steps[1].kind.Container.{key}")].clone();
        assert_eq!(&next.source()[image], r#""rust""#);
    }
}
