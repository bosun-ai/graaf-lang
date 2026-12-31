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

## Format a document

Use `Document::format` to clean up a file and keep its comments. The result
is a new checked document. Save its source only if the editor still has the
revision you started with.

```rust
let map = Document::<Network>::parse("city.graaf", source)?;
let next = map.format()?;
if next.source() != map.source() {
    println!("{}", next.source());
}
```

For example, `park->museum // eastbound` becomes
`park -> museum // eastbound`. A comment inside a chain stays between the
same tokens. The formatter keeps separate chains separate, retains quoted keys,
preserves existing block strings and uses the [writer's folding rules](format.md#folding-one-long-paragraph)
for long paragraphs. It respects a leading byte order mark and CRLF line endings.
A second pass on the same revision produces the same text.

The graph, nodes and edges must implement `Serialize`. Graaf reparses the
candidate with the same Rust schema, checks the comments in order and compares
the serialized graph fields and each node and edge. A changing Serde default
can make this check fail. The original revision stays available. As with other
Serde operations, this comparison covers the data a type serializes.

Use `next.locations()` and `next.syntax()` for the new positions, and obtain
fresh edge handles from `next`. The syntax includes `statements` for declaration
and chain starts and `strings` for quoted keys and values. All offsets are UTF-8
bytes. See the [example](../examples/edit.rs) and [round-trip tests](../tests/document_format.rs).

Run `cargo test --locked --features edit --test document_format` to check
the examples and 256 generated graphs with a repeatable seed. The test
varies strings, comments, line endings and the kind of each arrow. It
compares the typed graphs and comments, then checks that a second pass
leaves every byte in place. See [editor costs](benchmarks.md#compare-editor-costs-with-a-base-revision)
to measure the extra work.

## Editors that already have a modified graph

Call `document.preview(&graph)`. It compares the serialized fields, attempts a source patch and checks the result against the request. The parser records comment ranges, so the editor can check that each comment survives in order. A `//` inside a quoted URL is ordinary text. This convenience API allocates representations of both graphs. Direct edits avoid those two full projections.

Use `document.has_comments()` to decide whether to ask the author to review a rewrite. Both `Preview::Patch(next)` and `Preview::Rewrite(next)` carry the checked candidate. Once editing is complete, `let (text, checked, locations) = next.into_parts();` moves the matching source, graph and field ranges to the host in one operation. Use those ranges for domain diagnostics, including errors in a proposed rewrite.

When a host renames a node, update any host-owned references in the graph passed to `preview`. The editor can replace one record key while retaining its value, original quoting and surrounding comments. It can also change an edge payload or a custom route in place. Two adjacent edges that still agree on their shared endpoint keep one token. If they disagree, the editor splits the chain.

Use the source in `Preview::Patch` for a local change. Present `Preview::Rewrite` for review before accepting a complete rewrite. Reordering declarations, ambiguous key substitutions and edits that would discard a comment may require a rewrite. A graph that fails to round-trip returns an error. Recheck any application-specific policies before saving either result.
