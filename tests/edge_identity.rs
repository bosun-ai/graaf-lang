use graaf::{Checked, Edge, EdgeKind, GraphSchema, Node, NodeKind, Payload};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize, GraphSchema, JsonSchema)]
#[graaf(edge_key = service)]
struct Transit {
    #[graaf(nodes)]
    #[serde(rename = "stops")]
    places: Vec<Place>,
    #[graaf(edges)]
    #[serde(rename = "journeys")]
    paths: Vec<Link>,
}

#[derive(Debug, Deserialize, Serialize, Node, JsonSchema)]
struct Place {
    #[graaf(id)]
    code: String,
    #[graaf(kind)]
    #[serde(flatten)]
    kind: PlaceKind,
}

#[derive(Debug, Deserialize, Serialize, NodeKind, JsonSchema)]
enum PlaceKind {
    /// A stop on a local line.
    #[serde(rename = "local")]
    Station(String),
    Pier(String),
}

#[derive(Debug, Deserialize, Serialize, Edge, JsonSchema)]
struct Link {
    #[graaf(from)]
    source: String,
    #[graaf(to)]
    target: String,
    #[graaf(kind)]
    #[serde(default, rename = "by", skip_serializing_if = "Option::is_none")]
    via: Option<Mode>,
}

#[derive(Debug, Deserialize, Serialize, EdgeKind, JsonSchema)]
enum Mode {
    /// A pedestrian connection.
    #[graaf(default)]
    Walk,
    /// A scheduled service.
    #[serde(rename = "express")]
    #[graaf(from(Station), to(Station))]
    Ride {
        #[schemars(example = "Blue".to_owned())]
        line: String,
        #[serde(default)]
        minutes: u16,
    },
    #[graaf(from(Pier), to(Pier))]
    Ferry,
}

fn service(link: &Link) -> (&'static str, &str) {
    match &link.via {
        Some(Mode::Ride { line, .. }) => ("rail", line),
        Some(Mode::Ferry) => ("ferry", ""),
        Some(Mode::Walk) | None => ("walk", ""),
    }
}

const MAP: &str = r#"Transit {
    a: Station("East")
    b: Station("West")
    a -> b
    a -ride { line: "Blue" }-> b
    a -ride { line: "Red" }-> b
    b -ride { line: "Blue" }-> a
}"#;

#[test]
fn the_schema_owns_a_borrowed_edge_key_with_ordered_endpoints() {
    let graph = graaf::from_str::<Transit>(MAP).unwrap();
    assert_eq!(graph.graph().paths.len(), 4);
    Checked::new(graph.graph()).unwrap();
    for (index, first, duplicate) in [
        (0, "a -> b", "a -walk-> b"),
        (
            1,
            r#"a -ride { line: "Blue" }-> b"#,
            r#"a -ride { line: "Blue" minutes: 5 }-> b"#,
        ),
    ] {
        let source = format!("{}    {duplicate}\n}}", MAP.trim_end_matches('}'));
        let error = graaf::from_str_at::<Transit>("metro.graaf", &source).unwrap_err();
        assert_eq!(error.path(), "journeys[4]");
        assert_eq!(&source[error.span()], duplicate);
        let (path, range) = error.conflict().unwrap();
        assert_eq!(path, format!("journeys[{index}]"));
        assert_eq!(&source[range], first);
        let mut edited = graaf::from_str::<Transit>(MAP).unwrap().into_inner();
        edited.paths.push(
            serde_json::from_value(serde_json::to_value(&edited.paths[index]).unwrap()).unwrap(),
        );
        let violation = Checked::new(&edited).unwrap_err();
        assert_eq!(violation.conflict(), Some(path));
    }
}

#[test]
fn editors_get_descriptions_payloads_examples_and_only_compatible_kinds() {
    let schema = Transit::SCHEMA;
    assert_eq!(schema.rules.edge_key, Some("service"));
    assert_eq!(schema.default_port, Some("walk"));
    assert_eq!(schema.kinds[0].description, Some("A stop on a local line."));
    assert_eq!(schema.kinds[0].payload, Payload::Newtype);
    assert_eq!(schema.ports[1].description, Some("A scheduled service."));
    assert_eq!(
        schema
            .suggest_edges(Some("Station"), Some("Pier"))
            .map(|e| e.name)
            .collect::<Vec<_>>(),
        ["walk"]
    );
    assert_eq!(
        schema
            .suggest_edges(None, Some("Station"))
            .map(|e| e.name)
            .collect::<Vec<_>>(),
        ["walk", "ride"]
    );
    let doc = graaf_schemars::schema_for::<Transit>();
    let json = doc.as_value();
    let extension = &json["x-graaf"];
    assert_eq!(extension["rules"]["edge_key"], "service");
    let payload = |variant: &serde_json::Value| {
        let pointer = variant["payload_schema"]["$ref"]
            .as_str()
            .unwrap()
            .strip_prefix('#')
            .unwrap();
        json.pointer(pointer).unwrap()
    };
    assert_eq!(payload(&extension["kinds"][0])["type"], "string");
    let ride = payload(&extension["ports"][1]);
    assert_eq!(ride["properties"]["line"]["examples"][0], "Blue");
    assert_eq!(ride["properties"]["minutes"]["default"], 0);
}

#[test]
fn hosts_can_report_unresolved_names_without_indexing_the_graph_a_second_time() {
    use graaf::NodeIssue;
    let mut transit = graaf::from_str::<Transit>(MAP).unwrap().into_inner();
    transit.paths[0].target = "unknown-end".into();
    let failure = Checked::new(&transit).unwrap_err();
    assert_eq!(
        failure.node_issue(),
        Some((NodeIssue::MissingTarget, "unknown-end"))
    );
    transit.paths[0].source = "unknown-start".into();
    let failure = Checked::new(&transit).unwrap_err();
    assert_eq!(
        failure.node_issue(),
        Some((NodeIssue::MissingSource, "unknown-start"))
    );
}

#[cfg(feature = "diff")]
#[test]
fn a_service_change_uses_the_schema_key_and_implicit_walk() {
    use graaf::diff::{Change, Edit, compare};
    let old = graaf::from_str::<Transit>(MAP).unwrap();
    let edited = MAP
        .replace("a -> b", "a -walk-> b")
        .replacen("Blue\"", "Blue\", minutes: 7", 1)
        .replace("Red", "Orange");
    let new = graaf::from_str::<Transit>(&edited).unwrap();
    let diff = compare(&old, &new, &[], &[]).unwrap();
    assert!(matches!(
        diff.changes(),
        [
            Change::Edge {
                edit: Edit::Updated {
                    before_index: 1,
                    after_index: 1,
                    ..
                },
                ..
            },
            Change::Edge {
                edit: Edit::Removed { index: 2, .. },
                ..
            },
            Change::Edge {
                edit: Edit::Added { index: 2, .. },
                ..
            }
        ]
    ));
}

#[test]
fn plain_arrows_respect_the_default_destination_even_for_optional_kinds() {
    #[derive(GraphSchema, Deserialize)]
    struct Harbor {
        #[graaf(nodes)]
        stops: Vec<Place>,
        #[graaf(edges)]
        routes: Vec<Crossing>,
    }

    #[derive(Edge, Deserialize)]
    struct Crossing {
        #[graaf(from)]
        from: String,
        #[graaf(to)]
        to: String,
        #[graaf(kind)]
        by: Option<Boat>,
    }

    #[derive(EdgeKind, Deserialize)]
    enum Boat {
        #[graaf(default, to(Pier))]
        Ferry,
    }

    let prefix = r#"Harbor { a: Station("East") b: Pier("West") a -> "#;
    assert!(graaf::from_str::<Harbor>(&format!("{prefix}b }}")).is_ok());
    assert!(graaf::from_str::<Harbor>(&format!("{prefix}a }}")).is_err());
    assert_eq!(
        graaf::expected::<Harbor>(prefix),
        Some(graaf::Expected::EdgeTarget(vec!["b"]))
    );
}
