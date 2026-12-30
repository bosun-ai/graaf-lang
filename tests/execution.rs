use graaf::{Edge, EdgeKind, GraphSchema, Node, NodeKind, Outcomes, Requirement, Violation};
use serde::Deserialize;

#[derive(Debug, Deserialize, GraphSchema)]
struct Release {
    #[graaf(entry)]
    entry: String,
    #[graaf(nodes)]
    nodes: Vec<Step>,
    #[graaf(edges)]
    edges: Vec<Link>,
}

#[derive(Debug, PartialEq, serde::Serialize, Deserialize, Node)]
struct Step {
    #[graaf(id)]
    id: String,
    #[graaf(kind)]
    kind: Action,
    #[graaf(requires)]
    needs: Option<Requirement>,
}

#[derive(Debug, PartialEq, serde::Serialize, Deserialize, NodeKind)]
enum Action {
    Review,
    Run,
}

#[derive(Debug, Deserialize, Edge)]
struct Link {
    #[graaf(from)]
    from: String,
    #[graaf(to)]
    to: String,
    #[graaf(kind)]
    kind: Connection,
}

#[derive(Debug, Deserialize, EdgeKind)]
enum Connection {
    #[graaf(outcome, default)]
    Pass,
    #[graaf(outcome, from(Review))]
    Reject,
    #[graaf(route)]
    Retry,
    DependsOn,
}

const GRAPH: &str = "Release {
    entry: review
    review: Review
    ship: Run requires review.pass
    explain: Run
    review -> ship
    review -reject-> explain -depends_on-> ship
}";

#[test]
fn a_dependency_is_visible_for_traversal_but_never_executes() {
    let checked = graaf::from_str::<Release>(GRAPH).unwrap();
    assert_eq!(checked.outgoing(2).next().unwrap().0, 1);
    let isolation = GRAPH.replace("review -> ship", "");
    assert!(
        graaf::from_str::<Release>(&isolation)
            .unwrap_err()
            .to_string()
            .contains("unreachable")
    );
    let bypass = GRAPH.replace("-depends_on->", "-retry->");
    let error = graaf::from_str::<Release>(&bypass).unwrap_err();
    assert_eq!(error.path(), "nodes[1].needs");
    assert!(
        error
            .to_string()
            .contains("review -reject-> explain -retry-> ship"),
        "{error}"
    );
    assert_eq!(error.route().len(), 2);
}

#[test]
fn plain_and_dotted_arrows_offer_the_declared_steps() {
    let (prefix, _) = GRAPH.split_once("review ->").unwrap();
    for tail in [
        "review ->",
        "review.reject -> ex",
        "ship -retry-> review -> ",
    ] {
        assert_eq!(
            graaf::expected::<Release>(&format!("{prefix}{tail}")),
            Some(graaf::Expected::EdgeTarget(vec![
                "review", "ship", "explain"
            ])),
            "{tail}"
        );
    }
}

#[test]
fn only_results_of_the_declared_producer_can_be_required() {
    for name in ["review.retry", "review.depends_on", "explain.reject"] {
        let err = graaf::from_str::<Release>(&GRAPH.replace("review.pass", name)).unwrap_err();
        assert_eq!(err.path(), "nodes[1].needs");
        assert!(err.to_string().contains("result"), "{err}");
    }
    let hint = graaf::expected::<Release>("Release { build: Run ship: Run requires build.");
    assert_eq!(hint, Some(graaf::Expected::Outcomes(vec!["pass"])));
}

#[derive(Debug, Deserialize, GraphSchema)]
#[graaf(outcomes = incorrect)]
struct Override {
    #[graaf(entry)]
    entry: String,
    #[graaf(nodes)]
    nodes: Vec<Step>,
    #[graaf(edges)]
    edges: Vec<Link>,
}

#[allow(clippy::unnecessary_wraps)]
fn incorrect(_: &Override) -> Result<Vec<Outcomes>, Violation> {
    Ok(vec![
        Outcomes::One("pass"),
        Outcomes::One("reject"),
        Outcomes::Unknown,
    ])
}

#[test]
fn a_custom_outcome_callback_cannot_schedule_structural_relationships() {
    let error = graaf::from_str::<Override>(&GRAPH.replace("Release", "Override")).unwrap_err();
    assert_eq!(error.path(), "edges[2]");
    assert!(error.to_string().contains("structural"), "{error}");
}

#[test]
fn every_two_node_graph_with_one_kind_per_pair_agrees_with_lean() {
    use std::fmt::Write as _;
    let cases = include_str!("../proofs/relations.txt")
        .lines()
        .nth(1)
        .unwrap();
    let arrows = ["", " -> ", " -reject-> ", " -retry-> ", " -depends_on-> "];
    assert_eq!(cases.len(), arrows.len().pow(4));
    for (mut mask, expected) in cases.chars().enumerate() {
        let mut doc = String::from("Release { entry: a a: Review b: Review requires a.pass ");
        for (from, to) in [('a', 'a'), ('a', 'b'), ('b', 'a'), ('b', 'b')] {
            let arrow = arrows[mask % arrows.len()];
            if !arrow.is_empty() {
                write!(doc, "{from}{arrow}{to} ").unwrap();
            }
            mask /= arrows.len();
        }
        doc.push('}');
        let verdict = match graaf::from_str::<Release>(&doc) {
            Ok(_) => '+',
            Err(error) if error.to_string().contains("unreachable") => '?',
            Err(error) => {
                assert!(
                    error.to_string().contains("b requires a.pass"),
                    "{doc}: {error}"
                );
                '-'
            }
        };
        assert_eq!(verdict, expected, "{doc}");
    }
}

#[test]
fn an_unknown_required_result_is_reported_at_the_name() {
    let document = GRAPH.replace("review.pass", "review.pas");
    let error = graaf::from_str::<Release>(&document).unwrap_err();
    assert!(
        error.to_string().contains("unknown outcome 'pas'"),
        "{error}"
    );
    assert_eq!(error.path(), "nodes[1].needs");
    assert_eq!(&document[error.span()], "pas");
}

#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize, GraphSchema)]
struct Workflow {
    #[graaf(nodes)]
    nodes: Vec<Step>,
    #[graaf(edges)]
    edges: Vec<Transition>,
}

#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize, Edge)]
struct Transition {
    #[graaf(from)]
    from: String,
    #[graaf(to)]
    to: String,
    #[graaf(kind)]
    condition: Condition,
}

#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize, EdgeKind)]
#[serde(rename_all = "snake_case")]
enum Condition {
    #[graaf(outcome, default)]
    Passed,
    #[graaf(route)]
    RetryAfter(u16),
    #[graaf(route)]
    Notify { channel: String },
    #[serde(untagged)]
    #[graaf(route)]
    Custom(String),
}

#[test]
fn a_default_fills_only_missing_conditions_and_preserves_free_form_routes() {
    let source = r#"Workflow {
        a: Review b: Run c: Run
        a -> b -retry_after(5)-> c -> a { condition: "{{ ready }}" }
    }"#;
    let task = graaf::from_str::<Workflow>(source).unwrap();
    let edges = &task.graph().edges;
    assert_eq!(edges[0].condition, Condition::Passed);
    assert_eq!(edges[1].condition, Condition::RetryAfter(5));
    assert_eq!(edges[2].condition, Condition::Custom("{{ ready }}".into()));
    let text = graaf::to_string(task.graph()).unwrap();
    assert_eq!(
        task.graph(),
        graaf::from_str::<Workflow>(&text).unwrap().graph()
    );
    let invalid = source.replace("retry_after(5)", "retry_after(-1)");
    assert!(graaf::from_str::<Workflow>(&invalid).is_err());
    let duplicate = source.replace("c -> a", "c -passed-> a");
    assert!(graaf::from_str::<Workflow>(&duplicate).is_err());
}

#[test]
fn splitting_a_mixed_chain_keeps_exactly_the_same_three_connections() {
    let arrows = [
        "->",
        "-passed->",
        "-retry_after(5)->",
        r#"-notify { channel: "ops" }->"#,
    ];
    let load = |edges: &str| {
        let doc = format!("Workflow {{ a: Run b: Run c: Run {edges} }}");
        graaf::from_str::<Workflow>(&doc).unwrap().into_inner()
    };
    for first in arrows {
        for second in arrows {
            for third in arrows {
                let chain = load(&format!("a {first} b {second} c {third} a"));
                let separate = load(&format!("a {first} b\nb {second} c\nc {third} a"));
                assert_eq!(chain.edges.len(), 3);
                assert_eq!(chain, separate);
                let text = graaf::to_string(&chain).unwrap();
                assert_eq!(graaf::from_str::<Workflow>(&text).unwrap().graph(), &chain);
            }
        }
    }
}

#[cfg(feature = "edit")]
#[test]
fn editing_a_custom_route_and_its_endpoint_keeps_the_rest_of_the_connection() {
    let source = r#"Workflow {
        a: Review b: Run c: Run
        a -> b // one shared endpoint
          -> c { condition: // keep this note
            "{{ b.ready }}" }
    }"#;
    let doc = graaf::Document::<Workflow>::parse("workflow.graaf", source).unwrap();
    let mut next = graaf::from_str::<Workflow>(source).unwrap().into_inner();
    next.nodes[1].id = "start".into();
    next.edges[0].to = "start".into();
    next.edges[1].from = "start".into();
    next.edges[1].condition = Condition::Custom("{{ start.ready }}".into());
    let edit = doc.preview(&next).unwrap();
    assert!(!edit.is_rewrite());
    assert_eq!(
        edit.source(),
        source
            .replace("b: Run", "start: Run")
            .replace("-> b", "-> start")
            .replace("b.ready", "start.ready")
    );
}

#[cfg(feature = "edit")]
#[test]
fn preview_keeps_payload_comments_or_marks_a_destructive_change_for_review() {
    let source = r#"Workflow {
        a: Review b: Run
        a -notify { channel: // team
            "ops" }-> b
    }"#;
    let doc = graaf::Document::<Workflow>::parse("workflow.graaf", source).unwrap();
    let mut next = graaf::from_str::<Workflow>(source).unwrap().into_inner();
    next.edges[0].condition = Condition::Notify {
        channel: "alerts".into(),
    };
    let edit = doc.preview(&next).unwrap();
    assert!(!edit.is_rewrite());
    assert_eq!(edit.source(), source.replace("ops", "alerts"));
    next.edges[0].condition = Condition::RetryAfter(3);
    assert!(doc.preview(&next).unwrap().is_rewrite());
}

#[cfg(feature = "edit")]
#[test]
fn an_endpoint_change_cannot_silently_remove_a_comment() {
    let source = "Workflow { a: Review b: Run c: Run a // reason\n -> b }";
    let doc = graaf::Document::<Workflow>::parse("workflow.graaf", source).unwrap();
    let mut next = graaf::from_str::<Workflow>(source).unwrap().into_inner();
    next.edges[0].to = "c".into();
    let edit = doc.preview(&next).unwrap();
    assert!(!edit.is_rewrite());
    assert_eq!(edit.source(), source.replace("-> b", "-> c"));
}
