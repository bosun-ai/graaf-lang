use graaf::{Edge, GraphSchema, Node, NodeKind, Ports};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize, PartialEq, GraphSchema, JsonSchema)]
#[serde(deny_unknown_fields)]
#[graaf(name = "Pipeline", require(reachable, acyclic, unique_edges))]
struct Build {
    title: String,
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
    assert!(printed.contains("check.success -> review"));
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
    let schema = graaf_schemars::schema_for::<Build>();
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
