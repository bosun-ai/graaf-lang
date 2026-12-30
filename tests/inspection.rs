#![cfg(feature = "edit")]

use graaf::{Schema, from_str_at, inspect_source};
use std::path::Path;

#[path = "../examples/codebase/schema.rs"]
mod code;
#[path = "../examples/release/schema.rs"]
mod release;

#[test]
fn an_editor_can_locate_and_repair_a_missing_target_without_building_a_graph() {
    let source = r#"Release {
    entry: check  // π
    check: Check
    publish: Run("ship")
    check -pass-> typo // leave this alone
}"#;
    let path = "flows/deploy.graaf";
    let failure = from_str_at::<release::Release>(path, source).unwrap_err();
    let written = inspect_source::<release::Release>(path, source).unwrap();
    assert_eq!(written.entry, Some("check"));
    assert_eq!(written.nodes[1].id, "publish");
    assert_eq!(written.nodes[1].kind, "Run");
    assert_eq!(written.edges[0].from, "check");
    assert_eq!(written.edges[0].to, "typo");
    assert_eq!(written.edges[0].kind, Some("pass"));
    assert_eq!(&source[written.arrows[0].clone()], "-pass->");
    assert_eq!(&source[written.comments[0].clone()], "// π");
    assert_eq!(&source[written.comments[1].clone()], "// leave this alone");
    assert_eq!(&source[written.locations["steps[1].id"].clone()], "publish");
    let span = written.locations["edges[0].to"].clone();
    assert_eq!(failure.span(), span);
    assert_eq!(&source[span.clone()], "typo");
    let mut repaired = source.to_owned();
    repaired.replace_range(span, written.nodes[1].id);
    let doc = graaf::Document::<release::Release>::parse(path, repaired).unwrap();
    assert!(doc.has_comments());
    assert_eq!(doc.checked().outgoing(0).count(), 1);
}

#[test]
fn repeated_ids_an_empty_graph_and_shared_tokens_remain_visible_to_the_editor() {
    use release::Release;
    let file = "review.graaf";
    let source = "Release { entry: a a: Check a: Check a -> b -> c }";
    assert!(from_str_at::<Release>(file, source).is_err());
    let written = inspect_source::<Release>(file, source).unwrap();
    assert_eq!(written.nodes.len(), 2);
    assert_eq!(written.nodes[0].id, written.nodes[1].id);
    assert_ne!(
        written.locations["steps[0].id"],
        written.locations["steps[1].id"]
    );
    assert_eq!(
        written.locations["edges[0].to"],
        written.locations["edges[1].from"]
    );
    assert_eq!(written.edges[0].kind, None);
    assert_eq!(written.edges[1].to, "c");
    let empty = "Release { entry: missing // awaiting a declaration\n}";
    assert!(from_str_at::<Release>(file, empty).is_err());
    let written = inspect_source::<Release>(file, empty).unwrap();
    assert_eq!(written.nodes.len(), 0);
    assert_eq!(written.comments.len(), 1);
    let error = inspect_source::<Release>(file, "Release { a: Check a -> }").unwrap_err();
    assert_eq!(error.document(), Path::new(file));
    assert_eq!(error.path(), "edges[0].to");
    assert_eq!(&"Release { a: Check a -> }"[error.span()], "->");
}

#[test]
fn project_and_rust_readers_agree_on_source_facts_for_a_broken_chain() {
    let schema = Schema::from_str_at(
        "index.graaf",
        include_str!("../examples/codebase/codebase.schema.graaf"),
    )
    .unwrap();
    let text = r#"Codebase {
    root: Directory("src")
    file: File("src/main.rs")
    root -contains-> file -declares { line: 42 }-> missing
}"#;
    let file = "src/index.graaf";
    assert!(from_str_at::<code::Codebase>(file, text).is_err());
    assert!(schema.parse(file, text).is_err());
    let written = schema.inspect_source(file, text).unwrap();
    let rust = inspect_source::<code::Codebase>(file, text).unwrap();
    assert_eq!(written.nodes, rust.nodes);
    assert_eq!(written.edges, rust.edges);
    assert_eq!(written.arrows, rust.arrows);
    assert_eq!(written.edges[1].kind, Some("declares"));
    assert_eq!(&text[written.arrows[1].clone()], "-declares { line: 42 }->");
    let token = written.locations["edges[1].to"].clone();
    assert_eq!(rust.locations["edges[1].to"], token);
    let mut repaired = text.to_string();
    repaired.insert_str(text.rfind('}').unwrap(), r#"missing: Symbol("main") "#);
    assert_eq!(schema.parse(file, &repaired).unwrap().outgoing(1).len(), 1);
    assert_eq!(
        from_str_at::<code::Codebase>(file, &repaired)
            .unwrap()
            .outgoing(1)
            .count(),
        1
    );
}

#[test]
fn inspection_reads_the_whole_document_and_leaves_field_decoding_to_the_reader() {
    let schema = Schema::from_str_at(
        "index.graaf",
        include_str!("../examples/codebase/codebase.schema.graaf"),
    )
    .unwrap();
    let file = "src/index.graaf";
    let text = r#"Codebase { file: File(false) // unfinished data
        code: Symbol("main")
        file -declares { line: "first" }-> code }"#;
    assert!(from_str_at::<code::Codebase>(file, text).is_err());
    assert!(schema.parse(file, text).is_err());
    for written in [
        inspect_source::<code::Codebase>(file, text).unwrap(),
        schema.inspect_source(file, text).unwrap(),
    ] {
        assert_eq!(written.nodes.len(), 2);
        assert_eq!(written.edges[0].to, "code");
        assert_eq!(
            &text[written.locations["edges[0].relation.declares.line"].clone()],
            r#""first""#
        );
    }
    for (broken, path, token) in [
        ("Codebase { file: Unknown }", "nodes[0]", "Unknown"),
        ("Codebase { file: File(", "nodes[0].kind.File", ""),
        ("Codebase { } trailing", "$", "t"),
    ] {
        for error in [
            inspect_source::<code::Codebase>(file, broken).unwrap_err(),
            schema.inspect_source(file, broken).unwrap_err(),
        ] {
            assert_eq!(error.document(), Path::new(file));
            assert_eq!(error.path(), path);
            assert_eq!(&broken[error.span()], token);
            if token.is_empty() {
                assert_eq!(error.span().start, broken.len());
            }
        }
    }
}
