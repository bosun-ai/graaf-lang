#![cfg(feature = "catalog")]

use graaf_packages::GRAPHS;
use serde_json::{Value, json};

const SOURCE: &str = include_str!("../fixtures/publish.graaf");
const FILE: &str = "docs/release.graaf";

fn call(request: &Value) -> Value {
    serde_json::from_str(&GRAPHS.call(&request.to_string())).unwrap()
}

fn parse(source: &str, schema: &str) -> Value {
    call(&json!({"op":"parse","schema":schema,"document":FILE,"source":source}))
}

#[test]
fn every_package_reads_the_same_checked_data_and_prints_it_again() {
    assert_eq!(
        call(&json!({"op":"schemas"}))["ok"],
        json!(["Graph", "Dag"])
    );
    let graph: Value = serde_json::from_str(include_str!("../fixtures/publish.json")).unwrap();
    let result = parse(SOURCE, "Dag");
    assert_eq!(result, json!({"ok":graph}));
    let format =
        |graph: &Value| call(&json!({"op":"format","schema":"Dag","document":FILE,"graph":graph}));
    let printed = format(&graph);
    assert_eq!(parse(printed["ok"].as_str().unwrap(), "Dag"), result);
    let mut broken = graph;
    broken["edges"][1]["to"] = json!("absent");
    let err = format(&broken);
    assert_eq!(err["error"]["document"], FILE);
    assert_eq!(err["error"]["path"], "edges[1].to");
    broken["edges"][1]["to"] = json!(17);
    assert_eq!(format(&broken)["error"]["path"], "edges[1].to");
}

#[test]
fn the_host_selects_the_rules_and_bad_input_never_returns_a_graph() {
    let source = "Graph { entry: a a: Node b: Node a -> a }";
    assert!(parse(source, "Graph").get("ok").is_some());
    assert!(parse(source, "Dag").get("ok").is_none());
    for text in ["a -> a", "a -> b -> a", "a -> b a -> b", "a -> c", ""] {
        let doc = format!("Dag {{ entry: a a: Node b: Node {text} }}");
        let failure = parse(&doc, "Dag");
        assert_eq!(failure["error"]["document"], FILE, "{failure}");
        assert!(failure.get("ok").is_none());
    }
    let failure = parse(
        &SOURCE.replace("-> explain", "-> explain -> publish"),
        "Dag",
    );
    assert_eq!(failure["error"]["path"], "nodes[1].requires", "{failure}");
    assert_eq!(failure["error"]["route"].as_array().unwrap().len(), 2);
    let hint = call(
        &json!({"op":"expected","schema":"Dag","source":"Dag { entry: x x: Node y: Node requires x."}),
    );
    assert_eq!(hint["ok"]["kind"], "outcome");
}

#[test]
fn the_bridge_preserves_known_paths_and_rejects_malformed_requests() {
    let bad_value = call(&json!({"op":"parse","schema":"Graph","document":FILE,"source":42}));
    assert_eq!(bad_value["error"]["document"], FILE);
    assert_eq!(bad_value["error"]["path"], "source");
    for (request, path) in [
        (json!({"op":"parse","schema":"Dag"}), "source"),
        (json!({"op":"format","schema":"Graph"}), "graph"),
        (json!({"op":"execute","schema":"Graph"}), "op"),
        (json!({"op":"parse","source":SOURCE}), "schema"),
    ] {
        let reply = call(&request);
        assert!(reply.get("ok").is_none());
        assert_eq!(reply["error"]["path"], path);
    }
    let malformed: Value = serde_json::from_str(&GRAPHS.call("{")).unwrap();
    assert_eq!(malformed["error"]["path"], "$");
    assert_eq!(malformed["error"]["document"], "<request>");
    let extra: Value = serde_json::from_str(&GRAPHS.call(r#"{"op":"schemas"}{}"#)).unwrap();
    assert!(extra.get("ok").is_none());
}

#[test]
fn only_real_results_can_satisfy_a_requirement() {
    let source = "Graph { entry: a a: Node b: Node requires a.pass a -> b }";
    assert!(parse(source, "Graph").get("ok").is_some());
    for doc in [
        source.replace("a ->", "a.fallback ->"),
        source.replace("a.pass", "a.fallback"),
        source.replace("a ->", "a.fail ->"),
        source.replace("a.pass", "a.typo"),
    ] {
        assert_eq!(parse(&doc, "Graph")["error"]["path"], "nodes[1].requires");
    }
}

#[test]
fn host_metadata_and_json_data_survive_a_round_trip() {
    let source = r#"Graph {
        meta: { title: "Line 4" }
        entry: a
        a: Data(null) with { label: "🚃", meta: { services: [1, 2] } }
        b: Data({ enabled: true, visits: 18446744073709551615 })
        a.fallback -> b { label: "walk", meta: { minutes: 4 } }
    }"#;
    let read = parse(source, "Graph");
    assert_eq!(read["ok"]["nodes"][1]["kind"]["Data"]["visits"], u64::MAX);
    let text = call(&json!({"op":"format","schema":"Graph","graph":read["ok"]}));
    assert_eq!(parse(text["ok"].as_str().unwrap(), "Graph"), read);
    let bad = parse(&source.replace("label:", "lable:"), "Graph");
    assert_eq!(bad["error"]["path"], "nodes[0].lable");
}
