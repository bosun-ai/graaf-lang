#![cfg(feature = "cli")]

use serde_json::{Value, json};
use std::process::{Command, Output};

fn graaf(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_graaf"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn the_cli_offers_the_same_types_and_schemas_as_the_packages() {
    let list = graaf(&["schemas"]);
    assert!(list.status.success());
    assert_eq!(
        String::from_utf8(list.stdout)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        graaf_packages::GRAPHS.schemas()
    );
    for name in graaf_packages::GRAPHS.schemas() {
        let schema = graaf(&["schema", name]);
        assert!(schema.status.success());
        let schema: Value = serde_json::from_slice(&schema.stdout).unwrap();
        let reply =
            graaf_packages::GRAPHS.call(&json!({"op":"json_schema","schema":name}).to_string());
        assert_eq!(schema, serde_json::from_str::<Value>(&reply).unwrap()["ok"]);
    }
}

#[test]
fn check_selects_the_type_from_each_file() {
    for input in [
        "fixtures/network.graaf",
        "fixtures/publish.graaf",
        "fixtures/required.graaf",
    ] {
        let output = graaf(&["check", "--json", input]);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(
            serde_json::from_slice::<Value>(&output.stdout).unwrap(),
            json!({"ok":true})
        );
        assert_eq!(output.stderr, b"");
    }
}

fn invalid(name: &str, source: &str) -> (Value, String) {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("graaf-{}-{name}.graaf", std::process::id()));
    std::fs::write(&path, source).unwrap();
    let file = path.to_str().unwrap();
    let plain = graaf(&["check", file]);
    let json = graaf(&["check", file, "--json"]);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(plain.status.code(), Some(1));
    assert_eq!(plain.stdout, b"");
    assert_eq!(json.status.code(), Some(1));
    assert_eq!(json.stderr, b"");
    let mut reply: Value = serde_json::from_slice(&json.stdout).unwrap();
    let error = reply["error"].take();
    assert_eq!(error["document"], file);
    let text = String::from_utf8(plain.stderr).unwrap();
    assert!(text.starts_with(file), "{text}");
    (error, text)
}

fn token<'s>(source: &'s str, range: &Value) -> &'s str {
    let [start, end]: [usize; 2] = serde_json::from_value(range.clone()).unwrap();
    &source[start..end]
}

#[test]
fn the_parser_locates_the_type_after_comments_and_the_byte_order_mark() {
    let source = "\u{feff}// Dag { 🦀 }\r\n  Other {}";
    let (error, text) = invalid("type", source);
    assert_eq!(error["path"], "schema");
    assert_eq!(token(source, &error["span"]), "Other");
    assert!(text.contains(":2:3: schema:"), "{text}");
    let (error, text) = invalid("syntax", "// Dag\n  {");
    assert_eq!(error["path"], "$");
    assert!(text.contains(":2:3: $: expected an identifier"), "{text}");
}

#[test]
fn a_failed_requirement_keeps_the_route_that_bypassed_it() {
    let source = include_str!("../fixtures/publish.graaf")
        .replace("-fail-> explain", "-fail-> explain -> publish");
    let (error, text) = invalid("route", &source);
    assert_eq!(token(&source, &error["span"]), "review.pass");
    let route = error["route"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| token(&source, r))
        .collect::<Vec<_>>();
    assert_eq!(route, ["review -fail-> explain", "explain -> publish"]);
    assert!(
        text.contains(":4:") && text.contains("nodes[1].requires"),
        "{text}"
    );
}

#[test]
fn duplicate_names_point_at_the_repeated_node() {
    let source = "Dag { entry: a a: Node\na: Node }";
    let (error, text) = invalid("duplicate", source);
    assert_eq!(error["path"], "nodes[1].id");
    assert_eq!(token(source, &error["span"]), "a");
    assert!(text.contains(":2:1: nodes[1].id:"), "{text}");
}

#[test]
fn duplicate_edges_point_at_both_occurrences() {
    let source = "Dag { entry: a a: Node b: Node\na -> b\na -> b }";
    let (error, text) = invalid("edges", source);
    assert_eq!(error["path"], "edges[1].to");
    assert_eq!(error["conflict"]["path"], "edges[0].to");
    assert_eq!(error["conflict"]["span"], json!([36, 37]));
    assert_eq!(token(source, &error["conflict"]["span"]), "b");
    assert!(text.contains(":3:6: edges[1].to:"), "{text}");
}

#[test]
fn missing_files_and_invalid_commands_have_a_separate_exit_status() {
    let missing = graaf(&["check", "--json", "missing.graaf"]);
    assert_eq!(missing.status.code(), Some(2));
    let reply: Value = serde_json::from_slice(&missing.stdout).unwrap();
    assert_eq!(reply["error"]["document"], "missing.graaf");
    assert_eq!(reply["error"]["path"], "$");
    assert_eq!(graaf(&["check"]).status.code(), Some(2));
    assert_eq!(graaf(&["schema", "Missing"]).status.code(), Some(1));
    assert!(graaf(&["--help"]).status.success());
}

#[test]
fn a_caller_can_require_a_schema_regardless_of_the_header() {
    let path = "fixtures/publish.graaf";
    assert!(graaf(&["check", "--schema", "Dag", path]).status.success());
    let wrong = graaf(&["check", "--schema", "Graph", "--json", path]);
    assert_eq!(wrong.status.code(), Some(1));
    let reply: Value = serde_json::from_slice(&wrong.stdout).unwrap();
    assert_eq!(reply["error"]["document"], path);
    assert_eq!(reply["error"]["span"], json!([0, 3]));
    assert_eq!(reply["error"]["message"], "expected graph type 'Graph'");
}
