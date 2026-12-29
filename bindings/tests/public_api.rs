#![cfg(feature = "generate")]

use serde_json::{Value, json};
use std::process::Command;

#[test]
fn the_package_reference_follows_the_rust_exports_and_ignores_private_helpers() {
    let output = Command::new(env!("CARGO_BIN_EXE_graaf-api"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let contract: Value = serde_json::from_slice(&output.stdout).unwrap();
    let rust = contract["rust_api"].as_object().expect("public Rust API");
    assert_eq!(rust["Document::edge"]["params"], json!(["index"]));
    assert_eq!(rust["Edit::rename"]["params"], json!(["old", "new"]));
    assert!(
        rust["graaf::from_file"]["doc"]
            .as_str()
            .unwrap()
            .contains("UTF-8")
    );
    assert!(rust.contains_key("Analysis::select"));
    assert!(rust.contains_key("graaf_contracts::query"));
    assert!(rust.contains_key("graaf_contracts::check"));
    assert!(rust.contains_key("graaf_format::with_syntax"));
    assert!(rust.contains_key("diff::compare"));
    assert!(!rust.contains_key("Names::resolve"));
    assert!(!rust.contains_key("graaf_format::parse"));
    for graph in contract["graphs"].as_array().unwrap() {
        for operation in graph["operations"].as_array().unwrap() {
            let path = operation["rust"].as_str().unwrap();
            assert!(rust.contains_key(path), "{path} is missing from Rust");
        }
    }
}
