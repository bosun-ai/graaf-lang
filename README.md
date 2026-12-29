# Graaf

## Why Graaf?

A release should only reach `publish` after a passing review. It’s easy to check the arrow from `review`. It’s harder to notice a new path through `explain` that bypasses the check.

```graaf
Release {
    entry: review
    review: Check
    publish: Run("ship") requires review.pass
    explain: Run("explain")

    review -pass-> publish
    review -fail-> explain
}
```

`review -pass-> publish` adds a route. `requires review.pass` checks **every** route to `publish`. Add `explain -> publish` and the read fails with a counterexample.

```text
release.graaf: steps[1].needs: publish requires review.pass
  review -fail-> explain -> publish
```

Graaf is a text format for typed directed graphs. The host defines the vocabulary and rules once. The reader resolves names, decodes payloads and checks the graph before returning it. A Rust caller gets `Checked<G>`, with ordered adjacency and access to the original typed data. Nothing in the document executes.

[Roadmap](docs/roadmap.md) · [Editing](docs/editing.md) · [Analysis](docs/analysis.md) · [Policies](docs/queries.md) · [Comparisons](docs/differences.md) · [Language guide](docs/format.md) · [Rust derives](docs/schema.md) · [Python, TypeScript, Go and Ruby](docs/bindings.md) · [Graph guarantees](docs/checks.md) · [Benchmarks](docs/benchmarks.md)

## Relationships belong to the schema

A code index needs to distinguish declarations from references. One chain can describe both containment and a declaration.

```graaf
Codebase {
    src: Directory("src")
    lib-rs: File("src/lib.rs")
    parse: Symbol("parse")

    src -contains-> lib-rs -declares { line: 12 }-> parse
    lib-rs -references(23)-> parse
}
```

The [Rust enum](examples/codebase/schema.rs) lets a directory contain a file and a file declare a symbol. Reverse the declaration and the reader points to `declares`. A negative line number fails at the number. Each arrow creates exactly one edge with its own type and data. Nothing adds a direct link from `src` to `parse`.

| Example | What it checks | Run |
| --- | --- | --- |
| [Code index](examples/codebase/codebase.graaf) | Typed relationships and permitted endpoint kinds | `cargo run --example codebase` |
| [Infrastructure](examples/infrastructure.graaf) | A service publishes to a queue, which delivers to a worker | `cargo run --example infrastructure` |
| [Order](examples/order.graaf) | Every route to delivery includes payment | `cargo run --example order` |

## Try it

With a checkout and a recent stable Rust toolchain, run the [complete release example](examples/release/schema.rs). It adds a build step. The first command succeeds. The second introduces a bypass and exits with an error.

```sh
cargo run --example release
cargo run --example release -- --bypass
```

The example gives `review` a default `pass` result, so `review -> build` means `review -pass-> build`. A failed retry clears an earlier pass. The [outcome guide](docs/contracts.md) explains how to model retries, fallbacks and host policy.

### Use the Rust crate

Graaf is available from its public Git repository. The first registry release is pending. Add the `graaf-lang` package, import it as `graaf`, and commit your application’s lockfile to pin the revision.

```sh
cargo add graaf-lang --git https://github.com/bosun-ai/graaf-lang
cargo add serde --features derive
```

### Use another language

| Runtime | Package | Start here |
| --- | --- | --- |
| Python | `graaf-lang` • import `graaf_lang` | [`PyO3` and typed dictionaries](docs/bindings.md#python) |
| TypeScript | `graaf-lang` | [Node and browsers](docs/bindings.md#typescript) |
| Go | `github.com/bosun-ai/graaf-lang/bindings/go` | [Embedded WASI module](docs/bindings.md#go) |
| Ruby | `graaf-lang` • require `graaf` | [Ruby hashes and RBS signatures](docs/bindings.md#ruby) |

The packages follow the [Rust API](docs/bindings.md#start-from-the-rust-api). Read a checked graph, ask its analysis view about a path, then edit the source document. Try finding a shortcut around a required review in [Rust](bindings/src/catalog/checkpoint.rs), [Python](bindings/python/README.md), [TypeScript](bindings/typescript/README.md), [Go](bindings/go/README.md) or [Ruby](bindings/ruby/README.md). Each package includes generated types, operations and the guides. The Rust crate has no dependency on these runtimes. See [local builds](docs/bindings.md) for the commands to use before a registry release.

## A network with cycles

A transit network can have cycles and still require that every station is reachable from Central.

```graaf
Metro {
    entry: central

    central: Station { lines: 4 }
    museum: Station { lines: 1 }
    harbor: Interchange

    central -> museum { minutes: 3 }
    museum -> harbor { minutes: 6 }
    harbor -> central { minutes: 4 }
}
```

Run `cargo run --example metro` to check and traverse this graph. Add `-- --schema` to print its JSON Schema or `-- examples/metro.graaf` to load a file.

## Define a graph

A field's Rust type controls its data. A small number of attributes identify graph roles. This complete example runs as a documentation test.

```rust
use graaf::{GraphSchema, Node, NodeKind, Edge};
use serde::{Deserialize, Serialize};

#[derive(GraphSchema, Deserialize, Serialize)]
#[graaf(require(reachable))]
struct Metro {
    #[graaf(entry)] start: String,
    #[graaf(nodes)] stops: Vec<Stop>,
    #[graaf(edges)] routes: Vec<Route>,
}

#[derive(Node, Deserialize, Serialize)]
struct Stop {
    #[graaf(id)] id: String,
    #[graaf(kind)] kind: Kind,
}

#[derive(NodeKind, Deserialize, Serialize)]
enum Kind {
    Station { lines: u8 },
    Interchange,
}

#[derive(Edge, Deserialize, Serialize)]
struct Route {
    #[graaf(from)] from: String,
    #[graaf(to)] to: String,
    minutes: u16,
}

let source = r#"Metro {
    entry: central
    central: Station { lines: 4 }
    harbor: Interchange
    central -> harbor { minutes: 4 }
}"#;

let graph = graaf::from_str::<Metro>(source)?;
let (target, route) = graph.outgoing(0).next().unwrap();
assert_eq!(graph.graph().stops[target].id, "harbor");
assert_eq!(route.minutes, 4);

let proof = graph.reachability_from(0)?;
assert!(proof.verify(graph.graph(), 0));

let text = graaf::to_string(graph.graph())?;
let mut bytes = Vec::new();
graaf::to_writer(&mut bytes, graph.graph())?;
assert_eq!(bytes, text.as_bytes());
let reopened = graaf::from_str::<Metro>(&text)?;
assert_eq!(reopened.graph().start, "central");
# Ok::<(), Box<dyn std::error::Error>>(())
```

Change `harbor` on the last line to `harbour` and the read fails at the unknown ID. Change `minutes` to `-1` and the unsigned integer rejects it. Remove the route and the reachability requirement reports the isolated stop.

## Ordinary fields

Add `name: String` or `labels: BTreeMap<String, String>` directly to a graph. Serde supplies their names and types. For a map like `limits: BTreeMap<String, Limit>`, the Rust value can also define a short spelling.

```graaf
limits {
    width: Pixels
    height: Pixels?
    burst: Frames = 5
}
```

The [calibration example](examples/fields/schema.rs) derives `graaf::Field` on `Limit`. Its members `unit`, `enforced` and `ceiling` describe how to read and write each declaration. Try `cargo run --example fields` or [see how fields work](docs/schema.md#ordinary-rust-fields).

## Rust API

| Need | API |
| --- | --- |
| Read a file and retain its path in errors | `graaf::from_file::<G>(path)` |
| Write to a string or buffered destination | [`graaf::to_string(graph)` or `graaf::to_writer(writer, graph)`](docs/format.md#streaming-output) |
| Read a named buffer, including borrowed IDs | `graaf::from_str_at::<G>(path, text)` |
| Read anonymous text | `graaf::from_str::<G>(text)` |
| Point an editor at source values | `graaf::from_str_with_spans::<G>(text)` |
| Ask for a completion at a partial word | `graaf::expected::<G>(prefix)` |
| Check a value built in Rust or decoded from JSON | `graaf::Checked::new(value)` |
| Browse edge payloads without copying them | `checked.outgoing(source_index)` |
| Edit and check again | `checked.into_inner()`, edit, then `Checked::new` |
| Describe graph roles without a document | `graaf::schema_for!(G)` |
| Export JSON Schema with `x-graaf` | `graaf_schemars::schema_for::<G>()` |
| Edit a revision without rewriting unrelated text | Enable `edit` and use [Document](docs/editing.md) |
| Traverse a graph and inspect components | Enable `analysis` and use [Analyze](docs/analysis.md) |
| Compare graph revisions and policy results | Enable `diff` and use [compare](docs/differences.md) |
| Check an independent policy | Enable `proofs` and use [Claim](docs/queries.md) |
| Use petgraph algorithms | Enable the `petgraph` feature and call `checked.to_petgraph()` |

Every checked graph has unique node IDs and resolved endpoints. An entry, when present, must exist. Reachability, acyclicity, unique directed pairs and typed edge rules are opt-in. The host chooses these rules. A document cannot turn them off.

## Read further

- [Writing documents](docs/format.md) covers strings, field declarations, named arrows, edge order and the full grammar.
- [Derives and schema interop](docs/schema.md) covers Serde, Schemars, custom rules and library adapters.
- [Required results](docs/contracts.md) explains retries, fallbacks and counterexamples.
- [Lean 4 proofs](proofs/README.md) states the mathematical claims and how to reproduce them.
- [Guarantees and cost](docs/checks.md) explains the proof, memory layout, measurements and limitations.
- [Parser benchmarks](docs/benchmarks.md) compare the handwritten reader and Pest on the same typed graphs, including peak and retained heap.
- [Borrowing tests](tests/borrowing.rs) show how to read a network without copying identifiers.
- [Pipeline tests](tests/pipeline.rs) show a second domain with flattened actions, metadata, optional inputs and failure routes.
- [Bindings](docs/bindings.md) covers the packaged schemas, editing, analysis, policy checks, comparisons and custom Rust hosts.
- [Releasing](docs/releases.md) describes the version, package checks and publication controls.
- [Compatibility](docs/compatibility.md) covers upgrades, features and format migrations.
- [Contributing](CONTRIBUTING.md) explains the test-first workflow and CI checks.
- [Security](SECURITY.md) explains private reporting and handling untrusted graphs.

Graaf is experimental. The text codec supports the JSON-compatible subset of Serde. Entry IDs, node IDs and edge endpoints can [borrow directly from the input](docs/schema.md#borrowing-identifiers). Other payloads use owned values. Formatting drops comments. A structural proof says nothing about whether an external command will run successfully.

## License

[MIT](./LICENSE) © 2026 Bosun.ai.
