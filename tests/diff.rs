#![cfg(feature = "diff")]

#[path = "../examples/codebase/schema.rs"]
mod code;
#[path = "../examples/fulfillment/schema.rs"]
mod order;

use code::Codebase;
use graaf::diff::{Change, Edit, Rename, Status, compare};
use graaf::{Claim, Requirement, from_str};
use order::Order;
use std::fmt::Write;

const ORDER: &str = include_str!("../examples/fulfillment/order.graaf");

fn index(sites: &[u32]) -> graaf::Checked<Codebase> {
    let mut source = String::from("Codebase {\n f: File(\"f.rs\")\n s: Symbol(\"s\")\n");
    for line in sites {
        writeln!(source, " f -references({line})-> s").unwrap();
    }
    source.push('}');
    from_str(&source).unwrap()
}

#[test]
fn formatting_and_the_choice_of_chain_have_no_effect() {
    let old = from_str::<Order>(ORDER).unwrap();
    let new = from_str::<Order>(&ORDER.replace(
        "stock -reserved->",
        "stock // reserve\n    stock -reserved->",
    ))
    .unwrap();
    let same = compare(&old, &new, &[], &[Claim::Acyclic]).unwrap();
    assert!(same.is_empty());
    assert_eq!(same.policies()[0].after, Status::Proven);
    assert_eq!(same.to_string(), "no changes");
}

#[test]
fn only_explicit_renames_transfer_identity_and_resolved_references() {
    let old = from_str::<Order>(ORDER).unwrap();
    let new = from_str::<Order>(&ORDER.replace("payment", "funds")).unwrap();
    let renamed = [Rename {
        from: "payment",
        to: "funds",
    }];
    let diff = compare(&old, &new, &renamed, &[]).unwrap();
    assert!(
        matches!(diff.changes(), [Change::Rename { from, to }] if from == "payment" && to == "funds")
    );
    assert_eq!(diff.to_string(), "rename payment -> funds");
    let plain = compare(&old, &new, &[], &[]).unwrap();
    assert!(
        plain
            .changes()
            .iter()
            .any(|e| matches!(e, Change::Field{field,..} if field == "start"))
    );
    assert!(
        plain
            .changes()
            .iter()
            .any(|e| matches!(e, Change::Node { id, edit:Edit::Removed{..} } if id == "payment"))
    );
    assert!(
        plain
            .changes()
            .iter()
            .any(|e| matches!(e, Change::Node { id, edit:Edit::Added{..} } if id == "funds"))
    );
    for (mappings, path) in [
        (
            vec![Rename {
                from: "bad",
                to: "funds",
            }],
            "renames[0].from",
        ),
        (
            vec![Rename {
                from: "payment",
                to: "bad",
            }],
            "renames[0].to",
        ),
        (
            vec![Rename {
                from: "payment",
                to: "stock",
            }],
            "renames[0].to",
        ),
        (vec![renamed[0], renamed[0]], "renames[1].from"),
    ] {
        assert_eq!(
            compare(&old, &new, &mappings, &[]).unwrap_err().path(),
            path
        );
    }
}

#[test]
fn parallel_sites_match_equal_payloads_first_and_retain_positions() {
    let old = index(&[5, 6, 6, 9]);
    let new = index(&[6, 7, 9]);
    let diff = compare(&old, &new, &[], &[]).unwrap();
    assert!(matches!(diff.changes(), [
        Change::Edge{edit:Edit::Updated{before_index:0,after_index:1,..},..},
        Change::Edge{edit:Edit::Removed{index:2,..},..},
        Change::Reorder{collection:"edges",before_indices}
    ] if before_indices == &[1,0,3]));
    let json = serde_json::to_value(&diff).unwrap();
    assert_eq!(json["changes"][0]["kind"], "references");
    assert_eq!(json["changes"][0]["before"]["relation"]["ref"], 5);
    assert_eq!(json["changes"][0]["after"]["relation"]["ref"], 7);
    assert!(diff.to_string().contains("f -references-> s"));
    let added = compare(&index(&[5, 6]), &index(&[5, 5, 6]), &[], &[]).unwrap();
    assert!(matches!(
        added.changes(),
        [Change::Edge {
            edit: Edit::Added { index: 1, .. },
            ..
        }]
    ));
}

#[test]
fn changing_declaration_order_differs_from_inserting_a_new_node() {
    let old = from_str::<Order>(ORDER).unwrap();
    let new = from_str::<Order>(&ORDER.replace(
        "payment: Authorize\n    stock: Reserve",
        "stock: Reserve\n    payment: Authorize",
    ))
    .unwrap();
    let diff = compare(&old, &new, &[], &[]).unwrap();
    assert!(
        matches!(diff.changes(), [Change::Reorder{collection:"stages", before_indices}] if before_indices == &[1,0,2])
    );
}

#[test]
fn dropping_a_clause_does_not_drop_the_callers_guarantee() {
    let old = from_str::<Order>(ORDER).unwrap();
    let source = ORDER.replace(" requires [payment.authorized, stock.reserved]", "");
    let unchecked = from_str::<Order>(&source).unwrap();
    let new = from_str::<Order>(&source.replace("-documents->", "-authorized->")).unwrap();
    let reserve = Requirement::new("stock", "reserved").unwrap();
    let policy = [Claim::Arrival {
        at: "ship",
        requires: &reserve,
    }];
    let clauses = compare(&old, &unchecked, &[], &policy).unwrap();
    assert!(matches!(clauses.changes(), [Change::Node{id,edit:Edit::Updated{..}}] if id == "ship"));
    assert!(!clauses.policies()[0].changed());
    let diff = compare(&old, &new, &[], &policy).unwrap();
    assert!(diff.policies()[0].changed());
    assert_eq!(diff.policies()[0].before, Status::Proven);
    assert!(
        matches!(&diff.policies()[0].after, Status::Counterexample {nodes,edges,outcomes} if nodes == &["payment","ship"] && edges == &[2] && outcomes == &[Some("authorized")])
    );
    assert!(diff.to_string().contains("stock.reserved"));
    let missing = from_str::<Order>(&source.replace("stock", "inventory")).unwrap();
    assert!(matches!(
        compare(&old, &missing, &[], &policy).unwrap().policies()[0].after,
        Status::Invalid { .. }
    ));
}

#[cfg(feature = "edit")]
#[test]
fn an_edit_followed_by_its_inverse_has_no_changes() {
    let first = graaf::Document::<Order>::parse("order.graaf", ORDER).unwrap();
    let mut edit = first.edit();
    edit.rename("stock", "inventory").unwrap();
    let changed = edit.apply().unwrap();
    let mut undo = changed.edit();
    undo.rename("inventory", "stock").unwrap();
    let last = undo.apply().unwrap();
    assert!(
        compare(first.checked(), last.checked(), &[], &[])
            .unwrap()
            .is_empty()
    );
}

#[test]
fn rust_counts_parallel_sites_like_the_lean_multiset_model() {
    // All sequences of up to four calls with two possible line numbers.
    let versions: Vec<_> = (0..=4)
        .flat_map(|len| {
            (0..(1u32 << len)).map(move |mask| {
                let sites = (0..len).map(|pos| (mask >> pos) & 1).collect::<Vec<_>>();
                index(&sites)
            })
        })
        .collect();
    let mut cases = include_str!("../proofs/differences.txt").split_whitespace();
    for before in &versions {
        for after in &versions {
            let comparison = compare(before, after, &[], &[]).unwrap();
            let mut counts = [0u8; 3];
            for change in comparison.changes() {
                if let Change::Edge { edit, .. } = change {
                    counts[match edit {
                        Edit::Removed { .. } => 0,
                        Edit::Updated { .. } => 1,
                        Edit::Added { .. } => 2,
                    }] += 1;
                }
            }
            assert_eq!(cases.next().unwrap().as_bytes(), counts.map(|d| b'0' + d));
            assert_eq!(comparison.is_empty(), before.graph() == after.graph());
        }
    }
    assert!(cases.next().is_none());
}

#[test]
fn declared_renames_are_simultaneous_and_leave_literals_untouched() {
    let a = from_str::<Codebase>("Codebase {\n a: Symbol(\"a\")\n b: Symbol(\"b\")\n}").unwrap();
    let b = from_str::<Codebase>("Codebase {\n b: Symbol(\"a\")\n a: Symbol(\"b\")\n}").unwrap();
    let mapping = [Rename { from: "a", to: "b" }, Rename { from: "b", to: "a" }];
    assert!(matches!(
        compare(&a, &b, &mapping, &[]).unwrap().changes(),
        [Change::Rename { .. }, Change::Rename { .. }]
    ));
    assert!(matches!(
        compare(&a, &a, &mapping, &[]).unwrap().changes(),
        [
            Change::Rename { .. },
            Change::Rename { .. },
            Change::Node { .. },
            Change::Node { .. },
            Change::Reorder { .. }
        ]
    ));
}

#[test]
fn comparing_invalid_serialized_references_identifies_the_field_and_revision() {
    use serde::Serialize;

    fn omit_links(_: &[code::Link]) -> bool {
        true
    }

    #[derive(Serialize, graaf::GraphSchema)]
    struct Inventory {
        #[graaf(nodes)]
        items: Vec<code::Entity>,
        #[graaf(edges)]
        #[serde(skip_serializing_if = "omit_links")]
        links: Vec<code::Link>,
    }
    let incoming = |sites: &[u32]| {
        let g = index(sites).into_inner();
        graaf::Checked::new(Inventory {
            items: g.nodes,
            links: g.edges,
        })
        .unwrap()
    };
    let error = compare(&incoming(&[]), &incoming(&[1]), &[], &[]).unwrap_err();
    assert_eq!(error.path(), "after.links");
}

#[test]
fn an_unreachable_vertex_and_an_unknown_vertex_never_satisfy_policy() {
    let before = index(&[5]);
    let missing = from_str::<Codebase>("Codebase { f: File(\"f.rs\") }").unwrap();
    let unreachable = index(&[]);
    let claims = [Claim::Reachable { from: "f", to: "s" }];
    assert_eq!(
        compare(&before, &unreachable, &[], &claims)
            .unwrap()
            .policies()[0]
            .after,
        Status::Unreachable
    );
    assert!(matches!(
        compare(&before, &missing, &[], &claims).unwrap().policies()[0].after,
        Status::Invalid { .. }
    ));
}

#[test]
fn a_host_can_explicitly_match_stable_keys_even_when_aliases_are_reused() {
    use graaf::diff::compare_by;
    let a = from_str::<Codebase>(
        "Codebase {\n f: File(\"dir/a.rs\")\n s: Symbol(\"s\")\n f -references(1)-> s\n}",
    )
    .unwrap();
    let b = from_str::<Codebase>("Codebase {\n f: File(\"other/a.rs\")\n f_2: File(\"dir/a.rs\")\n s: Symbol(\"s\")\n f_2 -references(1)-> s\n}").unwrap();
    let diff = compare_by(&a, &b, |node| match &node.kind {
        code::EntityKind::File(path) => format!("file:{path}"),
        _ => format!("symbol:{}", node.id),
    })
    .unwrap();
    assert!(
        matches!(diff.changes(),[Change::Node{id,edit:Edit::Added{index:0,..}}] if id == "file:other/a.rs")
    );
    let error = compare_by(&a, &b, |_| "same".to_string()).unwrap_err();
    assert_eq!(error.path(), "before.nodes[1].id");
}
