# Editing a graph

Use the `edit` feature when people or tools need to keep comments, spacing and line endings. A normal read can still borrow identifiers and keeps no editing history. Run `cargo run --features edit --example edit` to change a station in a network.

```rust
let map = Document::<Network>::parse("city.graaf", source)?;
let mut edit = map.edit();
edit.rename("museum", "gallery")?;
let updated = edit.apply()?;
```

A document owns its typed graph and UTF-8 source. Its graph type must support owned deserialization. Every edit addresses the original revision. The checked result belongs to a new revision. Store the result only if the underlying file or editor buffer still matches the input.

Use `updated.locations()` for field ranges and `updated.syntax()` for the graph body, arrow tokens and comments. Both refer to UTF-8 bytes in `updated.source()`. For `a -> b`, the edge range covers `a -> b` and the arrow token covers only `->`.

- `rename` updates the declaration, entry, connections and named requirements. It leaves ordinary strings alone. Use `set` in the same edit for any additional references your schema understands.
- `insert` and `remove` edit declarations. Remove or redirect dangling connections in the same operation.
- `edge(i)` selects exactly one occurrence in declaration order. Use it with `disconnect`, `replace_edge` or `insert_between`. Supply both typed relationships when splitting a connection. Use `connect` to append another connection.
- `set` takes a slice of `Segment::Field`, `Segment::Key` and `Segment::Index` and a serializable literal. Use the Serde names. `Key("a.b")` selects a literal key. Two separate segments select nested values. Source maps display the first as `["a.b"]`.
- In [short declarations](format.md#short-declarations), use the same Serde paths for the type, flag and default as in a full record. Editing the type keeps the name unquoted. Editing the flag adds or removes `?`. Making a field with an existing default required needs the full record form.
- A field named `node.id` takes one `Field("node.id")` segment. For a declared map with a Serde alias, use its serialized name to address the map and its contents. Edits keep the spelling in the source.
- Replacing a whole short declaration group with `set` writes an ordinary record, such as `limits: { ... }`. This also works for empty maps and values with no short form.
- Changes replace only selected source ranges. A replacement of an entire value or declaration can remove comments inside that range. Overlapping incompatible edits and invalid candidate graphs fail without modifying the input. Each application checks the entire new graph once.

## Editors that already have a modified graph

Call `document.preview(&graph)`. It compares the serialized fields, attempts a source patch and checks the result against the request. The parser records comment ranges, so the editor can check that each comment survives in order. A `//` inside a quoted URL is ordinary text. This convenience API allocates representations of both graphs. Direct edits avoid those two full projections.

Use `document.has_comments()` to decide whether to ask the author to review a rewrite. Both `Preview::Patch(next)` and `Preview::Rewrite(next)` carry the checked candidate. Once editing is complete, `let (text, checked, locations) = next.into_parts();` moves the matching source, graph and field ranges to the host in one operation. Use those ranges for domain diagnostics, including errors in a proposed rewrite.

When a host renames a node, update any host-owned references in the graph passed to `preview`. The editor can replace one record key while retaining its value, original quoting and surrounding comments. It can also change an edge payload or a custom route in place. Two adjacent edges that still agree on their shared endpoint keep one token. If they disagree, the editor splits the chain.

Use the source in `Preview::Patch` for a local change. Present `Preview::Rewrite` for review before accepting a complete rewrite. Reordering declarations, ambiguous key substitutions and edits that would discard a comment may require a rewrite. A graph that fails to round-trip returns an error. Recheck any application-specific policies before saving either result.

## Repair a document that fails graph checks

An arrow can point to a missing declaration while you rename a node. Use
`graaf::inspect_source::<G>(path, text)` or `schema.inspect_source(path, text)`
to find the written IDs, arrows and comments. Each occurrence keeps its own
UTF-8 byte range, even if an ID appears more than once.

```rust
let text = r#"Schema { name: "Map" Town: Unit Town -edge("road")-> City }"#;
let written = graaf::inspect_source::<graaf::SchemaDefinition>("map.schema.graaf", text)?;
let target = written.locations["relations[0].to"].clone();
assert_eq!(&text[target.clone()], "City");
let mut fixed = text.to_owned();
fixed.replace_range(target, "Town");
let schema = graaf::Schema::from_str_at("map.schema.graaf", &fixed)?;
```

Inspection requires complete syntax and known node and arrow kinds.
It skips payload decoding and graph checks. A plain arrow keeps an absent
kind even when a checked read would supply a default. Only use the ranges on
the exact revision you inspected. Read the repaired document normally before
running queries or accepting an edit.

The [repair tests](../tests/inspection.rs) cover an empty graph, repeated IDs,
missing targets and the token shared by both arrows in a chain. For a cursor
in unfinished text, use [completion](format.md#completing-a-document).
