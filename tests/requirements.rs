#[path = "../examples/release/schema.rs"]
mod schema;
use graaf::{GraphSchema, Requirement};
use schema::{Action, Outcome, Release, Route, Step};
use serde::Deserialize;

const RELEASE: &str = include_str!("../examples/release/release.graaf");

#[test]
fn a_requirement_survives_serde_and_does_not_add_a_route() {
    let checked = graaf::from_str::<Release>(RELEASE).unwrap();
    let graph = checked.graph();
    let fact = graph.steps[0].requirement.as_ref().unwrap();
    assert_eq!((fact.node(), fact.port()), ("review", "pass"));
    assert_eq!(graph.edges.len(), 3);
    assert_eq!(checked.outgoing(1).len(), 2);
    assert_eq!(
        serde_json::to_value(graph).unwrap()["steps"][0]["needs"],
        "review.pass"
    );
    let printed = graaf::to_string(graph).unwrap();
    assert!(printed.contains(r#"requires review.pass with { label: "Publish" }"#));
    let copy = graaf::from_str::<Release>(&printed).unwrap();
    assert_eq!(graaf::to_string(copy.graph()).unwrap(), printed);
    let schema = graaf::schema_for!(Release);
    assert_eq!(schema.requires, Some("needs"));
    assert_eq!(schema.default_port, Some("pass"));
}

#[test]
fn a_new_bypass_reports_the_failing_route_and_the_guard_it_violates() {
    let text = RELEASE.replace("-> explain", "-> explain\n    explain -> build");
    let err = graaf::from_str::<Release>(&text).unwrap_err();
    assert!(
        err.to_string().contains("publish requires review.pass"),
        "{err}"
    );
    assert!(
        err.to_string()
            .contains("review -fail-> explain -> build -> publish"),
        "{err}"
    );
    assert_eq!(err.path(), "steps[0].needs");
    assert_eq!(&text[err.span()], "review.pass");
    assert!(
        err.route()
            .iter()
            .any(|hop| text[hop.clone()].trim() == "explain -> build")
    );
    let mapped = graaf::from_str_with_spans::<Release>(&text).unwrap_err();
    assert_eq!(mapped.route(), err.route());
}

#[test]
fn the_latest_outcome_wins_even_after_a_retry() {
    let good = RELEASE.replace("-> explain", "-> explain -> review");
    graaf::from_str::<Release>(&good).unwrap();
    let bad = RELEASE
        .replace("review -> build -> publish", "review -> build -> review")
        .replace("-> explain", "-> explain -> publish");
    assert!(graaf::from_str::<Release>(&bad).is_err());
}

#[test]
fn invalid_requirements_never_disappear_into_metadata() {
    for bad in [
        "missing.pass",
        "review.typo",
        "review.limit",
        "review",
        "review.pass requires build.pass",
        "review.pass.unknown",
    ] {
        let text = RELEASE.replace("review.pass", bad);
        assert!(graaf::from_str::<Release>(&text).is_err(), "{bad}");
    }
    let hidden = RELEASE.replace(
        "requires review.pass with {",
        r#"with { needs: "review.pass","#,
    );
    assert!(graaf::from_str::<Release>(&hidden).is_err());
    let disconnected = RELEASE.replace(" -> publish", "");
    assert!(
        graaf::from_str::<Release>(&disconnected)
            .unwrap_err()
            .to_string()
            .contains("unreachable")
    );
    let first = RELEASE.replace("entry: review", "entry: publish");
    assert!(graaf::from_str::<Release>(&first).is_err());
}

#[test]
fn the_checker_rejects_a_bypass_in_an_edited_graph() {
    let mut graph = graaf::from_str::<Release>(RELEASE).unwrap().into_inner();
    graph.edges.push(Route {
        from: "explain".into(),
        to: "publish".into(),
        on: None,
    });
    let err = graaf::Checked::new(graph).unwrap_err();
    assert_eq!(err.path, "steps[0].needs");
    assert!(
        err.to_string()
            .contains("review -fail-> explain -> publish")
    );
}

#[test]
fn editor_completion_and_reference_names_follow_the_document_grammar() {
    let source = "Release { entry: a a: Check b: Check requires ";
    assert_eq!(
        graaf::expected::<Release>(source),
        Some(graaf::Expected::Requirement(vec!["a"]))
    );
    assert_eq!(
        graaf::expected::<Release>(&format!("{source}a.pa")),
        Some(graaf::Expected::Outcome)
    );
    let schema = graaf::schema_for!(Release);
    assert!(
        schema
            .ports
            .iter()
            .any(|port| port.name == "limit" && port.route_only)
    );
    let as_id = RELEASE.replace("build", "requires");
    graaf::from_str::<Release>(&as_id).unwrap();
    let joined = RELEASE.replace(") requires", ")requires");
    assert!(graaf::from_str::<Release>(&joined).is_err());
    for name in [
        "",
        ".",
        "a",
        ".pass",
        "a.",
        "a.b.c",
        "a-.b.c",
        "foo..bar",
        "a.3",
        "x/42.pass",
        "a. b",
    ] {
        assert!(name.parse::<Requirement>().is_err(), "{name}");
    }
    assert!(Requirement::new("check-2", "needs_review").is_ok());
}

#[test]
fn the_schema_describes_the_same_reference_as_the_wire_format() {
    let data = schemars::schema_for!(Requirement);
    let schema = data.as_value();
    assert_eq!(schema["type"], "string");
    assert!(
        schema["pattern"]
            .as_str()
            .is_some_and(|pattern| pattern.contains(r"\.")),
        "{schema}"
    );
}

#[test]
fn named_documents_keep_their_path_for_syntax_payload_and_rule_failures() {
    use std::{error::Error, path::Path};
    let path = Path::new("tasks/release.graaf");
    for (before, after, field) in [
        ("review.pass", "review.", "steps[0].needs"),
        ("review.pass", "review.no", "steps[0].needs"),
        ("review.pass", "typo.pass", "steps[0].needs"),
        ("entry: review", "entry: !", "start"),
        ("review -fail", "review -broken", "edges[2].on"),
        ("label: \"Publish\"", "label: 1", "steps[0].label"),
        ("-> explain", "-> missing", "edges[2].to"),
    ] {
        let source = RELEASE.replace(before, after);
        let err = graaf::from_str_at::<Release>(path, &source).unwrap_err();
        assert_eq!(err.document(), path);
        assert!(err.to_string().contains("tasks/release.graaf"), "{err}");
        assert_eq!(err.path(), field, "{err}");
    }
    let missing = graaf::from_file::<Release>(path).unwrap_err();
    assert_eq!(missing.document(), path);
    assert_eq!(missing.path(), "$");
    assert!(missing.source().unwrap().is::<std::io::Error>());
    let wrong = graaf::from_file::<Release>(file!()).unwrap_err();
    assert_eq!(wrong.document(), Path::new(file!()));
    assert_eq!(wrong.path(), "$");
    let mut invalid = graaf::from_str::<Release>(RELEASE).unwrap().into_inner();
    invalid.edges[0].from = "a b".into();
    assert_eq!(
        graaf::to_string(&invalid).unwrap_err().path(),
        "edges[0].from"
    );
}

#[derive(Debug, Deserialize, GraphSchema)]
#[graaf(outcomes = results)]
struct Fallback {
    #[graaf(entry)]
    start: String,
    #[graaf(nodes)]
    steps: Vec<Step>,
    #[graaf(edges)]
    edges: Vec<Route>,
    mode: String,
}

fn results(graph: &Fallback) -> Result<Vec<graaf::Outcomes>, graaf::Violation> {
    use graaf::Outcomes;
    match graph.mode.as_str() {
        "ambiguous" => Ok(vec![Outcomes::AnyOf(&["pass", "fail"])]),
        "disabled" => Ok(vec![Outcomes::AnyOf(&[])]),
        "missing" => Ok(Vec::new()),
        "typo" => Ok(vec![Outcomes::One("ok")]),
        "unknown" => Ok(vec![Outcomes::Unknown]),
        _ => Err(graaf::Violation::at("mode", "unsupported behavior")),
    }
}

#[test]
fn routing_fallbacks_cannot_prove_success_and_broken_host_rules_fail_closed() {
    let source = r#"Fallback { mode: "ambiguous" entry: review review: Check ship: Check requires review.pass review -> ship }"#;
    for (mode, field, reason) in [
        ("ambiguous", "steps[1].needs", "review -fail-> ship"),
        ("disabled", "steps[1].needs", "unreachable"),
        ("unknown", "steps[1].needs", "ship requires review.pass"),
        ("missing", "edges", "one outcome"),
        ("typo", "edges[0]", "unknown outcome"),
        ("unsupported", "mode", "unsupported behavior"),
    ] {
        let error = graaf::from_str::<Fallback>(&source.replace("ambiguous", mode)).unwrap_err();
        assert_eq!(error.path(), field);
        assert!(error.to_string().contains(reason), "{error}");
    }
    let no_requirements = source
        .replace(" requires review.pass", "")
        .replace("ambiguous", "unsupported");
    graaf::from_str::<Fallback>(&no_requirements).unwrap();
}

// Each row is an edge set. Columns select the entry, producer, target and
// required port. The Lean model regenerates the expectations in proofs/check.
#[test]
fn every_two_node_graph_agrees_with_lean_and_every_reported_route_replays() {
    const NODES: [&str; 2] = ["a", "b"];
    const PORTS: [&str; 2] = ["pass", "fail"];
    let rows = include_str!("../proofs/decisions.txt").lines();
    assert_eq!(rows.clone().count(), 256);
    for (mask, row) in rows.enumerate() {
        let edges = (0..8)
            .filter(|&bit| mask & (1 << bit) != 0)
            .map(|bit| Route {
                from: NODES[bit / 4].into(),
                to: NODES[bit / 2 % 2].into(),
                on: Some(if bit % 2 == 0 {
                    Outcome::Pass
                } else {
                    Outcome::Fail
                }),
            })
            .collect();
        let mut graph = Release {
            start: String::new(),
            steps: vec![],
            edges,
        };
        assert_eq!(row.len(), 16);
        for (case, expected) in row.chars().enumerate() {
            let entry = NODES[case / 8];
            let producer = NODES[case / 4 % 2];
            let target = NODES[case / 2 % 2];
            let port = PORTS[case % 2];
            graph.start = entry.into();
            graph.steps = NODES
                .map(|id| Step {
                    id: id.into(),
                    kind: Action::Check,
                    requirement: (id == target).then(|| Requirement::new(producer, port).unwrap()),
                    label: None,
                })
                .into();
            let actual = match graaf::Checked::new(&graph) {
                Ok(_) => '+',
                Err(error) if error.message.contains("unreachable") => '?',
                Err(error) => {
                    assert!(error.message.contains(" requires "), "{error}");
                    let mut current = entry;
                    let mut last = None;
                    for &index in error.route() {
                        let edge = &graph.edges[index as usize];
                        assert_eq!(edge.from, current);
                        if current == producer {
                            last = graaf::Edge::port(edge);
                        }
                        current = &edge.to;
                    }
                    assert_eq!(current, target);
                    assert_ne!(last, Some(port));
                    '-'
                }
            };
            #[cfg(feature = "proofs")]
            check_query(&mut graph, producer, port, target, expected);
            assert_eq!(
                actual, expected,
                "mask {mask}, entry {entry}, {target} requires {producer}.{port}"
            );
        }
    }
}

// Parsing one connection should keep the diagnostic payload off the hot path.
#[test]
fn detailed_route_errors_stay_small_for_successful_reads() {
    assert!(size_of::<Result<&Release, graaf::Error>>() <= 2 * size_of::<usize>());
    let text = RELEASE.replace("-> explain", "-> explain -> publish");
    let error = graaf::from_str_at::<Release>("release.graaf", &text).unwrap_err();
    assert_eq!(error.route().len(), 2);
    assert_eq!(error.path(), "steps[0].needs");
    let cause = std::error::Error::source(&error).unwrap();
    assert_eq!(
        cause.downcast_ref::<graaf::Violation>().unwrap().route(),
        [2, 3]
    );
}

#[cfg(feature = "proofs")]
#[test]
fn caller_policies_distinguish_ambiguous_disabled_and_unmodelled_routes() {
    use graaf::{Analyze, Claim, Verdict};
    let fact = "review.pass".parse().unwrap();
    let claim = Claim::Arrival {
        at: "ship",
        requires: &fact,
    };
    for mode in ["ambiguous", "disabled", "unsupported", "missing"] {
        let text = format!(
            "Fallback {{ mode: \"{mode}\" entry: review review: Check ship: Check review -> ship }}"
        );
        let graph = graaf::from_str::<Fallback>(&text).unwrap();
        let decision = graph.analysis().prove(claim);
        match mode {
            "ambiguous" => assert!(
                matches!(decision,Ok(Verdict::Counterexample(trace)) if trace.outcomes == [Some("fail")])
            ),
            "disabled" => assert_eq!(decision.unwrap(), Verdict::Unreachable),
            "unsupported" => {
                assert!(
                    matches!(decision, Ok(Verdict::Unsupported(cause)) if cause.path == "mode")
                );
            }
            _ => assert_eq!(decision.unwrap_err().path, "edges"),
        }
    }
}

#[cfg(feature = "proofs")]
fn check_query(graph: &mut Release, producer: &str, port: &str, target: &str, expected: char) {
    use graaf::{Analyze, Claim, Verdict};
    graph
        .steps
        .iter_mut()
        .for_each(|step| step.requirement = None);
    let graph = graaf::Checked::new(&*graph).unwrap();
    let fact = Requirement::new(producer, port).unwrap();
    let decision = graph
        .analysis()
        .prove(Claim::Arrival {
            at: target,
            requires: &fact,
        })
        .unwrap();
    let code = match decision {
        Verdict::Proven(_) => '+',
        Verdict::Counterexample(trace) => {
            let mut node = graph.graph().start.as_str();
            let mut latest = None;
            for (i, outcome) in trace.path.edges().iter().zip(&trace.outcomes) {
                let edge = &graph.graph().edges[i.index()];
                assert_eq!(edge.from, node);
                assert_eq!(*outcome, graaf::Edge::port(edge));
                if node == producer {
                    latest = *outcome;
                }
                node = &edge.to;
            }
            assert_eq!(node, target);
            assert_ne!(latest, Some(port));
            '-'
        }
        Verdict::Unreachable => '?',
        Verdict::Unsupported(reason) => panic!("{reason}"),
    };
    assert_eq!(code, expected);
}
