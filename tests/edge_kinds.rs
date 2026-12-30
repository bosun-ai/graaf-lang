#[path = "../examples/codebase/schema.rs"]
mod schema;
use graaf::{Checked, from_str, from_str_at, from_str_with_spans, to_string};
use schema::{Codebase, Relation};
use std::path::Path;
const CODE: &str = include_str!("../examples/codebase/codebase.graaf");

#[test]
fn typed_arrows_keep_order_parallel_edges_and_their_own_payload() {
    let (checked, spans) = from_str_with_spans::<Codebase>(CODE).unwrap();
    let repo = checked.graph();
    assert_eq!(repo.edges.len(), 5);
    assert_eq!(checked.index_bytes(), 4 * (4 + 1) + 8 * 5);
    assert_eq!(repo.edges[1].relation, Relation::Declares { line: 12 });
    assert_eq!(
        &CODE[spans["edges[1].relation.declares.line"].clone()],
        "12"
    );
    assert_eq!(&CODE[spans["edges[4].relation.ref"].clone()], "23");
    assert_eq!(
        checked.outgoing(1).map(|(i, _)| i).collect::<Vec<_>>(),
        [2, 3, 3]
    );
    let printed = to_string(repo).unwrap();
    assert!(
        printed.contains("src -contains-> lib-rs -declares { line: 12 }-> parse"),
        "{printed}"
    );
    assert!(printed.contains("lib-rs -references(23)-> verify"));
    assert_eq!(from_str::<Codebase>(&printed).unwrap().graph(), repo);
    let json = serde_json::to_value(repo).unwrap();
    assert_eq!(json["edges"][4]["relation"]["ref"], 23);
    let data: Codebase = serde_json::from_value(json).unwrap();
    assert_eq!(Checked::new(data).unwrap().graph(), repo);
}

#[test]
fn only_compatible_endpoints_can_enter_a_checked_graph() {
    let mut repo = from_str::<Codebase>(CODE).unwrap().into_inner();
    repo.edges[1].to = "src".into();
    let error = Checked::new(&repo).unwrap_err();
    assert_eq!(error.path, "edges[1].relation");
    assert!(
        error.message.contains("File")
            && error.message.contains("Symbol")
            && error.message.contains("Directory")
    );
    for (old, new, path, token) in [
        ("-> parse", "-> src", "edges[1].relation", "declares"),
        (
            "src -contains",
            "parse -contains",
            "edges[0].relation",
            "contains",
        ),
        (
            "-references(23)",
            "-references(-1)",
            "edges[4].relation.ref",
            "-1",
        ),
        (
            "line: 12",
            "line: -2",
            "edges[1].relation.declares.line",
            "-2",
        ),
        ("-declares", "-creates", "edges[1].relation", "creates"),
    ] {
        let source = CODE.replace(old, new);
        let error = from_str_at::<Codebase>("src/graph.graaf", &source).unwrap_err();
        assert_eq!(error.document(), Path::new("src/graph.graaf"));
        assert_eq!(error.path(), path, "{error}");
        assert_eq!(&source[error.span()], token, "{error}");
        let mapped = from_str_with_spans::<Codebase>(&source).unwrap_err();
        assert_eq!(error.span(), mapped.span());
    }
}

#[test]
fn a_relation_cannot_be_omitted_inherited_or_replaced_in_metadata() {
    for old in [
        "->",
        "-contains(3)->",
        "-contains { extra: 1 }->",
        "-contains >",
        "-contains-> lib-rs { relation: \"contains\" } -contains->",
    ] {
        assert!(
            from_str::<Codebase>(&CODE.replace("-contains->", old)).is_err(),
            "{old}"
        );
    }
    for arrow in ["->", "-declares->", "-declares(12)->", "-declares {}->"] {
        assert!(
            from_str::<Codebase>(&CODE.replace("-declares { line: 12 }->", arrow)).is_err(),
            "{arrow}"
        );
    }
}

#[test]
fn schemas_and_completions_know_the_source_kind_even_mid_chain() {
    let schema = graaf_schemars::schema_for::<Codebase>();
    let kind = &schema.as_value()["x-graaf"]["ports"][1];
    assert_eq!(kind["role"], "relation");
    assert_eq!(kind["from"], serde_json::json!(["File"]));
    assert_eq!(kind["to"], serde_json::json!(["Symbol"]));
    assert_eq!(kind["payload"], "record");
    let prefix = CODE.split("-declares").next().unwrap();
    assert_eq!(
        graaf::expected::<Codebase>(&format!("{prefix}-de")),
        Some(graaf::Expected::EdgeKind(vec!["declares", "references"]))
    );
}

#[test]
fn all_code_relationships_and_endpoint_pairs_agree_with_lean() {
    let source = include_str!("../proofs/relations.txt")
        .lines()
        .next()
        .unwrap();
    let mut cases = source.chars();
    for arrow in [
        "contains",
        "declares { line: 42 }",
        "references(42)",
        "uses { kind: \"type\", site_count: 1 }",
    ] {
        for from in ["Directory", "File", "Symbol"] {
            for to in ["Directory", "File", "Symbol"] {
                let doc = format!(r#"Codebase {{ a -{arrow}-> b a: {from}("x") b: {to}("y") }}"#);
                let result = graaf::from_str::<Codebase>(&doc);
                if let Err(error) = &result {
                    assert_eq!(error.path(), "edges[0].relation", "{doc}: {error}");
                }
                assert_eq!(result.is_ok(), cases.next().unwrap() == '+', "{doc}");
            }
        }
    }
    assert!(cases.next().is_none());
}

#[derive(Debug, PartialEq, serde::Deserialize, serde::Serialize, graaf::GraphSchema)]
struct Rail {
    #[graaf(nodes)]
    nodes: Vec<schema::Entity>,
    #[graaf(edges)]
    edges: Vec<Track>,
}

#[derive(Debug, PartialEq, serde::Deserialize, serde::Serialize, graaf::Edge)]
struct Track {
    #[graaf(from)]
    from: String,
    #[graaf(to)]
    to: String,
    #[graaf(kind)]
    service: Option<Service>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    via: Option<String>,
}

#[derive(Debug, PartialEq, serde::Deserialize, serde::Serialize, graaf::EdgeKind)]
enum Service {
    Express(u16),
    Local { minutes: u16 },
}

#[test]
fn an_optional_field_with_no_default_still_requires_a_kind() {
    let source = r#"Rail {
        requires: Symbol("a")
        b: Symbol("b")
        c: Symbol("c")
        requires -express(13)-> b { via: "x" } -local { minutes: 45 }-> c
    }"#;
    let checked = from_str::<Rail>(source).unwrap();
    let printed = to_string(checked.graph()).unwrap();
    assert_eq!(from_str::<Rail>(&printed).unwrap().graph(), checked.graph());
    let mut broken = checked.into_inner();
    broken.edges[0].service = None;
    assert_eq!(Checked::new(broken).unwrap_err().path, "edges[0].service");
    for invalid in [
        source.replace("} -local", "}-local"),
        source.replace("-express(13)->", "->"),
    ] {
        assert!(from_str::<Rail>(&invalid).is_err(), "{invalid}");
    }
}

#[test]
fn a_new_relationship_cannot_be_mistaken_for_a_dotted_result() {
    for old in [
        CODE.replace(" -contains->", ".contains ->"),
        CODE.replace(" -declares { line: 12 }->", ".declares { line: 12 } ->"),
    ] {
        assert!(from_str::<Codebase>(&old).is_err(), "{old}");
    }
}

#[test]
fn an_unknown_arrow_reports_the_edge_kind_and_a_specific_span() {
    let source = CODE.replace("-declares", "-creates");
    let err = from_str_at::<Codebase>("repo.graaf", &source).unwrap_err();
    assert!(
        err.to_string().contains("unknown edge kind 'creates'"),
        "{err}"
    );
    assert_eq!(err.path(), "edges[1].relation");
    assert_eq!(&source[err.span()], "creates");
}

#[test]
fn the_readme_code_index_uses_the_same_schema_as_the_example() {
    let guide = include_str!("../README.md").replace("\r\n", "\n");
    let source = guide
        .split("```graaf\n")
        .find(|block| block.starts_with("Codebase {"))
        .expect("the guide includes a code index")
        .split_once("```")
        .unwrap()
        .0;
    let index = from_str::<Codebase>(source).unwrap();
    assert_eq!(index.outgoing(1).len(), 2);
    assert_eq!(
        index.graph().edges[1].relation,
        Relation::Declares { line: 12 }
    );
}

#[test]
fn a_chain_suggests_only_destinations_of_its_last_arrow() {
    let (prefix, _) = CODE.split_once("src -contains").unwrap();
    for (tail, ids) in [
        ("src -contains->", vec!["src", "lib-rs"]),
        (
            "src -contains-> lib-rs -declares { line: 12 }-> pa",
            vec!["parse", "verify"],
        ),
        (
            "lib-rs -references(23)-> // next\r\n ",
            vec!["parse", "verify"],
        ),
        ("parse -contains-> ", vec![]),
        ("future -contains-> lib-", vec!["src", "lib-rs"]),
    ] {
        assert_eq!(
            graaf::expected::<Codebase>(&format!("{prefix}{tail}")),
            Some(graaf::Expected::EdgeTarget(ids)),
            "{tail}"
        );
    }
    for tail in [
        "src -> ",
        "src -contains-> // skip",
        "src -unknown-> ",
        "src -contains-> lib-rs ",
    ] {
        assert!(
            !matches!(
                graaf::expected::<Codebase>(&format!("{prefix}{tail}")),
                Some(graaf::Expected::EdgeTarget(_))
            ),
            "{tail}"
        );
    }
}
