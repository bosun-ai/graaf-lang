use graaf::{Edge, GraphSchema, Node, NodeKind, Ports};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize, PartialEq, GraphSchema, JsonSchema)]
#[serde(deny_unknown_fields)]
#[graaf(name = "Pipeline", require(reachable, acyclic, unique_edges))]
#[graaf(header(title), footer(layout))]
struct Build {
    title: String,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    params: std::collections::BTreeMap<String, Input>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    layout: Option<String>,
    #[graaf(entry)]
    first: String,
    #[graaf(nodes)]
    jobs: Vec<Job>,
    #[graaf(edges)]
    links: Vec<Link>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Node, JsonSchema)]
struct Job {
    #[graaf(id)]
    key: String,
    #[serde(flatten)]
    #[graaf(kind)]
    action: Action,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    label: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, NodeKind, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Action {
    ShellCommand(String),
    #[serde(rename = "approval")]
    Review {
        reviewers: Vec<String>,
        needed: u8,
    },
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Edge, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Link {
    #[graaf(from)]
    source: String,
    #[graaf(to)]
    target: String,
    #[graaf(ports)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    on: Option<Outcome>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Ports, JsonSchema)]
enum Outcome {
    Success,
    Failure,
}

const PIPELINE: &str = r#"
Pipeline {
    title: "Ship 🚀"
    entry: check
    // Ordered transitions, with a forward reference.
    check.success -> review -> release
    check.failure -> notify

    check: ShellCommand("cargo test") with { label: "Verify" }
    review: Review { reviewers: ["Ada", "Grace"], needed: 2 }
    release: ShellCommand("ship")
    notify: ShellCommand("explain")
}
"#;

#[test]
fn a_consumer_can_follow_transitions_in_declaration_order_and_reopen_the_document() {
    let checked = graaf::from_str::<Build>(PIPELINE).unwrap();
    let build = checked.graph();
    assert_eq!(build.first, "check");
    assert_eq!(build.title, "Ship 🚀");
    assert_eq!(build.jobs[0].label.as_deref(), Some("Verify"));
    assert_eq!(
        build.jobs[1].action,
        Action::Review {
            reviewers: vec!["Ada".into(), "Grace".into()],
            needed: 2,
        }
    );
    let routes: Vec<_> = checked
        .outgoing(0)
        .map(|(target, link)| (build.jobs[target].key.as_str(), link.on.as_ref()))
        .collect();
    assert_eq!(
        routes,
        [
            ("review", Some(&Outcome::Success)),
            ("notify", Some(&Outcome::Failure))
        ]
    );
    assert_eq!(build.links[1].source, "review");
    assert_eq!(build.links[1].target, "release");
    let printed = graaf::to_string(build).unwrap();
    let mut stream = Vec::new();
    graaf::to_writer(&mut stream, build).unwrap();
    assert_eq!(stream, printed.as_bytes());
    assert!(printed.contains("check -success-> review"));
    assert!(printed.contains("review: Review"));
    let reopened = graaf::from_str::<Build>(&printed).unwrap();
    assert_eq!(reopened.graph(), build);
    assert_eq!(graaf::to_string(reopened.graph()).unwrap(), printed);
}

#[test]
fn invalid_connections_are_located_at_the_source() {
    for (from, to, fragment, reason) in [
        ("-> notify", "-> ghost", "ghost", "unknown"),
        ("entry: check", "entry: gone", "gone", "unknown"),
        ("check.failure -> notify", "", "notify", "unreachable"),
        (
            "check.failure -> notify",
            "release -> check\ncheck.failure -> notify",
            "check",
            "cycle",
        ),
        (
            "-> notify",
            "-> notify\ncheck -> notify",
            "notify",
            "duplicate",
        ),
        ("check.failure", "check.typo", "typo", "port"),
        (
            "notify: ShellCommand",
            "check: ShellCommand",
            "check",
            "duplicate",
        ),
    ] {
        let source = PIPELINE.replace(from, to);
        let error = graaf::from_str::<Build>(&source).unwrap_err();
        assert!(error.to_string().contains(reason), "{source}\n{error}");
        assert!(source[error.span()].contains(fragment), "{error:?}");
    }
}

#[test]
fn schema_consumers_see_serde_names_and_graph_constraints_together() {
    let native: schemars::Schema = graaf_schemars::schema_for::<Build>();
    let mut plain = schemars::schema_for!(Build);
    plain.insert(
        "x-graaf".into(),
        serde_json::json!(graaf::schema_for!(Build)),
    );
    // Interop adds pointers to payloads without changing the Serde schema.
    let mut without_pointers = native.as_value().clone();
    for collection in ["kinds", "ports"] {
        for variant in without_pointers["x-graaf"][collection]
            .as_array_mut()
            .unwrap()
        {
            if let Some(schema) = variant.as_object_mut().unwrap().remove("payload_schema") {
                assert!(
                    native
                        .as_value()
                        .pointer(&schema["$ref"].as_str().unwrap()[1..])
                        .is_some()
                );
            }
        }
    }
    assert_eq!(&without_pointers, plain.as_value());
    let schema = native.as_value();
    assert_eq!(schema["properties"]["title"]["type"], "string");
    let graph = &schema["x-graaf"];
    assert_eq!(graph["name"], "Pipeline");
    assert_eq!(graph["nodes"], "jobs");
    assert_eq!(graph["entry"], "first");
    assert_eq!(graph["kinds"][0]["field"], "shell_command");
    assert_eq!(graph["kinds"][1]["field"], "approval");
    assert_eq!(graph["rules"]["acyclic"], true);
    assert_eq!(graaf::schema_for!(Build).edges, "links");
}

#[test]
fn punctuation_and_escapes_inside_scripts_survive_formatting() {
    for s in [
        "hello\nworld",
        "echo '{{x}}' -> {\n  indented\n\n}",
        "a\n\n",
        "a\r\nb",
        "\n\n\n",
        "\"\"\"\n",
        "🚀\\\"xx",
    ] {
        let source = PIPELINE.replace("\"ship\"", &serde_json::to_string(s).unwrap());
        let build = graaf::from_str::<Build>(&source).unwrap();
        let text = graaf::to_string(build.graph()).unwrap();
        let parsed = graaf::from_str::<Build>(&text).unwrap();
        assert_eq!(
            parsed.graph().jobs[2].action,
            Action::ShellCommand(s.into()),
            "{text}"
        );
    }
}

#[test]
fn malformed_or_conflicting_declarations_are_never_silently_accepted() {
    for (from, to) in [
        ("needed: 2", "needed: 2 needed: 4"),
        ("needed: 2", "needed: 999"),
        ("\"Ada\", \"Grace\"", "\"Ada\"\"Grace\""),
        (
            "check.success -> review",
            "check.success -> review { on: \"Failure\" }",
        ),
        ("label: \"Verify\"", "key: \"new_id\""),
        ("label: \"Verify\"", "approval: {}"),
        ("title:", "jobs: [] title:"),
        (
            "check.success -> review",
            "check -> review { target: \"release\" }",
        ),
        ("entry: check", "entry: check entry: review"),
        ("Pipeline {", "Other {"),
        ("title:", "typo:"),
    ] {
        let source = PIPELINE.replace(from, to);
        assert!(graaf::from_str::<Build>(&source).is_err(), "{source}");
    }
}

#[test]
fn an_entry_named_entry_is_unambiguous_with_explicit_node_syntax() {
    let source = PIPELINE
        .replace("check", "entry")
        .replace("entry: ShellCommand", "node entry: ShellCommand");
    let graph = graaf::from_str::<Build>(&source).unwrap();
    assert_eq!(graph.graph().first, "entry");
    let text = graaf::to_string(graph.graph()).unwrap();
    assert_eq!(
        graaf::from_str::<Build>(&text).unwrap().graph(),
        graph.graph()
    );
}

#[derive(Debug, Deserialize, Serialize, PartialEq, JsonSchema, graaf::Field)]
#[serde(deny_unknown_fields)]
struct Input {
    #[graaf(ty)]
    #[serde(rename = "type")]
    ty: DataType,
    #[graaf(required)]
    required: bool,
    #[graaf(default)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    default: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    description: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, JsonSchema)]
enum DataType {
    Count,
    Path,
}

#[test]
fn input_declarations_remain_typed_and_presentation_stays_below_the_flow() {
    let source = PIPELINE.replace(
        "entry:",
        r#"
        layout: "left-to-right"
        params {
            dest: Path
            workers: Count = 2 with { description: "Parallel jobs" }
            log: Path?
        }
        entry:"#,
    );
    let checked = graaf::from_str::<Build>(&source).unwrap();
    let params = &checked.graph().params;
    assert!(params["dest"].required);
    assert!(!params["log"].required);
    assert!(!params["workers"].required);
    assert_eq!(params["workers"].default, Some(2.into()));
    let text = graaf::to_string(checked.graph()).unwrap();
    assert!(text.starts_with("Pipeline {\n    title:"));
    assert!(text.contains("workers: Count = 2 with { description: \"Parallel jobs\" }"));
    assert!(text.contains("log: Path?"));
    assert!(text.ends_with("    layout: \"left-to-right\"\n}\n"));
    assert_eq!(
        graaf::from_str::<Build>(&text).unwrap().graph(),
        checked.graph()
    );
    for typo in [
        "w: BadType",
        "x: Count x: Path",
        "x: Path with { required: false }",
        "x: Count? = 0",
        "x: Path with { default: 42 }",
    ] {
        let invalid = source.replace("log: Path?", typo);
        assert!(graaf::from_str::<Build>(&invalid).is_err(), "{typo}");
    }
}

#[test]
fn a_required_input_with_a_default_keeps_the_full_record_form() {
    let source = PIPELINE.replace(
        "entry:",
        r#"params: { x: { type: "Count", required: true, default: 3 } } entry:"#,
    );
    let checked = graaf::from_str::<Build>(&source).unwrap();
    let printed = graaf::to_string(checked.graph()).unwrap();
    assert!(printed.contains("params: {"));
    assert_eq!(
        graaf::from_str::<Build>(&printed).unwrap().graph(),
        checked.graph()
    );
}

#[test]
fn long_lists_break_at_element_boundaries() {
    let source = PIPELINE.replace("Grace", &"Grace".repeat(30));
    let graph = graaf::from_str::<Build>(&source).unwrap();
    let text = graaf::to_string(graph.graph()).unwrap();
    assert!(text.contains("reviewers: [\n"));
    assert_eq!(
        graaf::from_str::<Build>(&text).unwrap().graph(),
        graph.graph()
    );
}

#[test]
fn ambiguous_adjacent_fields_and_excessive_nesting_are_rejected() {
    for source in [
        PIPELINE.replace("\"Ship 🚀\"\n    entry", "\"Ship 🚀\"entry"),
        PIPELINE.replace("], needed", "]needed"),
        PIPELINE.replace(
            "title:",
            "params: {x: { type: \"Count\" required: truefoo: 2 }} title:",
        ),
        PIPELINE.replace(
            "\"Ship 🚀\"",
            &format!("{}0{}", "[".repeat(65), "]".repeat(65)),
        ),
    ] {
        let error = graaf::from_str::<Build>(&source).expect_err("ambiguous token or deep nesting");
        assert!(source.get(error.span()).is_some());
    }
}

#[test]
fn mapped_and_regular_reads_agree_on_exact_locations_in_utf8_text() {
    let (checked, spans) = graaf::from_str_with_spans::<Build>(PIPELINE).unwrap();
    assert_eq!(
        checked.graph(),
        graaf::from_str::<Build>(PIPELINE).unwrap().graph()
    );
    for (field, slice) in [
        ("title", "\"Ship 🚀\""),
        ("first", "check"),
        ("jobs[1].approval.needed", "2"),
        ("jobs[0].label", "\"Verify\""),
        ("links[0].on", "success"),
        ("links[1].source", "review"),
    ] {
        assert_eq!(&PIPELINE[spans[field].clone()], slice);
    }
    for source in [
        PIPELINE.replace("-> notify", "-> ghost"),
        PIPELINE.replace("needed: 2", "needed: 2000"),
        PIPELINE.replace("ShellCommand(\"ship\")", "Mystery"),
    ] {
        let plain = graaf::from_str::<Build>(&source).unwrap_err();
        let mapped = graaf::from_str_with_spans::<Build>(&source).unwrap_err();
        assert_eq!(plain.span(), mapped.span());
        assert_eq!(plain.to_string(), mapped.to_string());
    }
}

#[test]
fn editor_requests_follow_the_grammar_even_in_an_unfinished_document() {
    use graaf::{Expected, expected};
    for (prefix, role) in [
        (
            "Pipeline { check: ",
            Expected::NodeKind {
                field: Some("check"),
            },
        ),
        (
            "Pipeline { node entry: Sh",
            Expected::NodeKind { field: None },
        ),
        (
            "Pipeline { params { language: Pa",
            Expected::FieldType("params"),
        ),
        ("Pipeline { check.", Expected::Port),
        ("Pipeline { check -> release.suc", Expected::Port),
        (
            "Pipeline { // progress\n check: Review { needed: 2 } check.",
            Expected::Port,
        ),
    ] {
        assert_eq!(expected::<Build>(prefix), Some(role), "{prefix}");
    }
    for prefix in [
        "Other { check: ",
        "Pipeline { entry: ce",
        "Pipeline { title: // unfinished",
        "Pipeline { params { language: Path = // unfinished",
        "Pipeline { retries: 12",
        "Pipeline { visible: true",
        "Pipeline { retries: 1.5",
        "Pipeline { check: // ignore this",
        "Pipeline { check: ShellCommand(\"run.",
        "Pipeline { check: ShellCommand(\"\"\"\n  command: ",
        PIPELINE,
    ] {
        assert_eq!(expected::<Build>(prefix), None, "{prefix}");
    }
}

#[test]
fn checking_out_a_pipeline_with_windows_line_endings_keeps_the_same_commands() {
    let source = PIPELINE.replace(
        "\"ship\"",
        "\"\"\"\n        cargo check\n        cargo test\n        \"\"\"",
    );
    let windows = source.replace('\n', "\r\n");
    let unix = graaf::from_str::<Build>(&source).unwrap();
    let checked = graaf::from_str::<Build>(&windows).unwrap();
    assert_eq!(
        checked.graph().jobs[2].action,
        Action::ShellCommand("cargo check\ncargo test".into())
    );
    assert_eq!(checked.graph(), unix.graph());
    let printed = graaf::to_string(checked.graph()).unwrap();
    let reopened = graaf::from_str::<Build>(&printed).unwrap();
    assert_eq!(reopened.graph(), unix.graph());
}

#[test]
fn diagnostics_name_the_document_and_the_most_specific_field() {
    for (from, to, path) in [
        ("needed: 2", "needed: 700", "jobs[1].approval.needed"),
        ("check.failure", "check.missing", "links[2].on"),
        ("-> notify", "-> missing", "links[2].target"),
        ("needed: 2", "needed: ?", "jobs[1].approval.needed"),
        ("Pipeline {", "Other {", "$"),
        ("Pipeline {", r#"Pipeline { title: "Twice""#, "title"),
        (
            "Pipeline {",
            "Pipeline { params { limit: ? }",
            "params.limit.type",
        ),
        (
            "Pipeline {",
            "Pipeline { params { limit: Count limit: Count }",
            "params.limit",
        ),
        (
            "Pipeline {",
            "Pipeline { params { limit: Count with { required: true } }",
            "params.limit.required",
        ),
        ("label:", "key:", "jobs[0].key"),
        ("label:", "shell_command:", "jobs[0].shell_command"),
        (
            "-> notify",
            r#"-> notify { target: "notify" }"#,
            "links[2].target",
        ),
        ("-> notify", r#"-> notify { on: "Success" }"#, "links[2].on"),
    ] {
        let source = PIPELINE.replace(from, to);
        let error = graaf::from_str::<Build>(&source).unwrap_err();
        assert!(error.to_string().contains("<memory>"), "{error}");
        assert_eq!(error.path(), path, "{error}");
        let named = graaf::from_str_at::<Build>("ci/check.graaf", &source).unwrap_err();
        assert_eq!(named.path(), path);
        assert!(named.to_string().contains("ci/check.graaf"), "{named}");
    }
}

#[test]
fn each_arrow_in_a_chain_selects_its_own_result() {
    let source = PIPELINE.replace(
        "check.success -> review -> release",
        "check -success-> review // middle\n -failure-> release",
    );
    let checked = graaf::from_str::<Build>(&source).unwrap();
    assert_eq!(checked.graph().links[1].on, Some(Outcome::Failure));
    let printed = graaf::to_string(checked.graph()).unwrap();
    assert!(
        printed.contains("check -success-> review -failure-> release"),
        "{printed}"
    );
    assert!(printed.contains("check -failure-> notify"));
    assert_eq!(
        graaf::from_str::<Build>(&printed).unwrap().graph(),
        checked.graph()
    );
}

#[test]
fn conflicting_metadata_points_to_the_reserved_key() {
    for (field, path, key) in [
        (
            "one: ShellCommand(\"pwd\")\n    with {\n        key: \"other\"\n    }",
            "jobs[0].key",
            "key",
        ),
        (
            "one -> two {\n        source: \"other\"\n    }",
            "links[0].source",
            "source",
        ),
        (
            "params { count: Number with {\n        description: \"Test\"\n        type: \"String\"\n    } }",
            "params.count.type",
            "type",
        ),
    ] {
        let source = format!("Pipeline {{\n    {field}\n}}");
        let err = graaf::from_str::<Build>(&source).unwrap_err();
        assert_eq!(err.path(), path);
        assert_eq!(&source[err.span()], key);
    }
}

#[test]
fn an_absent_value_does_not_blame_the_next_field() {
    for (field, path, key) in [
        (
            "one: Review {\n        needed: // absent\n        reviewers: [\"alex\"]\n    }",
            "jobs[0].approval.needed",
            "needed",
        ),
        ("title:\n    entry: a", "title", "title"),
        (
            "one: Review { reviewers: []\n        needed:\n    }",
            "jobs[0].approval.needed",
            "needed",
        ),
        ("entry:\n    check: ShellCommand(\"cmd\")", "first", "entry"),
    ] {
        let source = format!("Pipeline {{\n    {field}\n}}");
        let err = graaf::from_str::<Build>(&source).unwrap_err();
        assert_eq!(err.path(), path, "{err}");
        assert_eq!(&source[err.span()], key, "{err}");
    }
}

#[test]
fn unfinished_declarations_do_not_consume_the_start_of_the_next_node() {
    for (field, path, token) in [
        (
            "one: ShellCommand\n    next: ShellCommand(\"pwd\")",
            "jobs[0].shell_command",
            "ShellCommand",
        ),
        (
            "one ->\n    next: ShellCommand(\"pwd\")",
            "links[0].target",
            "->",
        ),
        (
            "one: Review {\n        needed:\n        \"reviewers\": [\"alex\"]\n    }",
            "jobs[0].approval.needed",
            "needed",
        ),
    ] {
        let source = format!("Pipeline {{\n    {field}\n}}");
        let err = graaf::from_str::<Build>(&source).unwrap_err();
        assert_eq!(err.path(), path, "{err}");
        assert_eq!(&source[err.span()], token, "{err}");
    }
}

#[test]
fn editor_offers_only_the_keys_available_in_the_current_record() {
    use graaf::{Expected, expected};
    for (prefix, path, hidden) in [
        (
            "Pipeline { title: \"ready\" en",
            "",
            &["title", "jobs", "links", "first"][..],
        ),
        ("Pipeline { entry: check ", "", &["first", "entry"]),
        (
            "Pipeline { check: Review { needed: 2 rev",
            "jobs[0].approval",
            &["needed"],
        ),
        (
            "Pipeline { check: Review { reviewers: [{ name: \"//\" ",
            "jobs[0].approval.reviewers[0]",
            &["name"],
        ),
        (
            "Pipeline { check: ShellCommand(\"x\") with { ",
            "jobs[0]",
            &["key", "approval", "shell_command"],
        ),
        ("Pipeline { a -> b { ", "links[0]", &["source", "target"]),
        (
            "Pipeline { a.failure -> b { ",
            "links[0]",
            &["source", "target", "on"],
        ),
        (
            "Pipeline { params { \"a.b\": Path with { ",
            "params[\"a.b\"]",
            &["type", "required", "default"],
        ),
    ] {
        let Some(Expected::Key {
            path: actual,
            excluded,
        }) = expected::<Build>(prefix)
        else {
            panic!("expected record fields at {prefix}");
        };
        assert_eq!(path, actual);
        for key in hidden {
            assert!(excluded.iter().any(|k| k == key), "{prefix}: {excluded:?}");
        }
        assert!(!excluded.iter().any(|k| k == "label"));
    }
    for (prefix, path) in [
        ("Pipeline { title: ", "title"),
        ("Pipeline { layout: t", "layout"),
        (
            "Pipeline { params { language: Path = ",
            "params.language.default",
        ),
        (
            "Pipeline { task: Review { reviewers: ",
            "jobs[0].approval.reviewers",
        ),
        (
            "Pipeline { task: Review { reviewers: [\"Ada\", ",
            "jobs[0].approval.reviewers[1]",
        ),
        (
            "Pipeline { params { language: Path with { label: ",
            "params.language.label",
        ),
        (
            "Pipeline { task: Review { needed: f",
            "jobs[0].approval.needed",
        ),
    ] {
        assert_eq!(
            expected::<Build>(prefix),
            Some(Expected::Value(path.into())),
            "{prefix}"
        );
    }
    for prefix in [
        "Pipeline { check: Review { // ignored",
        "Pipeline { check: Review { needed: // ignored",
        "Pipeline { check: Review { // x\n  title: \"a: ",
        "Pipeline { check: Review { needed: 2 bad: } ",
        "Pipeline { check: Review { needed: 2 // ignore",
    ] {
        assert_eq!(expected::<Build>(prefix), None, "{prefix}");
    }
}

/// Write a title and check that it reads back unchanged. A folded block must
/// hold one paragraph, so its only empty line is a final line break.
fn write_title(value: &str) -> String {
    let source = PIPELINE.replace("\"Ship 🚀\"", &serde_json::to_string(value).unwrap());
    let build = graaf::from_str::<Build>(&source).unwrap();
    assert_eq!(build.graph().title, value);
    let text = graaf::to_string(build.graph()).unwrap();
    let mut bytes = vec![];
    graaf::to_writer(&mut bytes, build.graph()).unwrap();
    assert_eq!(bytes, text.as_bytes());
    for encoded in [text.clone(), text.replace('\n', "\r\n")] {
        let reopened = graaf::from_str::<Build>(&encoded).unwrap();
        assert_eq!(reopened.graph(), build.graph(), "{text}");
        assert_eq!(graaf::to_string(reopened.graph()).unwrap(), text);
    }
    if let Some((_, block)) = text.split_once("title: >\"\"\"\n") {
        let paragraph = value.strip_suffix('\n').unwrap_or(value);
        assert!(!paragraph.contains('\n'), "{text}");
        let (body, _) = block.split_once("\n        \"\"\"\n").unwrap();
        let body = body.strip_suffix('\n').unwrap_or(body);
        assert!(body.lines().all(|line| !line.is_empty()), "{text}");
    }
    text
}

#[test]
fn the_writer_wraps_one_long_paragraph_without_changing_its_value() {
    let interpolation = r#"{{ customer.name | default(value="a long }} fallback with spaces, quotes and punctuation") | upper }}"#;
    let more = "Read all the notes carefully before proposing a change. Then explain what you would change and why it matters. ";
    let link = format!("https://example.test/{}", "word/".repeat(25));
    let code = "\x60a long inline command --with arguments and a | pipe --option 'an argument'\x60";
    for paragraph in [
        more.repeat(6),
        format!("{more}{interpolation} and tell us what happened. {more}"),
        format!("{more}Use {link} for reference. {more}"),
        format!("{more}{code} then continue the explanation. {more}"),
        format!("Café 🚲  {}Use  two   spaces and\ttabs.  ", more.repeat(3)),
    ] {
        for value in [paragraph.clone(), format!("{paragraph}\n")] {
            let text = write_title(&value);
            assert!(text.contains("title: >\"\"\"\n"), "{text}");
            for line in text.lines() {
                assert!(
                    line.chars().count() <= 100
                        || line.contains(&link)
                        || line.contains(interpolation),
                    "{line}"
                );
            }
            for atom in [link.as_str(), interpolation, code] {
                assert_eq!(value.contains(atom), text.contains(atom), "{text}");
            }
        }
    }
}

#[test]
fn the_writer_puts_every_line_of_a_text_on_its_own_line() {
    let more = "Read all the notes carefully before proposing a change. Then explain what you would change and why it matters. ";
    for value in [
        format!("Café 🚲  {}  \n\n{}  \n", more.repeat(2), more.repeat(3)),
        format!("{more}\n{more}"),
        format!("{more}\n\n"),
        format!("\n{more}"),
        format!("{{% if team %}}\n{more}\n    {more}\n{{% endif %}}\n\n\n{more}"),
        "- one\n- two".into(),
    ] {
        let text = write_title(&value);
        let mut block = String::from("title: \"\"\"\n");
        for line in value.split('\n') {
            if !line.is_empty() {
                block.push_str("        ");
            }
            block.push_str(line);
            block.push('\n');
        }
        assert!(text.contains(&format!("{block}        \"\"\"\n")), "{text}");
    }
}

#[test]
fn formatting_keeps_a_hand_written_block_folded_only_for_one_long_paragraph() {
    let long =
        "Explain which callers depend on this behavior\n    and how to reproduce it. ".repeat(5);
    for (body, value) in [
        (long.as_str(), long.replace("\n    ", " ")),
        (
            "One\n    paragraph.\n\n    Another.",
            "One paragraph.\nAnother.".into(),
        ),
        ("One.\n\n\n    Another.", "One.\n\nAnother.".into()),
        (
            "Steps:\n\n    - one\n\n    - two",
            "Steps:\n- one\n- two".into(),
        ),
        (
            "Run:\n\n        cargo test\n\n    Done.",
            "Run:\n    cargo test\nDone.".into(),
        ),
        (
            "{% if team %}\n\n    Hello\n    team.\n\n    {% endif %}",
            "{% if team %}\nHello team.\n{% endif %}".into(),
        ),
        ("One.\n\n    Another.\n", "One.\nAnother.\n".into()),
        (
            "Print\n    \"\"\"this\"\"\".\n\n    Done.",
            "Print \"\"\"this\"\"\".\nDone.".into(),
        ),
    ] {
        let fence = if value.contains("\"\"\"") {
            "\"\"\"\""
        } else {
            "\"\"\""
        };
        let folded = format!(">{fence}\n    {body}\n    {fence}");
        let checked = graaf::from_str::<Build>(&PIPELINE.replace("\"Ship 🚀\"", &folded)).unwrap();
        assert_eq!(checked.graph().title, value);
        let text = write_title(&value);
        assert_eq!(graaf::to_string(checked.graph()).unwrap(), text);
        let mark = if value.contains('\n') { "" } else { ">" };
        assert!(text.contains(&format!("title: {mark}{fence}\n")), "{text}");
    }
}

#[test]
fn a_script_with_its_own_triple_quotes_remains_readable() {
    for size in [3, 4, 5, 6, 7] {
        let quotes = "\"".repeat(size);
        let script =
            format!("python - <<'PY'\nprint({quotes}A literal\nwith two lines{quotes})\nPY\n");
        let source = PIPELINE.replace("\"ship\"", &serde_json::to_string(&script).unwrap());
        let build = graaf::from_str::<Build>(&source).unwrap();
        let text = graaf::to_string(build.graph()).unwrap();
        let fence = "\"".repeat(if size == 5 { 7 } else { size + 1 });
        assert!(text.contains(&format!("ShellCommand({fence}\n")), "{text}");
        assert!(text.contains(&format!("print({quotes}A literal\n")));
        for encoded in [text.clone(), text.replace('\n', "\r\n")] {
            let reopened = graaf::from_str::<Build>(&encoded).unwrap();
            assert_eq!(build.graph(), reopened.graph());
            assert_eq!(graaf::to_string(reopened.graph()).unwrap(), text);
        }
    }
}

#[test]
fn adjacent_triple_quotes_mean_empty_even_at_the_end_of_a_line() {
    let empty = "\"".repeat(6);
    let source = PIPELINE
        .replace("\"Ship 🚀\"", &empty)
        .replace("\"ship\"", &empty);
    for text in [source.clone(), source.replace('\n', "\r\n")] {
        let checked = graaf::from_str::<Build>(&text).unwrap();
        assert_eq!(checked.graph().title, "");
        assert!(
            matches!(&checked.graph().jobs[2].action, Action::ShellCommand(cmd) if cmd.is_empty())
        );
    }
}

#[test]
fn scripts_and_template_expressions_survive_formatting() {
    let argument = "many spaces inside an opaque expression ".repeat(6);
    for value in [
        format!("{{{{ object | default(value='{argument}') }}}}"),
        format!("{{% if {argument} %}}ok{{% endif %}}"),
        format!("{{# {argument} #}}"),
        format!("{{% raw %}}{argument}{{% endraw %}}"),
        format!("{{{{ not_closed {argument}"),
        format!("{{{{ prompt\n{argument}\n}}}}\n{argument}"),
        format!("{{% if\n{argument}\n%}}\n{argument}\n{{% endif %}}"),
        format!("{{% raw %}}\n{argument}\n{{% endraw %}}"),
        format!("{{{{ prompt\n| default(value='{argument}')\n}}}}"),
        format!("#!/bin/sh\nprintf '%s' \\\n    '{argument}'\n"),
        format!("{argument}\r\n{argument}"),
        format!("literal \"\"\" {argument}"),
        "x".repeat(250),
    ] {
        for value in [value.clone(), format!("{value}\n")] {
            let text = write_title(&value);
            assert!(!text.contains(">\"\"\""), "{text}");
            // Without a line break of its own the text stays on the field's line.
            let quoted = !value.contains('\n') || value.contains('\r');
            assert_eq!(quoted, !text.contains("title: \"\"\""), "{text}");
        }
    }
}

#[test]
fn literal_and_folded_blocks_are_read_by_their_own_rules() {
    for (open, title) in [
        ("\"\"\"", "one\ntwo\n\nthree\n"),
        (">\"\"\"", "one two\nthree\n"),
    ] {
        let body = format!("{open}\n    one\n    two\n\n    three\n\n    \"\"\"");
        let source = PIPELINE.replace("\"Ship 🚀\"", &body);
        let (graph, spans) = graaf::from_str_with_spans::<Build>(&source).unwrap();
        assert_eq!(graph.graph().title, title);
        assert_eq!(&source[spans["title"].clone()], body);
    }
    let source = PIPELINE.replace("\"Ship 🚀\"", ">\"\"\"\n    unfinished");
    let error = graaf::from_str_at::<Build>("sample.graaf", &source).unwrap_err();
    assert!(error.to_string().contains("sample.graaf"), "{error}");
    assert!(error.to_string().contains("unterminated"), "{error}");
    assert!(graaf::expected::<Build>("Pipeline { title: >\"\"\"\n  a: ").is_none());
}
