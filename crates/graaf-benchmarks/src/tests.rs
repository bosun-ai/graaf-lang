use crate::Reader;
use schema::{Action, Outcome, Release};

#[path = "../../../examples/release/schema.rs"]
mod schema;

const RELEASE: &str = r#"Release {
    entry: review
    review: Check
    publish: Run("ship") requires review.pass with { label: "Publish" }
    explain: Run("explain")

    review -pass-> publish
    review -fail-> explain
}"#;

#[test]
fn either_reader_preserves_the_release_decision_and_its_ordered_routes() {
    for reader in Reader::ALL {
        let checked = reader.checked::<Release>(RELEASE).unwrap();
        let release = checked.graph();
        assert_eq!(release.start, "review");
        let publish = &release.steps[1];
        assert_eq!(publish.id, "publish");
        assert!(matches!(&publish.kind, Action::Run(command) if command == "ship"));
        assert_eq!(publish.label.as_deref(), Some("Publish"));
        let required = publish.requirement.as_ref().unwrap();
        assert_eq!((required.node(), required.port()), ("review", "pass"));
        assert_eq!(release.edges.len(), 2);
        assert!(matches!(release.edges[0].on, Some(Outcome::Pass)));
        assert!(matches!(release.edges[1].on, Some(Outcome::Fail)));
        assert_eq!(release.edges[0].to, "publish");
        assert_eq!(release.edges[1].to, "explain");
        let bypass = RELEASE.replace("-> explain", "-> explain -> publish");
        let failure = reader.checked::<Release>(&bypass).unwrap_err();
        assert_eq!(failure.path(), "steps[1].needs");
        assert!(
            failure
                .to_string()
                .contains("review -fail-> explain -> publish")
        );
    }
}

#[test]
fn either_reader_rejects_bad_syntax_and_unknown_vocabulary() {
    for source in [
        RELEASE.replace("Check", "Chekc"),
        RELEASE.replace("-fail", "-unknown"),
        RELEASE.replace("label:", "label: null, label:"),
        RELEASE.replace("Run(\"ship\")", "Run(\"ship\""),
        RELEASE.replace("review -pass->", "review -pass >"),
        format!("{RELEASE} garbage"),
    ] {
        for reader in Reader::ALL {
            let error = reader.checked::<Release>(&source).unwrap_err();
            assert_eq!(error.document(), std::path::Path::new("<memory>"));
            assert_ne!(error.path(), "");
            assert!(source.get(error.span()).is_some(), "{error}");
        }
    }
}

#[test]
fn both_readers_accept_an_empty_block_before_a_line_break() {
    let source = RELEASE.replace("\"Publish\" }", "\"\"\"\"\"\"\n    }");
    for reader in Reader::ALL {
        let checked = reader.checked::<Release>(&source).unwrap();
        assert_eq!(checked.graph().steps[1].label.as_deref(), Some(""));
    }
}

#[test]
fn both_readers_keep_the_script_delimiters_inside_the_value() {
    let script = "print(\"\"\"message\"\"\")";
    let source = RELEASE.replace("\"ship\"", &format!("\"\"\"\"\n    {script}\n    \"\"\"\""));
    for reader in Reader::ALL {
        let checked = reader.checked::<Release>(&source).unwrap();
        assert!(
            matches!(&checked.graph().steps[1].kind, Action::Run(command) if command == script)
        );
    }
}

#[test]
fn both_readers_preserve_block_indentation_escaped_data_and_explicit_names() {
    let source = r#"Release {
        // Reserved words can also be node names.
        entry: entry
        node entry: Check with { label: >"""
            Ready
            to ship
            """ }
        requires: Run("""
            ship
              🚢
            """) with { label: "a\"b" }
        entry.pass->requires
    }"#;
    for reader in Reader::ALL {
        let checked = reader.checked::<Release>(source).unwrap();
        assert_eq!(
            checked.graph().steps[0].label.as_deref(),
            Some("Ready to ship")
        );
        let node = &checked.graph().steps[1];
        assert_eq!(node.id, "requires");
        assert!(matches!(&node.kind, Action::Run(command) if command == "ship\n  🚢"));
        assert_eq!(node.label.as_deref(), Some("a\"b"));
    }
}

#[test]
fn every_timed_input_produces_the_public_readers_graph_and_adjacency() {
    for (name, source) in crate::workloads() {
        let expected = graaf::from_str_at::<Release>(name, &source).unwrap();
        for reader in Reader::ALL {
            let actual = reader.checked::<Release>(&source).unwrap();
            assert_eq!(actual.graph(), expected.graph(), "{name} {reader:?}");
            for i in 0..expected.graph().steps.len() {
                assert!(
                    actual.outgoing(i).eq(expected.outgoing(i)),
                    "{name} node {i}"
                );
            }
        }
    }
}

#[test]
fn errors_name_the_field_and_point_to_the_unknown_word() {
    for (from, word, path) in [
        ("Check", "Chekc", "steps[0]"),
        ("fail", "unknown", "edges[1].on"),
        ("pass with", "typo with", "steps[1].needs"),
    ] {
        let source = RELEASE.replace(from, word);
        for reader in Reader::ALL {
            let error = reader.checked::<Release>(&source).unwrap_err();
            assert_eq!(error.path(), path, "{reader:?} {error}");
            assert_eq!(
                &source[error.span()],
                word.split_whitespace().next().unwrap()
            );
        }
    }
}

#[test]
fn typed_fields_nested_records_and_lists_survive_both_readers() {
    use serde::Deserialize;
    use std::collections::BTreeMap;

    #[derive(Debug, Deserialize, Eq, PartialEq, graaf::GraphSchema)]
    struct Pipeline {
        #[serde(rename(serialize = "inputs", deserialize = "controls"))]
        inputs: BTreeMap<String, Input>,
        #[graaf(entry)]
        first: String,
        #[graaf(nodes)]
        nodes: Vec<schema::Step>,
        #[graaf(edges)]
        edges: Vec<schema::Route>,
    }

    #[derive(Debug, Deserialize, Eq, PartialEq, graaf::Field)]
    struct Input {
        #[graaf(ty)]
        kind: String,
        #[graaf(required)]
        #[serde(rename = "mandatory")]
        required: bool,
        #[graaf(default)]
        #[serde(rename = "preset")]
        default: Option<Vec<BTreeMap<String, bool>>>,
        description: Option<String>,
    }

    let source = r#"Pipeline {
        inputs {
            env: String
            comment: String? with { description: "say \"hello\" \\ 🌍" }
            flags: List = [{ debug: true }, { "has-space": false },]
        }
        entry: check
        check: Check
        ship: Run("ship")
        check.pass -> ship
    }"#;
    let expected = graaf::from_str::<Pipeline>(source).unwrap();
    assert!(expected.graph().inputs["env"].required);
    assert!(!expected.graph().inputs["comment"].required);
    assert!(!expected.graph().inputs["flags"].required);
    for reader in Reader::ALL {
        let actual = reader.checked::<Pipeline>(source).unwrap();
        assert_eq!(actual.graph(), expected.graph());
        let input = source.replace("inputs {", "controls {");
        assert_eq!(
            reader.checked::<Pipeline>(&input).unwrap().graph(),
            expected.graph()
        );
        for key in ["inputs", "controls"] {
            let text = format!("Pipeline {{ {key}: {{}} entry: a a: Check }}");
            assert!(
                reader
                    .checked::<Pipeline>(&text)
                    .unwrap()
                    .graph()
                    .inputs
                    .is_empty()
            );
        }
        let invalid = source.replace("env: String", "env: String? with { preset: [] }");
        let error = reader.checked::<Pipeline>(&invalid).unwrap_err();
        assert_eq!(error.path(), "inputs.env.preset", "{reader:?}");
        assert_eq!(&invalid[error.span()], "preset", "{reader:?}");
    }
}

#[path = "../../../examples/codebase/schema.rs"]
mod code;

#[test]
fn both_readers_agree_on_typed_chains_and_reject_invalid_legs() {
    let source = include_str!("../../../examples/codebase/codebase.graaf");
    let expected = graaf::from_str::<code::Codebase>(source).unwrap();
    for reader in Reader::ALL {
        let actual = reader.checked::<code::Codebase>(source).unwrap();
        assert_eq!(actual.graph(), expected.graph());
        for (old, new) in [
            ("-contains->", "->"),
            (" -contains->", ".contains ->"),
            ("-references(23)->", "-references { line: 42 }->"),
            ("-contains->", "-contains(1)->"),
            ("-> parse", "-> src"),
            ("line: 12", "line: -1"),
            ("-declares { line: 12 }->", "-declares->"),
        ] {
            assert!(
                reader
                    .checked::<code::Codebase>(&source.replace(old, new))
                    .is_err(),
                "{reader:?} {new}"
            );
        }
    }
}

#[test]
fn the_code_workload_has_four_distinct_relationships_per_file() {
    for (name, source) in crate::code_graphs() {
        let graph = graaf::from_str::<code::Codebase>(&source).unwrap();
        assert_eq!(format!("code-{}", graph.graph().edges.len()), name);
        assert_eq!(graph.graph().nodes.len(), graph.graph().edges.len() / 2 + 1);
        assert_eq!(graph.outgoing(0).len(), graph.graph().edges.len() / 4);
        for reader in Reader::ALL {
            assert_eq!(
                reader.checked::<code::Codebase>(&source).unwrap().graph(),
                graph.graph()
            );
        }
    }
}
