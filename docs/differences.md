# Reviewing a graph change

A formatting change should produce an empty report. Losing a required checkpoint deserves a witness, even if the proposal also removed its own requirement. The optional `diff` feature compares two checked revisions of the same host type and evaluates the caller's policies on both.

Run `cargo run --features diff --example compare`. The [example](../examples/compare.rs) opens this order, removes the clause on `ship`, and changes the documentation link into a direct route.

```graaf
Order {
    entry: payment
    payment: Authorize
    stock: Reserve
    ship: Ship requires [payment.authorized, stock.reserved]

    payment -authorized-> stock -reserved-> ship
    payment -documents-> ship
}
```

```rust
let reserved = graaf::Requirement::new("stock", "reserved")?;
let claim = graaf::Claim::Arrival { at: "ship", requires: &reserved };
let report = graaf::diff::compare(&before, &after, &[], &[claim])?;
println!("{report}");
```

```text
update [2 -> 2] node ship
remove [2] payment -documents-> ship
add [2] payment -authorized-> ship
ship requires stock.reserved (proven -> counterexample payment -> ship)
```

## Choosing identities

- By default a node keeps its ID. To transfer identity, pass `&[graaf::diff::Rename { from: "stock", to: "inventory" }]` as the third argument. Mappings apply simultaneously. The graph entry, resolved endpoints and requirement producers follow the mapping. Literal strings and application references stay as written. Renames cannot collapse two identities.
- For generated documents with revision-local aliases, `compare_by(&before, &after, |node| node.stable_key())` accepts a host function that returns a unique nonempty string for every node. The same key has to mean the same entity across both revisions. The report uses those keys. Run any policies in each graph's local names.
- A connection uses ordered endpoints and the host's [edge key](schema.md). The ordered-pair rule ignores kind for matching. With neither rule, the effective kind distinguishes parallel groups. The implicit default unit kind equals its explicit spelling. Payload changes still appear.
- A Rust host can choose its rules per graph with `GraphSchema::rules()`. Checking and comparison use the same choice. A graph may select either `unique_edges` or `edge_key`. If the two revisions disagree on either setting, comparison stops at `after.rules.unique_edges` or `after.rules.edge_key`. Check both revisions with the same edge identity before comparing them.
- Within one group, pair equal payloads first, in declaration order. Pair the remainder in order as updates, then report surplus occurrences. The position of an indistinguishable duplicate is a deterministic choice. [Lean](../proofs/Graaf/Difference.lean) checks the multiplicity model.

## Reading the result

`Comparison::changes()` lists explicit renames, sorted graph fields, node changes, then edge changes. Payloads use the host's Serde representation without the separate IDs and endpoints. Old occurrences are reported in original order followed by additions in new order. A reorder lists the original positions of surviving occurrences in their new order. Inserting a new item alone does not reorder survivors. Positions start at zero. Use the corresponding revision's source map to locate them.

`Comparison::policies()` retains both [verdicts](queries.md) for every requested claim, even when equal. Only `Status::Proven` satisfies a mandatory policy. A missing ID is invalid. Claims use the caller's original names after a rename. A counterexample includes node IDs, original edge positions and outcomes. `changed()` reports changes of verdict category. A different witness of the same verdict is available in the machine report.

`Display` summarizes changes without dumping payloads. Serialize the report with `serde_json::to_writer` to include payloads and all policy results. Treat the result as sensitive as either input. Missing fields are omitted, so null remains distinct. Use the [editor](editing.md) to apply changes. An empty comparison establishes no additional policy and says nothing about the parts of a larger graph absent from either document.

Comparison materializes the two Serde representations and uses hash tables over their identities and payloads. Expected matching cost is linear in serialized size plus graph field sorting, assuming ordinary hash behavior and small keys. Each policy also pays its [query cost](queries.md). Prefer the default reader when you need only one checked graph.

## What will a new schema break?

Run `cargo run --locked --features diff --example compare_schemas`. The
[example](../examples/compare_schemas.rs) changes the type of `line` in the
[code index schema](../examples/schema/codebase.schema.graaf) and checks the
same two files with both versions.

```text
File -declares-> Symbol   "u32" → "u8"
new.schema.graaf   relations[1].fields.line   bytes 200..204
small.graaf   accepted by both
large.graaf: edges[1].relation.declares.line: expected u8   bytes 131..134   420
```

Both versions accept line 42. A `u8` only reaches 255, so line 420 fails
under the new schema. The two ranges refer to different files.

```rust
use graaf::{Schema, diff::compare_schemas};

let old = Schema::from_str_at("old.schema.graaf", previous)?;
let (new, ranges) = Schema::from_str_with_spans("new.schema.graaf", proposed)?;
let report = compare_schemas(&old, &new, [("src/index.graaf", index)])?;
for file in &report.documents {
    if let (Ok(()), Err(problem)) = (&file.before, &file.after) {
        println!("New rejection at {problem}");
    }
}
```

The comparison matches a kind by name and an arrow by its source kind,
relationship name and target kind. Reordering declarations or editing comments
alone leaves the report empty. Renaming a relationship removes one declaration
and adds another. For an update, look up `before.path` and `after.path` in the
matching revision's map. Changing a field type highlights its value. Replacing
an entire kind of payload highlights the kind token. JSON and typed definitions
also work with `compare_schemas`. The paths still identify their fields.

| Earlier read | Later read | What we learned about this file |
| --- | --- | --- |
| Accepted | Accepted | Both schemas read the file. |
| Accepted | Rejected | This change breaks the file. |
| Rejected | Accepted | The new schema accepts a previously invalid file. |
| Rejected | Rejected | Inspect both errors. They may describe different problems. |

Both schemas must compile before comparison. Graaf reads one instance at a
time, releases the graph and keeps the file name and first diagnostic from
each read. A failed read does not stop the rest. The result covers only the
supplied examples. An empty list of files provides no compatibility evidence.
Host callbacks and execution policies remain the responsibility of the host.
See the [package calls](bindings.md#compare-project-schemas).
