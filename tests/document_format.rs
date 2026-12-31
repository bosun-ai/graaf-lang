#![cfg(feature = "edit")]

#[path = "../examples/codebase/schema.rs"]
mod code;
#[path = "../examples/release/schema.rs"]
mod release;

use graaf::Document;
use proptest::prelude::{any, prop_assert_eq, proptest};
use release::Release;

#[test]
fn format_keeps_comments_with_their_tokens_and_refreshes_locations() {
    let source = "\u{feff}// 🦀 release\r\nRelease{entry:a  // begin here\r\n a:Check  b : Run( \"https://example.org/a//b\" )\r\n// publish next\r\nc: Check  requires b.pass\r\na->b // wait\r\n ->c  // finish\r\n} // end\r\n";
    let doc = Document::<Release>::parse("plan.graaf", source).unwrap();
    let next = doc.format().unwrap();
    let expected = "\u{feff}// 🦀 release\r\nRelease {\r\n    entry: a // begin here\r\n    a: Check\r\n    b: Run(\"https://example.org/a//b\")\r\n    // publish next\r\n    c: Check requires b.pass\r\n\r\n    a -> b // wait\r\n        -> c // finish\r\n} // end\r\n";
    assert_eq!(next.source(), expected);
    assert_eq!(doc.source(), source);
    assert_eq!(next.checked().graph(), doc.checked().graph());
    assert_eq!(next.format().unwrap().source(), expected);
    assert_eq!(&next.source()[next.locations()["edges[1].to"].clone()], "c");
    assert_eq!(&next.source()[next.syntax().arrows[0].clone()], "->");
    let mut edit = next.edit();
    edit.rename("b", "build").unwrap();
    assert!(
        edit.apply()
            .unwrap()
            .source()
            .contains("requires build.pass")
    );
}

#[test]
fn a_typed_chain_keeps_its_payload_and_a_comment_inside_an_arrow() {
    let source = r#"Codebase {src:Directory("src") lib:File("lib.rs") run:Symbol("run")
src   -contains->lib -declares {line: // call site
19}->run}"#;
    let doc = Document::<code::Codebase>::parse("index.graaf", source).unwrap();
    let next = doc.format().unwrap();
    assert_eq!(next.checked().graph(), doc.checked().graph());
    assert_eq!(next.format().unwrap().source(), next.source());
    assert!(
        next.source().contains("    src -contains-> lib -declares"),
        "{}",
        next.source()
    );
    assert_eq!(next.syntax().comments.len(), 1);
    let at = &next.syntax().arrows[1];
    assert!(next.source()[at.clone()].contains("// call site"));
}

#[test]
fn the_document_and_graph_writers_share_the_rules_for_long_strings() {
    let expression = "{{ account | default(value=\"vendor name\") | upper }}";
    let value = format!(
        "{} {expression} {}",
        "please review".repeat(7),
        "then publish ".repeat(5)
    );
    let source = format!(
        "Release{{entry:a a:Run({})}}",
        serde_json::to_string(&value).unwrap()
    );
    let doc = Document::<Release>::parse("template.graaf", &source).unwrap();
    let next = doc.format().unwrap();
    assert_eq!(
        next.source(),
        graaf::to_string(doc.checked().graph()).unwrap()
    );
    assert!(next.source().contains(">\"\"\""));
    assert!(next.source().contains(expression));
    assert_eq!(next.checked().graph(), doc.checked().graph());
    assert_eq!(next.format().unwrap().source(), next.source());
}

#[path = "../examples/fields/schema.rs"]
mod fields;
#[path = "../examples/fulfillment/schema.rs"]
mod fulfillment;

#[test]
fn public_examples_are_stable_after_one_pass() {
    fn check<G>(source: &str)
    where
        G: graaf::GraphSchema
            + serde::de::DeserializeOwned
            + serde::Serialize
            + PartialEq
            + std::fmt::Debug,
        G::Node: serde::Serialize,
        G::Edge: serde::Serialize,
    {
        let doc = Document::<G>::parse("example.graaf", source).unwrap();
        let next = doc.format().unwrap();
        assert_eq!(doc.checked().graph(), next.checked().graph());
        assert_eq!(next.source(), next.format().unwrap().source());
    }
    check::<Release>(include_str!("../examples/release/release.graaf"));
    check::<code::Codebase>(include_str!("../examples/codebase/codebase.graaf"));
    check::<fields::Calibration>(include_str!("../examples/fields/calibration.graaf"));
    check::<fulfillment::Order>(include_str!("../examples/fulfillment/order.graaf"));
}

#[test]
fn a_literal_block_is_opaque_even_when_it_looks_like_graaf() {
    let source = r#"Release{ entry:a  // start
a:Run(""""
    // { [ ] -fail-> anything
    {% if title %}{{ title | replace(from="a", to="b") }}{% endif %}
    """ and // braces
    """") // done
}"#;
    let doc = Document::<Release>::parse("script.graaf", source).unwrap();
    let next = doc.format().unwrap();
    assert_eq!(next.checked().graph(), doc.checked().graph());
    assert_eq!(next.syntax().comments.len(), 2);
    assert_eq!(next.format().unwrap().source(), next.source());
    assert!(next.source().contains("    // { [ ] -fail-> anything"));
}

#[test]
fn nested_paragraphs_follow_their_record_and_leave_templates_and_keys_alone() {
    let paragraph = format!(
        "{} {{% if ready %}}{{{{ x }}}}{{% endif %}}",
        "space ".repeat(20)
    );
    let label = "not a template, just a long description ".repeat(4);
    let source = format!(
        r#"Release {{entry:r r:Run("{paragraph}") with {{
        label:"{label}" // final label
    }} }}"#
    );
    let doc = Document::<Release>::parse("messages.graaf", &source).unwrap();
    let next = doc.format().unwrap();
    assert_eq!(doc.checked().graph(), next.checked().graph());
    assert!(next.source().contains(&paragraph));
    assert!(
        next.source()
            .contains("label: >\"\"\"\n            not a template"),
        "{}",
        next.source()
    );
    assert_eq!(next.source(), next.format().unwrap().source());
}

#[test]
fn separate_chains_keep_their_own_comments_even_at_a_shared_endpoint() {
    let source =
        "Release {entry:r r:Check s:Check p:Check r.pass->s // recorded\n s->p // shipped\n}";
    let doc = Document::<Release>::parse("chains.graaf", source).unwrap();
    let next = doc.format().unwrap();
    assert!(
        next.source()
            .contains("r.pass -> s // recorded\n    s -> p // shipped"),
        "{}",
        next.source()
    );
    assert_eq!(next.source(), next.format().unwrap().source());
}

#[test]
fn changing_serde_defaults_fail_at_the_field_or_row_without_returning_a_revision() {
    use serde::{Deserialize, Serialize};
    #[derive(Debug, Deserialize, Serialize, graaf::GraphSchema)]
    struct Changing {
        #[serde(default = "revision")]
        revision: u32,
        #[graaf(nodes)]
        items: Vec<Item>,
        #[graaf(edges)]
        edges: Vec<release::Route>,
    }
    #[derive(Debug, Deserialize, Serialize, graaf::Node)]
    struct Item {
        #[graaf(id)]
        id: String,
        #[graaf(kind)]
        kind: release::Action,
        #[serde(default = "revision")]
        revision: u32,
    }
    fn revision() -> u32 {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(0);
        NEXT.fetch_add(1, Ordering::Relaxed)
    }
    for (source, path) in [
        ("Changing { a:Check with { revision: 1 } }", "revision"),
        (
            "Changing { revision: 1 a:Check with { revision: 1 } b:Check }",
            "items[1]",
        ),
    ] {
        let doc = Document::<Changing>::parse("rows.graaf", source).unwrap();
        let error = doc.format().unwrap_err().to_string();
        assert_eq!(
            error,
            format!("rows.graaf: {path}: formatting would change the graph")
        );
        assert_eq!(doc.source(), source);
    }
}

#[test]
fn a_comment_between_any_two_tokens_stays_with_its_source() {
    let words = [
        "Release", "{", "entry", ":", "a", "a", ":", "Check", "b", ":", "Run", "(", "\"ship\"",
        ")", "requires", "a", ".", "pass", "with", "{", "label", ":", "\"Ship\"", "}", "a", "-",
        "pass", "->", "b", "}",
    ];
    for cut in 0..=words.len() {
        let source = format!(
            "{} // 🚢\n {}",
            words[..cut].join(" "),
            words[cut..].join(" ")
        );
        let doc = Document::<Release>::parse("comments.graaf", &source).unwrap();
        let next = doc.format().unwrap();
        let (before, after) = next.source().split_once("// 🚢").unwrap();
        for (text, expected) in [(before, &words[..cut]), (after, &words[cut..])] {
            assert_eq!(
                text.split_whitespace().collect::<String>(),
                expected.concat(),
                "cut {cut}"
            );
        }
        assert_eq!(next.source(), next.format().unwrap().source(), "cut {cut}");
    }
}

#[test]
fn long_quoted_keys_stay_on_one_line_even_with_a_comment_before_the_colon() {
    let name = "a readable key with many words ".repeat(5);
    for gap in ["", "  // units\n  "] {
        let source =
            format!(r#"Calibration {{name:"Test" limits {{ "{name}"{gap}: Pixels }} a:Capture }}"#);
        let doc = Document::<fields::Calibration>::parse("keys.graaf", &source).unwrap();
        let next = doc.format().unwrap();
        assert!(
            next.source().contains(&format!(r#""{name}""#)),
            "{}",
            next.source()
        );
        assert_eq!(doc.checked().graph(), next.checked().graph());
        assert_eq!(next.source(), next.format().unwrap().source());
    }
}

proptest! {
    #![proptest_config(proptest::test_runner::Config {
        cases: 256,
        failure_persistence: None,
        rng_seed: proptest::test_runner::RngSeed::Fixed(42),
        ..Default::default()
    })]
    #[test]
    fn formatting_generated_routes_preserves_the_graph_and_every_comment(
        steps in proptest::collection::vec(
            (any::<String>(), 0..3usize, any::<bool>()),
            1..9,
        ),
        crlf in any::<bool>(),
    ) {
        use std::fmt::Write as _;

        let newline = if crlf { "\r\n" } else { "\n" };
        let mut source = String::from("Release{entry:root root:Check");
        let mut chain = String::from("root");
        let mut comments = Vec::new();
        for (i, (text, kind, annotate)) in steps.iter().enumerate() {
            let argument = serde_json::to_string(text).unwrap();
            write!(source, "{newline} n{i}:Run( {argument})").unwrap();
            chain.push_str([" ->", " -pass->", ".pass ->"][*kind]);
            if *annotate {
                let comment = format!("// route {i} 🚢");
                write!(chain, " {comment}{newline}").unwrap();
                comments.push(comment);
            }
            write!(chain, " n{i}").unwrap();
        }
        write!(source, "{newline} {chain}}}").unwrap();
        let doc = Document::<Release>::parse("generated.graaf", &source).unwrap();
        let next = doc.format().unwrap();
        let again = next.format().unwrap();
        let actual = next.syntax().comments.iter()
            .map(|span| next.source()[span.clone()].trim_end())
            .collect::<Vec<_>>();
        prop_assert_eq!(actual, comments);
        prop_assert_eq!(doc.checked().graph(), next.checked().graph());
        prop_assert_eq!(next.source(), again.source());
    }
}

#[test]
fn the_formatted_schema_still_reads_the_same_code_graph() {
    let path = "codebase.schema.graaf";
    let source = include_str!("../examples/codebase/codebase.schema.graaf")
        .replace(" -edge(\"uses\")-> ", "  -edge( \"uses\" )->")
        .replace("site_count:", "// per symbol\n   site_count :");
    let schema = graaf::Schema::from_str_at(path, &source).unwrap();
    let doc = Document::<graaf::SchemaDefinition>::parse(path, &source).unwrap();
    let next = doc.format().unwrap();
    assert_ne!(source, next.source());
    assert_eq!(next.format().unwrap().source(), next.source());
    assert_eq!(next.syntax().comments.len(), 1);
    let compiled = graaf::Schema::from_str_at(path, next.source()).unwrap();
    assert_eq!(schema.definition(), compiled.definition());
    let index = include_str!("../examples/codebase/codebase.graaf");
    assert_eq!(
        compiled.parse("index.graaf", index).unwrap().edges(),
        schema.parse("index.graaf", index).unwrap().edges(),
    );
}
