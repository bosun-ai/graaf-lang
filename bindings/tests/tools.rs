#![cfg(feature = "catalog")]

use graaf_packages::GRAPHS;
use serde_json::{Value, json};

const DAG: &str = include_str!("../fixtures/publish.graaf");
const FILE: &str = "docs/release.graaf";

fn request(schema: &str, op: &str, data: Value) -> Value {
    let mut body = data;
    body["op"] = json!(op);
    body["schema"] = json!(schema);
    body["document"] = json!(FILE);
    serde_json::from_str(&GRAPHS.call(&body.to_string())).unwrap()
}

fn run(schema: &str, op: &str, data: Value) -> Value {
    let mut result = request(schema, op, data);
    assert!(result.get("ok").is_some(), "{op} failed: {result}");
    result["ok"].take()
}

fn graph() -> Value {
    run("Dag", "parse", json!({"source": DAG}))
}

#[test]
fn the_host_exposes_its_schema_and_rechecks_values_from_the_caller() {
    let schema = run("Dag", "json_schema", json!({}));
    assert_eq!(schema["x-graaf"]["rules"]["acyclic"], true);
    assert!(schema["properties"]["nodes"].is_object());
    let edges = run(
        "Dag",
        "suggest_edges",
        json!({"args":{"source_kind":"Data"}}),
    );
    assert_eq!(edges[2]["name"], "fallback");
    let mut data = graph();
    assert_eq!(run("Dag", "check", json!({"graph":data})), data);
    data["edges"][1]["from"] = json!("lost");
    let error = request("Dag", "check", json!({"graph":data}));
    assert_eq!(error["error"]["path"], "edges[1].from");
    assert_eq!(error["error"]["document"], FILE);
}

#[test]
fn editing_a_revision_preserves_comments_and_maps_the_actual_bytes() {
    let source = format!("// 🚀\r\n{DAG}");
    let doc = run("Dag", "parse_with_spans", json!({"source":source}));
    assert_eq!(doc["graph"], graph());
    assert_eq!(doc["has_comments"], true);
    let at = source.find("review.pass").unwrap();
    assert_eq!(doc["locations"]["nodes[1].requires"], json!([at, at + 11]));
    let changes = json!([
        {"op":"rename", "from":"review", "to":"audit"},
        {"op":"set", "path":["nodes",1,"label"], "value":"Ship"}
    ]);
    let result = run(
        "Dag",
        "edit",
        json!({"source":source, "args":{"edits":changes}}),
    );
    assert_eq!(
        result,
        source.replace("review", "audit").replace("Publish", "Ship")
    );
    let mut target = graph();
    target["nodes"][1]["label"] = json!("Send");
    let preview = run("Dag", "preview", json!({"source":source, "graph":target}));
    assert_eq!(preview["is_rewrite"], false);
    assert_eq!(preview["source"], source.replace("Publish", "Send"));
    let broken = request(
        "Dag",
        "edit",
        json!({"source":source,"args":{"edits":[{"op":"disconnect","index":14}]}}),
    );
    assert_eq!(broken["error"]["document"], FILE);
    assert_eq!(broken["error"]["path"], "edges[14]");
    assert!(broken.get("ok").is_none());
}

#[test]
fn an_edit_returns_the_entire_checked_revision_in_one_reply() {
    let source = format!("// café 🚀\r\n{DAG}");
    let edits = json!([{"op":"rename", "from":"review", "to":"inspect_longer"}]);
    let input = json!({"source": source, "args":{"edits": edits}});
    let next = run("Dag", "apply", input.clone());
    let text = source.replace("review", "inspect_longer");
    assert_eq!(next["source"], text);
    assert_eq!(run("Dag", "edit", input), text);
    let parsed = run("Dag", "parse_with_spans", json!({"source":text}));
    assert_eq!(next["located"], parsed);
    let unchanged = run("Dag", "apply", json!({"source":text, "args":{"edits":[]}}));
    assert_eq!(unchanged, next);

    let invalid = json!({"source": source, "args":{"edits":[
        {"op":"rename","from":"review","to":"valid"},
        {"op":"disconnect","index":14}
    ]}});
    let failure = request("Dag", "apply", invalid.clone());
    assert_eq!(failure, request("Dag", "edit", invalid));
    assert_eq!(failure["error"]["document"], FILE);
    assert_eq!(failure["error"]["path"], "edges[14]");
    assert!(failure.get("ok").is_none());
}

#[test]
fn analysis_keeps_parallel_edge_positions_and_can_select_one_occurrence() {
    let network = run(
        "Multigraph",
        "parse",
        json!({"source":include_str!("../fixtures/network.graaf")}),
    );
    let query = |op, args| run("Multigraph", op, json!({"graph":network, "args":args}));
    assert_eq!(
        query("successors", json!({"source_id":"app"})),
        json!([{"node":"parse","edge":0},{"node":"parse","edge":1}])
    );
    assert_eq!(
        query(
            "shortest_path",
            json!({"start":"app","target":"parse","selection":[1]})
        ),
        json!({"nodes":["app","parse"],"edges":[1]})
    );
    assert_eq!(
        query("cycle", json!({})),
        json!({"nodes":["parse","parse"],"edges":[2]})
    );
    assert_eq!(
        query("topological_order", json!({}))["cycle"]["edges"],
        json!([2])
    );
    assert!(query("shortest_path", json!({"start":"unused","target":"app"})).is_null());
    let result = request(
        "Multigraph",
        "cycle",
        json!({"graph":network, "args":{"selection":[3]}}),
    );
    assert_eq!(result["error"]["path"], "selection[0]");
}

#[test]
fn a_proof_carries_evidence_and_a_changed_policy_can_show_a_counterexample() {
    let data = graph();
    let run_on = |op, args| run("Dag", op, json!({"graph":data,"args":args}));
    let tree = run_on("reachability_from", json!({"root":"review"}));
    assert_eq!(
        run_on("verify_reachability", json!({"root":"review","tree":tree})),
        true
    );
    assert_eq!(
        run_on(
            "verify_reachability",
            json!({"root":"review","tree":{"tree_edges":[0,0]}})
        ),
        false
    );
    let claim = json!({"kind":"arrival","at":"publish","requires":"review.pass"});
    let verdict = run_on("prove", json!({"claim":claim}));
    assert_eq!(verdict["status"], "proven");
    assert_eq!(verdict["evidence"]["kind"], "arrival");
    assert_eq!(verdict["evidence"]["trace"]["outcomes"], json!(["pass"]));
    let filtered = run_on("prove", json!({"claim":claim,"selection":[0]}));
    assert_eq!(filtered["status"], "unsupported");
    let mut after = graph();
    after["nodes"][1]
        .as_object_mut()
        .unwrap()
        .remove("requires");
    after["edges"][0]["on"] = json!("fail");
    let report = run_on("compare", json!({"after":after,"claims":[claim]}));
    assert_eq!(report["changes"][0]["change"], "node");
    assert_eq!(report["policies"][0]["before"]["status"], "proven");
    assert_eq!(report["policies"][0]["after"]["status"], "counterexample");
    assert_eq!(report["policies"][0]["after"]["edges"], json!([0]));
}

#[test]
fn malformed_arguments_and_bad_edits_keep_their_document_and_field() {
    let error =
        |op, args| request("Dag", op, json!({"graph":graph(),"args":args}))["error"].clone();
    assert_eq!(
        error("shortest_path", json!({"start":"a","target":8}))["path"],
        "target"
    );
    assert_eq!(
        error("prove", json!({"claim":{"kind":"typo"}}))["document"],
        FILE
    );
    let mut after = graph();
    after["edges"][1]["to"] = json!("missing");
    assert_eq!(
        error("compare", json!({"after":after}))["path"],
        "after.edges[1].to"
    );
    let failure = request(
        "Dag",
        "parse_with_spans",
        json!({"source":DAG.replace("-> explain","-> unknown")}),
    );
    assert_eq!(failure["error"]["document"], FILE);
    assert_eq!(failure["error"]["path"], "edges[1].to");
    assert!(failure["error"]["span"].is_array());
}

#[test]
fn an_editor_can_locate_and_print_individual_parts_of_the_document() {
    let source = format!("// café\r\n{DAG}");
    let doc = run("Dag", "parse_with_spans", json!({"source":source}));
    let slice = |span: &Value| {
        let [start, end]: [usize; 2] = serde_json::from_value(span.clone()).unwrap();
        &source[start..end]
    };
    assert_eq!(slice(&doc["comments"][0]).trim_end(), "// café");
    assert_eq!(slice(&doc["arrows"][1]), "-fail->");
    assert!(slice(&doc["body"]).starts_with("\n    entry"));
    let label = source.find("\"Publish\"").unwrap();
    let at = run(
        "Dag",
        "syntax_at",
        json!({"source":source,"args":{"index":label}}),
    );
    assert_eq!(slice(&at["key"]), "label");
    assert!(at["declaration"].is_null());
    let data = &doc["graph"];
    let show = |op, args| run("Dag", op, json!({"args":args}));
    assert_eq!(
        show("node_text", json!({"node":data["nodes"][0]})),
        "review: Node"
    );
    assert_eq!(
        show("edge_text", json!({"edge":data["edges"][1]})),
        "review -fail-> explain"
    );
    assert_eq!(show("data_text", json!({"value":"ship"})), "\"ship\"");
    assert_eq!(show("data_text", json!({"value":null})), "null");
    assert_eq!(show("is_identifier", json!({"name":"ship-2"})), true);
    assert_eq!(show("is_identifier", json!({"name":"2ship"})), false);
    assert_eq!(
        show("requirement_parts", json!({"reference":"review.pass"})),
        json!({"node":"review","outcome":"pass"})
    );
    assert_eq!(show("supports_dot", json!({"kind":"pass"})), true);
    assert_eq!(
        run(
            "Multigraph",
            "supports_dot",
            json!({"args":{"kind":"link"}})
        ),
        false
    );
    assert_eq!(
        request("Graph", "supports_dot", json!({"args":{"kind":"typo"}}))["error"]["path"],
        "kind"
    );
}

#[test]
fn a_batch_can_change_topology_without_leaving_a_dangling_edge() {
    let source = "Graph { entry: a a: Node b: Node a -> b }";
    let apply = |text, edits| {
        run(
            "Graph",
            "edit",
            json!({"source":text, "args":{"edits":edits}}),
        )
    };
    let read = |text| run("Graph", "parse", json!({"source":text}));
    let split = apply(
        json!(source),
        json!([{
            "op":"insert_between", "index":0, "node":{"id":"m","kind":"Node"},
            "left":{"from":"a","to":"m"},"right":{"from":"m","to":"b"}
        }]),
    );
    assert_eq!(
        read(split.clone())["edges"],
        json!([{"from":"a","to":"m"},{"from":"m","to":"b"}])
    );
    let changed = apply(
        split,
        json!([
            {"op":"replace_edge","index":0,"edge":{"from":"a","to":"b"}},
            {"op":"disconnect","index":1},
            {"op":"remove","id":"m"}
        ]),
    );
    assert_eq!(read(changed.clone()), read(json!(source)));
    let extended = apply(
        changed,
        json!([
            {"op":"insert","node":{"id":"c","kind":"Node"}},
            {"op":"connect","edge":{"from":"b","to":"c"}}
        ]),
    );
    assert_eq!(read(extended)["edges"][1]["to"], "c");
    let invalid = request(
        "Graph",
        "edit",
        json!({"source":source,"args":{"edits":[
            {"op":"rename","from":"a","to":"start"}, {"op":"remove","id":"b"}
        ]}}),
    );
    assert!(invalid.get("ok").is_none());
    assert_eq!(invalid["error"]["document"], FILE);
    assert_eq!(invalid["error"]["path"], "edges[0].to");
}

#[test]
fn explicit_renames_and_host_identities_are_distinct_from_replacing_a_node() {
    let read = |id| {
        run(
            "Graph",
            "parse",
            json!({"source":format!("Graph {{ entry: {id} {id}: Node with {{ meta: {{ key: \"fixed\" }} }} }}")}),
        )
    };
    let before = read("draft");
    let after = read("final");
    let report = run(
        "Graph",
        "compare",
        json!({"graph":before,"args":{"after":after,"renames":[{"from":"draft","to":"final"}]}}),
    );
    assert_eq!(
        report["changes"][0],
        json!({"change":"rename","from":"draft","to":"final"})
    );
    let changes = |identity| {
        run(
            "Graph",
            "compare_by",
            json!({"graph":before,"args":{"after":after,"identity":identity}}),
        )
    };
    assert_eq!(changes("/meta/key")["is_empty"], true);
    assert_eq!(changes("/id")["is_empty"], false);
}

#[cfg(feature = "generate")]
#[test]
fn the_rust_public_api_places_methods_on_the_same_owners_in_every_package() {
    let contract = GRAPHS.contract();
    let definitions = &contract["$defs"];
    assert_eq!(definitions["Link"]["required"], json!(["node", "edge"]));
    assert!(definitions["Connection_Relation"]["properties"]["from"].is_object());
    assert!(definitions["Expected"]["oneOf"].is_array());
    assert!(definitions["Comparison"]["properties"]["changes"].is_object());
    let file_methods = contract["schema_methods"].as_array().unwrap();
    for method in file_methods {
        let name = method["name"]
            .as_str()
            .unwrap()
            .strip_prefix("schema_")
            .unwrap();
        assert_eq!(method["rust"], format!("Schema::{name}"));
    }
    for schema in contract["graphs"].as_array().unwrap() {
        let ops = schema["operations"].as_array().unwrap();
        let rust = |name| {
            ops.iter().find(|op| op["name"] == name).unwrap()["rust"]
                .as_str()
                .unwrap()
        };
        assert_eq!(rust("parse"), "graaf::from_str");
        assert_eq!(rust("format"), "graaf::to_string");
        assert_eq!(rust("suggest_edges"), "SchemaInfo::suggest_edges");
        assert_eq!(rust("accepts_source"), "EdgeVariant::accepts_source");
        assert_eq!(rust("accepts_target"), "EdgeVariant::accepts_target");
        assert_eq!(rust("edge_spans"), "Path::edge_spans");
        assert_eq!(rust("reachability_from"), "Checked::reachability_from");
        assert_eq!(rust("shortest_path"), "Analysis::shortest_path");
        assert_eq!(rust("prove"), "Analysis::prove");
        assert_eq!(rust("edit"), "Document::edit");
        assert_eq!(rust("apply"), "Edit::apply");
        assert_eq!(rust("compare"), "diff::compare");
        assert_eq!(rust("compare_by"), "diff::compare_by");
        let paths: std::collections::BTreeSet<_> =
            ops.iter().map(|op| op["rust"].as_str().unwrap()).collect();
        assert_eq!(paths.len(), ops.len());
    }
}

#[test]
fn literal_path_parts_and_required_results_keep_their_rust_meaning() {
    let append = |segment: Value| {
        run(
            "Graph",
            "push",
            json!({"args":{"segment":segment,"path":"nodes[1]"}}),
        )
    };
    assert_eq!(append(json!("a.b")), r#"nodes[1]["a.b"]"#);
    assert_eq!(append(json!(2)), "nodes[1][2]");
    let ends = |segment: &str| {
        run(
            "Graph",
            "ends",
            json!({"args":{"segment":segment,"path":"nodes[1].kind"}}),
        )
    };
    assert_eq!(ends("kind"), true);
    assert_eq!(ends("ind"), false);
    assert_eq!(
        run(
            "Graph",
            "requirements",
            json!({"args":{"value":"review.pass"}})
        ),
        "review.pass"
    );
    let err = request("Graph", "requirements", json!({"args":{"value":"review."}}));
    assert_eq!(err["error"]["document"], FILE);
    assert_eq!(err["error"]["path"], "requires");
}

#[test]
fn outgoing_links_keep_the_target_position_separate_from_the_arrow_index() {
    let links = |position| {
        run(
            "Dag",
            "links_from",
            json!({
                "graph":graph(), "args":{"position":position}
            }),
        )
    };
    assert_eq!(links(0), json!([{"node":1,"edge":0},{"node":2,"edge":1}]));
    assert_eq!(links(1), json!([]));
    assert_eq!(links(9), json!([]));
}

#[test]
fn formatting_returns_the_graph_and_ranges_of_the_new_revision() {
    let source = "// 🚀\nDag{ entry:a  a:Node b:Data(\"//\") a->b }";
    let next = run("Dag", "format_document", json!({"source": source}));
    let text = next["source"].as_str().unwrap();
    assert!(text.starts_with("// 🚀\nDag {\n    entry: a"));
    assert!(text.contains("\n    a -> b\n"));
    let located = &next["located"];
    assert_eq!(
        located["graph"],
        run("Dag", "parse", json!({"source":source}))
    );
    let [start, end]: [usize; 2] =
        serde_json::from_value(located["locations"]["edges[0].to"].clone()).unwrap();
    assert_eq!(&text[start..end], "b");
    assert_eq!(run("Dag", "format_document", json!({"source":text})), next);
    let error = request(
        "Dag",
        "format_document",
        json!({"source":source.replace("->b", "->gone")}),
    );
    assert_eq!(error["error"]["document"], FILE);
    assert_eq!(error["error"]["path"], "edges[0].to");
}
