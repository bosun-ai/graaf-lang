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

const BUILD: &str = r#"Schema {
    name: "Release"
    Container: Record { image: "String", command: "String" } with { positional: "image" }
    Query: Record { statement: "String" } with { positional: "statement" }
}"#;

#[test]
fn a_file_and_a_derive_read_the_same_argument_as_a_named_field() {
    let schema = graaf::Schema::from_str_at("build.schema.graaf", BUILD).unwrap();
    let text =
        r#"Release { entry: a a: Container("rust") { command: "test" } b: Query("select 1") }"#;
    let named = text
        .replace(r#"("rust") {"#, r#"{ image: "rust","#)
        .replace(r#"Query("select 1")"#, r#"Query { statement: "select 1" }"#);
    let native = graaf::from_str::<Release>(text).unwrap();
    let Action::Container { source, command } = &native.graph().steps[0].kind else {
        panic!()
    };
    let json = serde_json::to_string(&schema).unwrap();
    let written = schema.to_string();
    assert!(
        written.contains(r#"with { positional: "image" }"#),
        "{written}"
    );
    for loaded in [
        schema,
        graaf::Schema::from_json_at("build.json", &json).unwrap(),
        graaf::Schema::from_str_at("copy.graaf", &written).unwrap(),
    ] {
        let (graph, spans) = loaded.parse_with_spans("job.graaf", text).unwrap();
        let other = loaded.parse("named.graaf", &named).unwrap();
        assert_eq!(graph.nodes(), other.nodes());
        assert_eq!(graph.nodes()[0].payload.get("image").unwrap(), source);
        assert_eq!(graph.nodes()[0].payload.get("command").unwrap(), command);
        let at = &spans["nodes[0].kind.Container.image"];
        assert_eq!(&text[at.clone()], r#""rust""#);
        let printed = other.to_string();
        assert!(
            printed.contains(r#"Container("rust") { command: "test" }"#),
            "{printed}"
        );
        assert!(printed.contains("Query(\"select 1\")\n"), "{printed}");
        assert_eq!(loaded.format("copy.graaf", &printed).unwrap(), printed);
        assert_eq!(
            graph.nodes(),
            loaded.parse("copy.graaf", &printed).unwrap().nodes()
        );
        let Some(graaf::Expected::Key { path, excluded }) =
            loaded.expected(r#"Release { a: Container("rust") { "#)
        else {
            panic!()
        };
        assert_eq!(path, "nodes[0].kind.Container");
        assert!(excluded.iter().any(|key| key == "image"));
        assert!(!excluded.iter().any(|key| key == "command"));
    }
}

#[test]
fn positional_metadata_does_not_reserve_or_rewrite_a_record_key() {
    for key in ["positional", "image.tag", ""] {
        let declaration = format!(
            r#"Schema {{
            name: "Build"
            Job: Record {{ "{key}": "u16" }} with {{ positional: "{key}" }}
        }}"#
        );
        let schema = graaf::Schema::from_str_at("build.schema.graaf", &declaration).unwrap();
        let graph = schema.parse("build.graaf", "Build { ci: Job(8) }").unwrap();
        assert_eq!(graph.nodes()[0].payload.get(key), Some(&8.into()));
        assert!(graph.to_string().contains("Job(8)"));
        let named = format!(r#"Build {{ ci: Job {{ "{key}": 8 }} }}"#);
        assert_eq!(
            schema.parse("other.graaf", &named).unwrap().nodes(),
            graph.nodes()
        );
    }
}

#[test]
fn the_schema_points_at_an_argument_that_cannot_bind_to_a_field() {
    for shape in ["Unit", r#"Node("String")"#, r#"Record { image: "String" }"#] {
        let text = format!(
            r#"Schema {{ name: "Release" Job: {shape} with {{ positional: "missing" }} }}"#
        );
        let error = graaf::Schema::from_str_at("bad.schema.graaf", &text).unwrap_err();
        assert_eq!(error.document(), std::path::Path::new("bad.schema.graaf"));
        assert_eq!(error.path(), "kinds[0].positional");
        assert_eq!(&text[error.span()], r#""missing""#);
    }
    let data = r#"{"name":"Release","kinds":[{"name":"Job","definition":"Unit","positional":"missing"}],"relations":[]}"#;
    let error = graaf::Schema::from_json_at("bad.json", data).unwrap_err();
    assert_eq!(error.document(), std::path::Path::new("bad.json"));
    assert_eq!(error.path(), "kinds[0].positional");
    assert_eq!(&data[error.span()], r#""missing""#);
}

#[test]
fn the_argument_and_the_named_field_share_type_and_duplicate_checks() {
    let schema = graaf::Schema::from_str_at("build.schema.graaf", BUILD).unwrap();
    for (record, token) in [
        (r#"Container(8) { command: "run" }"#, "8"),
        (
            r#"Container("go") { image: "rust", command: "run" }"#,
            "image",
        ),
        (r#"Container { image: 8, command: "run" }"#, "8"),
    ] {
        let source = format!("Release {{ entry: ci ci: {record} }}");
        let err = schema.parse("build.graaf", &source).unwrap_err();
        assert_eq!(err.document(), std::path::Path::new("build.graaf"));
        assert_eq!(err.path(), "nodes[0].kind.Container.image");
        assert_eq!(&source[err.span()], token);
        assert!(graaf::from_str::<Release>(&source).is_err());
    }
    let missing = r#"Release { entry: ci ci: Container { command: "run" } }"#;
    let err = schema.parse("build.graaf", missing).unwrap_err();
    assert_eq!(err.path(), "nodes[0].kind.Container.image");
    // As with other missing fields, point to the kind that requires it.
    assert_eq!(&missing[err.span()], "Container");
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
