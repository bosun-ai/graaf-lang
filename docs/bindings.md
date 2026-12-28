# Python, TypeScript and Go

Use the same reader for editing a graph in the browser, checking it in a Python script and loading it in a Go service. One Rust schema defines which routes are legal. Every package runs the same tests against [a document](../bindings/fixtures/publish.graaf) and [its decoded graph](../bindings/fixtures/publish.json).

## The shipped graphs

```graaf
Dag {
    entry: review
    review: Node
    publish: Data("ship") requires review.pass with { label: "Publish" }
    explain: Data({ reason: "needs changes" })

    review -pass-> publish
    review -fail-> explain
}
```

Select the schema in the caller. The document header must match. This keeps a file from changing the host's policy.

| Schema | Entry | Cycles | Disconnected nodes | Repeated source and target |
| --- | --- | --- | --- | --- |
| `Multigraph` | Absent | Allowed | Allowed | Allowed |
| `Graph` (default) | Required | Allowed | Allowed | Allowed |
| `Dag` | Required | Rejected | Rejected | Rejected, even with different edge kinds |

`Graph` and `Dag` check unique IDs, the entry, endpoints and declared requirements. They use the same [Rust types](../bindings/src/catalog.rs).

- `Node` has no payload. `Data(value)` carries any supported [ordinary value](format.md#data), including a record, list or `null`.
- A plain arrow means `pass`. The two execution schemas define `-pass->` and `-fail->` as outcomes and `-fallback->` as a route without a known result. Only the first two can appear in `requires`. Read the [rules for every arrival](contracts.md).
- Put a record in the graph's `meta:` field. Nodes accept `with { label: "…", meta: { … } }`. Edge records take the same two optional fields directly after the target.
- The execution graph has `entry`, `nodes` and `edges` in declaration order. A node has `id`, `kind` and optional `requires` such as `review.pass` or `[a.pass, b.fail]`. A kind is `"Node"` or `{"Data": value}`. An edge has `from`, `to` and an optional `on` condition. An omitted `on` stays omitted. An empty metadata record is omitted when writing.

The returned values are ordinary editable data. Each formatter decodes and checks that data again. Once a caller edits a value, the original successful read says nothing about the edited graph. The formatter drops comments and may join adjacent arrows into chains.

### Structural links

```graaf
Multigraph {
    app: Data({ file: "app.rs" })
    parse: Node with { label: "parse" }
    unused: Node

    app -link-> parse { label: "calls" meta: { line: 9 } }
    app -> parse { label: "calls" meta: { line: 14 } }
    parse -> parse
}
```

Select `Multigraph` in the caller to load [this code index](../bindings/fixtures/network.graaf). It permits isolated nodes, self-loops and repeated connections. A plain arrow and `-link->` both represent structural relationships. Use labels for the domain name and metadata for individual observations. The document omits an entry point and has no outcomes or requirements.

`Graph` and `Dag` accept `requires [a.pass, b.fail]` as well as a scalar. Python and TypeScript expose a string or a nonempty list. Go keeps `Node.Requires` for a single fact and `Node.RequiresAll` for a list. A duplicate diagnostic includes the earlier position in `conflict` alongside the primary path and range.

## Python

Use CPython 3.10 or later. From a checkout with Rust installed, run the following in a virtual environment. Once published, install the `graaf-lang` distribution with pip.

```sh
python -m pip install .
```

```python
import graaf_lang as graaf

graph = graaf.load("bindings/fixtures/publish.graaf", schema="Dag")
assert graph["nodes"][1]["requires"] == "review.pass"
text = graaf.dumps(graph, schema="Dag")
assert graaf.loads(text, schema="Dag") == graph
```

`load(path)` reads UTF-8 bytes, preserving CRLF offsets. `loads(source, document="ship.graaf")` accepts memory input. Both accept the keyword `schema`. The PyO3 module releases the interpreter while Rust handles a request. Typed dictionaries and `py.typed` ship in the wheel. `GraafError` is a `ValueError`.

For a local wheel and source archive, install Maturin 1.17.1 and run `maturin build --release --out dist` and `maturin sdist --out dist`. Install one into a clean environment and run `python -m unittest discover -s bindings/python/tests`.

The all-feature Rust tests link a Python interpreter. If a Python version manager selects an installation whose shared library has moved, use a virtual environment or set `PYO3_PYTHON` to an interpreter with a working shared library, for example `export PYO3_PYTHON="$(command -v python3)"` on macOS.

## TypeScript

The ESM package runs in Node 22+ and modern browsers. It includes WebAssembly and TypeScript declarations. The Node entry reads the adjacent module from disk. Browsers fetch it once using top-level await. Keep the emitted `.wasm` file next to the JavaScript or let your bundler handle its relative URL. Serve it as `application/wasm`.

```ts
import { parse, format, type Options } from "graaf-lang";

const options: Options = { schema: "Dag", document: "example.graaf" };
const graph = parse("Dag { entry: a a: Node b: Node a -> b }", options);
console.log(format(graph, options));
```

`parse` and `format` throw `GraafError` on failure. JavaScript numbers cannot represent every Graaf integer. The adapter rejects non-finite numbers and integers outside the safe range. Store exact large identifiers as strings.

Build from the checkout with Node, npm, stable Rust and the **same version** of `wasm-bindgen-cli` as `wasm-bindgen` in the workspace lockfile. The following commands use jq.

```sh
rustup target add wasm32-unknown-unknown
version=$(cargo metadata --all-features --locked --format-version 1 | jq -r '.packages[] | select(.name == "wasm-bindgen").version')
cargo install wasm-bindgen-cli --version "=$version" --locked
cd bindings/typescript
npm ci --ignore-scripts
npm pack
sh test-package.sh "$PWD"/graaf-lang-*.tgz
```

Use `npm install /path/to/graaf-lang-0.1.0.tgz` in another project, substituting the archive you built. After publication use `npm install graaf-lang`.

## Go

The module embeds the Rust reader compiled to WASI. Reuse an `Engine` to share compilation. Each call gets fresh memory, input and output, without filesystem or network access. Calls may run concurrently. Cancel the context to stop work.

```go
package main

import (
    "context"
    "fmt"
    "log"

    "github.com/bosun-ai/graaf-lang/bindings/go"
)

func main() {
    ctx := context.Background()
    engine, err := graaf.New(ctx)
    if err != nil { log.Fatal(err) }
    defer engine.Close(ctx)

    opts := graaf.Options{Schema: "Dag", Document: "example.graaf"}
    graph, err := engine.Parse(ctx, "Dag { entry: a a: Node b: Node a -> b }", opts)
    if err != nil { log.Fatal(err) }
    fmt.Println(graph.Edges[0].To)
}
```

`engine.Format(ctx, graph, opts)` returns checked text. Use `errors.As` with `*graaf.Error` for graph failures. A zero `graaf.Kind` means `Node`. Set `Kind.Data` to a `json.RawMessage` for `Data(value)`. Metadata values also preserve their JSON bytes.

Use Go 1.25 or later. From a source checkout, generate the embedded reader once before working in the module. Rerun generation when Rust changes.

```sh
rustup target add wasm32-wasip1
cd bindings/go
go generate ./...
go test -race ./...
```

Point another local Go project at this directory with `go mod edit -replace github.com/bosun-ai/graaf-lang/bindings/go=/absolute/path/to/graaf-lang/bindings/go` and run `go mod tidy` after adding the import.

Until the first Go release, use the local build above. The main branch contains only the sources. A future module tag will include the tested WASI binary so consumers can use `go get` without Rust or cgo.

## Diagnostics and completion

| Operation | Python | TypeScript | Go |
| --- | --- | --- | --- |
| Enumerate compiled schemas | `schemas()` | `schemas()` | `engine.Schemas(ctx)` |
| Read vocabulary and rules | `schema("Dag")` | `schema("Dag")` | `engine.Schema(ctx, "Dag")` |
| Ask what goes at the cursor | `expected(prefix, schema="Dag")` | `expected(prefix, options)` | `engine.Expected(ctx, prefix, opts)` |

For `Dag { entry: a a: Node b: Node requires a.` the hint is `outcome`. For `Dag { entry: a a: Node a -fa` the hint is `{"kind":"edgeKind","names":["pass","fail","fallback"]}`. Filter these names by the unfinished word in the editor. A restricted outcome hint also includes `names`. Other categories are `nodeKind`, `requirement`, `port` (older dot syntax) and `fieldType`. A `nodeKind` hint for `check: ` includes `"field":"check"` so a host can suggest values for a root field with that name. Explicit `node check: ` only asks for node kinds. A custom Rust map can return `{"kind":"fieldType","field":"limits"}`. The `schema.fields` object gives each map's declaration keys. A `requirement` hint includes the node IDs declared so far. A `key` hint includes `path` and `excluded` for field suggestions inside a record. A `value` hint includes the Serde `path` of the value. The absence of a hint is `None`, `null` or `nil`. See [completion semantics](format.md#completing-a-document).

The schema’s `ports` array gives the text and Serde names, `role`, `payload` and the allowed `from` and `to` node kinds. An empty list allows every kind. See [the Rust schema](schema.md#edge-kinds) for the shapes of the three payload forms.

Errors include the document name, a Serde field path such as `nodes[1].requires` and, when available, a source span and an ordered route of spans. A span gives the start and exclusive end in **UTF-8 bytes**. Slice `source.encode("utf-8")` in Python, `new TextEncoder().encode(source)` in JavaScript or the source string directly in Go. Python file reads and Go source reads reject invalid UTF-8 and report the offending bytes in the original input. Errors on edited values can have no text location. Use `document` or `Document` to label memory input. The default is `<memory>`.

## Bring a Rust schema

The [Rust library](schema.md) supports domain types such as `Release` and `Metro`. The prebuilt packages know only the three schemas above. A JSON Schema description cannot carry Rust deserializers, edge checks or outcome functions. To expose those rules in your application, register the actual Rust types with `graaf-bindings`.

```rust,ignore
use graaf_bindings::graphs;

let hosts = graphs![Release, Metro];
let response = hosts.call(r#"{"op":"schema","schema":"Release"}"#);
```

Each type must implement `GraphSchema`, `Serialize` and `DeserializeOwned`. The [host test](../bindings/tests/host.rs) registers the release, code index and calibration schemas. It tests result requirements, typed edge payloads, endpoint checks on edited data and filtered completion in the middle of a chain. The registry dispatches only to compiled types. Register each schema name once.

A request has `op`, `schema` and optional `document` fields. `parse` and `expected` take `source`. `format` takes the graph's Serde representation in `graph`. `schema` returns the graph vocabulary. `schemas` needs no schema name. A reply is either `{"ok": …}` or `{"error": …}`. No operation executes a node.

For a custom distribution, use your registry in place of [`GRAPHS`](../bindings/src/catalog.rs), supply guest types for the Serde shape you selected and rebuild the desired adapters. Borrowed Rust graph views and the adjacency index stay in Rust. Cross-language calls allocate owned data and use JSON at the boundary. The [native measurements](benchmarks.md) exclude that cost.

## Cargo features

`graaf-packages` has an empty default feature set. All binding-specific dependencies are optional. The shared `catalog` feature selects the three packaged graphs. The three public build commands enable it automatically.

| Target | Build from the repository root |
| --- | --- |
| PyO3 | `cargo build -p graaf-packages --features python --lib` |
| WebAssembly for TypeScript | `cargo build -p graaf-packages --features typescript --target wasm32-unknown-unknown --lib` |
| WASI for Go | `cargo build -p graaf-packages --features go --target wasm32-wasip1 --bin graaf-go` |

These commands compile the adapters. Use the language-specific packaging instructions above to install them. [CI checks isolation](../scripts/check-features.sh) and tests the distribution archives.
