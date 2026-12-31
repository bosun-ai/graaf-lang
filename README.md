# Graaf

Graaf is a typed language for writing and checking graphs in plain text.

A **graph** shows how things connect, from steps in a workflow to calls between functions.
In `start -> review -> ship`, the steps are **nodes** and the arrows are **edges**.

Tell Graaf that every path from `start` to `ship` must go through `review`.
If an agent adds `start -> ship`, Graaf shows you the shortcut before you run
the workflow.

<!-- End of the introduction from src/intro.md -->

[Install](#install) · [Try it in five languages](#find-the-shortcut) · [Language guide](docs/format.md) · [Project schemas](docs/schema-files.md) · [Rust derives](docs/schema.md) · [Proofs](proofs/README.md) · [Benchmarks](docs/benchmarks.md)

## Why Graaf?

Start with a line of code. It calls a function. The function lives in a module. The module depends on a package. A build job tests that package before another job ships it. Follow the arrows for a minute and almost everything in computer science starts to look like a graph.

At [Bosun](https://bosun.ai), we let agents edit those graphs. Ask one to “explain a failed review” and it can add a step and connect it in seconds. One extra arrow from `explain` to `publish` would let a failed review ship.

How do you spot that extra arrow when the plan has 500 steps?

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

The arrow `review -pass-> publish` describes **one route**. The rule `requires review.pass` covers **every arrival** at `publish`. Add `explain -> publish` and Graaf returns the route that broke the rule.

```text
release.graaf: steps[1].needs: publish requires review.pass
  review -fail-> explain -> publish
```

The [Rust schema](examples/release/schema.rs) uses Serde and Graaf derives to define `Check`, `Run` and the possible outcomes. Graaf resolves IDs, decodes typed data and checks graph rules before returning a value. Reading the file never runs a command. Keep mandatory rules in your application so the agent cannot edit them away.

## Install

| Language | Install a release | Get started |
| --- | --- | --- |
| [Rust](https://crates.io/crates/graaf-lang) | `cargo add graaf-lang --features proofs` and `cargo add serde --features derive` | [Define a schema](#rust) |
| [Python](https://pypi.org/project/graaf-lang/) 3.10+ | `python -m pip install graaf-lang` | [Python example](#python) |
| [TypeScript](https://www.npmjs.com/package/@bosun-ai/graaf-lang) · Node 22+ or browser | `npm install @bosun-ai/graaf-lang` | [TypeScript example](#typescript) |
| [Go](https://pkg.go.dev/github.com/bosun-ai/graaf-lang/bindings/go) 1.25+ | `go get github.com/bosun-ai/graaf-lang/bindings/go@latest` | [Go example](#go) |
| [Ruby](https://rubygems.org/gems/graaf-lang) 3.3+ | `gem install graaf-lang` | [Ruby example](#ruby) |

All five packages share a [release version](https://github.com/bosun-ai/graaf-lang/releases). In Rust, install `graaf-lang` and import it as `graaf`.

To try unreleased changes, [build a package locally](docs/bindings.md) or install the Rust crate from Git.

```sh
cargo add graaf-lang --git https://github.com/bosun-ai/graaf-lang --features proofs
cargo add serde --features derive
```

With a checkout and stable Rust you can also run the [release example](examples/release/) immediately. The second command adds a bypass and exits with an error.

```sh
cargo run --example release
cargo run --example release -- --bypass
```

## Find the shortcut

Save this as `review.graaf`. A directed acyclic graph can be perfectly valid and still have a shortcut. **Does every path from `start` to `ship` pass through `review`?**

```graaf
Dag {
    entry: start
    start: Node
    review: Node
    ship: Node

    start -> review -> ship
    start -> ship
}
```

Each program below prints `start -> ship`, the counterexample. Delete the last arrow and run it again. The result is `proven`. This checks that the path visits review. Requiring a **passing result** is a [different policy](docs/queries.md).

All five languages can read a [project schema](docs/schema-files.md). This example uses a Rust derive and one of the [three built-in schemas](docs/bindings.md#the-shipped-graphs) in the other packages. Selecting `Dag` requires a valid entry, reachable nodes, no cycles and no repeated directed pairs. The caller chooses the schema. Changing the first line of the document cannot turn those checks off.

### Rust

The Rust types below describe just what this file uses. The `proofs` feature adds `Claim` and `Verdict`. Basic parsing and the rules on `Dag` work with the default features.

<details>
<summary>Show the full Rust program, including the schema</summary>

```rust,no_run
use graaf::{Analyze, Claim, Edge, GraphSchema, Node, NodeKind, Verdict};
use serde::Deserialize;

#[derive(GraphSchema, Deserialize)]
#[graaf(require(reachable, acyclic, unique_edges))]
struct Dag {
    #[graaf(entry)] entry: String,
    #[graaf(nodes)] nodes: Vec<Step>,
    #[graaf(edges)] edges: Vec<Route>,
}

#[derive(Node, Deserialize)]
struct Step {
    #[graaf(id)] id: String,
    #[graaf(kind)] kind: Kind,
}

#[derive(NodeKind, Deserialize)]
enum Kind { Node }

#[derive(Edge, Deserialize)]
struct Route {
    #[graaf(from)] from: String,
    #[graaf(to)] to: String,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let graph = graaf::from_file::<Dag>("review.graaf")?;
    let claim = Claim::Checkpoint { from: "start", through: "review", to: "ship" };
    match graph.analysis().prove(claim)? {
        Verdict::Counterexample(trace) => {
            let ids: Vec<_> = trace.path.nodes().iter()
                .map(|node| graph.graph().nodes[node.index()].id.as_str())
                .collect();
            println!("{}", ids.join(" -> "));
        }
        Verdict::Proven(_) => println!("proven"),
        other => println!("{other:?}"),
    }
    Ok(())
}
```

</details>

### Python

```python
import graaf_lang as graaf

graph = graaf.from_file("review.graaf", schema="Dag")
verdict = graph.analysis().prove({
    "kind": "checkpoint", "from": "start", "through": "review", "to": "ship"
})
if verdict["status"] == "counterexample":
    print(" -> ".join(verdict["trace"]["path"].nodes))
else:
    print(verdict["status"])
```

### TypeScript

Use a Node ES module for this example. In the browser, pass a `File` to `fromFile`.

```ts
import { fromFile } from "@bosun-ai/graaf-lang";

const graph = await fromFile("review.graaf", { schema: "Dag" });
const verdict = graph.analysis().prove({
    kind: "checkpoint", from: "start", through: "review", to: "ship"
});
console.log(verdict.status === "counterexample"
    ? verdict.trace.path.nodes.join(" -> ")
    : verdict.status);
```

### Go

<details>
<summary>Show the full Go program</summary>

```go
package main

import (
    "context"
    "fmt"
    "log"
    "strings"

    "github.com/bosun-ai/graaf-lang/bindings/go"
)

func main() {
    ctx := context.Background()
    engine, err := graaf.New(ctx)
    if err != nil {
        log.Fatal(err)
    }
    defer engine.Close(ctx)

    opts := graaf.Options{Schema: graaf.SchemaNameDag}
    graph, err := engine.FromFile(ctx, "review.graaf", opts)
    if err != nil {
        log.Fatal(err)
    }
    verdict, err := graph.Analysis().Prove(ctx, graaf.Claim{
        Kind: graaf.ClaimKindCheckpoint, From: "start", Through: "review", To: "ship",
    })
    if err != nil {
        log.Fatal(err)
    }
    if verdict.Status == graaf.VerdictStatusCounterexample {
        fmt.Println(strings.Join(verdict.Trace.Path.Nodes, " -> "))
    } else {
        fmt.Println(verdict.Status)
    }
}
```

</details>

### Ruby

```ruby
require "graaf"

graph = Graaf.from_file("review.graaf", schema: "Dag")
verdict = graph.analysis.prove(
  "kind" => "checkpoint", "from" => "start", "through" => "review", "to" => "ship"
)
if verdict["status"] == "counterexample"
  puts verdict.dig("trace", "path").nodes.join(" -> ")
else
  puts verdict["status"]
end
```

Want to fix the graph in code? Open a `Document`, disconnect the shortcut and check the new revision. The complete examples in [Rust](bindings/src/catalog/checkpoint.rs), [Python](bindings/python/README.md), [TypeScript](bindings/typescript/README.md), [Go](bindings/go/README.md) and [Ruby](bindings/ruby/README.md) preserve the rest of the source.

## Give the arrows meaning

A code index needs a different vocabulary. A directory can contain a file. A file can declare a symbol. A line number belongs to the declaration.

```graaf
Codebase {
    src: Directory("src")
    lib-rs: File("src/lib.rs")
    parse: Symbol("parse")

    src -contains-> lib-rs -declares { line: 12 }-> parse
    lib-rs -references(23)-> parse
}
```

Each arrow creates one edge. The chain adds no direct link from `src` to `parse`. Reverse the declaration and the [schema](examples/codebase/schema.rs) rejects the endpoints. Try `line: -1` and the reader points to the number.

You can describe the allowed connections in Graaf too. In a schema, a node names a kind and an arrow says which kinds it can connect.

```graaf
Schema {
    name: "Codebase"
    Directory: Node("String")
    File: Node("String")
    Symbol: Node("String")

    Directory -edge("contains")-> File
    File -edge("declares")-> Symbol { fields: { line: "u32" } }
    File -edge("references")-> Symbol { value: "u32" }
}
```

[Load a schema in Rust, TypeScript, Python, Ruby or Go](docs/schema-files.md) and change it without rebuilding your program. Try `cargo run --example schema` from a checkout. The [fuller schema](examples/codebase/codebase.schema.graaf) adds nested directories and links between symbols.

| Try another graph | What it checks | Run from a checkout |
| --- | --- | --- |
| [Code index](examples/codebase/codebase.graaf) | Which kinds of nodes an arrow can connect | `cargo run --example codebase` |
| [Metro](examples/metro.graaf) | Every station is reachable, even with cycles | `cargo run --example metro` |
| [Infrastructure](examples/infrastructure.graaf) | A service publishes to a queue that delivers to a worker | `cargo run --example infrastructure` |
| [Order](examples/order.graaf) | Every route to delivery includes payment | `cargo run --example order` |
| [Calibration](examples/fields/schema.rs) | Rust types define field names, units and optional values | `cargo run --example fields` |

## What Graaf checks

Every checked graph has unique node IDs and resolved endpoints. An entry, when present, must exist. The schema controls additional guarantees. The default Rust reader can borrow identifiers from the input and builds ordered adjacency for traversal. [See the memory layout and costs](docs/checks.md).

The [Lean 4 proofs](proofs/README.md) cover the mathematical models. [Rust tests](docs/checks.md) exercise the implementation separately. Graaf can show that every route passes through a review. Whether the reviewer really ran and whether its answer is trustworthy are the host’s responsibility.

## Explore Graaf

<details>
<summary>Rust API and optional features</summary>

| Need | API |
| --- | --- |
| Load a [project schema](docs/schema-files.md) | `graaf::Schema::load(path)` |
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

</details>

- [Write a document](docs/format.md) · [Define types with Serde](docs/schema.md) · [Describe ordinary fields](docs/schema.md#ordinary-rust-fields)
- [Edit source](docs/editing.md) · [Traverse graphs](docs/analysis.md) · [Compare revisions](docs/differences.md) · [Check policies](docs/queries.md)
- [Outcomes and retries](docs/contracts.md) · [Borrowing IDs](tests/borrowing.rs) · [Parser benchmarks](docs/benchmarks.md) · [Bindings](docs/bindings.md)
- [Roadmap](docs/roadmap.md) · [Compatibility](docs/compatibility.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Releases](docs/releases.md)

Graaf is experimental. The text format supports the JSON-compatible subset of Serde. Use [`Document::format`](docs/editing.md#format-a-document) to keep comments. `graaf::to_string` writes a fresh document from graph data.

## Authors and license

Graaf is by [Timon Vonk](https://github.com/timonv) and [Bosun.ai](https://github.com/bosun-ai). [MIT](LICENSE) © 2026 Bosun.ai.
