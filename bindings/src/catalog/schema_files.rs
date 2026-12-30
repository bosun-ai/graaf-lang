use crate::GRAPHS;
use serde_json::{Value, json};

const SCHEMA: &str = include_str!("../../fixtures/library.schema.graaf");
const SOURCE: &str = include_str!("../../fixtures/library.graaf");

fn call(request: &Value) -> Value {
    serde_json::from_str(&GRAPHS.call(&request.to_string())).unwrap()
}

#[test]
fn schema_files_work_in_an_empty_registry_by_default() {
    let registry = graaf_bindings::Registry::new([]);
    let request =
        json!({"op":"schema_from_str_at","document":"library.schema.graaf","source":SCHEMA});
    let reply: Value = serde_json::from_str(&registry.call(&request.to_string())).unwrap();
    assert_eq!(reply["ok"]["name"], "Library", "{reply}");
    let named = registry.call(r#"{"op":"parse","schema":"Library","source":"Library {}"}"#);
    assert!(
        named.contains("expected a registered graph type"),
        "{named}"
    );
}

#[test]
fn a_file_cannot_weaken_the_registered_dag() {
    let mut request = json!({
        "op": "schema_parse",
        "source": "Dag { entry: a a: Node b: Node }",
        "args": {"definition": {"name": "Dag", "rules": {}, "kinds": [{"name": "Node", "definition": "Unit"}], "relations": []}}
    });
    let accepted = call(&request);
    assert_eq!(accepted["ok"]["name"], "Dag", "{accepted}");
    request["schema"] = json!("Dag");
    assert!(call(&request).get("error").is_some());
    let named = call(&json!({"op": "parse", "schema": "Dag", "source": request["source"]}));
    assert_eq!(named["error"]["path"], "nodes[1].id", "{named}");
}

#[test]
fn the_host_chooses_whether_to_accept_schema_documents() {
    let request =
        json!({"op":"schema_from_str_at","document":"library.schema.graaf","source":SCHEMA});
    let closed = graaf_bindings::Registry::new([]).registered_only();
    assert!(
        closed
            .call(&request.to_string())
            .contains("expected a registered graph type")
    );
    let definition = call(&request)["ok"].take();
    assert_eq!(definition["name"], "Library");
    for (from, to, matches) in [
        ("Author", "Book", json!(["owns"])),
        ("Publisher", "Edition", json!(["owns"])),
        ("Author", "Edition", json!([])),
    ] {
        let reply = call(
            &json!({"op":"schema_suggest_edges", "args":{"definition":definition, "source_kind":from, "target_kind":to}}),
        );
        assert_eq!(reply["ok"], matches, "{reply}");
    }
    let parse = |source: &str, data: &Value| {
        call(&json!({
            "op":"schema_parse", "document":"book.graaf", "source":source,
            "args":{"definition":data}
        }))
    };
    let graph = parse(SOURCE, &definition);
    assert_eq!(graph["ok"]["edges"][1]["payload"]["since"], 1971, "{graph}");
    let crossed = parse(&SOURCE.replace("-> book", "-> first"), &definition);
    assert_eq!(crossed["error"]["path"], "edges[0].relation");

    let mut broken = definition;
    broken["relations"][0]["to"] = json!("Missing");
    let error = parse(SOURCE, &broken);
    assert!(error.get("error").is_some(), "{error}");
    assert_eq!(
        call(&json!({"op":"schemas"}))["ok"],
        json!(["Graph", "Dag", "Multigraph"])
    );
}

#[test]
fn the_derived_and_loaded_dag_agree_on_every_three_node_edge_set() {
    use std::fmt::Write;

    let schema = graaf::Schema::from_str_at(
        "dag.schema.graaf",
        r#"Schema {
        name: "Dag"
        rules: { reachable: true, acyclic: true, unique_edges: true }
        Node: Unit
        Node -edge("pass")-> Node
    }"#,
    )
    .unwrap();

    let nodes = ["a", "b", "c"];
    for mask in 0..(1 << 9) {
        let mut source = String::from("Dag { entry: a a: Node b: Node c: Node");
        for (i, from) in nodes.iter().enumerate() {
            for (j, to) in nodes.iter().enumerate() {
                if mask & (1 << (3 * i + j)) != 0 {
                    write!(source, " {from} -pass-> {to}").unwrap();
                }
            }
        }
        source.push_str(" }");
        let typed = graaf::from_str_at::<super::Dag>("dag.graaf", &source);
        let dynamic = schema.parse("dag.graaf", &source);
        match (typed, dynamic) {
            (Ok(checked), Ok(graph)) => {
                assert_eq!(
                    graaf::to_string(checked.graph()).unwrap(),
                    graph.to_string()
                );
                for i in 0..nodes.len() {
                    let node = checked.node_at(i).unwrap();
                    assert_eq!(checked.links_from(node), graph.outgoing(i));
                }
            }
            (Err(a), Err(b)) => {
                assert_eq!(a.path(), b.path(), "{source}");
                assert_eq!(a.span(), b.span(), "{source}");
                assert_eq!(a.route(), b.route(), "{source}");
            }
            _ => panic!("readers disagree on {source}"),
        }
    }
}

#[cfg(feature = "generate")]
#[test]
fn a_registry_only_advertises_the_operations_it_accepts() {
    let closed = graaf_bindings::Registry::new([]).registered_only();
    assert!(closed.contract().get("schema_methods").is_none());
    assert!(
        GRAPHS.contract()["schema_methods"]
            .as_array()
            .is_some_and(|ops| !ops.is_empty())
    );
}

#[test]
fn packages_describe_the_editable_definition_on_both_sides_of_the_reader() {
    let mut types = schemars::SchemaGenerator::default();
    assert_eq!(
        types.subschema_for::<graaf::Schema>(),
        types.subschema_for::<graaf::SchemaDefinition>()
    );
    assert_eq!(
        schemars::schema_for!(graaf::Schema),
        schemars::schema_for!(graaf::SchemaDefinition)
    );
}

#[test]
fn editors_can_describe_the_schema_document_using_the_normal_export() {
    let registry = graaf_bindings::graphs![described; graaf::SchemaDefinition];
    let response: Value =
        serde_json::from_str(&registry.call(r#"{"schema":"Schema","op":"json_schema"}"#)).unwrap();
    let graph = &response["ok"]["x-graaf"];
    assert_eq!(graph["name"], "Schema", "{response}");
    assert_eq!(graph["nodes"], "kinds");
    assert_eq!(graph["edges"], "relations");
    assert_eq!(graph["ports"][0]["name"], "edge");
    assert!(
        response["ok"]["$defs"]["Scalar"]["oneOf"]
            .as_array()
            .unwrap()
            .iter()
            .any(|choice| choice["const"] == "u32")
    );
}
