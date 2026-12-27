# Editing a graph

Use the `edit` feature when people or tools need to keep comments, spacing and line endings. A normal read can still borrow identifiers and keeps no editing history. Run `cargo run --features edit --example edit` to change a station in a network.

```rust
let map = Document::<Network>::parse("city.graaf", source)?;
let mut edit = map.edit();
edit.rename("museum", "gallery")?;
let updated = edit.apply()?;
```

A document owns its typed graph and UTF-8 source. Its graph type must support owned deserialization. Every edit addresses the original revision. The checked result belongs to a new revision. Store the result only if the underlying file or editor buffer still matches the input.

- `rename` updates the declaration, entry, connections and named requirements. It leaves ordinary strings alone. Use `set` in the same edit for any additional references your schema understands.
- `insert` and `remove` edit declarations. Remove or redirect dangling connections in the same operation.
- `edge(i)` selects exactly one occurrence in declaration order. Use it with `disconnect`, `replace_edge` or `insert_between`. Supply both typed relationships when splitting a connection. Use `connect` to append another connection.
- `set` takes a slice of `Segment::Field`, `Segment::Key` and `Segment::Index` and a serializable literal. Use the Serde names. `Key("a.b")` selects a literal key. Two separate segments select nested values. Source maps display the first as `["a.b"]`.
- Changes replace only selected source ranges. A replacement of an entire value or declaration can remove comments inside that range. Overlapping incompatible edits and invalid candidate graphs fail without modifying the input. Each application checks the entire new graph once.

## Editors that already have a modified graph

Call `document.preview(&graph)`. It compares the serialized fields, attempts a source patch and checks the result against the request. This convenience API allocates representations of both graphs. Direct edits avoid those two full projections.

Use the source in `Preview::Patch` for a local change. Present `Preview::Rewrite` for review before accepting a complete rewrite. For example, reordering declarations with no explicit edit history may require a rewrite. A graph that fails to round-trip returns an error. Recheck any application-specific policies before saving either result.
