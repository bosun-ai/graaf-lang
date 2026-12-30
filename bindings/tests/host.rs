#![cfg(feature = "catalog")]

use graaf_bindings::graphs;
use serde_json::{Value, json};

#[path = "../../examples/release/schema.rs"]
mod release;

#[path = "../../examples/codebase/schema.rs"]
mod code;

#[path = "../../examples/fields/schema.rs"]
mod fields;

fn call(request: &Value) -> Value {
    let catalog = graphs![release::Release, code::Codebase, fields::Calibration];
    serde_json::from_str(&catalog.call(&request.to_string())).unwrap()
}

#[test]
fn comparing_project_schemas_is_explicit_and_never_uses_a_registered_graph() {
    let source = include_str!("../fixtures/library.schema.graaf");
    let next = source.replace("year: \"u32\"", "year: \"u8\"");
    let book = include_str!("../fixtures/library.graaf");
    let checked = call(&json!({
        "op":"schema_from_str_with_spans", "document":"new.graaf", "source":next,
    }));
    let range = &checked["ok"]["locations"]["kinds[1].definition.Record.year"];
    let at = |i: usize| usize::try_from(range[i].as_u64().unwrap()).unwrap();
    assert_eq!(&next[at(0)..at(1)], r#""u8""#);
    let request = json!({
        "op":"schema_compare",
        "args":{
            "before": call(&json!({"op":"schema_from_str_at","source":source}))["ok"],
            "after":checked["ok"]["definition"],
            "documents":[{"document":"book.graaf","source":book}],
        }
    });
    let report = call(&request);
    assert_eq!(report["ok"]["changes"][0]["after"]["value"], "u8");
    let checks = &report["ok"]["documents"][0];
    assert!(checks["before"].is_null());
    assert_eq!(checks["after"]["document"], "book.graaf");
    assert_eq!(checks["after"]["path"], "nodes[1].kind.Book.year");
    let denied = graaf_bindings::Registry::new([])
        .registered_only()
        .call(&request.to_string());
    let refused: Value = serde_json::from_str(&denied).unwrap();
    assert_eq!(refused["error"]["path"], "schema");
}

#[test]
fn a_rust_host_exposes_its_actual_type_and_cannot_drop_its_rules() {
    let source = include_str!("../../examples/release/release.graaf");
    let file = "team/shipping.graaf";
    let read = |source: &str| {
        call(&json!({"op":"parse","schema":"Release","document":file,"source":source}))
    };
    let parsed = read(source);
    let graph = &parsed["ok"];
    assert_eq!(graph["start"], "review", "{parsed}");
    assert_eq!(graph["steps"][0]["needs"], "review.pass");
    let printed = call(&json!({"op":"format","schema":"Release","graph": graph,"document": file}));
    assert_eq!(read(printed["ok"].as_str().unwrap()), parsed);
    let damaged = source.replace("-> explain", "-> explain -> build");
    let failure = read(&damaged);
    let err = &failure["error"];
    assert_eq!(err["document"], file);
    assert_eq!(err["path"], "steps[0].needs");
    assert_eq!(err["route"].as_array().unwrap().len(), 3);
    assert!(
        err["message"]
            .as_str()
            .unwrap()
            .contains("review -fail-> explain -> build -> publish")
    );
    let typo = read(&source.replace("-> publish", "-> puplish"));
    assert_eq!(typo["error"]["path"], "edges[1].to");
    assert!(typo.get("ok").is_none());
    let schema = call(&json!({"op":"schema","schema":"Release"}));
    assert_eq!(schema["ok"]["nodes"], "steps");
    assert_eq!(schema["ok"]["fields"], json!({}));
    assert_eq!(schema["ok"]["requires"], "needs");
    let unknown = call(&json!({"op":"parse","source":source,"schema":"Other","document":file}));
    assert_eq!(unknown["error"]["path"], "schema");
    assert_eq!(unknown["error"]["document"], file);
}

#[test]
fn applying_a_batch_reads_the_original_and_the_result_once_each() {
    use serde::{Deserialize, Deserializer, Serialize};
    use std::sync::Mutex;

    static READS: Mutex<Vec<String>> = Mutex::new(Vec::new());

    #[derive(Deserialize, Serialize, graaf::GraphSchema)]
    struct Project {
        #[graaf(nodes)]
        #[serde(deserialize_with = "read_files")]
        files: Vec<code::Entity>,
        #[graaf(edges)]
        imports: Vec<code::Link>,
    }

    fn read_files<'de, D: Deserializer<'de>>(input: D) -> Result<Vec<code::Entity>, D::Error> {
        let files = Vec::<code::Entity>::deserialize(input)?;
        READS.lock().unwrap().push(files[0].id.clone());
        Ok(files)
    }

    let request = json!({
        "op":"apply", "schema":"Project", "document":"project.graaf",
        "source": r#"Project { old: File("src/lib.rs") }"#,
        "args":{"edits":[{"op":"rename","from":"old","to":"updated"}]}
    });
    let reply: Value = serde_json::from_str(&graphs![Project].call(&request.to_string())).unwrap();
    let located = &reply["ok"]["located"];
    assert_eq!(located["graph"]["files"][0]["id"], "updated", "{reply}");
    assert!(located["locations"]["files[0].id"].is_array());
    assert_eq!(*READS.lock().unwrap(), ["old", "updated"]);
}

#[test]
fn registered_relationships_keep_their_serde_shape_and_endpoint_rules() {
    let source = include_str!("../../examples/codebase/codebase.graaf");
    let schema = call(&json!({"op":"schema","schema":"Codebase"}));
    assert_eq!(schema["ok"]["ports"][1]["from"], json!(["File"]));
    assert_eq!(schema["ok"]["ports"][1]["role"], "relation");
    let parsed = call(&json!({"op":"parse","schema":"Codebase","source":source}));
    let mut graph = parsed["ok"].clone();
    assert_eq!(graph["edges"][1]["relation"]["declares"]["line"], 12);
    let write = |graph: &Value| call(&json!({"op":"format","schema":"Codebase","graph":graph}));
    assert!(
        write(&graph)["ok"]
            .as_str()
            .unwrap()
            .contains("-references(23)->")
    );
    graph["edges"][0]["to"] = json!("parse");
    assert_eq!(write(&graph)["error"]["path"], "edges[0].relation");
    let prefix = source.split("-declares").next().unwrap();
    let hints = call(&json!({"op":"expected","schema":"Codebase","source":format!("{prefix}-")}));
    assert_eq!(
        hints["ok"],
        json!({"kind":"edgeKind","names":["declares","references"]})
    );
    let hints = call(
        &json!({"op":"expected","schema":"Codebase","source":format!("{prefix}-references(23)-> ")}),
    );
    assert_eq!(
        hints["ok"],
        json!({"kind":"edgeTarget","nodes":["parse","verify"]})
    );
}

#[test]
fn the_rust_map_value_drives_field_syntax_and_completion() {
    let source = include_str!("../../examples/fields/calibration.graaf");
    let schema = call(&json!({"op":"schema","schema":"Calibration"}));
    assert_eq!(
        schema["ok"]["fields"]["limits"],
        json!({"type":"unit", "required":"enforced", "default":"ceiling"})
    );
    let hint = call(
        &json!({"op":"expected","schema":"Calibration","source":"Calibration { limits { burst: Fr"}),
    );
    assert_eq!(hint["ok"], json!({"kind":"fieldType","field":"limits"}));
    let hint = call(
        &json!({"op":"expected","schema":"Calibration","source":"Calibration { limits { burst: Frames with { "}),
    );
    assert_eq!(hint["ok"]["kind"], "key");
    assert_eq!(hint["ok"]["path"], "limits.burst");
    assert!(
        hint["ok"]["excluded"]
            .as_array()
            .unwrap()
            .contains(&json!("unit"))
    );
    let graph = call(&json!({"op":"parse","schema":"Calibration","source":source}));
    assert_eq!(
        graph["ok"]["limits"]["burst"],
        json!({
            "unit":"Frames", "enforced":false, "ceiling":5
        })
    );
    let printed = call(&json!({"op":"format","schema":"Calibration","graph":graph["ok"]}));
    assert!(
        printed["ok"]
            .as_str()
            .unwrap()
            .contains("burst: Frames = 5")
    );
}

#[test]
fn the_registered_host_decides_arrow_constraints_and_field_names_for_editors() {
    let arrow = |from| {
        call(
            &json!({"op":"check_endpoints","schema":"Codebase","args":{"kind":"declares","source_kind":from,"target_kind":"Symbol"}}),
        )
    };
    assert_eq!(arrow("File")["ok"]["name"], "declares");
    assert_eq!(arrow("Symbol")["error"]["path"], "relation");
    let field =
        call(&json!({"op":"resolve_field","schema":"Calibration","args":{"field":"limits"}}));
    assert_eq!(field["ok"]["declaration"]["required"], "enforced");
    let reserved = |key| {
        call(
            &json!({"op":"is_reserved","schema":"Calibration","args":{"field":"limits","key":key}}),
        )
    };
    assert_eq!(reserved("unit")["ok"], true);
    assert_eq!(reserved("label")["ok"], false);
    let source = include_str!("../../examples/fields/calibration.graaf");
    let token = |token: &str| {
        call(
            &json!({"op":"syntax_at","schema":"Calibration","source":source,"args":{"index":source.find(token).unwrap()}}),
        )
    };
    assert_eq!(token("Frames")["ok"]["declaration"]["type"], "unit");
    let [start, end]: [usize; 2] =
        serde_json::from_value(token("{\n        width")["ok"]["group_key"].clone()).unwrap();
    assert_eq!(&source[start..end], "limits");
}

#[test]
fn each_arrow_can_explain_which_endpoint_kinds_it_accepts() {
    let check = |op, key: &str, kind| {
        call(&json!({
            "op":op, "schema":"Codebase",
            "args":{"kind":"declares", (key):kind}
        }))
    };
    for (op, key, yes, no) in [
        ("accepts_source", "source_kind", "File", "Symbol"),
        ("accepts_target", "target_kind", "Symbol", "File"),
    ] {
        assert_eq!(check(op, key, yes)["ok"], true);
        assert_eq!(check(op, key, no)["ok"], false);
    }
}
