use graaf::{Expected, PayloadValue, Schema};
use std::path::Path;

const SCHEMA: &str = include_str!("../examples/schema/codebase.schema.graaf");
const SOURCE: &str = include_str!("../examples/schema/example.graaf");

#[path = "../examples/codebase/schema.rs"]
mod code;

#[test]
fn schema_files_and_derives_suggest_the_same_arrows_for_every_endpoint_pair() {
    let derived: graaf::SchemaInfo = graaf::schema_for!(code::Codebase);
    let loaded = Schema::load("examples/codebase/codebase.schema.graaf").unwrap();
    let kinds = || std::iter::once(None).chain(derived.kinds.iter().map(|kind| Some(kind.name)));
    for source in kinds() {
        for target in kinds() {
            let names = derived.suggest_edges(source, target).map(|edge| edge.name);
            assert_eq!(
                loaded.suggest_edges(source, target).collect::<Vec<_>>(),
                names.collect::<Vec<_>>(),
                "{source:?} -> {target:?}"
            );
        }
    }
}

#[test]
fn codebase_is_defined_by_a_file_and_can_change_without_rebuilding() {
    let schema = Schema::load("examples/schema/codebase.schema.graaf").unwrap();
    assert_eq!(
        schema
            .suggest_edges(Some("File"), Some("Symbol"))
            .collect::<Vec<_>>(),
        ["declares"]
    );
    let graph: graaf::GraphInstance<'_> = schema.parse("example.graaf", SOURCE).unwrap();
    assert_eq!(graph.nodes().len(), 3);
    assert_eq!(graph.edges().len(), 2);
    assert_eq!(graph.edges()[1].kind, "declares");
    assert_eq!(graph.edges()[1].payload.get("line"), Some(&42.into()));
    assert_eq!(graph.nodes()[0].id, "lib");
    let text = graph.to_string();
    let copy = schema.parse("copy.graaf", &text).unwrap();
    assert_eq!(copy.edges(), graph.edges());
    let prefix = SOURCE.split("-declares").next().unwrap();
    assert_eq!(
        schema.expected(&format!("{prefix}-")),
        Some(Expected::EdgeKind(vec!["imports", "declares"]))
    );
    let changed = SCHEMA.replace("\"u32\"", "\"String\"");
    let other = Schema::from_str_at("other.schema.graaf", &changed).unwrap();
    let error = other.parse("changed.graaf", SOURCE).unwrap_err();
    assert_eq!(error.path(), "edges[1].relation.declares.line");
    assert_eq!(&SOURCE[error.span()], "42");
    other
        .parse("changed.graaf", &SOURCE.replace("42", "\"42\""))
        .unwrap();
    schema.parse("again.graaf", SOURCE).unwrap();
}

#[test]
fn report_the_declared_type_the_reference_and_the_real_offending_token() {
    for (old, new, path, token) in [
        ("-> Symbol", "-> Symbl", "relations[1].to", "Symbl"),
        (
            "\"u32\"",
            "\"strng\"",
            "relations[1].fields.line",
            "\"strng\"",
        ),
        ("acyclic", "unknown", "rules.unknown", "unknown"),
        ("File: Node", "Symbol: Node", "kinds[1].name", "Symbol"),
    ] {
        let source = SCHEMA.replace(old, new);
        let err = Schema::from_str_at("bad.schema.graaf", &source).unwrap_err();
        assert_eq!(err.document(), Path::new("bad.schema.graaf"));
        assert_eq!(err.path(), path);
        assert_eq!(&source[err.span()], token);
        if path == "kinds[1].name" {
            let (first, span) = err.conflict().unwrap();
            assert_eq!(first, "kinds[0].name");
            assert_eq!(&source[span], "Symbol");
        }
    }

    let schema = Schema::from_str_at("codebase.schema.graaf", SCHEMA).unwrap();
    for (old, new, path, token) in [
        ("-> parse", "-> lib", "edges[1].relation", "declares"),
        ("-> parse", "-> prase", "edges[1].to", "prase"),
        ("42", "-1", "edges[1].relation.declares.line", "-1"),
        (
            "42",
            "4294967296",
            "edges[1].relation.declares.line",
            "4294967296",
        ),
        ("42", "42.0", "edges[1].relation.declares.line", "42.0"),
        (
            "line: 42",
            "line: \"42\"",
            "edges[1].relation.declares.line",
            "\"42\"",
        ),
        ("line: 42", "ln: 42", "edges[1].relation.declares.ln", "ln"),
        ("line: 42", "", "edges[1].relation.declares.line", "{  }"),
        ("\n}", "\n    util -imports-> lib\n}", "edges[2].to", "lib"),
    ] {
        let source = SOURCE.replace(old, new);
        let err = schema.parse("bad.graaf", &source).unwrap_err();
        assert_eq!(err.document(), Path::new("bad.graaf"));
        assert_eq!(err.path(), path, "{err}");
        assert_eq!(&source[err.span()], token, "{err}");
    }
}

#[test]
fn sharing_a_relation_preserves_each_declared_pair_and_filters_completions() {
    let schema = Schema::from_str_at(
        "library.schema.graaf",
        r#"Schema {
        name: "Library"
        Author: Node("String")
        Book: Node("String")
        Publisher: Node("String")
        Edition: Node("String")
        Author -edge("owns")-> Book
        Publisher -edge("owns")-> Edition
    }"#,
    )
    .unwrap();
    let start = r#"Library {
        author: Author("Ursula")
        book: Book("Earthsea")
        publisher: Publisher("Press")
        edition: Edition("Paperback")
        author -owns-> "#;
    assert_eq!(
        schema.expected(start),
        Some(Expected::EdgeTarget(vec!["book"]))
    );
    let ok = format!("{start}book publisher -owns-> edition }}");
    schema.parse("library.graaf", &ok).unwrap();
    let crossed = format!("{start}edition }}");
    let err = schema.parse("bad.graaf", &crossed).unwrap_err();
    assert_eq!(&crossed[err.span()], "owns");
}

#[test]
fn the_schema_can_be_recursive_while_instances_obey_each_selected_rule() {
    let source = r#"Schema {
        name: "Map"
        rules: { reachable: true, acyclic: true, unique_edges: true }
        Town: Unit
        Town -edge("rail")-> Town
        Town -edge("road")-> Town { value: "u16" }
    }"#;
    let schema = Schema::from_str_at("map.schema.graaf", source).unwrap();
    let graph = "Map { entry: a a: Town b: Town c: Town a -road(12)-> b -rail-> c }";
    let checked = schema.parse("map.graaf", graph).unwrap();
    assert_eq!(checked.entry(), Some("a"));
    assert_eq!(checked.outgoing(1)[0].edge.index(), 1);
    assert_eq!(checked.outgoing(1)[0].node.index(), 2);
    assert_eq!(checked.outgoing(3), []);
    assert_eq!(checked.edges()[0].payload, PayloadValue::Scalar(12.into()));
    let copy = Schema::from_str_at("copy.schema.graaf", &schema.to_string()).unwrap();
    copy.parse("copy.graaf", &checked.to_string()).unwrap();
    for (from, to, path, word) in [
        ("entry: a ", "", "entry", "Map"),
        ("entry: a", "entry: gone", "entry", "gone"),
        ("b: Town", "a: Town", "nodes[1].id", "a"),
        (" -rail-> c", "", "nodes[2].id", "c"),
        (" -rail-> c", " -rail-> c -road(4)-> b", "edges[2].to", "b"),
        (" -rail-> c", " -rail-> c a -rail-> b", "edges[2].to", "b"),
        ("12", "65536", "edges[0].relation.road", "65536"),
        ("-road(12)->", "->", "edges[0].relation", "->"),
        ("-road(12)->", "-road(-1)->", "edges[0].relation.road", "-1"),
        ("-road(12)->", "-ferry->", "edges[0].relation", "ferry"),
        ("a -road(12)->", "a.rail ->", "edges[0].relation", "rail"),
    ] {
        let invalid = graph.replacen(from, to, 1);
        let err = schema.parse("map.graaf", &invalid).unwrap_err();
        assert_eq!(err.path(), path, "{err}");
        assert_eq!(&invalid[err.span()], word, "{err}");
        if to.ends_with("a -rail-> b") {
            let (original, span) = err.conflict().unwrap();
            assert_eq!(original, "edges[0].to");
            assert_eq!(&invalid[span], "b");
        }
    }
    let loose =
        Schema::from_str_at("loose.schema.graaf", &source.replace("true", "false")).unwrap();
    loose
        .parse(
            "loose.graaf",
            "Map { a: Town b: Town a -rail-> a -rail-> a }",
        )
        .unwrap();
}

#[test]
fn schemas_report_ambiguities_before_any_instance_is_read() {
    let fixture = r#"Schema { name: "Map" Town: Unit City: Unit Town -edge("road")-> City }"#;
    for (from, to, path, token) in [
        ("Map", "1Map", "name", r#""1Map""#),
        ("Town", "town", "kinds[0].name", "town"),
        ("road", "a.b", "relations[0].definition.edge", r#""a.b""#),
        (
            "-> City",
            "-> City { value: \"bool\" fields: { xyz: \"String\" } }",
            "relations[0].fields",
            r#"{ xyz: "String" }"#,
        ),
        (
            "-> City",
            "-> City { typo: true }",
            "relations[0].typo",
            "typo",
        ),
        (
            "-> City",
            "-> City Town -edge(\"road\")-> City",
            "relations[1].definition.edge",
            r#""road""#,
        ),
        (
            "-> City",
            "-> City City -edge(\"road\")-> Town { value: \"u32\" }",
            "relations[1].definition.edge",
            r#""road""#,
        ),
    ] {
        let text = fixture.replace(from, to);
        let error = Schema::from_str_at("bad.schema.graaf", &text).unwrap_err();
        assert_eq!(error.path(), path, "{text} -- {error}");
        assert_eq!(&text[error.span()], token, "{error}");
        if path.starts_with("relations[1]") {
            let (other, span) = error.conflict().unwrap();
            assert_eq!(other, "relations[0].definition.edge");
            assert!(span.start < error.span().start);
            assert_eq!(&text[span], token);
        }
    }
    let miss = Schema::load("tests/does-not-exist.schema.graaf").unwrap_err();
    assert_eq!(
        miss.document(),
        Path::new("tests/does-not-exist.schema.graaf")
    );
    assert_eq!(miss.path(), "$");
}

#[test]
fn records_reject_extra_missing_and_mistyped_data_at_their_source() {
    let schema = Schema::from_str_at(
        "schema.graaf",
        r#"Schema {
        name: "Network"
        Service: Record { port: "u16", enabled: "bool", "x.y": "String" }
        Service -edge("calls")-> Service
    }"#,
    )
    .unwrap();
    let text = r#"Network { node entry: Service { port: 8080, enabled: true, "x.y": "service" } entry -calls-> entry }"#;
    let graph = schema.parse("net.graaf", text).unwrap();
    let printed = graph.to_string();
    assert_eq!(
        graph.nodes(),
        schema.parse("net.graaf", &printed).unwrap().nodes()
    );
    for (a, b, path, token) in [
        ("8080", "65536", "nodes[0].kind.Service.port", "65536"),
        ("true", "1", "nodes[0].kind.Service.enabled", "1"),
        ("true", "null", "nodes[0].kind.Service.enabled", "null"),
        ("\"service\"", "12", r#"nodes[0].kind.Service["x.y"]"#, "12"),
        ("port:", "other:", "nodes[0].kind.Service.other", "other"),
        ("port: 8080, ", "", "nodes[0].kind.Service.port", "Service"),
        (
            " } entry",
            " } with { notes: 0 } entry",
            "nodes[0].notes",
            "notes",
        ),
        (
            "-> entry",
            "-> entry { notes: 0 }",
            "edges[0].notes",
            "notes",
        ),
        ("node entry", "notes: 0 node entry", "notes", "notes"),
    ] {
        let input = text.replacen(a, b, 1);
        let error = schema.parse("bad.graaf", &input).unwrap_err();
        assert_eq!(error.path(), path, "{error}");
        assert_eq!(&input[error.span()], token, "{error}");
    }
}

#[test]
fn serde_schema_data_round_trips_and_never_skips_reference_or_payload_checks() {
    let schema = Schema::from_str_at("codebase.schema.graaf", SCHEMA).unwrap();
    let data = serde_json::to_string_pretty(&schema).unwrap();
    let parsed = Schema::from_json_at("schema.json", &data).unwrap();
    assert_eq!(parsed.to_string(), schema.to_string());
    let via_serde: Schema = serde_json::from_str(&data).unwrap();
    assert_eq!(
        parsed.format("one", SOURCE).unwrap(),
        via_serde.format("two", SOURCE).unwrap()
    );
    for (a, b, path, token) in [
        (
            r#""to": "Symbol""#,
            r#""to": "Missing""#,
            "relations[1].to",
            r#""Missing""#,
        ),
        (
            "\"u32\"",
            "\"strng\"",
            "relations[1].fields.line",
            "\"strng\"",
        ),
        ("\"Codebase\"", "\"1bad\"", "name", "\"1bad\""),
    ] {
        let bad = data.replace(a, b);
        let err = Schema::from_json_at("bad.json", &bad).unwrap_err();
        assert_eq!(err.document(), Path::new("bad.json"));
        assert_eq!(err.path(), path, "{err}");
        assert_eq!(&bad[err.span()], token);
        assert!(serde_json::from_str::<Schema>(&bad).is_err());
    }
    assert!(Schema::from_json_at("trailing.json", &format!("{data} 9")).is_err());
    assert!(
        Schema::from_json_at("not-a-schema.json", r#"{"type":"object","properties":{}}"#).is_err()
    );
}

#[test]
fn different_documents_can_borrow_one_schema_concurrently() {
    let schema = Schema::from_str_at("codebase.schema.graaf", SCHEMA).unwrap();
    std::thread::scope(|scope| {
        for i in 0..4 {
            let schema = &schema;
            scope.spawn(move || {
                let source = SOURCE.replace("lib.rs", &format!("lib{i}.rs"));
                let graph = schema.parse("code.graaf", &source).unwrap();
                assert_eq!(
                    graph.nodes()[0].id.as_ptr(),
                    source[source.find("lib:").unwrap()..].as_ptr()
                );
                assert_eq!(
                    graph.nodes()[0].kind.as_ptr(),
                    graph.nodes()[1].kind.as_ptr()
                );
            });
        }
    });
}

#[test]
fn editor_reads_the_same_graph_and_can_locate_payloads_after_multibyte_text() {
    let schema = Schema::from_str_at("codebase.schema.graaf", SCHEMA).unwrap();
    let input = format!("// café 猫\n{SOURCE}");
    let (graph, spans) = schema.parse_with_spans("project.graaf", &input).unwrap();
    assert_eq!(
        graph.edges(),
        schema.parse("project.graaf", &input).unwrap().edges()
    );
    assert_eq!(
        &input[spans["edges[1].relation.declares.line"].clone()],
        "42"
    );
    assert_eq!(&input[spans["edges[1].relation"].clone()], "declares");
    assert_eq!(&input[spans["nodes[2].id"].clone()], "parse");
    let bad = input.replace("42", "-9");
    let error = schema.parse_with_spans("bad.graaf", &bad).unwrap_err();
    assert_eq!(error.span(), spans[error.path()]);
    assert_eq!(error.document(), Path::new("bad.graaf"));
}

#[test]
fn repeated_records_share_schema_field_names_and_keep_their_own_values() {
    let schema = Schema::from_str_at(
        "log.schema.graaf",
        r#"Schema {
        name: "Log" Event: Record { at: "u64" } Marker: Unit Empty: Record {}
    }"#,
    )
    .unwrap();
    let graph = schema
        .parse(
            "log.graaf",
            "Log { a: Event { at: 1 } b: Event { at: 2 } c: Marker d: Empty {} }",
        )
        .unwrap();
    let rows = graph.nodes();
    let (PayloadValue::Record(a), PayloadValue::Record(b)) = (&rows[0].payload, &rows[1].payload)
    else {
        panic!("both events have data")
    };
    assert!(std::ptr::eq(a[0].0, b[0].0));
    assert_eq!(rows[0].payload.get("at"), Some(&1.into()));
    assert_eq!(rows[1].payload.get("at"), Some(&2.into()));
    let data = serde_json::to_value(&graph).unwrap();
    assert_eq!(data["nodes"][1]["payload"]["at"], 2);
    assert!(data["nodes"][2]["payload"].is_null());
    assert_eq!(data["nodes"][3]["payload"], serde_json::json!({}));
    assert_eq!(
        schema
            .parse("copy.graaf", &graph.to_string())
            .unwrap()
            .nodes(),
        rows
    );
}

#[test]
fn json_schemas_preserve_quoted_paths_and_reject_duplicate_keys() {
    let source = r#"{
        "name":"Map",
        "kinds":[{"name":"Town","definition":{"Record":{"geo.lat": "u32"}}}],
        "relations":[]
    }"#;
    let schema = Schema::from_json_at("city.json", source).unwrap();
    let text = r#"Map { a: Town { "geo.lat": 4 } }"#;
    schema.parse("city.graaf", text).unwrap();
    let bad = source.replace("u32", "integer");
    let err = Schema::from_json_at("city.json", &bad).unwrap_err();
    assert_eq!(err.path(), r#"kinds[0].definition.Record["geo.lat"]"#);
    assert_eq!(&bad[err.span()], r#""integer""#);
    let duplicate = source.replace(r#""u32""#, r#""u32", "geo.lat": "String""#);
    assert!(Schema::from_json_at("city.json", &duplicate).is_err());
    assert!(serde_json::from_str::<Schema>(&duplicate).is_err());

    let repeated = r#"{"name":"Map","kinds":[
        {"name":"Town","definition":"Unit"},
        {"name":"Town","definition":"Unit"}
    ],"relations":[]}"#;
    let error = Schema::from_json_at("duplicate.json", repeated).unwrap_err();
    assert_eq!(error.path(), "kinds[1].name");
    assert_eq!(&repeated[error.span()], r#""Town""#);
    let (path, span) = error.conflict().unwrap();
    assert_eq!(path, "kinds[0].name");
    assert_eq!(&repeated[span.clone()], r#""Town""#);
    assert!(span.end < error.span().start);
}

#[test]
fn the_definition_is_itself_a_typed_graaf_graph() {
    use graaf::{NodeShape, Scalar, SchemaDefinition, SchemaInfo};
    let project = Schema::from_str_at("schema.graaf", SCHEMA).unwrap();
    let definition: &graaf_schema::SchemaDefinition = project.definition();
    let vocabulary = graaf_schema::CompiledSchema::try_from(definition.clone()).unwrap();
    let compiled = Schema::from(vocabulary);
    assert_eq!(
        compiled.format("example.graaf", SOURCE).unwrap(),
        project.format("example.graaf", SOURCE).unwrap()
    );
    let start = graaf::from_str::<SchemaDefinition>(SCHEMA).unwrap();
    let layout: SchemaInfo = graaf::schema_for!(SchemaDefinition);
    assert_eq!(layout.name, "Schema");
    assert_eq!(start.graph(), definition);
    assert_eq!(
        definition.kinds[0].definition,
        NodeShape::Node(Scalar::String)
    );
    assert_eq!(definition.relations[1].fields["line"], Scalar::U32);
    assert_eq!(start.outgoing(0).count(), 2);

    let mut revision = definition.clone();
    revision.relations[1]
        .fields
        .insert("line".into(), Scalar::String);
    let revised = Schema::try_from(revision).unwrap();
    let err = revised.parse("example.graaf", SOURCE).unwrap_err();
    assert_eq!(err.path(), "edges[1].relation.declares.line");
    project.parse("example.graaf", SOURCE).unwrap();

    let mut inconsistent = definition.clone();
    inconsistent.relations[0].to = "Missing".into();
    let error = Schema::try_from(inconsistent).unwrap_err();
    assert_eq!(error.path, "relations[0].to");
}

#[test]
fn completion_can_follow_a_declaration_with_a_mistyped_value() {
    let schema = Schema::from_str_at("schema.graaf", SCHEMA).unwrap();
    let prefix = r#"Codebase { f: File(1) parse: Symbol("parse") f -declares { line: "?" }-> "#;
    assert_eq!(
        schema.expected(prefix),
        Some(Expected::EdgeTarget(vec!["parse"]))
    );
    let input = format!("{prefix} parse }}");
    let err = schema.parse("bad.graaf", &input).unwrap_err();
    assert_eq!(&input[err.span()], "1");
}

#[test]
fn json_points_at_the_rejected_key_even_after_multibyte_text() {
    for (text, path, key) in [
        (
            r#"{"name":"Map", "kinds":[],"relations":[],"rules":{"typo":true}}"#,
            "rules.typo",
            r#""typo""#,
        ),
        (
            r#"{"name":"Map", "kinds":[],"relations":[], "name": "Other"}"#,
            "name",
            r#""name""#,
        ),
        (
            r#"{"name":"Map","kinds":[{"name":"Town","definition":{"Record":{
           "geo.é":"u8","geo.é":"i8"
        }}}],"relations":[]}"#,
            r#"kinds[0].definition.Record["geo.é"]"#,
            r#""geo.é""#,
        ),
        (
            r#"{"name":"Map","kinds":[],"relations":[], "ty\"po": true}"#,
            r#"["ty\"po"]"#,
            r#""ty\"po""#,
        ),
    ] {
        let err = Schema::from_json_at("bad.json", text).unwrap_err();
        assert_eq!(err.path(), path, "{err}");
        let start = text.rfind(key).unwrap();
        assert_eq!(err.span(), start..start + key.len(), "{err}");
    }
    let text = "{\n  ]";
    let err = Schema::from_json_at("typo.json", text).unwrap_err();
    assert_eq!(&text[err.span()], "]");
}

#[test]
fn formatting_preserves_floats_on_nodes_and_arrows() {
    let schema = Schema::from_str_at(
        "readings.schema.graaf",
        r#"Schema {
        name: "Readings"
        Value: Node("f64")
        Sample: Record { n: "f64" }
        Value -edge("scale")-> Sample { value: "f64" }
        Sample -edge("shift")-> Value { fields: { by: "f64" } }
    }"#,
    )
    .unwrap();
    let source = "Readings {
        a: Value(30e22)
        b: Sample { n: 37e-23 }
        a -scale(37e-23)-> b -shift { by: 30e22 }-> a
    }";
    let graph = schema.parse("original.graaf", source).unwrap();
    let text = schema.format("original.graaf", source).unwrap();
    let read = schema.parse("formatted.graaf", &text).unwrap();
    assert_eq!(graph.nodes(), read.nodes());
    assert_eq!(graph.edges(), read.edges());
    assert_eq!(graph.nodes()[1].payload.get("n"), Some(&3.7e-22.into()));
    assert_eq!(text, read.to_string());
}

#[test]
fn reordering_declarations_does_not_change_the_edges_of_a_graph() {
    let read_schema = |edges| {
        Schema::from_str_at(
            "map.schema.graaf",
            &format!(r#"Schema {{ name: "Map" Town: Unit {edges} }}"#),
        )
        .unwrap()
    };
    let first = read_schema(r#"Town -edge("road")-> Town -edge("rail")-> Town"#);
    let second = read_schema(r#"Town -edge("rail")-> Town -edge("road")-> Town"#);
    let source = "Map { a: Town b: Town a -road-> b -rail-> a }";
    let a = first.parse("map.graaf", source).unwrap();
    let b = second.parse("map.graaf", source).unwrap();
    assert_eq!(a.edges(), b.edges());
    assert!(!format!("{:?}", a.edges()).contains("endpoints"));
    assert_ne!(a.edges()[0], b.edges()[1]);
}

#[test]
fn bare_kinds_reject_payloads_at_their_declaration() {
    let schema =
        Schema::from_str_at("map.schema.graaf", r#"Schema { name: "Map" Town: Unit }"#).unwrap();
    for extra in [r#"("Delft")"#, r#"{ name: "Delft" }"#] {
        let source = format!("Map {{\n    a: Town\n    b: Town // 📍\n    {extra}\n}}");
        let err = schema.parse("map.graaf", &source).unwrap_err();
        assert_eq!(err.document(), Path::new("map.graaf"));
        assert_eq!(err.path(), "nodes[1].kind.Town", "{err}");
        assert_eq!(&source[err.span()], &extra[..1]);
        assert!(err.to_string().contains("payload"), "{err}");
    }
}

#[test]
fn the_kind_token_has_its_own_range_for_every_payload_shape() {
    let schema = Schema::from_str_at(
        "map.schema.graaf",
        r#"Schema {
        name: "Map" Town: Unit Port: Node("String") Stop: Record { line: "u8" }
    }"#,
    )
    .unwrap();
    let text = r#"Map { node entry: Town b: Port("🚢") c: Stop { line: 42 } }"#;
    let (_, spans) = schema.parse_with_spans("map.graaf", text).unwrap();
    for (i, name) in ["Town", "Port", "Stop"].iter().enumerate() {
        let path = format!("nodes[{i}].kind");
        assert_eq!(&text[spans[&path].clone()], *name);
    }
    assert_eq!(&text[spans["nodes[2].kind.Stop.line"].clone()], "42");
}

#[test]
fn rules_require_named_flags_in_both_source_formats() {
    for flags in ["[]", "[true]", "[false,true]", "[false,false,true]"] {
        let graaf = format!(r#"Schema {{ name: "Map" rules: {flags} Town: Unit }}"#);
        let json = format!(r#"{{"name":"Map","rules":{flags},"kinds":[],"relations":[]}}"#);
        for (text, result) in [
            (&graaf, Schema::from_str_at("rules", &graaf)),
            (&json, Schema::from_json_at("rules", &json)),
        ] {
            let error = result.unwrap_err();
            assert_eq!(error.path(), "rules", "{error}");
            assert_eq!(error.document(), Path::new("rules"));
            assert_eq!(&text[error.span()], flags);
        }
        assert!(serde_json::from_str::<Schema>(&json).is_err());
    }
}

#[test]
fn json_definitions_require_named_fields_at_each_level() {
    for (text, path) in [
        (r#"["Map",{},[],[]]"#, "$"),
        (
            r#"{"name":"Map","kinds":[["Town","Unit"]],"relations":[]}"#,
            "kinds[0]",
        ),
        (
            r#"{"name":"Map","kinds":[{"name":"Town","definition":"Unit"}],"relations":[["Town","Town",{"edge":"road"}]]}"#,
            "relations[0]",
        ),
    ] {
        let err = Schema::from_json_at("map.json", text).unwrap_err();
        assert_eq!(err.path(), path, "{err}");
        assert_eq!(err.document(), Path::new("map.json"));
        assert!(text[err.span()].starts_with('['));
        assert!(serde_json::from_str::<Schema>(text).is_err());
    }
}

#[test]
#[cfg(feature = "analysis")]
fn the_same_code_graph_answers_the_same_queries_with_either_schema() {
    use graaf::{Analyze, GraphSchema};

    let source = include_str!("../examples/codebase/codebase.graaf");
    let schema = Schema::load("examples/codebase/codebase.schema.graaf").unwrap();
    let (graph, spans) = schema.parse_with_spans("code.graaf", source).unwrap();
    let native = graaf::from_str_at::<code::Codebase>("code.graaf", source).unwrap();
    let checked = graph.checked();
    assert_eq!(graph.name(), "Codebase");
    assert!(std::ptr::eq(graph.nodes(), checked.graph().nodes()));
    assert!(std::ptr::eq(graph.edges(), checked.graph().edges()));
    let file = checked.analysis();
    let rust = native.analysis();
    assert_eq!(
        file.topological_order().unwrap(),
        rust.topological_order().unwrap()
    );
    assert_eq!(
        file.strongly_connected_components(),
        rust.strongly_connected_components()
    );
    for x in graph.nodes() {
        let start = file.node(x.id).unwrap();
        assert_eq!(start, rust.node(x.id).unwrap());
        assert!(std::ptr::eq(
            graph.outgoing(start.index()),
            checked.links_from(start)
        ));
        assert_eq!(file.reachable_from(start), rust.reachable_from(start));
        for y in graph.nodes() {
            let end = file.node(y.id).unwrap();
            assert_eq!(
                file.shortest_path(start, end),
                rust.shortest_path(start, end)
            );
        }
    }

    let start = file.node("parse").unwrap();
    let end = file.node("verify").unwrap();
    let uses = file.select(|edge| edge.kind == "uses");
    let path = uses.shortest_path(start, end).unwrap();
    let native_uses = rust.select(|edge| matches!(edge.relation, code::Relation::Uses { .. }));
    assert_eq!(path, native_uses.shortest_path(start, end).unwrap());
    let index = path.edges()[0].index();
    assert_eq!(index, 2);
    let key = format!("edges[{index}].relation.uses.kind");
    assert_eq!(&source[spans[&key].clone()], r#""call""#);
}

#[test]
#[cfg(feature = "analysis")]
fn a_cycle_and_a_selection_keep_the_original_parallel_arrow_positions() {
    use graaf::Analyze;

    let schema = Schema::from_str_at(
        "map.schema.graaf",
        r#"Schema { name: "Map" Town: Unit Town -edge("road")-> Town Town -edge("rail")-> Town }"#,
    )
    .unwrap();
    let source = "Map { a: Town b: Town a -road-> b a -rail-> b -rail-> a }";
    let (graph, spans) = schema.parse_with_spans("map.graaf", source).unwrap();
    let all = graph.checked().analysis();
    let a = all.node("a").unwrap();
    let b = all.node("b").unwrap();
    assert_eq!(all.successors(a).count(), 2);
    assert_eq!(all.shortest_path(a, b).unwrap().edges()[0].index(), 0);
    let rail = all.select(|edge| edge.kind == "rail");
    let cycle = rail.topological_order().unwrap_err();
    assert_eq!(cycle.witness().nodes(), &[a, b, a]);
    assert_eq!(
        cycle
            .witness()
            .edges()
            .iter()
            .map(|edge| edge.index())
            .collect::<Vec<_>>(),
        [1, 2]
    );
    assert_eq!(cycle.path, "edges[2].to");
    assert_eq!(&source[spans[&cycle.path].clone()], "a");
    assert_eq!(
        all.select(|edge| edge.kind == "road")
            .topological_order()
            .unwrap(),
        [a, b]
    );
}

#[cfg(feature = "proofs")]
#[test]
fn a_relationship_named_pass_is_not_an_outcome() {
    use graaf::{Analyze, Claim, Requirement, Verdict};

    let schema = Schema::from_str_at(
        "release.schema.graaf",
        r#"Schema { name: "Release" Step: Unit Step -edge("pass")-> Step }"#,
    )
    .unwrap();
    let graph = schema
        .parse(
            "release.graaf",
            "Release { entry: a a: Step b: Step a -pass-> b }",
        )
        .unwrap();
    let view = graph.checked().analysis();
    assert!(matches!(
        view.prove(Claim::Reachable { from: "a", to: "b" }).unwrap(),
        Verdict::Proven(_)
    ));
    let requires = Requirement::new("a", "pass").unwrap();
    let error = view
        .prove(Claim::Arrival {
            at: "b",
            requires: &requires,
        })
        .unwrap_err();
    assert_eq!(error.path, "requires");
    assert_eq!(error.message, "unknown outcome 'pass'");
}
