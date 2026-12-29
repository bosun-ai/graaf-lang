#![cfg(feature = "edit")]
#[path = "../examples/release/schema.rs"]
mod schema;
use graaf::{
    Document,
    Segment::{Field, Index},
};
use schema::{Action, Outcome, Release, Route, Step};

const SOURCE: &str = "// keep 🍊\r\nRelease {\r\n    entry: a\r\n    a: Check\r\n    b: Run(\"b\")\r\n    c: Check requires b.pass\r\n    a -> b -> c // preserve\r\n}\r\n";

fn route(from: &str, to: &str) -> Route {
    Route {
        from: from.into(),
        to: to.into(),
        on: None,
    }
}

#[test]
fn shared_tokens_are_renamed_once_without_touching_literals_or_line_endings() {
    let doc = Document::<Release>::parse("release.graaf", SOURCE).unwrap();
    let mut edits = doc.edit();
    edits.rename("b", "review").unwrap();
    let next = edits.apply().unwrap();
    let expected = SOURCE
        .replace("b: Run", "review: Run")
        .replace("b.pass", "review.pass")
        .replace("-> b ->", "-> review ->");
    assert_eq!(next.source(), expected);
    assert_eq!(doc.source(), SOURCE);
    let mut edits = next.edit();
    edits.rename("a", "entry").unwrap();
    assert!(
        edits
            .apply()
            .unwrap()
            .source()
            .contains("entry: entry\r\n    node entry: Check")
    );
}

#[test]
fn schema_names_with_path_syntax_are_literal_during_renames_and_edge_edits() {
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Deserialize, Serialize, graaf::GraphSchema)]
    struct Flow {
        #[graaf(entry)]
        #[serde(rename = "entry.id")]
        entry: String,
        #[graaf(nodes)]
        #[serde(rename = "all.nodes")]
        nodes: Vec<Vertex>,
        #[graaf(edges)]
        #[serde(rename = "all[links]")]
        links: Vec<Link>,
    }
    #[derive(Debug, Deserialize, Serialize, graaf::Node)]
    struct Vertex {
        #[graaf(id)]
        #[serde(rename = "node.id")]
        id: String,
        #[graaf(kind)]
        kind: Action,
        #[graaf(requires)]
        #[serde(rename = "needs[0]", default, skip_serializing_if = "Option::is_none")]
        needs: Option<graaf::Requirement>,
    }
    #[derive(Debug, Deserialize, Serialize, graaf::Edge)]
    struct Link {
        #[graaf(from)]
        #[serde(rename = "node.from")]
        from: String,
        #[graaf(to)]
        #[serde(rename = "node.to")]
        to: String,
        #[graaf(kind)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<Outcome>,
    }

    let text = "Flow { entry: a a: Check b: Check c: Check requires b.pass a -> b -> c // chain\n}";
    let doc = Document::<Flow>::parse("flow.graaf", text).unwrap();
    let mut edit = doc.edit();
    edit.rename("b", "gate").unwrap();
    edit.rename("a", "start").unwrap();
    let next = edit.apply().unwrap();
    assert_eq!(
        next.source(),
        "Flow { entry: start start: Check gate: Check c: Check requires gate.pass start -> gate -> c // chain\n}"
    );
    let preview = doc.preview(next.checked().graph()).unwrap();
    assert!(!preview.is_rewrite());
    assert_eq!(preview.source(), next.source());
    let mut edit = doc.edit();
    edit.replace_edge(
        &doc.edge(0).unwrap(),
        &Link {
            from: "a".into(),
            to: "b".into(),
            on: Some(Outcome::Fail),
        },
    )
    .unwrap();
    assert_eq!(
        edit.apply().unwrap().source(),
        text.replace("a -> b", "a -fail-> b")
    );

    let bad = text.replace("b -> c", "b -> missing");
    let error = graaf::from_str::<Flow>(&bad).unwrap_err();
    assert_eq!(error.path(), r#"["all[links]"][1]["node.to"]"#);
    assert_eq!(&bad[error.span()], "missing");
}

#[test]
fn a_host_can_update_additional_references_in_one_change() {
    let doc = Document::<Release>::parse("release.graaf", SOURCE).unwrap();
    let mut edits = doc.edit();
    edits.rename("b", "go").unwrap();
    edits
        .set(
            &[Field("steps"), Index(1), Field("kind"), Field("Run")],
            &"see go",
        )
        .unwrap();
    assert!(
        edits
            .apply()
            .unwrap()
            .source()
            .contains("go: Run(\"see go\")")
    );
}

#[test]
fn a_parallel_edge_is_addressed_only_in_its_original_revision() {
    let doc = Document::<Release>::parse(
        "graph.graaf",
        "Release { entry: a a: Check b: Check a -> b a -> b }",
    )
    .unwrap();
    let second = doc.edge(1).unwrap();
    let mut edits = doc.edit();
    edits
        .replace_edge(
            &second,
            &Route {
                on: Some(Outcome::Fail),
                ..route("a", "b")
            },
        )
        .unwrap();
    let next = edits.apply().unwrap();
    assert!(next.source().ends_with("a -> b a -fail-> b }"));
    assert!(next.edit().disconnect(&second).is_err());
    let mut edits = next.edit();
    edits.disconnect(&next.edge(0).unwrap()).unwrap();
    assert_eq!(edits.apply().unwrap().checked().graph().edges.len(), 1);
}

#[test]
fn changing_one_endpoint_splits_the_chain_and_leaves_the_other_edge_alone() {
    let doc = Document::<Release>::parse(
        "graph.graaf",
        "Release {entry: a a: Check b: Check c: Check a -> b -> c}",
    )
    .unwrap();
    let mut edit = doc.edit();
    edit.replace_edge(&doc.edge(0).unwrap(), &route("a", "c"))
        .unwrap();
    let next = edit.apply().unwrap();
    assert_eq!(
        next.checked().graph().edges,
        [route("a", "c"), route("b", "c")]
    );
}

#[test]
fn a_stop_can_be_inserted_and_removed_without_losing_a_trailing_comment() {
    let doc = Document::<Release>::parse("release.graaf", SOURCE).unwrap();
    let mut edits = doc.edit();
    let stop = Step {
        id: "d".into(),
        kind: Action::Check,
        requirement: None,
        label: None,
    };
    edits
        .insert_between(
            &doc.edge(0).unwrap(),
            &stop,
            &route("a", "d"),
            &route("d", "b"),
        )
        .unwrap();
    let next = edits.apply().unwrap();
    assert!(next.source().contains("a -> d -> b -> c // preserve\r\n"));
    let mut edits = next.edit();
    edits.disconnect(&next.edge(0).unwrap()).unwrap();
    edits.disconnect(&next.edge(1).unwrap()).unwrap();
    edits.remove("d").unwrap();
    edits.connect(&route("a", "b")).unwrap();
    let updated = edits.apply().unwrap();
    assert_eq!(updated.checked().graph().steps, doc.checked().graph().steps);
    assert!(updated.source().contains("// preserve\r\n"));
}

#[test]
fn invalid_edits_do_not_publish_partial_results() {
    let doc = Document::<Release>::parse("release.graaf", SOURCE).unwrap();
    let mut edits = doc.edit();
    edits.remove("b").unwrap();
    let error = edits.apply().unwrap_err();
    assert!(error.to_string().contains("release.graaf"));
    assert!(error.to_string().contains("edges[0].to"));
    assert_eq!(doc.source(), SOURCE);
    let mut edits = doc.edit();
    edits.connect(&route("a", "c")).unwrap();
    assert!(
        edits
            .apply()
            .unwrap_err()
            .to_string()
            .contains("requires b.pass")
    );
}

#[test]
fn reconciling_a_host_graph_distinguishes_local_edits_and_rewrites() {
    let doc = Document::<Release>::parse("release.graaf", SOURCE).unwrap();
    let mut changed = graaf::from_str::<Release>(SOURCE).unwrap().into_inner();
    changed.steps[1].kind = Action::Run("rename".into());
    let preview = doc.preview(&changed).unwrap();
    assert!(!preview.is_rewrite());
    assert_eq!(preview.source(), SOURCE.replace("\"b\"", "\"rename\""));
    changed.steps.swap(0, 1);
    let rewrite = doc.preview(&changed).unwrap();
    assert!(rewrite.is_rewrite());
    assert!(doc.has_comments());
    assert_eq!(
        graaf::from_str::<Release>(rewrite.source())
            .unwrap()
            .graph(),
        &changed
    );
}

#[test]
fn a_folded_block_stays_until_its_own_text_changes() {
    let folded = "Run(>\"\"\"\n        one\n        two\n\n        three\n        \"\"\")";
    let source =
        format!("Release {{\n    entry: a\n    a: Run(\"a\")\n    b: {folded}\n    a -> b\n}}\n");
    let doc = Document::<Release>::parse("release.graaf", &source).unwrap();
    let mut changed = graaf::from_str::<Release>(&source).unwrap().into_inner();
    changed.steps[0].kind = Action::Run("other".into());
    let preview = doc.preview(&changed).unwrap();
    assert_eq!(preview.source(), source.replace("\"a\"", "\"other\""));
    changed.steps[1].kind = Action::Run("one two\nfour".into());
    let text = doc.preview(&changed).unwrap().source().to_owned();
    assert!(!text.contains(">\"\"\""), "{text}");
    assert_eq!(graaf::from_str::<Release>(&text).unwrap().graph(), &changed);
}

#[test]
fn replacing_a_kind_preserves_comments_between_tokens() {
    let source = "Release { entry: a a: Check b: Check a // reason\n ->  b }";
    let doc = Document::<Release>::parse("graph.graaf", source).unwrap();
    let mut edit = doc.edit();
    edit.replace_edge(
        &doc.edge(0).unwrap(),
        &Route {
            on: Some(Outcome::Fail),
            ..route("a", "b")
        },
    )
    .unwrap();
    assert_eq!(
        edit.apply().unwrap().source(),
        source.replace("->", "-fail->")
    );
}

#[test]
fn consecutive_updates_can_share_the_new_middle_stop() {
    let source = "Release { entry: a a: Check b: Check c: Check d: Check a -> b -> c }";
    let doc = Document::<Release>::parse("graph.graaf", source).unwrap();
    let mut edit = doc.edit();
    edit.replace_edge(&doc.edge(0).unwrap(), &route("a", "d"))
        .unwrap();
    edit.replace_edge(&doc.edge(1).unwrap(), &route("d", "c"))
        .unwrap();
    assert_eq!(
        edit.apply().unwrap().source(),
        source.replace("-> b ->", "-> d ->")
    );
}

#[test]
fn preview_can_rebind_both_sides_of_a_shared_endpoint_without_reprinting_arrows() {
    let source = "Release {entry: a a: Check b: Check c: Check d: Check a // reason\n -> b -fail-> c a -> b}";
    let doc = Document::<Release>::parse("map.graaf", source).unwrap();
    let mut next = graaf::from_str::<Release>(source).unwrap().into_inner();
    next.edges[0].to = "d".into();
    next.edges[1].from = "d".into();
    let edit = doc.preview(&next).unwrap();
    assert!(!edit.is_rewrite());
    assert_eq!(edit.source(), source.replace("-> b -fail", "-> d -fail"));
}

#[test]
fn preview_splits_a_chain_only_where_two_new_endpoints_disagree() {
    let source = "Release {entry: a a: Check b: Check c: Check d: Check a -> b -fail-> c}";
    let doc = Document::<Release>::parse("map.graaf", source).unwrap();
    let mut next = graaf::from_str::<Release>(source).unwrap().into_inner();
    next.edges[1].from = "d".into();
    let edit = doc.preview(&next).unwrap();
    assert!(!edit.is_rewrite());
    assert_eq!(edit.source(), source.replace("b -fail", "b\n    d -fail"));
}

#[test]
fn every_assignment_of_two_connections_in_a_chain_round_trips() {
    let source = "Release {entry: a a: Check b: Check c: Check a -> b -> c}";
    let doc = Document::<Release>::parse("map.graaf", source).unwrap();
    let mut next = graaf::from_str::<Release>(source).unwrap().into_inner();
    let names = ["a", "b", "c"];
    for start in names {
        for left in names {
            for right in names {
                for end in names {
                    next.edges = vec![route(start, left), route(right, end)];
                    let edit = doc.preview(&next).unwrap();
                    assert!(!edit.is_rewrite(), "{:?}", next.edges);
                    assert_eq!(
                        graaf::from_str::<Release>(edit.source()).unwrap().graph(),
                        &next
                    );
                }
            }
        }
    }
}

#[test]
fn the_host_can_keep_a_checked_revision_without_losing_its_source_locations() {
    let source = r#"Release { entry: a a: Run("https://example.org") }"#;
    let doc = Document::<Release>::parse("release.graaf", source).unwrap();
    assert!(!doc.has_comments());
    let mut changed = graaf::from_str::<Release>(source).unwrap().into_inner();
    changed.steps[0].kind = Action::Run("https://example.org/a".into());
    let graaf::Preview::Patch(next) = doc.preview(&changed).unwrap() else {
        panic!("a command edit should preserve the document");
    };
    let (text, checked, locations) = next.into_parts();
    assert_eq!(checked.graph(), &changed);
    assert_eq!(&text[locations["steps[0].id"].clone()], "a");
    assert!(text.contains("https://example.org/a"));
}
