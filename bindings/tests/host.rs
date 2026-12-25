#![cfg(feature = "catalog")]

use graaf_bindings::graphs;
use serde_json::{Value, json};

#[path = "../../examples/release/schema.rs"]
mod release;

fn call(request: &Value) -> Value {
    let catalog = graphs![release::Release];
    serde_json::from_str(&catalog.call(&request.to_string())).unwrap()
}

#[test]
fn a_rust_host_exposes_its_actual_type_and_cannot_drop_its_rules() {
    let source = include_str!("../../examples/release/release.graaf");
    let file = "team/shipping.graaf";
    let read = |source: &str| {
        call(&json!({"op":"parse","schema":"Release","document":file,"source":source}))
    };
    let parsed = read(source);
    let graph = &parsed["ok"];
    assert_eq!(graph["start"], "review", "{parsed}");
    assert_eq!(graph["steps"][0]["needs"], "review.pass");
    let printed = call(&json!({"op":"format","schema":"Release","graph": graph,"document": file}));
    assert_eq!(read(printed["ok"].as_str().unwrap()), parsed);
    let damaged = source.replace("-> explain", "-> explain -> build");
    let failure = read(&damaged);
    let err = &failure["error"];
    assert_eq!(err["document"], file);
    assert_eq!(err["path"], "steps[0].needs");
    assert_eq!(err["route"].as_array().unwrap().len(), 3);
    assert!(
        err["message"]
            .as_str()
            .unwrap()
            .contains("review.fail -> explain -> build -> publish")
    );
    let typo = read(&source.replace("-> publish", "-> puplish"));
    assert_eq!(typo["error"]["path"], "edges[1].to");
    assert!(typo.get("ok").is_none());
    let schema = call(&json!({"op":"schema","schema":"Release"}));
    assert_eq!(schema["ok"]["nodes"], "steps");
    assert_eq!(schema["ok"]["requires"], "needs");
    let unknown = call(&json!({"op":"parse","source":source,"schema":"Other","document":file}));
    assert_eq!(unknown["error"]["path"], "schema");
    assert_eq!(unknown["error"]["document"], file);
}
