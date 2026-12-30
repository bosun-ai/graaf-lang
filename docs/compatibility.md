# Compatibility before 1.0

A Graaf document depends on the host's schema. Share that schema or its version with the data. A field rename, a changed default or a different outcome callback can change what an old document means even when its text still parses.

| Surface | What to keep stable | What to check when upgrading |
| --- | --- | --- |
| Documents | Ordered declarations, one directed edge per arrow, explicit kind on each hop | Read old examples, compare typed data and check a second write |
| Older notation | Dot routes remain readable, a single requirement remains a scalar | The formatter emits named arrows. Accept lists with the host's `Requirements` field before writing conjunctions |
| Data | Serde names, payloads, defaults and ID references | Test renamed, flattened, optional and custom fields against real data |
| Graph rules | Structural links participate in topology. Outcome facts concern sequential arrivals | Reapply host policies and review [verdict changes](differences.md) |
| Strings | Literal triple quotes keep line breaks. One long paragraph may use a [folded block](format.md#folding-one-long-paragraph) | Upgrade readers before writing `>"""`. Formatting turns a folded block with several paragraphs into `"""` with the same value. Compare decoded values when upgrading |
| Completion | `Expected` includes `Key` and `Value` for record fields and typed values | Handle both cases in exhaustive matches and use the schema at the supplied path |
| Positions | A position, occurrence or byte range belongs to its own revision | Use stable IDs across revisions. Obtain a fresh source map after edits |
| Integration | Rust uses `graaf-lang` as its package and `graaf` in code | Keep consumers pinned during experiments and test the enabled features |
| Foreign runtimes | The [shipped schemas](bindings.md) share Rust's reader and diagnostics | Install and run each artifact against the shared fixtures |

## Reading schema files and upgrading from 0.1.1

`Schema` now reads a project schema. `schema_for!` still returns the static description of a derived graph. Where you named its type explicitly, change `graaf::Schema` to `graaf::SchemaInfo`. Make the same change to the result type of `schemaFor` in TypeScript, `schema_for` in Python and Ruby, and `SchemaFor` in Go. Inferred calls need no changes.

The [binding registry](bindings.md#bring-a-rust-schema) accepts separate schema operations by default. They cannot change the checks on named graphs. Hosts that only accept registered types can use `registry.registered_only()`.

If you implement `GraphSchema` by hand, choose at most one of `unique_edges` and `edge_key`. Set `rules().edge_key` to the name of your callback to use it for checking and [comparison](differences.md#choosing-identities). The derive already sets this for you.

The [schema reader](schema-files.md) borrows names from the loaded schema. Rust code using the `Node` trait should treat `kind_name()` as `&str` tied to the node. Names in `Expected::EdgeKind` have the lifetime of the completion result. If your application previously required `&'static str` in either place, borrow for the shorter lifetime or copy names you need to keep.

## Moving from the early language packages

The language packages follow Rust’s public API. Replace the old top-level parser with `from_str` (`fromStr` in TypeScript or `engine.FromStr` in Go). Use `checked.graph()` to get an editable copy and `to_string` to write one. Use `checked.analysis()` for queries and `Document.parse` to keep source positions. Go exposes a single `Node.Requires` slice for both one fact and a conjunction. See [the package guide](bindings.md#start-from-the-rust-api) for each language’s spelling.

## Feature choices

The default Rust package reads, checks and formats graphs with either Rust derives or schema files. Only the analysis features build optional query indexes. The `edit` feature retains source, syntax and spans in a document. `analysis` enables graph queries, `proofs` adds independent policy queries, and `diff` includes those queries to compare guarantees. `petgraph` enables the graph adapter. `graaf-schemars` is separate. Go, Python, TypeScript and Ruby build from independent package features. The [binding registry](bindings.md#bring-a-rust-schema) requires Serde support on individual nodes and edges as well as the graph for source edits. No feature runs Lean in a host application.

## Upgrading an application

1. Read the stored data with the existing schema and retain the original sources.
2. Check those inputs against the candidate version. For format migrations, compare the reopened typed values, including metadata, parallel edges, defaults and order.
3. Compare the host's policies independently. Keep results such as unsupported or unreachable visible.
4. Review full rewrites separately. Formatting discards comments. Use the [editor](editing.md) for precise changes to existing source.

The pre-release API may change. Record breaking changes, input migration steps and proof scope in the release notes.
