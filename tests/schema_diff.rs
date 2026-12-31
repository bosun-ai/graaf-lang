#![cfg(feature = "diff")]

use graaf::{
    Schema,
    diff::{SchemaChange, compare_schemas},
};
use std::path::Path;

const CONTRACT: &str = include_str!("../examples/schema/codebase.schema.graaf");
const INDEX: &str = include_str!("../examples/schema/example.graaf");

#[test]
fn a_smaller_line_number_breaks_one_file_and_locates_both_types_and_the_value() {
    let narrow = CONTRACT.replace("u32", "u8");
    let (old, left) = Schema::from_str_with_spans("old.schema.graaf", CONTRACT).unwrap();
    let (new, right) = Schema::from_str_with_spans("new.schema.graaf", &narrow).unwrap();
    let large = INDEX.replace("lib.rs", "réseau.rs").replace("42", "420");
    let files = [("small.graaf", INDEX), ("large.graaf", large.as_str())];
    let report = compare_schemas(&old, &new, files).unwrap();
    let [
        SchemaChange::Updated {
            subject,
            before,
            after,
        },
    ] = report.changes.as_slice()
    else {
        panic!("{:?}", report.changes);
    };
    assert_eq!(subject, "File -declares-> Symbol");
    assert_eq!(before.path, "relations[1].fields.line");
    assert_eq!(before.value, "u32");
    assert_eq!(after.path, before.path);
    assert_eq!(after.value, "u8");
    assert_eq!(&CONTRACT[left[&before.path].clone()], r#""u32""#);
    assert_eq!(&narrow[right[&after.path].clone()], r#""u8""#);
    assert_eq!(report.documents.len(), files.len());
    let small = &report.documents[0];
    assert_eq!(small.document, Path::new("small.graaf"));
    assert!(small.before.is_ok() && small.after.is_ok());
    let big = &report.documents[1];
    assert!(big.before.is_ok());
    let error = big.after.as_ref().unwrap_err();
    assert_eq!(error.document(), Path::new("large.graaf"));
    assert_eq!(error.path(), "edges[1].relation.declares.line");
    assert_eq!(&large[error.span()], "420");
}

#[test]
fn both_results_survive_invalid_input_and_a_wider_schema_can_repair_a_file() {
    let narrow = Schema::from_str_at("narrow.graaf", &CONTRACT.replace("u32", "u8")).unwrap();
    let wide = Schema::from_str_at("wide.graaf", CONTRACT).unwrap();
    let large = INDEX.replace("42", "420");
    let report = compare_schemas(
        &narrow,
        &wide,
        [
            ("other.graaf", "City {}"),
            ("broken.graaf", "Codebase {"),
            ("new.graaf", &large),
        ],
    )
    .unwrap();
    assert_eq!(report.documents.len(), 3);
    for doc in &report.documents[..2] {
        let old = doc.before.as_ref().unwrap_err();
        let new = doc.after.as_ref().unwrap_err();
        assert_eq!(old.document(), doc.document);
        assert_eq!(new.document(), doc.document);
        assert_eq!(old.span(), new.span());
    }
    assert!(report.documents[2].before.is_err());
    assert!(report.documents[2].after.is_ok());
}

#[test]
fn changed_parallel_declarations_keep_their_identity_when_reordered() {
    let before = r#"Schema {
        name: "Travel"
        Stop: Unit
        Stop -edge("rail")-> Stop { value: "u32" }
        Stop -edge("bus")-> Stop { value: "f64" }
    }"#;
    let after = r#"Schema {
        name: "Travel"
        Stop: Unit
        Stop -edge("bus")-> Stop { value: "i32" }
        Stop -edge("rail")-> Stop { value: "u8" }
    }"#;
    let first = Schema::from_str_at("old.graaf", before).unwrap();
    let last = Schema::from_str_at("new.graaf", after).unwrap();
    let report = compare_schemas(&first, &last, [("valid.graaf", "Travel {}")]).unwrap();
    assert_eq!(report.changes.len(), 2);
    let SchemaChange::Updated {
        subject,
        before,
        after,
    } = &report.changes[0]
    else {
        panic!()
    };
    assert_eq!(subject, "Stop -rail-> Stop");
    assert_eq!(before.path, "relations[0].value");
    assert_eq!(before.value, "u32");
    assert_eq!(after.path, "relations[1].value");
    assert_eq!(after.value, "u8");
}

#[test]
fn the_report_uses_each_revisions_own_locations_for_fields_rules_and_declarations() {
    let a = r#"Schema {
        name: "Library"
        Book: Record { "page.count": "u32", price: "f64" }
        Author: Unit
        Author -edge("wrote")-> Book
    }"#;
    let b = r#"Schema {
        name: "Catalogue"
        rules: { acyclic: true }
        Editor: Unit
        Book: Record { "page.count": "u8", title: "String" }
        Editor -edge("edited")-> Book
    }"#;
    let (old, left) = Schema::from_str_with_spans("old.graaf", a).unwrap();
    let (new, right) = Schema::from_str_with_spans("new.graaf", b).unwrap();
    let changes = compare_schemas(&old, &new, [("old-book.graaf", "Library {}")])
        .unwrap()
        .changes;
    assert_eq!(changes.len(), 9, "{changes:#?}");
    let locate = |value: &graaf::diff::SchemaValue, text: &str, map: &graaf::SourceMap| {
        let span = map
            .get(&value.path)
            .unwrap_or_else(|| panic!("no location for {} in {map:?}", value.path));
        assert_ne!(&text[span.clone()], "");
    };
    for change in &changes {
        match change {
            SchemaChange::Added { after, .. } => locate(after, b, &right),
            SchemaChange::Removed { before, .. } => locate(before, a, &left),
            SchemaChange::Updated { before, after, .. } => {
                locate(before, a, &left);
                locate(after, b, &right);
            }
        }
    }
    assert!(changes.iter().any(|change| matches!(change,
        SchemaChange::Updated {before,after,..}
        if before.path == r#"kinds[0].definition.Record["page.count"]"# &&
           after.path == r#"kinds[1].definition.Record["page.count"]"#
    )));
    assert!(changes.iter().any(|change| matches!(change,
        SchemaChange::Added {after,..} if after.path == "rules.acyclic"
    )));
}

#[test]
fn moving_declarations_does_not_change_the_contract_and_malformed_schemas_fail_before_replay() {
    let updated = CONTRACT.replace("File: Node(\"String\")", "").replace(
        "Symbol: Node(\"String\")",
        "Symbol: Node(\"String\") // moved\n    File: Node(\"String\")",
    );
    let a = Schema::from_str_at("old.graaf", CONTRACT).unwrap();
    let b = Schema::from_str_at("moved.graaf", &updated).unwrap();
    let report = compare_schemas(&a, &b, [("index.graaf", INDEX)]).unwrap();
    assert_eq!(report.changes.len(), 0);
    assert!(report.documents[0].after.is_ok());

    let invalid = CONTRACT.replace("-> Symbol", "-> Undefined");
    let error = Schema::from_str_with_spans("invalid.schema.graaf", &invalid).unwrap_err();
    assert_eq!(error.document(), Path::new("invalid.schema.graaf"));
    assert_eq!(error.path(), "relations[1].to");
    assert_eq!(&invalid[error.span()], "Undefined");
}

#[test]
fn replacing_a_record_with_a_single_value_is_one_change_to_the_kind() {
    for old_shape in [
        "Unit",
        "Record {}",
        r#"Record { code: "String", year: "u32" }"#,
    ] {
        let a = format!(r#"Schema {{ name: "Library" Book: {old_shape} }}"#);
        let b = r#"Schema { name: "Library" Book: Node("String") }"#;
        let (old, left) = Schema::from_str_with_spans("old.graaf", &a).unwrap();
        let (new, right) = Schema::from_str_with_spans("new.graaf", b).unwrap();
        let changes = compare_schemas(&old, &new, std::iter::empty::<(&str, &str)>())
            .unwrap()
            .changes;
        let [
            SchemaChange::Updated {
                subject,
                before,
                after,
            },
        ] = changes.as_slice()
        else {
            panic!("expected one change to Book, got {changes:?}");
        };
        assert_eq!(subject, "Book");
        assert_eq!(
            &a[left[&before.path].clone()],
            old_shape.split_whitespace().next().unwrap()
        );
        assert_eq!(&b[right[&after.path].clone()], "Node");
    }
}
