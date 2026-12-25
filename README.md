# Graaf

Graaf is a text format for typed directed graphs. Define the graph once in Rust, derive its schema and load documents as `Checked<YourType>`. The type decides which connections are valid and which properties must hold.

```text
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

This network has a cycle. Every station is reachable from Central. A build pipeline can use the same syntax and also require acyclicity.

## Try it

With a checkout and a recent stable Rust toolchain, run the metro example. It reads a document, checks it, traverses its connections and verifies a reachability witness against the original data. Pass `--schema` to print the combined JSON Schema.

```sh
cargo run --example metro
cargo run --example metro -- --schema
cargo run --example metro -- examples/metro.graaf
cargo test --workspace --all-features --locked
```

For another Rust project with read access to this private repository, add the façade crate under its default name. Commit the application's lockfile to pin the revision. The crates have publishing disabled.

```sh
cargo add graaf --git ssh://git@github.com/bosun-ai/graaf-lang.git
cargo add serde --features derive
```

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
let reopened = graaf::from_str::<Metro>(&text)?;
assert_eq!(reopened.graph().start, "central");
# Ok::<(), Box<dyn std::error::Error>>(())
```

Change `harbor` on the last line to `harbour` and the read fails at the unknown ID. Change `minutes` to `-1` and the unsigned integer rejects it. Remove the route and the reachability requirement reports the isolated stop.

## Require an outcome

A step can state a condition on every arrival. In this example the release host gives each step a default `pass` result. The second arrow only runs on failure.

```text
Release {
    entry: review
    review: Check
    publish: Run("ship") requires review.pass
    explain: Run("explain")

    review -> publish
    review.fail -> explain
}
```

Adding `explain -> publish` would let a failed review reach publication. The parser rejects the change and reports the failing route. The latest review counts, so a failed retry clears an earlier pass. The [full example](examples/release/schema.rs) adds a build step. Try the good graph and then the bypass.

```sh
cargo run --example release
cargo run --example release -- --bypass
```

## Choose a boundary

| Need | API |
| --- | --- |
| Read a file and retain its path in errors | `graaf::from_file::<G>(path)` |
| Read a named buffer, including borrowed IDs | `graaf::from_str_at::<G>(path, text)` |
| Read anonymous text | `graaf::from_str::<G>(text)` |
| Point an editor at source values | `graaf::from_str_with_spans::<G>(text)` |
| Ask for a completion at a partial word | `graaf::expected::<G>(prefix)` |
| Check a value built in Rust or decoded from JSON | `graaf::Checked::new(value)` |
| Browse edge payloads without copying them | `checked.outgoing(source_index)` |
| Edit and check again | `checked.into_inner()`, edit, then `Checked::new` |
| Describe graph roles without a document | `graaf::schema_for!(G)` |
| Export JSON Schema with `x-graaf` | `graaf_schemars::schema_for::<G>()` |
| Use petgraph algorithms | Enable the `petgraph` feature and call `checked.to_petgraph()` |

Every checked graph has unique node IDs and resolved endpoints. An entry, when present, must exist. Reachability, acyclicity, unique directed pairs and typed edge rules are opt-in. The host chooses these rules. A document cannot turn them off.

## Read further

- [Writing documents](docs/format.md) covers strings, parameters, ports, edge order and the full grammar.
- [Derives and schema interop](docs/schema.md) covers Serde, Schemars, custom rules and library adapters.
- [Required results](docs/contracts.md) explains retries, fallbacks and counterexamples.
- [Lean 4 proofs](proofs/README.md) states the mathematical claims and how to reproduce them.
- [Guarantees and cost](docs/checks.md) explains the proof, memory layout, measurements and limitations.
- [Parser benchmarks](docs/benchmarks.md) compare the handwritten reader and Pest on the same typed graphs, including peak and retained heap.
- [Borrowing tests](tests/borrowing.rs) show how to read a network without copying identifiers.
- [Pipeline tests](tests/pipeline.rs) show a second domain with flattened actions, metadata, optional inputs and failure routes.
- [Contributing](AGENTS.md) describes the test-first workflow and CI checks.

Graaf is experimental. The text codec supports the JSON-compatible subset of Serde. Entry IDs, node IDs and edge endpoints can [borrow directly from the input](docs/schema.md#borrowing-identifiers). Other payloads use owned values. Formatting drops comments. A structural proof says nothing about whether an external command will run successfully.
