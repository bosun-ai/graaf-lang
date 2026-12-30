use graaf::Schema;
use std::path::Path;

#[path = "../examples/codebase/schema.rs"]
mod code;

const TYPES: &str = include_str!("../examples/codebase/codebase.schema.graaf");
const INDEX: &str = include_str!("../examples/codebase/codebase.graaf");

#[test]
fn the_code_index_agrees_with_rust_on_every_use_kind_and_on_typos() {
    let schema = Schema::from_str_at("index.schema.graaf", TYPES).unwrap();
    let data = serde_json::to_string(&schema).unwrap();
    let copy = Schema::from_json_at("index.json", &data).unwrap();
    let text = Schema::from_str_at("copy.graaf", &copy.to_string()).unwrap();
    for word in [
        "call",
        "type",
        "inherit",
        "reference",
        "spelling_mistake",
        "CALL",
        "",
        "cáll",
    ] {
        let quoted = format!(r#""{word}""#);
        let source = INDEX.replace(r#""call""#, &quoted);
        let native = graaf::from_str_at::<code::Codebase>("code.graaf", &source);
        assert_eq!(
            native.is_ok(),
            matches!(word, "call" | "type" | "inherit" | "reference")
        );
        for reader in [&schema, &copy, &text] {
            let read = reader.parse("code.graaf", &source);
            assert_eq!(read.is_ok(), native.is_ok(), "{word}");
            if let Err(error) = read {
                assert_eq!(error.document(), Path::new("code.graaf"));
                assert_eq!(error.path(), "edges[2].relation.uses.kind");
                assert_eq!(&source[error.span()], quoted);
                assert!(error.to_string().contains("call"), "{error}");
            }
        }
    }
}

#[test]
fn string_choices_apply_to_scalar_and_record_payloads_on_nodes_and_arrows() {
    let schema = Schema::from_str_at(
        "map.schema.graaf",
        r#"Schema {
        name: "Map"
        Town: Node({ enum: ["urban", "rural"] })
        Port: Record { "open.on": { enum: ["Mo", "Tu"] } }
        Town -edge("road")-> Port { value: { enum: ["bus", "rail"] } }
    }"#,
    )
    .unwrap();
    let source = r#"Map { a: Town("urban") b: Port { "open.on": "Tu" } a -road("rail")-> b }"#;
    let graph = schema.parse("map.graaf", source).unwrap();
    let copy = Schema::from_str_at("copy.schema.graaf", &schema.to_string()).unwrap();
    assert_eq!(copy.format("map.graaf", source).unwrap(), graph.to_string());
    for (word, path) in [
        ("urban", "nodes[0].kind.Town"),
        ("Tu", r#"nodes[1].kind.Port["open.on"]"#),
        ("rail", "edges[0].relation.road"),
    ] {
        for value in [r#""unknown""#, "123", "false", "null"] {
            let invalid = source.replace(&format!(r#""{word}""#), value);
            let error = copy.parse("map.graaf", &invalid).unwrap_err();
            assert_eq!(error.path(), path, "{error}");
            assert_eq!(&invalid[error.span()], value);
        }
    }
}

#[test]
fn a_schema_rejects_empty_choices_and_points_to_both_uses_of_a_name() {
    for (list, suffix, token) in [
        ("[]", "", "[]"),
        (r#"["café", "bar", "café"]"#, "[2]", r#""café""#),
    ] {
        let text =
            format!(r#"Schema {{ name: "Map" Town: Record {{ "open.on": {{ enum: {list} }} }} }}"#);
        let json = r#"{"name":"Map","kinds":[{"name":"Town","definition":{"Record":{"open.on":{"enum":CHOICES}}}}],"relations":[]}"#
            .replace("CHOICES", list);
        for (file, source, error) in [
            (
                "map.schema.graaf",
                &text,
                Schema::from_str_at("map.schema.graaf", &text).unwrap_err(),
            ),
            (
                "map.json",
                &json,
                Schema::from_json_at("map.json", &json).unwrap_err(),
            ),
        ] {
            let key = r#"kinds[0].definition.Record["open.on"].enum"#;
            assert_eq!(error.document(), Path::new(file));
            assert_eq!(error.path(), format!("{key}{suffix}"), "{error}");
            assert_eq!(&source[error.span()], token);
            if !suffix.is_empty() {
                let (first, span) = error.conflict().unwrap();
                assert_eq!(first, format!("{key}[0]"));
                assert!(span.start < error.span().start);
                assert_eq!(&source[span], token);
            }
        }
    }
}

#[test]
fn choices_must_be_strings_even_in_an_arrow_definition() {
    let text = r#"Schema {
        name: "Map"
        Town: Unit
        Town -edge("road")-> Town { value: { enum: ["rail", true] } }
    }"#;
    let json = r#"{"name":"Map","kinds":[{"name":"Town","definition":"Unit"}],"relations":[{"from":"Town","to":"Town","definition":{"edge":"road"},"value":{"enum":["rail",true]}}]}"#;
    for (source, error) in [
        (text, Schema::from_str_at("map.graaf", text).unwrap_err()),
        (json, Schema::from_json_at("map.json", json).unwrap_err()),
    ] {
        assert_eq!(error.path(), "relations[0].value.enum[1]", "{error}");
        assert_eq!(&source[error.span()], "true");
    }
}
