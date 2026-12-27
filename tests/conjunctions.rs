#[path = "../examples/fulfillment/schema.rs"]
mod schema;
use graaf::{Node, Requirement, Requirements};
use schema::Order;

const TEXT: &str = include_str!("../examples/fulfillment/order.graaf");

#[test]
fn every_fact_is_required_on_every_arrival_without_adding_routes() {
    let order = graaf::from_str::<Order>(TEXT).unwrap();
    let graph = order.graph();
    assert_eq!(graph.routes.len(), 3);
    let facts = graph.stages[2].requirements();
    assert_eq!(
        facts,
        &[
            "payment.authorized".parse::<Requirement>().unwrap(),
            "stock.reserved".parse().unwrap()
        ]
    );
    assert!(graph.stages[2].requirement().is_none());
    let json = serde_json::to_value(graph).unwrap();
    assert_eq!(
        json["stages"][2]["requires"],
        serde_json::json!(["payment.authorized", "stock.reserved"])
    );
    let printed = graaf::to_string(graph).unwrap();
    assert!(printed.contains("requires [payment.authorized, stock.reserved]"));
    assert_eq!(graaf::from_str::<Order>(&printed).unwrap().graph(), graph);
    let retry = TEXT.replace(
        "payment -documents",
        "stock -denied-> payment\n    payment -documents",
    );
    graaf::from_str::<Order>(&retry).unwrap();
}

#[test]
fn a_bypass_names_the_actual_element_and_route() {
    for (edge, index, fact) in [
        ("payment -denied-> ship", 0, "payment.authorized"),
        ("payment -authorized-> ship", 1, "stock.reserved"),
    ] {
        let source = TEXT.replace("payment -documents-> ship", edge);
        let error = graaf::from_str_at::<Order>("orders.graaf", &source).unwrap_err();
        assert_eq!(error.path(), format!("stages[2].requires[{index}]"));
        assert_eq!(&source[error.span()], fact);
        assert!(error.to_string().contains("orders.graaf"));
        assert_eq!(&source[error.route()[0].clone()], edge);
    }
}

#[test]
fn singleton_lists_and_legacy_strings_have_the_same_meaning() {
    for clause in ["payment.authorized", "[payment.authorized,]"] {
        let text = TEXT.replace("[payment.authorized, stock.reserved]", clause);
        let order = graaf::from_str::<Order>(&text).unwrap();
        let fact = order.graph().stages[2].requirement().unwrap();
        assert_eq!(fact.node(), "payment");
        assert!(
            graaf::to_string(order.graph())
                .unwrap()
                .contains("requires payment.authorized")
        );
    }
    assert!(Requirements::try_from(Vec::<Requirement>::new()).is_err());
    assert!(serde_json::from_str::<Requirements>("[]").is_err());
    for bad in [
        "[]",
        "[payment.authorized stock.reserved]",
        "[payment.authorized, absent.reserved]",
        "[payment.authorized, stock.documents]",
        "[stock.reserved, , payment.authorized]",
    ] {
        let text = TEXT.replace("[payment.authorized, stock.reserved]", bad);
        let error = graaf::from_str::<Order>(&text).unwrap_err();
        assert!(error.path().starts_with("stages[2].requires"), "{error}");
    }
}

#[cfg(feature = "edit")]
#[test]
fn rename_updates_all_references_including_singleton_lists() {
    for clause in [
        "[payment.authorized, // ok\n stock.reserved]",
        "[stock.reserved]",
    ] {
        let text = TEXT.replace("[payment.authorized, stock.reserved]", clause);
        let doc = graaf::Document::<Order>::parse("order.graaf", &text).unwrap();
        let mut edit = doc.edit();
        edit.rename("stock", "supply").unwrap();
        assert_eq!(
            edit.apply().unwrap().source(),
            text.replace("stock", "supply")
        );
    }
}

#[test]
fn the_checker_matches_lean_for_every_pair_of_required_outcomes() {
    use schema::{Action, Kind, Route, Stage};
    const IDS: [&str; 3] = ["a", "b", "ship"];
    const PORTS: [&str; 2] = ["authorized", "denied"];
    let rows = include_str!("../proofs/conjunctions.txt").lines();
    assert_eq!(rows.clone().count(), 256);
    for (mask, row) in rows.enumerate() {
        let routes = (0..8)
            .filter(|bit| mask & (1 << bit) != 0)
            .map(|bit| {
                let from = bit / 4;
                let to = if bit / 2 % 2 == 0 { 1 - from } else { 2 };
                Route {
                    from: IDS[from].into(),
                    to: IDS[to].into(),
                    kind: if bit % 2 == 0 {
                        Kind::Authorized
                    } else {
                        Kind::Denied
                    },
                }
            })
            .collect();
        let mut order = Order {
            start: "a".into(),
            stages: IDS
                .map(|id| Stage {
                    id: id.into(),
                    action: Action::Authorize,
                    requires: None,
                })
                .into(),
            routes,
        };
        assert_eq!(row.len(), 4);
        for (case, expected) in row.chars().enumerate() {
            let facts = vec![
                Requirement::new("a", PORTS[case / 2]).unwrap(),
                Requirement::new("b", PORTS[case % 2]).unwrap(),
            ];
            order.stages[2].requires = Some(facts.try_into().unwrap());
            assert_eq!(
                graaf::Checked::new(&order).is_ok(),
                expected == '+',
                "mask {mask} case {case}"
            );
        }
    }
}

#[test]
fn completion_and_schema_describe_nonempty_lists() {
    use graaf::Expected;
    assert_eq!(
        graaf::expected::<Order>(
            "Order { entry: a a: Authorize b: Reserve c: Ship requires [a.authorized, "
        ),
        Some(Expected::Requirement(vec!["a", "b"]))
    );
    let json = schemars::schema_for!(Requirements);
    let list = json.as_value()["anyOf"]
        .as_array()
        .unwrap()
        .iter()
        .find(|schema| schema["type"] == "array")
        .unwrap();
    assert_eq!(list["minItems"], 1);
}

#[test]
fn editors_can_change_individual_facts_without_emptying_the_clause() {
    let mut order = graaf::from_str::<Order>(TEXT).unwrap().into_inner();
    let facts = order.stages[2].requires.as_mut().unwrap();
    let all: &mut [Requirement] = facts.as_mut();
    all[1] = "payment.denied".parse().unwrap();
    assert_eq!(
        graaf::Checked::new(order).unwrap_err().path,
        "stages[2].requires[1]"
    );
}
