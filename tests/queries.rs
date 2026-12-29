#![cfg(feature = "proofs")]
#[path = "../examples/fulfillment/schema.rs"]
mod schema;
use graaf::{Analyze, Claim, Edge, EdgeRole, Evidence, Requirement, Verdict};
use schema::Order;

const TEXT: &str = include_str!("../examples/fulfillment/order.graaf");

#[test]
fn topology_and_actual_routes_answer_different_questions() {
    let (graph, spans) = graaf::from_str_with_spans::<Order>(TEXT).unwrap();
    let all = graph.analysis();
    let routes = all.select(|edge| edge.variant().unwrap().role != EdgeRole::Relation);
    let checkpoint = Claim::Checkpoint {
        from: "payment",
        through: "stock",
        to: "ship",
    };
    let Verdict::Counterexample(bypass) = all.prove(checkpoint).unwrap() else {
        panic!("direct relationship")
    };
    assert_eq!(bypass.path.edges()[0].index(), 2);
    assert_eq!(
        &TEXT[bypass.path.edge_spans::<Order>(&spans).unwrap()[0].clone()],
        "payment -documents-> ship"
    );
    let Verdict::Proven(Evidence::Checkpoint { path, without }) = routes.prove(checkpoint).unwrap()
    else {
        panic!("all routes reserve stock")
    };
    assert_eq!(path.nodes().len(), 3);
    assert_eq!(without, [routes.node("payment").unwrap()]);
    let Verdict::Proven(Evidence::Path(path)) = all
        .prove(Claim::Reachable {
            from: "payment",
            to: "ship",
        })
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(path.edges().len(), 1);
    assert_eq!(
        all.prove(Claim::Reachable {
            from: "ship",
            to: "payment"
        })
        .unwrap(),
        Verdict::Unreachable
    );
    assert!(
        matches!(all.prove(Claim::Acyclic).unwrap(), Verdict::Proven(Evidence::Order(order)) if order.len() == 3)
    );
    let fact = Requirement::new("stock", "reserved").unwrap();
    let claim = Claim::Arrival {
        at: "ship",
        requires: &fact,
    };
    assert!(matches!(
        routes.prove(claim).unwrap(),
        Verdict::Unsupported(_)
    ));
    let Verdict::Proven(Evidence::Arrival { trace, states }) = all.prove(claim).unwrap() else {
        panic!()
    };
    assert_eq!(trace.outcomes, [Some("authorized"), Some("reserved")]);
    assert!(states[2].present && !states[2].absent);
    assert!(
        all.prove(Claim::Arrival {
            at: "nowhere",
            requires: &fact
        })
        .is_err()
    );
    let bad = "stock.documents".parse().unwrap();
    assert!(
        all.prove(Claim::Arrival {
            at: "ship",
            requires: &bad
        })
        .is_err()
    );
}

#[test]
fn removing_the_document_clause_cannot_silence_a_caller_policy() {
    let erased = TEXT.replace(" requires [payment.authorized, stock.reserved]", "");
    let fact = "stock.reserved".parse().unwrap();
    let claim = Claim::Arrival {
        at: "ship",
        requires: &fact,
    };
    let source = erased.replace(
        "payment -documents-> ship",
        "stock -denied-> payment\n    payment -authorized-> ship",
    );
    let graph = graaf::from_str::<Order>(&source).unwrap();
    let view = graph.analysis();
    let Verdict::Counterexample(failure) = view.prove(claim).unwrap() else {
        panic!()
    };
    assert_eq!(failure.outcomes, [Some("authorized")]);
    assert_eq!(failure.path.edges()[0].index(), 3);
    let Verdict::Counterexample(cycle) = view.prove(Claim::Acyclic).unwrap() else {
        panic!()
    };
    assert_eq!(cycle.path.nodes().first(), cycle.path.nodes().last());
    assert_eq!(cycle.path.edges().len(), 2);
    let isolated = erased.replace(" -reserved-> ship", "");
    let disconnected = graaf::from_str::<Order>(&isolated).unwrap();
    assert_eq!(
        disconnected.analysis().prove(claim).unwrap(),
        Verdict::Unreachable
    );
}

#[test]
fn a_retry_replaces_the_last_outcome_and_entry_has_none() {
    let text = TEXT
        .replace(" requires [payment.authorized, stock.reserved]", "")
        .replace(
            "payment -documents-> ship",
            "stock -reserved-> stock -denied-> ship",
        );
    let graph = graaf::from_str::<Order>(&text).unwrap();
    let fact = "stock.reserved".parse().unwrap();
    for (at, hops) in [("payment", 0), ("ship", 2)] {
        let claim = Claim::Arrival {
            at,
            requires: &fact,
        };
        let Verdict::Counterexample(trace) = graph.analysis().prove(claim).unwrap() else {
            panic!()
        };
        assert_eq!(trace.path.edges().len(), hops);
        if hops != 0 {
            assert_eq!(trace.outcomes.last(), Some(&Some("denied")));
        }
    }
}
