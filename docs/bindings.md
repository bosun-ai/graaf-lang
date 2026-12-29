# Graaf for Python, TypeScript, Go and Ruby

Use the same graph rules in an editor, a script and a service. Each package calls the Rust reader. It can also answer questions about paths, explain a failed policy, edit the original text and compare two revisions.

Start with a working example in [Python](../bindings/python/README.md), [TypeScript](../bindings/typescript/README.md), [Go](../bindings/go/README.md) or [Ruby](../bindings/ruby/README.md). Each one finds a route to `ship` that skips `review`, then shows what changes when that route is gone. Each README lists the operations using that language's names.

The packages include these guides for offline reading. Look in `graaf_lang/guides/` in Python, `dist/guides/` in npm and `guides/` in the Go module or Ruby gem. Links to the repository's tests and examples need a checkout.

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

`Graph` and `Dag` accept `requires [a.pass, b.fail]` as well as a scalar. Python, TypeScript and Ruby expose a string or a nonempty list. Go keeps `Node.Requires` for a single fact and `Node.RequiresAll` for a list. A duplicate diagnostic includes the earlier position in `conflict` alongside the primary path and range.

## Choose the operation

The names here follow Python and Ruby. TypeScript uses `shortestPath` and Go uses `engine.ShortestPath` for `shortest_path`. In every language, choose the schema in the caller and pass it again on subsequent calls. Node arguments are IDs. Positions start at zero and follow declaration order.

| Question | Where to start |
| --- | --- |
| What can I write here? | `schemas` lists the available schemas. `schema` describes their vocabulary. `json_schema` describes the serialized data. `expected` and `suggest_edges` narrow the suggestions. |
| Is the document valid? | `parse` reads a document. `check` rechecks a value after you edit it. `format` checks it and writes fresh text. |
| Where did this value come from? | `parse_with_spans` returns the graph, field locations, body, arrow and comment ranges. `syntax_at` finds the key or declaration at a byte offset. `field_path` encodes literal keys and indices. `edge_spans` maps a path's arrow indices back to text. |
| Can I print a fragment? | `node_text`, `edge_text` and `data_text` render a single declaration, arrow or literal. |
| Which names can I use? | `is_identifier` checks the spelling. `check_endpoints` checks the two kinds for a named arrow. `supports_dot` checks its short syntax. For compact declarations, `resolve_field` looks up a map and `is_reserved` checks a metadata key. |
| How can I keep comments? | `edit` applies a batch to the original source. `preview` compares a proposed graph with that source and flags a full rewrite. |
| Which arrows touch a node? | `node_at` and `node_index` convert between positions and IDs. `successors` and `predecessors` return the neighbor ID and the index into `edges` for each arrow. `index_bytes` measures Rust's adjacency storage. |
| Where can I go? | `reachable_from` includes the start. `shortest_path` finds one route. `simple_paths` takes a maximum edge count per path and a result limit. `dominates` checks a checkpoint on every path to a reachable target. |
| Can I order these nodes? | `topological_order` returns an order or a cycle. `cycle`, `back_edges` and `strongly_connected_components` help explain loops. |
| Can I check the evidence? | `reachability_from` needs every node to be reachable. Pass its tree to `verify_reachability` with the same graph and root. `prove` decides a policy. `outcomes` lists possible results per edge. `requirement` constructs a checked reference and `requirement_parts` splits one. |
| What changed? | `compare` takes optional renames and claims. `compare_by` pairs nodes by a unique string at a JSON pointer such as `/meta/key`. |

### Follow a path back to the source

```python
import graaf_lang as graaf

text = "Graph { entry: a a: Node b: Node a -> b a -fail-> b }"
graph = graaf.parse(text)
path = graaf.shortest_path(graph, "a", "b", selection=[1])
assert path is not None and path["edges"] == [1]
start, end = graaf.edge_spans(text, path["edges"])[0]
assert b"-fail->" in text.encode("utf-8")[start:end]
```

An [analysis](analysis.md) selection keeps all nodes and only the specified arrows. Omit it for all arrows. An empty list keeps none. Even when two arrows have the same endpoints, their indices refer to distinct occurrences in the original graph. Resolve positions against the same source revision. After any edit, parse the new text again for fresh positions.

A [policy](queries.md) can return evidence, a counterexample, an unreachable target or an unsupported model. For example, a requirement about every arrival needs the full graph. Selecting a subset could hide an arrival. For a structural graph, `outcomes` returns an empty list for each link. A route with an unknown outcome has a null entry instead.

### Change a document

Use a list of [edits](editing.md) to apply several changes together. Each item has an `op` tag and the fields below. The reader checks the final document and returns either the complete text or an error. `node` and `edge` records use the same shapes as the parsed graph.

| `op` | Fields |
| --- | --- |
| `rename` | `from`, `to` |
| `set` | `path` such as `["nodes", 0, "meta", "a.b"]` and `value`. A literal key may contain dots. |
| `insert` / `remove` | `node` to add, or `id` to remove |
| `connect` / `disconnect` | `edge` to add, or `index` to remove |
| `replace_edge` | `index`, `edge` |
| `insert_between` | `index`, the new `node` and its `left` and `right` edges |

Use `preview` when you already have the entire replacement graph. If `is_rewrite` is true, review the new text before saving it. A full rewrite can drop comments. [Compare](differences.md) the two parsed values to see how the change affects the graph and its policies.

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

## Ruby

Use Ruby 3.3+ on a platform supported by the `wasmtime` gem. Build the gem from the repository root with Rust installed.

```sh
rustup target add wasm32-wasip1
sh bindings/build-wasi.sh ruby
cd bindings/ruby
gem build graaf-lang.gemspec --strict
gem install ./graaf-lang-*.gem
ruby example.rb
```

```ruby
require "graaf"

graph = Graaf.parse("Dag { entry: a a: Node b: Node a -> b }", schema: "Dag")
puts Graaf.shortest_path(graph, "a", "b", schema: "Dag").fetch("nodes").join(" -> ")
```

`Graaf.load_file(path)` reads a local file. Graphs and results are hashes with string keys. The gem ships RBS signatures in `sig/`. Rescue `Graaf::Error` to inspect a failure. From `bindings/ruby`, run `sh test-package.sh ./graaf-lang-*.gem` to test an archive in a temporary gem directory with the locked dependencies. The gem compiles the embedded WASI reader once and gives each call fresh memory and streams.

## Diagnostics and completion

| Operation | Python | TypeScript | Go | Ruby |
| --- | --- | --- | --- | --- |
| Enumerate compiled schemas | `schemas()` | `schemas()` | `engine.Schemas(ctx)` | `Graaf.schemas` |
| Read vocabulary and rules | `schema("Dag")` | `schema("Dag")` | `engine.Schema(ctx, "Dag")` | `Graaf.schema("Dag")` |
| Ask what goes at the cursor | `expected(prefix, schema="Dag")` | `expected(prefix, options)` | `engine.Expected(ctx, prefix, opts)` | `Graaf.expected(prefix, schema: "Dag")` |

For `Dag { entry: a a: Node b: Node requires a.` the hint is `outcome`. For `Dag { entry: a a: Node a -fa` the hint is `{"kind":"edgeKind","names":["pass","fail","fallback"]}`. Filter these names by the unfinished word in the editor. A restricted outcome hint also includes `names`. Other categories are `nodeKind`, `requirement`, `port` (older dot syntax) and `fieldType`. A `nodeKind` hint for `check: ` includes `"field":"check"` so a host can suggest values for a root field with that name. Explicit `node check: ` only asks for node kinds. A custom Rust map can return `{"kind":"fieldType","field":"limits"}`. The `schema.fields` object gives each map's declaration keys. A `requirement` hint includes the node IDs declared so far. A `key` hint includes `path` and `excluded` for field suggestions inside a record. A `value` hint includes the Serde `path` of the value. The absence of a hint is `None`, `null` or `nil`. See [completion semantics](format.md#completing-a-document).

The schema’s `ports` array gives the text and Serde names, `role`, `payload` and the allowed `from` and `to` node kinds. An empty list allows every kind. See [the Rust schema](schema.md#edge-kinds) for the shapes of the three payload forms.

Errors include the document name, a Serde field path such as `nodes[1].requires` and, when available, a source span and an ordered route of spans. A span gives the start and exclusive end in **UTF-8 bytes**. Slice `source.encode("utf-8")` in Python, `new TextEncoder().encode(source)` in JavaScript, `source.byteslice(start...stop)` in Ruby or the source string directly in Go. Python and Ruby file reads and Go source reads reject invalid UTF-8 and report the offending bytes in the original input. Errors on edited values can have no text location. Use `document` or `Document` to label memory input. The default is `<memory>`.

## Bring a Rust schema

The [Rust library](schema.md) supports domain types such as `Release` and `Metro`. The prebuilt packages know only the three schemas above. A JSON Schema description cannot carry Rust deserializers, edge checks or outcome functions. To expose those rules in your application, register the actual Rust types with `graaf-bindings`.

```rust,ignore
use graaf_bindings::graphs;

let hosts = graphs![Release, Metro];
let response = hosts.call(r#"{"op":"schema","schema":"Release"}"#);
```

The graph needs `GraphSchema`. The graph, nodes and edges each need `Serialize` and `DeserializeOwned` so callers can edit individual records. The [host test](../bindings/tests/host.rs) registers the release, code index and calibration schemas. It tests result requirements, typed edge payloads, endpoint checks on edited data and filtered completion in the middle of a chain. The registry dispatches only to compiled types. Register each schema name once.

A request has `op`, `schema` and an optional `document`. Text goes in `source`, a serialized graph in `graph`, and additional arguments in `args`. Only `schemas` omits the schema name. A reply is either `{"ok": …}` or `{"error": …}`. No operation executes a node.

```json
{
  "op": "shortest_path",
  "schema": "Graph",
  "graph": {
    "entry": "a",
    "nodes": [{"id": "a", "kind": "Node"}, {"id": "b", "kind": "Node"}],
    "edges": [{"from": "a", "to": "b"}]
  },
  "args": {"start": "a", "target": "b", "selection": [0]}
}
```

For JSON Schema export, enable the `schema` feature on `graaf-bindings`, derive `schemars::JsonSchema` on the graph and its records, and register `graphs![described; Release, Metro]`. With `generate` enabled, `Registry::contract()` describes the typed operations for those registrations. A custom distribution can replace [the packaged registry](../bindings/src/catalog.rs), regenerate its interface and rebuild the adapters. Check custom Serde representations and naming conventions against the language generators.

### What stays in Rust

The packages exchange owned values as JSON and recheck mutable graphs on each call. The [native measurements](benchmarks.md) exclude that cost. Borrowed views, Rust derives, host callbacks and the `petgraph` adapter live in Rust. Use arrays for indexed access, edge selections for filtered traversals and native file APIs for I/O. Use the Rust streaming writer when a complete output string would be too large.

## Regenerate the packages

Run these commands at the repository root with stable Rust, Python 3.11+ and `gofmt` available.

```sh
python3 scripts/bindings/generate.py
python3 scripts/bindings/generate.py --check
```

[The Rust operation list](../crates/graaf-bindings/src/api.rs) defines dispatch, argument and return types, and the short help for each call. Schemars describes those types and the Serde records in the registry. Run `cargo run --locked -p graaf-packages --features generate --bin graaf-api` to inspect that description.

[The generator](../scripts/bindings/generate.py) writes the public calls, types and README examples and tables. Edit the language's example file to change a snippet. Package builds copy the Markdown guides directly from `docs/`. The handwritten parts handle loading Rust or WebAssembly, language-specific errors, files and value encodings. CI checks for stale files and runs the examples against the packages.

## Cargo features

`graaf-packages` has an empty default feature set. All binding-specific dependencies are optional. The shared `catalog` feature selects the three packaged graphs. Each adapter enables it automatically.

| Target | Build from the repository root |
| --- | --- |
| PyO3 | `cargo build -p graaf-packages --features python --lib` |
| WebAssembly for TypeScript | `cargo build -p graaf-packages --features typescript --target wasm32-unknown-unknown --lib` |
| WASI for Go | `cargo build -p graaf-packages --features go --target wasm32-wasip1 --bin graaf-wasi` |
| WASI for Ruby | `cargo build -p graaf-packages --features ruby --target wasm32-wasip1 --bin graaf-wasi` |

These commands compile the adapters. Use the language-specific packaging instructions above to install them. [CI checks isolation](../scripts/check-features.sh) and tests the distribution archives.
